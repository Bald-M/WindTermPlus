use super::{widgets::*, *};
use crate::language::UiError;
use egui::{Align2, Rect, ScrollArea, Ui, vec2};
use egui_phosphor::regular as ico;
use std::{fs, path::Path, sync::mpsc};

struct Entry {
    path: PathBuf,
    directory: bool,
    modified: Option<std::time::SystemTime>,
    size: Option<u64>,
}

fn list(path: &Path, hidden: bool) -> Result<Vec<Entry>, UiError> {
    let mut entries = Vec::new();
    for item in fs::read_dir(path)
        .map_err(|e| UiError::new("Cannot read directory", "无法读取目录").with_detail(e))?
    {
        let item =
            item.map_err(|e| UiError::new("Cannot read entry", "无法读取条目").with_detail(e))?;
        if !hidden && item.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let metadata = item.metadata().ok();
        let modified = metadata.as_ref().and_then(|m| m.modified().ok());
        let size = metadata.as_ref().filter(|m| m.is_file()).map(|m| m.len());
        entries.push(Entry {
            directory: metadata.is_some_and(|m| m.is_dir()),
            path: item.path(),
            modified,
            size,
        });
    }
    Sort::default().apply(&mut entries);
    Ok(entries)
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Column {
    #[default]
    Name,
    Modified,
    Size,
}

#[derive(Default)]
struct Sort {
    column: Column,
    descending: bool,
}

impl Sort {
    fn apply(&self, entries: &mut [Entry]) {
        entries.sort_by(|a, b| {
            let order = match self.column {
                Column::Name => a.path.cmp(&b.path),
                Column::Modified => a.modified.cmp(&b.modified),
                Column::Size => a.size.cmp(&b.size),
            }
            .then(a.path.cmp(&b.path));
            b.directory.cmp(&a.directory).then(if self.descending {
                order.reverse()
            } else {
                order
            })
        });
    }
}

fn bytes(size: u64) -> String {
    if size < 1024 {
        return format!("{size} Bytes");
    }
    let mut n = size as f64 / 1024.;
    for unit in ["KB", "MB", "GB", "TB"] {
        if n < 1024. || unit == "TB" {
            return format!("{n:.1} {unit}");
        }
        n /= 1024.;
    }
    unreachable!()
}

#[derive(Default)]
pub(super) struct Files {
    pane: Option<u64>,
    directory: PathBuf,
    path: String,
    hidden: bool,
    entries: Vec<Entry>,
    selected: Option<usize>,
    sort: Sort,
    total_size: u64,
    error: Option<UiError>,
    loading: Option<mpsc::Receiver<Result<Vec<Entry>, UiError>>>,
    queued: Option<Context>,
}

impl Files {
    pub(super) fn set_hidden(&mut self, ctx: &Context, hidden: bool) {
        if hidden != self.hidden {
            self.hidden = hidden;
            if !self.directory.as_os_str().is_empty() {
                self.visit(ctx, self.directory.clone());
            }
        }
    }

    // Keep at most one scan in flight. Rapid navigation replaces the queued destination.
    fn visit(&mut self, ctx: &Context, path: PathBuf) {
        self.directory = path;
        self.total_size = 0;
        self.path = self.directory.to_string_lossy().into_owned();
        self.selected = None;
        self.error = None;
        self.entries.clear();
        if self.loading.is_some() {
            self.queued = Some(ctx.clone());
        } else {
            self.scan(ctx.clone());
        }
    }

    fn scan(&mut self, ctx: Context) {
        let (tx, rx) = mpsc::channel();
        self.loading = Some(rx);
        let path = self.directory.clone();
        let hidden = self.hidden;
        std::thread::spawn(move || {
            let _ = tx.send(list(&path, hidden));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.loading {
            let result = rx.try_recv();
            if matches!(result, Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            self.loading = None;
            if let Some(ctx) = self.queued.take() {
                self.scan(ctx);
                return;
            }
            match result {
                Ok(Ok(mut entries)) => {
                    if self.sort.column != Column::Name || self.sort.descending {
                        self.sort.apply(&mut entries);
                    }
                    self.total_size = entries.iter().filter_map(|e| e.size).sum();
                    self.entries = entries;
                }
                Ok(Err(e)) => self.error = Some(e),
                Err(_) => {
                    self.error = Some(UiError::new("Failed to read directory", "读取目录失败"))
                }
            }
        }
    }
}

impl TerminalApp {
    pub(super) fn file_pane(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut rect: Rect,
        pending: &mut Option<Command>,
    ) {
        let lang = crate::Language::current(ui.ctx());
        let main = self.desk.current(Group::Main).map(|tab| tab.active);
        let pane = main.map(|id| &self.desk.panes[&id]);
        let local = pane.and_then(|pane| match &pane.target {
            Target::Local(_, path, _) if pane.session.is_ok() => Some(path),
            _ => None,
        });
        let files = &mut self.files;
        if files.pane != main || (local.is_some() && files.directory.as_os_str().is_empty()) {
            files.pane = main;
            if let Some(path) = local {
                files.visit(ui.ctx(), path.clone());
            } else {
                *files = Files {
                    pane: main,
                    hidden: self.cfg.interface.hidden_files,
                    loading: files.loading.take(),
                    ..Default::default()
                };
            }
        }
        let bar = top(&mut rect, if p.dark { 31. } else { 37. });
        let at = |dx| bar.right_center() - vec2(dx, 0.);
        let mut visit = None;
        let edit = bar.shrink2(vec2(4., 4.)).with_max_x(bar.right() - 94.);
        if local.is_some() {
            let id = ui.make_persistent_id("directory");
            let focused = ui.memory(|m| m.has_focus(id));
            let input = edit.with_max_x(edit.right() - 24.);
            let mut short = String::new();
            if !focused {
                let limit = (input.width() / theme::UI_ADVANCE).floor() as usize;
                let suffix = files
                    .path
                    .chars()
                    .count()
                    .saturating_sub(limit.saturating_sub(1));
                short.extend(files.path.chars().skip(suffix));
                if !short.ends_with(std::path::is_separator) {
                    short.push(std::path::MAIN_SEPARATOR);
                }
            }
            let response = ui.place(
                input,
                egui::TextEdit::singleline(if focused { &mut files.path } else { &mut short })
                    .id(id)
                    .frame(false)
                    .desired_width(input.width() - 4.)
                    .margin(egui::Margin::symmetric(2, 2))
                    .char_limit(4096),
            );
            ui.painter().rect_filled(
                Rect::from_min_size(edit.left_bottom() - vec2(0., 1.), vec2(edit.width(), 1.)),
                0.,
                if focused { p.accent } else { p.line },
            );
            let clear = tool(
                ui,
                p,
                edit.right_center() - vec2(13., 0.),
                ico::BACKSPACE,
                lang.pick("Clear path", "清空路径"),
                15.,
            );
            if clear.clicked() {
                files.path.clear();
                response.request_focus();
            } else if response.lost_focus() {
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    let path = crate::connection::expand_home(files.path.trim());
                    visit = Some(files.directory.join(path));
                } else {
                    files.path = files.directory.to_string_lossy().into_owned();
                }
            }
            response.on_hover_text(files.directory.to_string_lossy());
        } else {
            rule(
                ui,
                p,
                Rect::from_min_size(edit.left_bottom() - vec2(0., 1.), vec2(edit.width(), 1.)),
            );
            text(
                ui,
                edit.left_center() + vec2(4., -0.5),
                Align2::LEFT_CENTER,
                lang.pick("Filter", "筛选"),
                12.,
                if p.dark { p.line } else { p.text },
            );
        }
        if tool(
            ui,
            p,
            at(80.),
            ico::ARROW_UP,
            lang.pick("Parent Directory", "上层目录"),
            15.,
        )
        .clicked()
        {
            visit = files.directory.parent().map(Path::to_owned);
        }
        let dirs = tool(
            ui,
            p,
            at(62.),
            ico::CARET_DOWN,
            lang.pick("Select Directory", "选择目录"),
            11.,
        );
        egui::Popup::menu(&dirs).show(|ui| {
            if let Some(start) = local
                && ui
                    .button(lang.pick("Session Directory", "会话起始目录"))
                    .clicked()
            {
                visit = Some(start.clone());
                ui.close();
            }
            menu_items(
                ui,
                pending,
                &[(
                    lang.pick("Open in Folder...", "在文件夹中打开…"),
                    Command::Folder,
                )],
            );
        });
        if tool(
            ui,
            p,
            at(43.),
            ico::ARROWS_CLOCKWISE,
            lang.pick("Refresh", "刷新"),
            16.,
        )
        .clicked()
            && local.is_some()
        {
            visit = Some(files.directory.clone());
        }
        let more = tool(
            ui,
            p,
            at(16.),
            ico::DOTS_THREE_VERTICAL,
            lang.pick("More", "更多"),
            16.,
        );
        egui::Popup::menu(&more).show(|ui| {
            let mut hidden = self.cfg.interface.hidden_files;
            if local.is_some()
                && ui
                    .checkbox(&mut hidden, lang.pick("Show Hidden Files", "显示隐藏项"))
                    .changed()
            {
                *pending = Some(Command::ToggleHiddenFiles);
            }
            menu_items(
                ui,
                pending,
                &[(
                    lang.pick("Open in Folder...", "在文件夹中打开…"),
                    Command::Folder,
                )],
            );
        });
        if let Some(dir) = visit {
            files.visit(ui.ctx(), dir);
        }
        if local.is_none() {
            let action = match pane.map(|p| &p.target) {
                Some(target) if target.sftp_source().is_some() => {
                    Some((lang.pick("Open SFTP", "打开 SFTP"), Command::Sftp))
                }
                Some(Target::Remote(Protocol::Sftp, _)) => {
                    Some((lang.pick("Upload File...", "上传文件…"), Command::Upload))
                }
                _ => None,
            };
            if let (Some((label, cmd)), Some(id)) = (action, main) {
                let r = Rect::from_center_size(rect.center() - vec2(0., 13.), vec2(100., 23.));
                if ui.place(r, egui::Button::new(label)).clicked() {
                    self.run(ui.ctx(), Command::Focus(id));
                    *pending = Some(cmd);
                }
                if cmd == Command::Upload
                    && ui
                        .place(
                            r.translate(vec2(0., 26.)),
                            egui::Button::new(lang.pick("Download File...", "下载文件…")),
                        )
                        .clicked()
                {
                    self.run(ui.ctx(), Command::Focus(id));
                    *pending = Some(Command::Download);
                }
            } else {
                text(
                    ui,
                    rect.center(),
                    Align2::CENTER_CENTER,
                    lang.pick("No filer available", "没有可用的文件管理器"),
                    12.,
                    p.text,
                );
            }
            return;
        }
        files.poll();
        ui.painter().rect_filled(rect, 0., p.canvas);
        let foot = bottom(&mut rect, 30.);
        let status = if files.loading.is_some() {
            lang.pick("Loading...", "正在读取…").to_owned()
        } else if files.total_size > 0 {
            crate::language::local_format!(
                lang,
                "{} items  {}",
                "{} 项 {}",
                files.entries.len(),
                bytes(files.total_size)
            )
        } else {
            crate::language::local_format!(lang, "{} items", "{} 项", files.entries.len())
        };
        clipped(
            ui,
            foot.with_max_x(foot.right() - 80.),
            &status,
            12.,
            p.text,
        );
        let open = tool(
            ui,
            p,
            foot.right_center() - vec2(68., 1.),
            ico::FOLDER_OPEN,
            lang.pick("Open Local Shell Here", "在此目录打开本地终端"),
            16.,
        )
        .clicked();
        if tool(
            ui,
            p,
            foot.right_center() - vec2(42., 1.),
            ico::MAP_PIN,
            lang.pick("Copy Directory Path", "复制目录路径"),
            15.,
        )
        .clicked()
        {
            ui.ctx()
                .copy_text(files.directory.to_string_lossy().into_owned());
        }
        if tool(
            ui,
            p,
            foot.right_center() - vec2(16., 1.),
            ico::MAP_PIN_LINE,
            lang.pick("Go to Session Directory", "返回会话起始目录"),
            15.,
        )
        .clicked()
        {
            files.visit(ui.ctx(), local.unwrap().clone());
        }
        let (enter, insert) = files.table(ui, p, rect);
        if let Some(path) = enter {
            files.visit(ui.ctx(), path);
        }
        if open {
            let path = files.directory.clone();
            self.open(
                ui.ctx(),
                Target::Local(
                    self.cfg.shell,
                    path,
                    self.cfg.session_defaults.local.clone(),
                ),
                None,
            );
        } else if let (Some(path), Some(id)) = (insert, main) {
            self.run(ui.ctx(), Command::Focus(id));
            self.insert_paths(vec![path]);
        }
    }
}

impl Files {
    fn table(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut rect: Rect,
    ) -> (Option<PathBuf>, Option<PathBuf>) {
        let lang = crate::Language::current(ui.ctx());
        let mut insert = None;
        let mut enter = None;
        let header = top(&mut rect, 20.);
        if rect.height() <= 0. {
            return (None, None);
        }
        let name_width = if self.entries.is_empty() { 100. } else { 166. };
        let table_width = rect.width().max(name_width + 246.);
        let list = &mut sub_ui(ui, rect, "entries");
        list.spacing_mut().item_spacing = egui::Vec2::ZERO;
        list.spacing_mut().scroll = egui::style::ScrollStyle {
            bar_width: 8.,
            ..egui::style::ScrollStyle::solid()
        };
        if let Some(error) = &self.error {
            list.colored_label(p.danger, error.text(lang));
            return (None, None);
        }
        let output = ScrollArea::both()
            .id_salt(&self.directory)
            .auto_shrink([false, false])
            .show_rows(list, 24., self.entries.len(), |ui, rows| {
                ui.set_width(table_width);
                for index in rows {
                    let entry = &self.entries[index];
                    let label = entry.path.file_name().unwrap_or_default().to_string_lossy();
                    let r = list_row(ui, p, &label, self.selected == Some(index));
                    if r.clicked() {
                        self.selected = Some(index);
                    }
                    if double_click(&r, &entry.path) {
                        if entry.directory {
                            enter = Some(entry.path.clone())
                        } else {
                            insert = Some(entry.path.clone())
                        }
                    }
                    let center = r.rect.left_center() + vec2(14., 0.);
                    if entry.directory {
                        folder_icon(ui, center)
                    } else {
                        text(ui, center, Align2::CENTER_CENTER, ico::FILE, 15., p.muted);
                    }
                    let left = r.rect.left();
                    let split = left + name_width;
                    clipped(
                        ui,
                        r.rect.with_min_x(left + 26.).with_max_x(split - 4.),
                        &label,
                        12.,
                        p.text,
                    );
                    if let Some(time) = entry.modified {
                        let date =
                            chrono::DateTime::<chrono::Local>::from(time).format("%Y/%m/%d %H:%M");
                        clipped(
                            ui,
                            r.rect.with_min_x(split + 4.).with_max_x(split + 138.),
                            &date.to_string(),
                            12.,
                            p.text,
                        );
                    }
                    if let Some(size) = entry.size {
                        clipped(
                            ui,
                            r.rect.with_min_x(split + 146.),
                            &bytes(size),
                            12.,
                            p.text,
                        );
                    }
                    r.on_hover_text(label).context_menu(|ui| {
                        if ui.button(lang.pick("Copy Path", "复制路径")).clicked() {
                            ui.ctx()
                                .copy_text(entry.path.to_string_lossy().into_owned());
                            ui.close()
                        }
                        if ui.button(lang.pick("Insert Path", "插入路径")).clicked() {
                            insert = Some(entry.path.clone());
                            ui.close();
                        }
                    });
                }
            });
        let mut x = header.left() - output.state.offset.x;
        for (column, label, width) in [
            (Column::Name, lang.pick("Name", "名称"), name_width),
            (Column::Modified, lang.pick("Modified", "修改时间"), 142.),
            (
                Column::Size,
                lang.pick("Size", "大小"),
                table_width - name_width - 142.,
            ),
        ] {
            let area =
                Rect::from_min_size(egui::pos2(x, header.top()), vec2(width, header.height()));
            let button = hit(ui, area, label);
            if button.clicked() {
                self.sort.descending = self.sort.column == column && !self.sort.descending;
                self.sort.column = column;
                self.sort.apply(&mut self.entries);
                self.selected = None;
                ui.ctx().request_repaint();
            }
            ui.painter().rect_filled(
                area,
                0.,
                if button.hovered() {
                    p.hover
                } else {
                    p.inactive_tab.gamma_multiply(0.42)
                },
            );
            rule(ui, p, area.with_min_x(area.right() - 1.));
            text(
                ui,
                area.left_center() + vec2(3., 0.),
                Align2::LEFT_CENTER,
                label,
                12.,
                p.text,
            );
            if self.sort.column == column {
                text(
                    ui,
                    area.right_center() - vec2(6., 0.),
                    Align2::RIGHT_CENTER,
                    if self.sort.descending { "▼" } else { "▲" },
                    9.,
                    p.muted,
                );
            }
            x += width;
        }
        (enter, insert)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_sort_folders_before_files_and_respect_hidden_setting() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a"), "data").unwrap();
        fs::create_dir(dir.path().join("folder")).unwrap();
        fs::write(dir.path().join(".hidden"), "data").unwrap();
        let entries = list(dir.path(), false).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries[0].directory && entries[0].path.ends_with("folder"));
        assert!(!entries[1].directory && entries[1].path.ends_with("a"));
        assert_eq!(list(dir.path(), true).unwrap().len(), 3);
        let Err(error) = list(&entries[1].path, false) else {
            panic!("read a file as a directory")
        };
        let english = error.text(crate::Language::English);
        let chinese = error.text(crate::Language::SimplifiedChinese);
        assert_eq!(
            english.strip_prefix("Cannot read directory · "),
            chinese.strip_prefix("无法读取目录 · ")
        );
        assert!(english.starts_with("Cannot read directory · "));
    }

    #[test]
    fn busy_file_pane_coalesces_navigation_and_rejects_stale_output() {
        let dir = tempfile::tempdir().unwrap();
        let latest = dir.path().join("latest");
        fs::create_dir(&latest).unwrap();
        fs::write(latest.join("selected"), "content").unwrap();
        let ctx = Context::default();
        let (tx, rx) = mpsc::channel();
        let mut files = Files {
            loading: Some(rx),
            ..Default::default()
        };
        for _ in 0..20 {
            files.visit(&ctx, dir.path().into());
        }
        files.visit(&ctx, latest.clone());
        assert!(tx.send(Err(UiError::new("stale", "过时"))).is_ok());
        let deadline = Instant::now() + Duration::from_secs(4);
        while files.loading.is_some() && Instant::now() < deadline {
            files.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(files.directory, latest);
        assert!(files.error.is_none());
        assert_eq!(files.entries.len(), 1);
        assert!(files.entries[0].path.ends_with("selected"));
    }

    #[test]
    fn replacing_a_directory_request_discards_stale_results_and_handles_errors() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut files = Files::default();
        let mut poll = |a: PathBuf, b: PathBuf| {
            files.visit(&ctx, a);
            files.visit(&ctx, b.clone());
            let deadline = Instant::now() + Duration::from_secs(4);
            while files.loading.is_some() && Instant::now() < deadline {
                files.poll();
                std::thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(files.directory, b);
            assert!(files.loading.is_none());
            files.error.is_some()
        };
        let missing = dir.path().join("missing");
        assert!(!poll(missing.clone(), dir.path().into()));
        assert!(poll(dir.path().into(), missing));
    }
}
