mod forms;
use super::{widgets::*, *};
use crate::{connection::expand_home, settings::Theme};
use egui::{
    Align, Align2, Button, Frame, Layout, Margin, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use egui_phosphor::regular as ico;
pub(super) use forms::{ConnectionForm, Page};

fn heading(ui: &mut Ui, p: Palette, label: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(14.).strong());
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
}

fn session_heading(ui: &mut Ui, label: &str, expanded: &mut bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 27.), egui::Sense::hover());
    ui.painter().rect_filled(
        r.expand2(vec2(9., 0.)),
        egui::CornerRadius {
            nw: 4,
            ne: 4,
            ..Default::default()
        },
        theme::hex(0xf0f0f0),
    );
    text(
        ui,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        13.,
        theme::hex(0x333333),
    );
    let close = r.left_center() + vec2(4., 0.);
    let button = hit(
        ui,
        egui::Rect::from_center_size(close, vec2(16., 16.)),
        "关闭",
    );
    ui.painter().circle_filled(close, 6., theme::hex(0xff6058));
    if button.hovered() {
        text(
            ui,
            close,
            Align2::CENTER_CENTER,
            "×",
            12.,
            theme::hex(0x611208),
        );
    }
    if button.on_hover_text("取消    Esc").clicked() {
        ui.close();
    }
    ui.painter()
        .circle_filled(close + vec2(20., 0.), 6., theme::hex(0xd8d8d8));
    let zoom = close + vec2(40., 0.);
    let button = hit(
        ui,
        egui::Rect::from_center_size(zoom, vec2(16., 16.)),
        "缩放",
    );
    ui.painter().circle_filled(zoom, 6., theme::hex(0x27c840));
    if button.hovered() {
        text(
            ui,
            zoom,
            Align2::CENTER_CENTER,
            if *expanded { "−" } else { "+" },
            12.,
            theme::hex(0x0b5314),
        );
    }
    if button
        .on_hover_text(if *expanded { "还原" } else { "放大" })
        .clicked()
    {
        *expanded = !*expanded;
    }
}

fn caption(ui: &mut Ui, p: Palette, text: &str) {
    ui.label(RichText::new(text).size(12.).color(p.muted));
}

fn field<'a>(value: &'a mut String, hint: &'a str) -> TextEdit<'a> {
    TextEdit::singleline(value)
        .char_limit(1024)
        .hint_text(hint)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(5, 3))
}

