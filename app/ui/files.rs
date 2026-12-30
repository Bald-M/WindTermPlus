use super::{widgets::*, *};
use crate::language::UiError;
use egui::{Align2, Rect, ScrollArea, Ui, vec2};
use egui_phosphor::regular as ico;
use std::{fs, path::Path, sync::mpsc};

mod actions;
mod attributes;
mod completion;
mod document;
pub(super) use document::Document;
mod form;
pub(super) use form::{Form, Job};
mod footer;
mod highlight;
mod remote;
mod rewrite;
mod table;

struct Entry {
    path: PathBuf,
    directory: bool,
    symlink: bool,
    /// The name in lower case, for sorting.
    folded: String,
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
            folded: item.file_name().to_string_lossy().to_lowercase(),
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
                Column::Name => a.folded.cmp(&b.folded),
                Column::Modified => a.modified.cmp(&b.modified),
                Column::Kind => a.kind(self.language).cmp(b.kind(self.language)),
                Column::Size => a.size.cmp(&b.size),
                Column::Permissions => a.mode.cmp(&b.mode),
            }
            .then_with(|| a.path.cmp(&b.path));
            let order = b.directory.cmp(&a.directory).then(order);
            if self.descending {
                order.reverse()
            } else {
                order
            }
        });
    }
}

/// The local time of a file, or nothing if the calendar cannot represent it.
/// Damaged file systems can hold such times, and chrono panics on converting them.
fn date(time: std::time::SystemTime) -> Option<String> {
    use chrono::TimeZone;
    let seconds = match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).ok()?,
        Err(before) => {
            let before = before.duration();
            -i64::try_from(before.as_secs()).ok()? - i64::from(before.subsec_nanos() > 0)
        }
    };
    let time = chrono::Local.timestamp_opt(seconds, 0).single()?;
    Some(time.format("%Y/%m/%d %H:%M:%S").to_string())
}

/// Whole units have no fraction, kilobytes have one digit and larger units two.
pub(super) fn bytes(size: u64) -> String {
    let (unit, name, digits) = match size {
        0..1_000 => (1, "Bytes", 0),
        1_000..1_000_000 => (1_000, "KB", 1),
        1_000_000..1_000_000_000 => (1_000_000, "MB", 2),
        1_000_000_000..1_000_000_000_000 => (1_000_000_000, "GB", 2),
        _ => (1_000_000_000_000, "TB", 2),
    };
    if size.is_multiple_of(unit) {
        return format!("{} {name}", size / unit);
    }
    let label = format!("{:.digits$} {name}", size as f64 / unit as f64);
    // Rounding up to the next unit keeps the smaller one.
    label.replacen("1000.", "1,000.", 1)
}

fn more_rows(l: crate::Language, local: bool, hidden: bool) -> Vec<popup::Row<Command>> {
    use popup::{Row, item};
    let off = |en, zh, keys| item(l.pick(en, zh), keys, None);
    vec![
        off("Go &Backward", "后退", "Alt+Left").icon().into(),
        off("Go &Forward", "前进", "Alt+Right").into(),
        Row::Rule,
        off("&Copy To...", "复制到…", "F3").into(),
        off("Copy &From...", "从…复制", "F4").into(),
        Row::Rule,
        off("&Remove", "移除", "Del").into(),
        off("Re&name...", "重命名…", "F2").into(),
        off("&Move To...", "移动到…", "F6").into(),
        Row::Rule,
        off("New &Directory...", "新建目录…", "Meta+Shift+N").into(),
        off("New &File...", "新建文件…", "Meta+N").into(),
        off("New &Link...", "新建链接…", "Meta+L").into(),
        Row::Rule,
        off("&Set Default Editor...", "设置默认编辑器…", "").into(),
        item(
            l.pick("Show &Hidden Items", "显示隐藏项"),
            "",
            local.then_some(Command::ToggleHiddenFiles),
        )
        .check(hidden)
        .into(),
    ]
}

struct Listing {
    directory: PathBuf,
    entries: Vec<Entry>,
}

