use super::{widgets::*, *};
use crate::{
    connection::expand_home,
    settings::{Cursor, Theme},
};
use egui::{
    Align, Align2, Button, Frame, Layout, Margin, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use egui_phosphor::regular as ico;

fn heading(ui: &mut Ui, p: Palette, label: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(19.).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(Button::new(RichText::new(ico::X).size(17.).color(p.muted)).frame(false))
                .on_hover_text("取消    Esc")
                .clicked()
            {
                ui.close();
            }
        });
    });
    ui.add_space(5.);
}

fn caption(ui: &mut Ui, p: Palette, text: &str) {
    ui.label(RichText::new(text).size(13.).color(p.muted));
}

fn field<'a>(value: &'a mut String, hint: &'a str) -> TextEdit<'a> {
    TextEdit::singleline(value)
        .char_limit(1024)
        .hint_text(hint)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(9, 7))
}

fn choice<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) {
    ui.horizontal(|ui| {
        for (item, label) in options {
            ui.selectable_value(value, *item, *label);
        }
    });
}

fn path_field(ui: &mut Ui, value: &mut String, hint: &str, folder: bool) {
    ui.horizontal(|ui| {
        let width = ui.available_width() - 45.;
        ui.add(field(value, hint).desired_width(width - 18.));
        #[cfg(target_os = "macos")]
        if ui
            .add_sized(
                [36., 32.],
                Button::new(RichText::new(ico::FOLDER_OPEN).size(18.)),
            )
            .on_hover_text("浏览…")
            .clicked()
        {
            let pick = rfd::FileDialog::new();
            let path = if folder {
                pick.pick_folder()
            } else {
                pick.pick_file()
            };
            if let Some(path) = path {
                *value = path.to_string_lossy().into_owned();
            }
        }
    });
}

fn warning(ui: &mut Ui, p: Palette, message: &str) {
    if !message.is_empty() {
        ui.label(RichText::new(message).size(13.).color(p.danger));
    }
}

fn actions(ui: &mut Ui, p: Palette, label: &str) -> bool {
    ui.add_space(8.);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let submit = primary(ui, p, label, vec2(106., 34.)).clicked();
        if ui.button("取消").clicked() {
            ui.close();
        }
        submit
    })
    .inner
}

fn server_fields(ui: &mut Ui, p: Palette, draft: &mut Server, focus: &mut bool) {
    choice(
        ui,
        &mut draft.protocol,
        &[
            (Protocol::Ssh, "SSH  终端"),
            (Protocol::Sftp, "SFTP  文件传输"),
        ],
    );
    ui.add_space(2.);
    caption(ui, p, "主机地址或 SSH 别名");
    let host = ui.add(field(&mut draft.host, "host.example.com"));
    if *focus {
        host.request_focus();
        *focus = false;
    }
    ui.columns(2, |cols| {
        caption(&mut cols[0], p, "用户名");
        cols[0].add(field(&mut draft.user, "使用 SSH 配置"));
        caption(&mut cols[1], p, "端口");
        cols[1].add(field(&mut draft.port, "默认 22").char_limit(5));
    });
    caption(ui, p, "连接名称（可选）");
    ui.add(field(&mut draft.name, "默认使用主机地址"));
    caption(ui, p, "身份文件（可选）");
    path_field(ui, &mut draft.identity, "使用系统 SSH 配置或代理", false);
    caption(ui, p, "密码和密钥口令请在终端中输入，应用不会保存。");
}