fn path_field(ui: &mut Ui, value: &mut String, hint: &str, folder: bool) {
    ui.horizontal(|ui| {
        let width = ui.available_width() - 33.;
        ui.add(field(value, hint).desired_width(width - 10.));
        #[cfg(target_os = "macos")]
        if ui
            .add_sized(
                [26., 23.],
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
    ui.add_space(2.);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let submit = primary(ui, p, label, vec2(92., 24.)).clicked();
        if ui.button("取消").clicked() {
            ui.close();
        }
        submit
    })
    .inner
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
        ("左侧窗格 / 底部窗格", "⌘B   /   ⇧⌘B"),
        ("专注模式 / 偏好设置", "⇧⌘F   /   ⌘,"),
        ("编辑命令 / 返回终端", "⌘L   /   Esc"),
        ("执行 / 插入换行 / 历史", "回车   /   ⇧回车   /   ↑↓"),
        ("中断当前命令", "⌃C"),
    ] {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), egui::Sense::hover());
        text(ui, r.left_center(), Align2::LEFT_CENTER, name, 12., p.text);
        text(
            ui,
            r.right_center(),
            Align2::RIGHT_CENTER,
            keys,
            12.,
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
        let session = matches!(dialog, Dialog::Server { .. });
        let preferences = matches!(dialog, Dialog::Preferences { .. });
        let mut margin = Margin::same(9);
        if session {
            margin.top = 0;
        }
        let mut frame = Frame::window(&ctx.style()).inner_margin(margin);
        let id = egui::Id::new(("dialog", std::mem::discriminant(&dialog)));
        let mut area =
            egui::Modal::default_area(id).default_height(ctx.content_rect().height() - 30.);
        let mut modal = egui::Modal::new(id);
        if preferences {
            // This titleless panel is centered on the full macOS window, including its title bar.
            let offset = (ctx.content_rect().height() - 570.).clamp(0., 28.) / 2.;
            area = area.anchor(Align2::CENTER_CENTER, vec2(0., -offset));
            frame = frame.corner_radius(10).stroke(egui::Stroke::NONE);
            if !p.dark {
                modal =
                    modal.backdrop_color(egui::Color32::from_rgba_unmultiplied(180, 180, 180, 172));
            }
        }
        let response = modal.area(area).frame(frame).show(ctx, |ui| {
            let width: f32 = match &dialog {
                Dialog::Server { form, .. } if form.expanded => ctx.content_rect().width() - 40.,
                Dialog::Server { .. } => 620.,
                Dialog::Preferences { .. } => 558.,
                _ => 432.,
            };
            ui.set_width(width.min(ctx.content_rect().width() - 32.));
            let title = match &dialog {
                Dialog::Server { index: Some(_), .. } => "会话设置",
                Dialog::Server { .. } => "新建会话",
                Dialog::Preferences { .. } => "",
                Dialog::Rename { .. } => "重命名标签页",
                Dialog::Paste { .. } => "确认粘贴到终端",
                Dialog::Execute { .. } => "确认执行命令",
                Dialog::Transfer { .. } => "SFTP 文件传输",
                Dialog::Delete(_) => "删除保存的连接",
                Dialog::Disconnect(_) => "断开会话",
                Dialog::ConfirmClose(None) => "退出 WindTermPlus",
                Dialog::ConfirmClose(Some((_, true))) => "关闭标签页",
                Dialog::ConfirmClose(Some(_)) => "关闭当前窗格",
                Dialog::Focus(_) => "专注模式",
                Dialog::Help => "键盘快捷键",
                Dialog::Error(_) => "遇到问题",
            };
            if let Dialog::Server { form, .. } = &mut dialog {
                ui.spacing_mut().item_spacing.y = 0.;
                session_heading(ui, title, &mut form.expanded);
            } else if preferences {
                ui.spacing_mut().item_spacing.y = 0.;
            } else {
                heading(ui, p, title);
                ui.spacing_mut().item_spacing.y = 5.;
            }
            self.dialog_body(ctx, ui, p, &mut dialog);
        });
        if !response.should_close() && self.dialog.is_none() {
            self.dialog = Some(dialog);
        } else {
            if let Dialog::Execute { id, .. } = &dialog
                && Some(*id) == self.desk.active_id()
                && self.dialog.is_none()
            {
                self.edit_command(ctx, None);
                ctx.request_discard("恢复命令输入框焦点");
            }
            if session && let Some(Dialog::Preferences { parent, .. }) = &mut self.dialog {
                *parent = Some(Box::new(dialog));
            } else if let Dialog::Preferences {
                parent: Some(parent),
                ..
            } = dialog
            {
                self.dialog = Some(*parent);
            }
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
                form,
            } => {
                forms::connection(ui, p, draft, form, index.is_some(), focus, error);
                warning(ui, p, error);
                let mut connect = false;
                let mut save = false;
                ui.horizontal(|ui| {
                    if index.is_none() && ui.button("编辑默认设置…").clicked() {
                        self.run(ctx, Command::Settings);
                        ui.close();
                    }
                    if let Some(i) = *index
                        && ui
                            .add(Button::new(RichText::new("删除…").color(p.danger)).frame(false))
                            .clicked()
                    {
                        self.dialog = Some(Dialog::Delete(i));
                        ui.close();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ready = form.local || !draft.host.trim().is_empty();
                        ui.add_enabled_ui(ready, |ui| {
                            connect = primary(ui, p, "连接", vec2(79., 24.)).clicked();
                            if !form.local {
                                save = ui.add_sized([79., 24.], Button::new("保存")).clicked();
                            }
                        });
                        if ui.add_sized([79., 24.], Button::new("取消")).clicked() {
                            ui.close();
                        }
                    });
                });
                if save || connect {
                    if form.local {
                        let path = expand_home(form.directory.trim());
                        if !path.is_absolute() || !path.is_dir() {
                            *error = "请选择存在的目录或使用绝对路径".into();
                            return;
                        }
                        self.open(ctx, Target::Local(form.shell, path), None);
                        if let Some(tab) = self.desk.active_tab_mut() {
                            tab.custom_title = form.title.trim().into();
                        }
                        ui.close();
                        return;
                    }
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
                        self.docks.show_sessions();
                    } else {
                        self.open(ctx, Target::Remote(server.protocol, server), None);
                    }
                    ui.close();
                }
            }
            Dialog::Preferences {
                draft, error, page, ..
            } => {
                let failed_dir = (!error.is_empty()).then(|| draft.start_dir.clone());
                forms::preferences(ui, p, draft, page, error);
                let changed = *draft != self.cfg;
                if failed_dir.is_some_and(|dir| !changed || dir != draft.start_dir) {
                    error.clear();
                    ctx.request_repaint();
                }
                warning(ui, p, error);
                let apply = ui
                    .with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if changed { "应用设置" } else { "关闭" };
                        let submit = primary(ui, p, label, vec2(80., 24.)).clicked();
                        if (!changed && submit) || (changed && ui.button("取消").clicked()) {
                            ui.close();
                        }
                        if *page == Page::Appearance {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.colored_label(p.amber, "语言和窗口不透明度为只读项");
                            });
                        }
                        submit && changed
                    })
                    .inner;
                if apply {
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
            Dialog::Execute { id, text } => {
                if let Some(pane) = self.desk.panes.get(id) {
                    let target = command_bar::destination(*id, &pane.target);
                    ui.add(egui::Label::new(&target).truncate())
                        .on_hover_text(target);
                }
                ui.label("将发送全部内容并回车。多行命令可能连续执行，请先核对。");
                ScrollArea::vertical().max_height(160.).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text.as_str()).monospace()).wrap());
                });
                if actions(ui, p, "确认执行") {
                    self.execute_command(ctx, *id, text);
                    ui.close();
                }
            }
            Dialog::Paste { id, text, delivery } => {
                if let Some(options) = delivery {
                    ui.label(options.summary());
                }
                ui.label("请核对下方内容。换行可能会直接执行其中的命令。");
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
                        && pane.live()
                        && let Ok(s) = &pane.session
                    {
                        if let Some(options) = *delivery {
                            self.sender.start(*id, std::mem::take(text), options);
                        } else {
                            s.paste(text);
                        }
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
            Dialog::Focus(profile) => {
                if profile.editor(ui, p) {
                    self.enter_focus(ctx, *profile);
                    ui.close();
                }
            }
            Dialog::Disconnect(id) => {
                ui.label("断开将结束当前进程，未保存的工作可能丢失。标签页及回滚历史将保留。");
                if actions(ui, p, "断开") {
                    if let Some(pane) = self.desk.panes.get_mut(id)
                        && let Ok(session) = &mut pane.session
                    {
                        session.disconnect();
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
                        self.close(ctx, id, whole);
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
        assert!(visible(&ctx, &mut app, 440., "关闭"));
        let Some(Dialog::Preferences { draft, .. }) = &mut app.dialog else {
            panic!("settings editor closed unexpectedly");
        };
        draft.font_size += 1.;
        assert!(visible(&ctx, &mut app, 440., "应用设置"));
        assert!(visible(&ctx, &mut app, 440., "取消"));
    }
}
