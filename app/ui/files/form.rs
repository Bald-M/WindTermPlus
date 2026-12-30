//! Remote file dialogs are bound to the connection and directory that opened them.
use super::*;
use crate::Language;
use actions::Kind::{self, *};
use dialogs::{actions, caption, field, path_field, warning};
use egui::text::{CCursor, CCursorRange};
use std::io;

pub(in crate::ui) struct Form {
    kind: Kind,
    socket: PathBuf,
    directory: PathBuf,
    path: PathBuf,
    folder: bool,
    input: String,
    target: String,
    error: String,
    focus: bool,
    inspecting: Option<mpsc::Receiver<io::Result<remote::Properties>>>,
    properties: Option<remote::Properties>,
}

pub(in crate::ui) struct Job {
    pub(super) socket: PathBuf,
    directory: PathBuf,
    pub(super) kind: Kind,
    result: mpsc::Receiver<io::Result<()>>,
}

pub(super) fn start<T: Send + 'static>(
    ctx: &Context,
    socket: &Path,
    work: impl FnOnce(&Path) -> io::Result<T> + Send + 'static,
) -> mpsc::Receiver<io::Result<T>> {
    let ctx = ctx.clone();
    let socket = socket.to_owned();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work(&socket));
        ctx.request_repaint();
    });
    rx
}

fn parse_mode(input: &str) -> Option<u32> {
    if !(3..=4).contains(&input.len()) || !input.bytes().all(|b| matches!(b, b'0'..=b'7')) {
        return None;
    }
    u32::from_str_radix(input, 8).ok()
}

pub(super) fn failure(lang: Language, e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::AlreadyExists => lang
            .pick("Destination already exists.", "目标已存在，未覆盖。")
            .into(),
        io::ErrorKind::PermissionDenied => lang.pick("Permission denied.", "没有访问权限。").into(),
        io::ErrorKind::NotFound => lang
            .pick("File or directory not found.", "找不到文件或目录。")
            .into(),
        io::ErrorKind::TimedOut => lang
            .pick(
                "SFTP timed out. Refresh to check the result.",
                "SFTP 超时，请刷新确认结果。",
            )
            .into(),
        _ => UiError::new("SFTP operation failed", "SFTP 操作失败")
            .with_detail(e)
            .text(lang),
    }
}

impl TerminalApp {
    pub(in crate::ui) fn poll_file_job(&mut self, ctx: &Context) {
        let Some(job) = &self.file_job else { return };
        let result = match job.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(io::ErrorKind::BrokenPipe.into()),
        };
        // Navigation or switching tabs while a transfer runs must not take
        // the user back to the original directory or refresh another server.
        if job.kind != Download
            && self.files.socket.as_ref() == Some(&job.socket)
            && self.files.directory == job.directory
        {
            self.files.visit(ctx, job.directory.clone());
        }
        let lang = self.cfg.language;
        self.file_job = None;
        match result {
            Ok(()) => self.notify(lang.pick("SFTP operation completed.", "SFTP 操作已完成。")),
            Err(e) => {
                let message = failure(lang, e);
                if self.dialog.is_none() {
                    self.dialog = Some(Dialog::Error(message));
                } else {
                    self.notify(message);
                }
            }
        }
    }
}

impl Form {
    pub(super) fn new(ctx: &Context, files: &Files, kind: Kind, path: PathBuf) -> Self {
        let socket = files.socket.clone().expect("remote action requires SFTP");
        let folder = files.entries.iter().any(|e| e.path == path && e.directory);
        let input = match kind {
            Rename => path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_owned(),
            Move => files.typed_path(),
            _ => String::new(),
        };
        let inspecting = (kind == Property).then(|| {
            let path = path.clone();
            start(ctx, &socket, move |socket| {
                remote::channel(socket, move |s| s.properties(&path))
            })
        });
        Self {
            kind,
            socket,
            directory: files.directory.clone(),
            path,
            folder,
            input,
            target: String::new(),
            error: String::new(),
            focus: true,
            inspecting,
            properties: None,
        }
    }