fn preferences(ui: &mut Ui, p: Palette, cfg: &mut Settings) {
    caption(ui, p, "外观");
    choice(
        ui,
        &mut cfg.theme,
        &[
            (Theme::Dark, "深色"),
            (Theme::Light, "浅色"),
            (Theme::System, "跟随系统"),
        ],
    );
    ui.horizontal(|ui| {
        ui.label("终端字号");
        ui.add(
            egui::Slider::new(&mut cfg.font_size, 10.0..=32.0)
                .step_by(1.)
                .suffix(" pt"),
        );
    });
    ui.horizontal(|ui| {
        ui.label("光标");
        choice(
            ui,
            &mut cfg.cursor,
            &[
                (Cursor::Bar, "竖线"),
                (Cursor::Block, "方块"),
                (Cursor::Underline, "下划线"),
            ],
        );
        ui.checkbox(&mut cfg.blink, "闪烁");
    });
    ui.separator();
    caption(ui, p, "默认终端");
    choice(
        ui,
        &mut cfg.shell,
        &[
            (Shell::Login, "系统默认"),
            (Shell::Zsh, "zsh"),
            (Shell::Bash, "bash"),
            (Shell::Sh, "sh"),
        ],
    );
    caption(ui, p, "启动目录");
    path_field(ui, &mut cfg.start_dir, "主目录  ~", true);
    ui.horizontal(|ui| {
        ui.label("历史行数");
        ui.add(
            egui::DragValue::new(&mut cfg.scrollback)
                .range(100..=100000)
                .speed(100.),
        );
        caption(ui, p, "仅保留在内存中");
    });
    caption(ui, p, "终端类型和目录对新会话生效。");
}

fn shortcuts(ui: &mut Ui, p: Palette) {
    for (name, keys) in [
        ("本地终端 / 远程连接", "⌘T   /   ⌘N"),
        ("在文件夹中打开", "⌘O"),
        ("左右分屏 / 上下分屏", "⌘D   /   ⇧⌘D"),
        ("切换窗格 / 最大化", "⌘]   /   ⌘回车"),
        ("切换标签页", "⌃Tab   /   ⌘1–9"),
        ("关闭窗格 / 标签页", "⌘W   /   ⇧⌘W"),
        ("复制 / 粘贴 / 全选", "⌘C   /   ⌘V   /   ⌘A"),
        ("查找 / 清除回滚历史", "⌘F   /   ⌘K"),
        ("放大 / 缩小 / 复原", "⌘+   /   ⌘−   /   ⌘0"),
        ("侧边栏 / 偏好设置", "⌘B   /   ⌘,"),
        ("中断当前命令", "⌃C"),
    ] {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), egui::Sense::hover());
        text(ui, r.left_center(), Align2::LEFT_CENTER, name, 14., p.text);
        text(
            ui,
            r.right_center(),
            Align2::RIGHT_CENTER,
            keys,
            14.,
            p.accent,
        );
    }
    ui.separator();
    caption(
        ui,
        p,
        "双击标签重命名。按住 Shift 拖动可在鼠标模式下选取文本。",
    );
}