#[derive(Default)]
pub(super) struct Files {
    socket: Option<PathBuf>,
    pane: Option<u64>,
    directory: PathBuf,
    /// Visited directories, most recent first.
    recent: Vec<PathBuf>,
    path: String,
    hidden: bool,
    entries: Vec<Entry>,
    selected: Option<usize>,
    focus: Option<egui::Id>,
    pub(super) restore_focus: bool,
    shortcut: Option<(table::Action, PathBuf)>,
    busy: Option<actions::Kind>,
    sort: Sort,
    total_size: u64,
    size_chars: Option<usize>,
    /// The width that the footer needs to keep its text whole.
    pub(super) least: f32,
    error: Option<UiError>,
    loading: Option<mpsc::Receiver<Result<Listing, UiError>>>,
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

    /// The path field ends in a separator, as in the original.
    fn typed_path(&self) -> String {
        let mut path = self.directory.to_string_lossy().into_owned();
        if !path.ends_with(std::path::is_separator) {
            path.push(std::path::MAIN_SEPARATOR);
        }
        path
    }

    // Keep at most one scan in flight. Rapid navigation replaces the queued destination.
    fn visit(&mut self, ctx: &Context, path: PathBuf) {
        self.recent.retain(|dir| *dir != path);
        self.recent.insert(0, path.clone());
        self.recent.truncate(20);
        self.directory = path;
        self.total_size = 0;
        self.size_chars = None;
        self.restore_focus |= self.focused(ctx);
        self.selected = None;
        self.shortcut = None;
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
        let socket = self.socket.clone();
        std::thread::spawn(move || {
            let result = match socket {
                Some(socket) => remote::list(&socket, path, hidden),
                None => list(&path, hidden).map(|entries| Listing {
                    directory: path,
                    entries,
                }),
            };
            let _ = tx.send(result);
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
                Ok(Ok(Listing {
                    directory,
                    mut entries,
                })) => {
                    if self.directory != directory {
                        self.directory = directory.clone();
                        self.recent.remove(0);
                        self.recent.retain(|dir| *dir != directory);
                        self.recent.insert(0, directory);
                    }
                    if self.socket.is_some()
                        || self.sort.column != Column::Name
                        || self.sort.descending
                    {
                        self.sort.apply(&mut entries);
                    }
                    self.total_size = entries
                        .iter()
                        .filter_map(|e| e.size)
                        .fold(0u64, u64::saturating_add);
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
        let socket = pane.and_then(|pane| {
            pane.target.sftp_source()?;
            let session = pane.session.as_ref().ok()?;
            let monitor = session.monitor.as_ref()?;
            if session.exited() {
                return None;
            }
            let socket = monitor.socket();
            if socket.is_none() {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(500));
            }
            socket
        });
        let remote = socket.is_some();
        let home = local
            .map(PathBuf::as_path)
            .or_else(|| remote.then(|| Path::new(".")));
        let files = &mut self.files;
        if files.pane != main
            || files.socket != socket
            || (home.is_some() && files.directory.as_os_str().is_empty())
        {
            // Never carry entries or directory history across SSH connections.
            if home.is_none() || files.socket != socket {
                *files = Files {
                    socket,
                    // A new visit queues behind any outstanding scan and discards its result.
                    loading: files.loading.take(),
                    hidden: self.cfg.interface.hidden_files,
                    ..Default::default()
                };
            }
            files.pane = main;
            if let Some(path) = home {
                files.visit(ui.ctx(), path.to_owned());
                files.path = files.typed_path();
            }
        }
        let mut bar = top(&mut rect, if p.dark { 31. } else { 37. });
        // In the narrowest panel an overflow arrow stands in for the last tool.
        let narrow = bar.width() < 154.;
        if narrow {
            bar.max.x += 12.;
        }
        let at = |dx| bar.right_center() - vec2(dx, 0.);
        let mut visit = None;
        let edit = bar.shrink2(vec2(4., 4.)).with_max_x(bar.right() - 94.);
        if home.is_some() {
            let id = ui.make_persistent_id("directory");
            let focused = ui.memory(|m| m.has_focus(id));
            if !focused {
                files.path = files.typed_path();
            }
            let length = files.path.chars().count();
            let field = egui::TextEdit::singleline(&mut files.path)
                .font(egui::FontId::monospace(12.))
                .char_limit(4096);
            let top = if p.dark { 4. } else { 7. };
            let columns = edit.left() + 4.0..=edit.right() - 28.;
            let area = line_edit::row(ui, columns, edit.top() + top);
            let response = line_edit::show(ui, area, p.panel, id, length, field);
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
            } else if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let value = files.path.trim();
                let path = if remote {
                    if value == "~" || value.starts_with("~/") {
                        Path::new(".").join(value.trim_start_matches('~').trim_start_matches('/'))
                    } else {
                        files.directory.join(value)
                    }
                } else {
                    files.directory.join(crate::connection::expand_home(value))
                };
                visit = Some(path);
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
            ico::ARROW_LEFT,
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
        let rows = || {
            files
                .recent
                .iter()
                .map(|dir| {
                    let label = dir.to_string_lossy().replace('&', "＆");
                    popup::item(label, "", dir.clone()).into()
                })
                .collect()
        };
        let popup = egui::Popup::menu(&dirs)
            .anchor(egui::pos2(bar.right() - 92., bar.center().y + 11.5))
            .gap(0.);
        if let Some(dir) = popup::show(popup, p, rows) {
            visit = Some(dir);
        }
        if tool(
            ui,
            p,
            at(43.),
            ico::ARROWS_CLOCKWISE,
            lang.pick("Refresh", "刷新"),
            16.,
        )
        .clicked()
            && home.is_some()
        {
            visit = Some(files.directory.clone());
        }
        let label = lang.pick("More", "更多");
        let more = if narrow {
            footer::overflow(ui, p, at(20.), label)
        } else {
            tool(
                ui,
                p,
                at(15.) + vec2(0., 1.5),
                ico::DOTS_THREE_VERTICAL,
                label,
                16.,
            )
        };
        let hidden = self.cfg.interface.hidden_files;
        let popup = popup::below(&more, (-1., -0.5));
        if let Some(command) = popup::show(popup, p, || more_rows(lang, home.is_some(), hidden)) {
            *pending = Some(command);
        }
        if let Some(dir) = visit {
            files.visit(ui.ctx(), dir);
        }
        if home.is_none() {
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
                let width = if cmd == Command::Upload {
                    (rect.width() - 8.).clamp(0., 136.)
                } else {
                    100.
                };
                let r = Rect::from_center_size(rect.center() - vec2(0., 13.), vec2(width, 23.));
                if ui.place(r, egui::Button::new(label).truncate()).clicked() {
                    self.run(ui.ctx(), Command::Focus(id));
                    *pending = Some(cmd);
                }
                if cmd == Command::Upload
                    && ui
                        .place(
                            r.translate(vec2(0., 26.)),
                            egui::Button::new(lang.pick("Download File...", "下载文件…"))
                                .truncate(),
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
        files.busy = self
            .file_job
            .as_ref()
            .filter(|job| Some(&job.socket) == files.socket.as_ref())
            .map(|job| job.kind);
        ui.painter().rect_filled(rect, 0., p.panel);
        let under = ui.interact(rect, ui.id().with("file-menu"), egui::Sense::click());
        let foot = bottom(&mut rect, 30.);
        let action = files.footer(ui, p, foot);
        match action {
            Some(footer::Action::Copy) => ui
                .ctx()
                .copy_text(files.directory.to_string_lossy().into_owned()),
            Some(footer::Action::Home) => files.visit(ui.ctx(), home.unwrap().to_owned()),
            _ => {}
        }
        let background = under.id;
        let (mut enter, mut insert, chosen) = files.table(ui, p, rect, under);
        // egui still blocks focus on widgets drawn below the previous modal
        // for one pass. Restore it after the table has registered its rows.
        if std::mem::take(&mut files.restore_focus) {
            let id = files
                .focus
                .filter(|_| files.selected.is_some())
                .unwrap_or(background);
            ui.memory_mut(|m| m.request_focus(id));
            files.focus = Some(id);
        }
        if let Some((action, path)) = chosen
            && self.dialog.is_none()
        {
            use table::Action;
            let name = path.file_name().map(PathBuf::from).unwrap_or_default();
            let copy = |path: &Path| ui.ctx().copy_text(path.to_string_lossy().into_owned());
            match action {
                Action::Refresh => enter = Some(files.directory.clone()),
                Action::Remote(kind) => {
                    if self.file_job.is_some() && kind != actions::Kind::Property {
                        self.notify(
                            lang.pick("An SFTP operation is in progress.", "正在执行 SFTP 操作"),
                        );
                        return;
                    }
                    self.dialog = Some(Dialog::Filer(Box::new(Form::new(
                        ui.ctx(),
                        files,
                        kind,
                        path,
                    ))));
                }
                Action::Open => enter = Some(path),
                Action::View { edit } => {
                    self.dialog = Some(Dialog::Document(Box::new(Document::new(
                        ui.ctx(),
                        files,
                        path,
                        edit,
                    ))));
                }
                Action::Edit if remote => {}
                Action::Edit => {
                    let mut open = std::process::Command::new("/usr/bin/open");
                    match open.arg("-t").arg(path).spawn() {
                        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
                        Err(_) => {
                            let text = lang.pick("Could not open the file.", "无法打开文件。");
                            self.dialog = Some(Dialog::Error(text.into()));
                        }
                    }
                }
                Action::CopyDirectory => copy(&files.directory),
                Action::InsertDirectory => insert = Some(files.directory.clone()),
                Action::CopyName => copy(&name),
                Action::CopyPath => copy(&path),
                Action::InsertName => insert = Some(name),
                Action::InsertPath => insert = Some(path),
            }
        }
        if let Some(path) = enter {
            files.visit(ui.ctx(), path);
        }
        if !remote && action == Some(footer::Action::Open) {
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
            if remote {
                let Some(path) = path.to_str() else {
                    self.notify(lang.pick("The path is not valid UTF-8.", "路径不是有效的 UTF-8"));
                    return;
                };
                match input::file_arg(path, input::Quoting::Posix, lang) {
                    Ok(arg) => self.paste(format!("{arg} ")),
                    Err(e) => self.notify(e),
                }
            } else {
                self.insert_paths(vec![path]);
            }
        }
    }
}

#[cfg(test)]
fn pointer_input(pos: egui::Pos2, click: bool) -> egui::RawInput {
    let mut raw = egui::RawInput::default();
    raw.events.push(egui::Event::PointerMoved(pos));
    if click {
        for pressed in [true, false] {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    // Windows cannot hold such times.
    #[cfg(unix)]
    #[test]
    fn times_outside_the_calendar_have_no_label() {
        use std::time::{Duration, UNIX_EPOCH};
        let far = |seconds| {
            UNIX_EPOCH
                .checked_add(Duration::from_secs(seconds))
                .unwrap()
        };
        assert_eq!(date(far(99_999_999_999_999)), None);
        // The last second that chrono knows, which a time zone can push further.
        assert!(date(far(8_210_266_876_799)).is_some());
        assert_eq!(date(far(8_210_266_876_800)), None);
        assert_eq!(date(far(86_400 * 365)).unwrap().len(), 19);
        let before = UNIX_EPOCH - Duration::from_millis(86_400_500);
        assert!(date(before).unwrap().starts_with("1969/12/3"));
    }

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
    fn filer_descending_sorts_put_directories_last() {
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
        assert!(rows[0].path.ends_with("a.sh"));
        assert!(rows[2].directory);
        sort.descending = false;
        sort.apply(&mut rows);
        assert!(rows[1].path.ends_with("z.txt"));
    }

    #[test]
    fn names_sort_without_regard_to_case_or_digits() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Zz2", "zz", "b", "A1", "a b", "_x", "9z", "10z", "中文"] {
            fs::write(dir.path().join(name), "").unwrap();
        }
        let rows = list(dir.path(), false).unwrap();
        let names: Vec<_> = rows
            .iter()
            .map(|row| row.path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["10z", "9z", "_x", "a b", "A1", "b", "zz", "Zz2", "中文"]
        );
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
