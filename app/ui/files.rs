use super::{widgets::*, *};
use crate::language::UiError;
use egui::{Align2, Rect, ScrollArea, Ui, vec2};
use egui_phosphor::regular as ico;
use std::{fs, path::Path, sync::mpsc};

mod attributes;
mod table;

struct Entry {
    path: PathBuf,
    directory: bool,
    symlink: bool,
    extension: String,
    mode: Option<u32>,
    modified: Option<std::time::SystemTime>,
    size: Option<u64>,
    size_label: String,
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
        // DirEntry::metadata describes the link itself, including broken links.
        let metadata = item.metadata().ok();
        let modified = metadata.as_ref().and_then(|m| m.modified().ok());
        let size = metadata.as_ref().filter(|m| m.is_file()).map(|m| m.len());
        let path = item.path();
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        entries.push(Entry {
            directory: metadata.as_ref().is_some_and(|m| m.is_dir()),
            symlink: metadata.as_ref().is_some_and(|m| m.is_symlink()),
            mode: metadata.as_ref().map(attributes::mode),
            extension,
            path,
            modified,
            size,
            size_label: size.map(bytes).unwrap_or_default(),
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
    Kind,
    Size,
    Permissions,
}

#[derive(Default)]
struct Sort {
    column: Column,
    descending: bool,
    language: crate::Language,
}

impl Sort {
    fn apply(&self, entries: &mut [Entry]) {
        entries.sort_by(|a, b| {
            let order = match self.column {
                Column::Name => a.path.cmp(&b.path),
                Column::Modified => a.modified.cmp(&b.modified),
                Column::Kind => a.kind(self.language).cmp(b.kind(self.language)),
                Column::Size => a.size.cmp(&b.size),
                Column::Permissions => a.mode.cmp(&b.mode),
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
    size_chars: Option<usize>,
    error: Option<UiError>,
    loading: Option<mpsc::Receiver<Result<Vec<Entry>, UiError>>>,
    queued: Option<Context>,
}

impl Files {
    fn resort(&mut self, language: crate::Language) {
        let path = self
            .selected
            .and_then(|i| self.entries.get(i))
            .map(|entry| entry.path.clone());
        self.sort.language = language;
        self.sort.apply(&mut self.entries);
        self.selected = path.and_then(|path| self.entries.iter().position(|e| e.path == path));
    }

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
        self.size_chars = None;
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
                    self.size_chars = entries.iter().map(|e| e.size_label.len()).max();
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
                p.line,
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
            at(15.) + vec2(0., 1.5),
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
        ui.painter().rect_filled(rect, 0., p.panel);
        let foot = bottom(&mut rect, 30.);
        ui.painter().rect_filled(foot, 0., p.panel);
        let status = if files.loading.is_some() {
            lang.pick("Loading...", "正在读取…").to_owned()
        } else if files.total_size > 0 {
            crate::language::local_format!(
                lang,
                "{} items {}",
                "{} 项 {}",
                files.entries.len(),
                bytes(files.total_size)
            )
        } else {
            crate::language::local_format!(lang, "{} items", "{} 项", files.entries.len())
        };
        clipped(
            ui,
            foot.with_max_x(foot.right() - 80.)
                .translate(vec2(0., -0.5)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn file_rows_report_the_entry_mode_without_following_links() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report.txt");
        fs::write(&path, "local sample").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        symlink("missing", dir.path().join("alias")).unwrap();
        let files = list(dir.path(), false).unwrap();
        let en = crate::Language::English;
        let zh = crate::Language::SimplifiedChinese;
        assert_eq!(files[0].kind(en), "Symbolic link");
        assert!(files[0].permissions(en).starts_with('l'));
        assert_eq!(files[1].permissions(en), "-rw-r-----");
        assert_eq!(files[1].kind(en), "plain text document");
        assert_eq!(files[1].kind(zh), "纯文本文档");
    }

    #[cfg(unix)]
    #[test]
    fn socket_with_execute_bits_is_not_a_program() {
        use std::os::unix::{fs::PermissionsExt, net::UnixListener};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent");
        let _socket = UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        let rows = list(dir.path(), false).unwrap();
        let entry = &rows[0];
        assert_eq!(entry.permissions(crate::Language::English), "srwxr-xr-x");
        assert!(!entry.executable());
        assert_eq!(entry.kind(crate::Language::English), "Socket");
        assert_eq!(entry.kind(crate::Language::SimplifiedChinese), "套接字");
    }

    #[cfg(unix)]
    #[test]
    fn executability_comes_from_the_mode_not_the_extension() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        for (name, mode) in [("script.sh", 0o644), ("tool", 0o750)] {
            let path = dir.path().join(name);
            fs::write(&path, "").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        }
        let rows = list(dir.path(), false).unwrap();
        assert!(!rows[0].executable());
        assert!(rows[1].executable());
        assert_eq!(rows[1].kind(crate::Language::English), "Execute File");
    }

    #[test]
    fn filer_type_and_permission_sorts_keep_directories_first() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("folder")).unwrap();
        fs::write(dir.path().join("a.sh"), "").unwrap();
        fs::write(dir.path().join("z.txt"), "").unwrap();
        let mut rows = list(dir.path(), false).unwrap();
        let mut sort = Sort {
            column: Column::Kind,
            ..Default::default()
        };
        sort.apply(&mut rows);
        assert!(rows[0].directory);
        assert!(rows[1].path.ends_with("z.txt"));
        rows[1].mode = Some(0o600);
        rows[2].mode = Some(0o755);
        sort.column = Column::Permissions;
        sort.descending = true;
        sort.apply(&mut rows);
        assert!(rows[0].directory);
        assert!(rows[1].path.ends_with("a.sh"));
        sort.descending = false;
        sort.apply(&mut rows);
        assert!(rows[1].path.ends_with("z.txt"));
    }

    #[test]
    fn switching_language_keeps_the_selected_file_while_sorting_by_type() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.sh", "z.txt"] {
            fs::write(dir.path().join(name), "").unwrap();
        }
        let mut files = Files {
            entries: list(dir.path(), false).unwrap(),
            selected: Some(0),
            ..Default::default()
        };
        files.sort.column = Column::Kind;
        files.resort(crate::Language::English);
        assert_eq!(files.selected, Some(1));
        files.resort(crate::Language::SimplifiedChinese);
        assert_eq!(files.selected, Some(0));
        assert!(files.entries[0].path.ends_with("a.sh"));
    }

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