impl TerminalApp {
    pub(super) fn dialogs(&mut self, ctx: &Context, p: Palette) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let frame = Frame::window(&ctx.style()).inner_margin(21);
        let id = egui::Id::new(("dialog", std::mem::discriminant(&dialog)));
        let area = egui::Modal::default_area(id).default_height(ctx.content_rect().height() - 30.);
        let response = egui::Modal::new(id)
            .area(area)
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(432.);
                let title = match &dialog {
                    Dialog::Server { index: Some(_), .. } => "编辑连接",
                    Dialog::Server { .. } => "新建连接",
                    Dialog::Preferences { .. } => "偏好设置",
                    Dialog::Rename { .. } => "重命名标签页",
                    Dialog::Paste { .. } => "确认粘贴到终端",
                    Dialog::Transfer { .. } => "SFTP 文件传输",
                    Dialog::Delete(_) => "删除保存的连接",
                    Dialog::ConfirmClose(None) => "退出 WindTermPlus",
                    Dialog::ConfirmClose(Some((_, true))) => "关闭标签页",
                    Dialog::ConfirmClose(Some(_)) => "关闭当前窗格",
                    Dialog::Help => "键盘快捷键",
                    Dialog::Error(_) => "遇到问题",
                };
                heading(ui, p, title);
                ui.spacing_mut().item_spacing.y = 8.;
                self.dialog_body(ctx, ui, p, &mut dialog);
            });
        if !response.should_close() && self.dialog.is_none() {
            self.dialog = Some(dialog);
        } else {
            ctx.request_repaint();
        }
    }

    fn dialog_body(&mut self, ctx: &Context, ui: &mut Ui, p: Palette, dialog: &mut Dialog) {
        // Only the editor scrolls. Keep both the title and action buttons reachable.
        let editor = ScrollArea::vertical()
            .max_height((ctx.content_rect().height() - 190.).max(155.))
            .auto_shrink([false, true]);
        match dialog {
            Dialog::Server {
                index,
                draft,
                error,
                focus,
            } => {
                editor.show(ui, |ui| server_fields(ui, p, draft, focus));
                warning(ui, p, error);
                ui.add_space(6.);
                let mut connect = false;
                let mut save = false;
                ui.horizontal(|ui| {
                    if let Some(i) = *index
                        && ui
                            .add(Button::new(RichText::new("删除…").color(p.danger)).frame(false))
                            .clicked()
                    {
                        self.dialog = Some(Dialog::Delete(i));
                        ui.close();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        connect = primary(ui, p, "连接", vec2(96., 34.)).clicked();
                        save = ui.add_sized([83., 34.], Button::new("保存")).clicked();
                        if ui.button("取消").clicked() {
                            ui.close();
                        }
                    });
                });
                if save || connect {
                    let server = draft.trimmed();
                    if let Err(e) = server.args(server.protocol) {
                        *error = e;
                        return;
                    }
                    if save {
                        let mut cfg = self.cfg.clone();
                        if let Some(i) = *index {
                            cfg.servers[i] = server;
                        } else {
                            cfg.servers.push(server);
                        }
                        if let Err(e) = self.save(ctx, cfg) {
                            *error = e;
                            return;
                        }
                        self.sidebar = Some(true);
                    } else {
                        self.open(ctx, Target::Remote(server.protocol, server), None);
                    }
                    ui.close();
                }
            }
            Dialog::Preferences { draft, error } => {
                editor.show(ui, |ui| preferences(ui, p, draft));
                warning(ui, p, error);
                if actions(ui, p, "应用设置") {
                    let path = expand_home(draft.start_dir.trim());
                    if !path.is_absolute() || !path.is_dir() {
                        *error = "请选择存在的目录或使用绝对路径".into();
                        return;
                    }
                    match self.save(ctx, draft.clone()) {
                        Ok(()) => ui.close(),
                        Err(e) => *error = e,
                    }
                }
            }
            Dialog::Rename { id, name, focus } => {
                let input = ui.add(field(name, "留空则使用默认名称").char_limit(64));
                if *focus {
                    input.request_focus();
                    *focus = false;
                }
                if actions(ui, p, "确定")
                    || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                {
                    if let Some(tab) = self.desk.tabs.iter_mut().find(|t| t.active == *id) {
                        tab.custom_title = name.trim().into();
                    }
                    ui.close();
                }
            }
            Dialog::Paste { id, text } => {
                ui.label("包含换行或大量文本。粘贴可能会直接执行其中的命令。");
                let preview = text.chars().take(850).collect::<String>();
                Frame::NONE
                    .fill(p.canvas)
                    .corner_radius(6.)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("preview")
                            .max_height(155.)
                            .show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new(preview).monospace()).wrap());
                            });
                    });
                if text.chars().count() > 850 {
                    caption(ui, p, "只展示前 850 个字符，确认后将粘贴全部内容。");
                }
                if actions(ui, p, "确认粘贴") {
                    if let Some(pane) = self.desk.panes.get(id)
                        && let Ok(s) = &pane.session
                    {
                        s.paste(text);
                    }
                    ui.close();
                }
            }
            Dialog::Transfer { id, draft, error } => {
                let Some(pane) = self.desk.panes.get(id) else {
                    ui.close();
                    return;
                };
                caption(ui, p, &pane.target.name());
                let upload = draft.direction == Direction::Upload;
                if upload {
                    caption(ui, p, "要上传的本地文件");
                    path_field(ui, &mut draft.local, "选择本地文件", false);
                    caption(ui, p, "远程目标路径（可选）");
                    ui.add(field(&mut draft.remote, "默认上传到当前远程目录"));
                } else {
                    caption(ui, p, "要下载的远程文件");
                    ui.add(field(&mut draft.remote, "当前目录下的文件名或远程绝对路径"));
                    caption(ui, p, "保存到本地");
                    path_field(ui, &mut draft.local, "选择下载目录", true);
                }
                caption(
                    ui,
                    p,
                    "请先确认终端已显示 sftp> 提示符。检查插入的命令和目标路径后按回车。同名文件可能被覆盖。",
                );
                warning(ui, p, error);
                if actions(
                    ui,
                    p,
                    if upload {
                        "插入上传命令"
                    } else {
                        "插入下载命令"
                    },
                ) {
                    if !pane.live() {
                        *error = "会话已断开，请重新连接".into();
                        return;
                    }
                    match draft.command() {
                        Ok(line) => {
                            if let Ok(session) = &pane.session {
                                session.paste(&line);
                            }
                            ui.close();
                        }
                        Err(e) => *error = e,
                    }
                }
            }
            Dialog::Delete(index) => {
                ui.label(format!(
                    "从列表删除「{}」？正在运行的会话将保留。",
                    self.cfg.servers[*index].label()
                ));
                if actions(ui, p, "删除") {
                    let mut cfg = self.cfg.clone();
                    cfg.servers.remove(*index);
                    if let Err(e) = self.save(ctx, cfg) {
                        self.dialog = Some(Dialog::Error(e));
                    }
                    ui.close();
                }
            }
            Dialog::ConfirmClose(target) => {
                ui.label(if target.is_none() {
                    "所有运行中的会话都将关闭。未保存的工作可能丢失。"
                } else {
                    "会话仍在运行。关闭后，未保存的工作可能丢失。"
                });
                if actions(ui, p, if target.is_none() { "退出" } else { "关闭" }) {
                    if let Some((id, whole)) = *target {
                        self.desk.close(id, whole);
                        self.find = None;
                        self.reveal_tab = true;
                    } else {
                        self.quit(ctx);
                    }
                    ui.close();
                }
            }
            Dialog::Help => {
                editor
                    .max_height(ctx.content_rect().height() - 125.)
                    .show(ui, |ui| shortcuts(ui, p));
            }
            Dialog::Error(e) => {
                ui.label(e.as_str());
                if ui.button("知道了").clicked() {
                    ui.close();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Context, TerminalApp) {
        let ctx = Context::default();
        let app = TerminalApp::start(
            &ctx,
            Settings {
                start_dir: "invalid".into(),
                ..Default::default()
            },
            None,
        );
        (ctx, app)
    }

    fn visible(ctx: &Context, app: &mut TerminalApp, height: f32, label: &str) -> bool {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(690., height));
        let mut found = false;
        for _ in 0..5 {
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                },
                |ctx| app.dialogs(ctx, Palette::new(true)),
            );
            found=frame.shapes.into_iter().any(|s|matches!(s.shape,egui::Shape::Text(t)
                if t.galley.text()==label && s.clip_rect.intersect(rect).contains_rect(t.visual_bounding_rect())));
        }
        found
    }

    #[test]
    fn server_controls_stay_visible_without_scrolling() {
        for h in [695., 440.] {
            let (ctx, mut app) = setup();
            app.run(&ctx, Command::Connect);
            assert!(
                visible(&ctx, &mut app, h, "保存"),
                "save missing at height {h}"
            );
            assert!(
                visible(&ctx, &mut app, h, "连接"),
                "connect missing at height {h}"
            );
        }
    }

    #[test]
    fn settings_can_be_applied_at_minimum_height() {
        let (ctx, mut app) = setup();
        app.run(&ctx, Command::Settings);
        assert!(visible(&ctx, &mut app, 440., "应用设置"));
    }
}