    pub(in crate::ui) fn title(&self, lang: Language) -> &'static str {
        match self.kind {
            Remove => lang.pick("Confirm Removal", "删除"),
            Rename => lang.pick("Rename", "重命名"),
            Move => lang.pick("Move To", "移动到"),
            Download => lang.pick("Download", "下载"),
            Upload => lang.pick("Upload To Current Folder", "上传到当前目录"),
            NewDirectory => lang.pick("New Directory", "新建目录"),
            NewFile => lang.pick("New File", "新建文件"),
            NewLink => lang.pick("New Link", "新建链接"),
            Property => lang.pick("Property", "属性"),
        }
    }

    pub(in crate::ui) fn show(&mut self, ui: &mut Ui, p: Palette, app: &mut TerminalApp) {
        let lang = app.cfg.language;
        let create = matches!(self.kind, NewDirectory | NewFile | NewLink);
        let path = if create || self.kind == Upload {
            &self.directory
        } else {
            &self.path
        };
        // Keep the file name visible even when the parent path is long.
        ScrollArea::vertical()
            .max_height(72.)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(path.to_string_lossy().as_ref())
                        .wrap()
                        .selectable(true),
                );
            });
        let mut enter = false;
        let submit = match self.kind {
            Property => {
                if self.show_properties(ui, p, lang, app.file_job.is_none()) {
                    self.launch(ui, app);
                }
                return;
            }
            Remove => {
                let prompt = if self.folder {
                    lang.pick(
                        "Permanently remove this directory and all its contents?",
                        "永久删除此目录及其全部内容？",
                    )
                } else {
                    lang.pick("Permanently remove this item?", "永久删除此项？")
                };
                warning(ui, p, prompt);
                lang.pick("Remove", "确认删除")
            }
            Download | Upload => {
                let download = self.kind == Download;
                let hint = if download {
                    lang.pick("Local destination folder", "本地保存目录")
                } else {
                    lang.pick("Local file to upload", "要上传的本地文件")
                };
                caption(ui, p, hint);
                let input = path_field(ui, &mut self.input, hint, download, &mut self.error);
                if self.focus {
                    input.request_focus();
                    self.focus = false;
                }
                enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                caption(
                    ui,
                    p,
                    lang.pick(
                        "Existing items will not be overwritten.",
                        "不会覆盖已有文件或目录。",
                    ),
                );
                if download {
                    lang.pick("Save", "保存")
                } else {
                    lang.pick("Upload", "上传")
                }
            }
            Rename | Move | NewDirectory | NewFile | NewLink => {
                let hint = if self.kind == Move {
                    lang.pick("Remote destination folder", "远程目标目录")
                } else {
                    lang.pick("Name", "名称")
                };
                caption(ui, p, hint);
                let input = ui.add(field(&mut self.input, hint));
                if self.focus {
                    self.focus = false;
                    input.request_focus();
                    let mut state =
                        egui::TextEdit::load_state(ui.ctx(), input.id).unwrap_or_default();
                    state.cursor.set_char_range(Some(CCursorRange::two(
                        CCursor::new(0),
                        CCursor::new(self.input.chars().count()),
                    )));
                    state.store(ui.ctx(), input.id);
                }
                let mut submitted = input.lost_focus();
                if self.kind == NewLink {
                    let hint = lang.pick("Link target", "链接目标");
                    caption(ui, p, hint);
                    submitted = ui.add(field(&mut self.target, hint)).lost_focus();
                }
                enter = submitted && ui.input(|i| i.key_pressed(Key::Enter));
                if create {
                    lang.pick("Create", "创建")
                } else {
                    lang.pick("OK", "确定")
                }
            }
        };
        warning(ui, p, &self.error);
        let clicked = ui
            .allocate_ui(vec2(ui.available_width(), 26.), |ui| actions(ui, p, submit))
            .inner;
        if clicked || enter {
            self.launch(ui, app);
        }
    }

    fn launch(&mut self, ui: &mut Ui, app: &mut TerminalApp) {
        let lang = app.cfg.language;
        if app.file_job.is_some() {
            self.error = lang
                .pick("An SFTP operation is in progress.", "正在执行 SFTP 操作")
                .into();
            return;
        }
        if app.files.socket.as_ref() != Some(&self.socket) || app.files.directory != self.directory
        {
            self.error = lang
                .pick("The session or directory changed.", "会话或目录已改变。")
                .into();
            return;
        }
        match self.submit(ui.ctx(), lang) {
            Ok(job) => {
                app.file_job = Some(job);
                ui.close();
            }
            Err(error) => self.error = error.into(),
        }
    }

    fn job(
        &self,
        ctx: &Context,
        run: impl FnOnce(&mut remote::Client) -> io::Result<()> + Send + 'static,
    ) -> Job {
        Job {
            socket: self.socket.clone(),
            directory: self.directory.clone(),
            kind: self.kind,
            result: start(ctx, &self.socket, move |socket| {
                remote::channel(socket, run)
            }),
        }
    }

    fn submit(&self, ctx: &Context, lang: Language) -> Result<Job, &'static str> {
        let source = self.path.clone();
        let input = self.input.as_str();
        let name = || {
            self.path
                .file_name()
                .ok_or(lang.pick("Select an item.", "请选择文件或目录。"))
        };
        let new_path = || {
            if matches!(input, "" | "." | "..") || input.contains(['/', '\0']) {
                return Err(lang.pick(
                    "Enter a single name without slashes.",
                    "请输入不含斜杠的有效名称。",
                ));
            }
            Ok(self.directory.join(input))
        };
        let job = match self.kind {
            Rename | Move => {
                let dest = if self.kind == Rename {
                    new_path()?
                } else {
                    if input.is_empty() || input.contains('\0') {
                        return Err(lang.pick("Enter a destination folder.", "请输入目标目录。"));
                    }
                    self.directory.join(input).join(name()?)
                };
                self.job(ctx, move |s| s.rename(&source, &dest))
            }
            NewFile => {
                let dest = new_path()?;
                self.job(ctx, move |s| s.create(&dest))
            }
            NewDirectory => {
                let dest = new_path()?;
                self.job(ctx, move |s| s.mkdir(&dest))
            }
            NewLink => {
                let dest = new_path()?;
                if self.target.is_empty() || self.target.contains('\0') {
                    return Err(lang.pick("Enter a link target.", "请输入链接目标。"));
                }
                let target = PathBuf::from(&self.target);
                self.job(ctx, move |s| s.symlink(&target, &dest))
            }
            Download | Upload => {
                let local = crate::connection::expand_home(input);
                if input.is_empty() || !local.is_absolute() || input.contains('\0') {
                    return Err(lang.pick("Choose an absolute local path.", "请选择本地绝对路径。"));
                }
                if self.kind == Download {
                    let dest = local.join(name()?);
                    self.job(ctx, move |s| s.download(&source, &dest))
                } else {
                    let name = local
                        .file_name()
                        .ok_or(lang.pick("Choose a file.", "请选择文件。"))?;
                    let dest = self.directory.join(name);
                    self.job(ctx, move |s| s.upload(&local, &dest))
                }
            }
            Remove => {
                let folder = self.folder;
                self.job(ctx, move |s| s.remove(&source, folder))
            }
            Property => {
                let original = self
                    .properties
                    .as_ref()
                    .and_then(|p| p.attrs.mode)
                    .ok_or(lang.pick("Permissions unavailable.", "无法读取权限。"))?;
                let mode = parse_mode(input).ok_or(
                    lang.pick("Enter 3 or 4 octal digits.", "请输入三位或四位八进制权限。"),
                )?;
                self.job(ctx, move |s| s.permissions(&source, original, mode))
            }
        };
        Ok(job)
    }

    fn show_properties(&mut self, ui: &mut Ui, p: Palette, lang: Language, idle: bool) -> bool {
        if let Some(rx) = &self.inspecting {
            match rx.try_recv() {
                Ok(Ok(data)) => {
                    if let Some(mode) = data.attrs.mode {
                        self.input = format!("{:04o}", mode & 0o7777);
                    }
                    self.properties = Some(data);
                }
                Ok(Err(e)) => self.error = failure(lang, e),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = failure(lang, io::ErrorKind::BrokenPipe.into())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    return false;
                }
            }
            self.inspecting = None;
        }
        let mut editable = false;
        let mut changed = false;
        if let Some(data) = &self.properties {
            let a = &data.attrs;
            egui::Grid::new("sftp-properties")
                .num_columns(2)
                .spacing(vec2(16., 6.))
                .show(ui, |ui| {
                    let mut row = |key: &str, value: String| {
                        caption(ui, p, key);
                        ui.add(egui::Label::new(&value).truncate())
                            .on_hover_text(&value);
                        ui.end_row();
                    };
                    let kind = match a.kind() {
                        0o040000 => lang.pick("Directory", "目录"),
                        0o120000 => lang.pick("Symbolic link", "符号链接"),
                        0o100000 => lang.pick("File", "文件"),
                        _ => lang.pick("Other", "其他"),
                    };
                    row(lang.pick("Type", "类型"), kind.into());
                    if let Some(target) = &data.target {
                        row(
                            lang.pick("Link target", "链接目标"),
                            target.to_string_lossy().into_owned(),
                        );
                    }
                    if let Some(size) = a.size {
                        row(
                            lang.pick("Size", "大小"),
                            crate::language::local_format!(lang, "{size} Bytes", "{size} 字节"),
                        );
                    }
                    if let Some(time) = a.modified {
                        row(
                            lang.pick("Date Modified", "修改时间"),
                            chrono::DateTime::<chrono::Local>::from(time)
                                .format("%Y/%m/%d %H:%M:%S")
                                .to_string(),
                        );
                    }
                    if let Some((uid, gid)) = a.owner {
                        row("UID / GID", format!("{uid} / {gid}"));
                    }
                    if let Some(mode) = a.mode {
                        caption(ui, p, lang.pick("Permissions", "权限"));
                        ui.horizontal(|ui| {
                            editable = matches!(a.kind(), 0o040000 | 0o100000);
                            let mut preview = mode;
                            if editable {
                                // Keep a pasted fifth digit so validation rejects the
                                // entire value instead of applying a different mode.
                                if ui
                                    .add(field(&mut self.input, "0644").desired_width(55.))
                                    .changed()
                                {
                                    self.error.clear();
                                }
                                let new_mode = parse_mode(&self.input);
                                changed = new_mode != Some(mode & 0o7777);
                                if let Some(bits) = new_mode {
                                    preview = a.kind() | bits;
                                }
                            }
                            ui.monospace(attributes::unix_mode(preview));
                        });
                        ui.end_row();
                    }
                });
        }
        warning(ui, p, &self.error);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let apply = editable
                    && ui
                        .add_enabled(
                            idle && changed,
                            egui::Button::new(lang.pick("Apply Permissions", "应用权限")),
                        )
                        .clicked();
                if ui.button(lang.pick("Close", "关闭")).clicked() {
                    ui.close();
                }
                apply
            })
            .inner
        })
        .inner
    }
}

#[test]
fn permission_field_accepts_exactly_three_or_four_octal_digits() {
    assert_eq!(parse_mode("000"), Some(0));
    assert_eq!(parse_mode("640"), Some(0o640));
    assert_eq!(parse_mode("4755"), Some(0o4755));
    for input in ["", "07", "00777", "+64", "648", " 77", "7a7"] {
        assert_eq!(parse_mode(input), None);
    }
}
