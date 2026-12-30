mod bevel;
mod controls;
mod forms;
mod keyboard;
mod login;
pub(super) use keyboard::Keyboard;
mod panel;
mod quit;
use super::{widgets::*, *};
use crate::{
    connection::{check_entry, expand_home},
    settings::Theme,
};
use egui::{
    Align, Align2, Button, Frame, Layout, Margin, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use egui_phosphor::regular as ico;
pub(super) use forms::{AssistantForm, ConnectionForm, Page, reset_engines};
pub(super) use login::LoginForm;
pub(super) use panel::PanelSize;

fn heading(ui: &mut Ui, p: Palette, label: &str) {
    let lang = crate::Language::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(14.).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(Button::new(RichText::new(ico::X).size(17.).color(p.muted)).frame(false))
                .on_hover_text(lang.pick("Cancel    Esc", "取消    Esc"))
                .clicked()
            {
                ui.close();
            }
        });
    });
}

fn title_text(ui: &Ui, center: egui::Pos2, label: &str) {
    #[cfg(target_os = "macos")]
    if ui.input(|input| input.viewport().native_pixels_per_point.is_some()) {
        let scale = if ui.ctx().pixels_per_point() <= 1. {
            1
        } else {
            2
        };
        let dark = ui.visuals().dark_mode;
        let focused = ui.input(|i| i.focused);
        let id = egui::Id::new(("session-title", scale, label, dark, focused));
        let texture = ui
            .data(|d| d.get_temp::<Option<egui::TextureHandle>>(id))
            .unwrap_or_else(|| {
                let texture = panel::title_image(label, scale, dark, focused).map(|image| {
                    ui.ctx()
                        .load_texture("session title", image, egui::TextureOptions::LINEAR)
                });
                ui.data_mut(|d| d.insert_temp(id, texture.clone()));
                texture
            });
        if let Some(texture) = texture {
            let size = texture.size_vec2() / scale as f32;
            ui.painter().image(
                texture.id(),
                egui::Rect::from_center_size(center, size),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                egui::Color32::WHITE,
            );
            return;
        }
    }
    let ink = if ui.input(|i| i.focused) {
        0x474747
    } else {
        0xa7a6a6
    };
    text(
        ui,
        center,
        Align2::CENTER_CENTER,
        label,
        13.,
        theme::hex(ink),
    );
}

/// A window that cannot be zoomed shows neither its title nor a live zoom button.
fn window_heading(ui: &mut Ui, label: &str, expanded: Option<&mut bool>) {
    use icons::WindowControl;
    let lang = crate::Language::current(ui.ctx());
    let (r, heading) =
        ui.allocate_exact_size(vec2(ui.available_width(), 28.), egui::Sense::hover());
    heading.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label));
    panel::title_bar(ui, r.expand2(vec2(9., 0.)));
    if expanded.is_some() {
        title_text(ui, r.center(), label);
    }
    let close = r.left_center() + vec2(5., 0.);
    let middle = close + vec2(20., 0.);
    let hover = ui.rect_contains_pointer(egui::Rect::from_center_size(middle, vec2(56., 16.)));
    let pressed =
        |button: &egui::Response| button.is_pointer_button_down_on() && button.contains_pointer();
    let button = hit(
        ui,
        egui::Rect::from_center_size(close, vec2(16., 16.)),
        lang.pick("Close", "关闭"),
    );
    WindowControl::Close.paint(ui, close, hover, pressed(&button));
    if button
        .on_hover_text(lang.pick("Cancel    Esc", "取消    Esc"))
        .clicked()
    {
        ui.close();
    }
    WindowControl::Minimize.paint(ui, middle, false, false);
    let zoom = close + vec2(40., 0.);
    let Some(expanded) = expanded else {
        // Every disabled control has the same gray face.
        WindowControl::Minimize.paint(ui, zoom, false, false);
        return;
    };
    let button = hit(
        ui,
        egui::Rect::from_center_size(zoom, vec2(16., 16.)),
        lang.pick("Zoom", "缩放"),
    );
    WindowControl::Zoom.paint(ui, zoom, hover, pressed(&button));
    if button
        .on_hover_text(if *expanded {
            lang.pick("Restore", "还原")
        } else {
            lang.pick("Zoom In", "放大")
        })
        .clicked()
    {
        *expanded = !*expanded;
    }
}

pub(super) fn caption(ui: &mut Ui, p: Palette, text: &str) {
    ui.label(RichText::new(text).size(12.).color(p.muted));
}

pub(super) fn field<'a>(value: &'a mut String, hint: &'a str) -> TextEdit<'a> {
    TextEdit::singleline(value)
        .font(egui::FontId::monospace(12.))
        .char_limit(1024)
        .hint_text(hint)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(5, 3))
}

pub(super) fn path_field(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    folder: bool,
    error: &mut String,
) -> egui::Response {
    let lang = crate::Language::current(ui.ctx());
    ui.horizontal(|ui| {
        let width = ui.available_width() - 33.;
        let edit = ui.add(field(value, hint).desired_width(width - 10.));
        if ui
            .add_sized(
                [26., 23.],
                Button::new(RichText::new(ico::FOLDER_OPEN).size(18.)),
            )
            .on_hover_text(lang.pick("Browse...", "浏览…"))
            .clicked()
        {
            let pick = rfd::FileDialog::new();
            let path = if folder {
                pick.pick_folder()
            } else {
                pick.pick_file()
            };
            if let Some(path) = path {
                // A lossy conversion can select a different local file.
                if let Some(path) = path.to_str() {
                    *value = path.to_owned();
                    error.clear();
                } else {
                    value.clear();
                    *error = lang
                        .pick("The local path is not valid UTF-8.", "本地路径不是 UTF-8")
                        .into();
                }
            }
        }
        edit
    })
    .inner
}

pub(super) fn warning(ui: &mut Ui, p: Palette, message: &str) {
    if !message.is_empty() {
        ui.label(RichText::new(message).size(13.).color(p.danger));
    }
}

pub(super) fn actions(ui: &mut Ui, p: Palette, label: &str) -> bool {
    let lang = crate::Language::current(ui.ctx());
    ui.add_space(2.);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let submit = primary(ui, p, label, vec2(92., 24.)).clicked();
        if ui.button(lang.pick("Cancel", "取消")).clicked() {
            ui.close();
        }
        submit
    })
    .inner
}

fn session_directory(value: &str, lang: crate::Language) -> Result<PathBuf, String> {
    let path = expand_home(value.trim());
    if path.is_absolute() && path.is_dir() {
        check_entry(&path).map_err(|e| e.text(lang))?;
        Ok(path)
    } else {
        Err(lang
            .pick(
                "Choose an existing directory using an absolute path.",
                "请选择存在的目录或使用绝对路径",
            )
            .into())
    }
}

impl TerminalApp {
    pub(super) fn dialogs(&mut self, ctx: &Context, p: Palette) {
        let lang = self.cfg.language;
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let session = matches!(dialog, Dialog::Server { .. });
        let preferences = matches!(dialog, Dialog::Preferences { .. });
        let quit = matches!(dialog, Dialog::Quit { .. });
        let editing = session
            && !matches!(
                dialog,
                Dialog::Server {
                    mode: SessionEdit::New,
                    ..
                }
            );
        let mut margin = Margin::same(9);
        if session || quit {
            margin.top = 0;
        }
        let mut frame = Frame::window(&ctx.style()).inner_margin(margin);
        let nested = matches!(
            dialog,
            Dialog::Server {
                mode: SessionEdit::Defaults { .. },
                ..
            }
        );
        let id = egui::Id::new(("dialog", std::mem::discriminant(&dialog), nested));
        let mut area =
            egui::Modal::default_area(id).default_height(ctx.content_rect().height() - 30.);
        let mut modal = egui::Modal::new(id);
        let custom = session || preferences || quit;
        let panel = match &dialog {
            Dialog::Server { mode, .. } => panel::Style::session(mode),
            Dialog::Quit { .. } => panel::Style::Message,
            _ => panel::Style::Preferences,
        };
        if custom {
            frame = frame
                .stroke(egui::Stroke::NONE)
                .fill(egui::Color32::TRANSPARENT);
        }
        let [wash, veil] = panel::backdrop(ctx.pixels_per_point());
        if preferences || editing {
            // This titleless panel is centered on the full macOS window, including its title bar.
            let height = if editing { 608. } else { 570. };
            let offset = (ctx.content_rect().height() - height).clamp(0., 28.) / 2.;
            area = area.anchor(Align2::CENTER_CENTER, vec2(0., -offset));
            modal = modal.backdrop_color(wash);
        } else if session || quit {
            // These windows float above an undimmed workbench.
            modal = modal.backdrop_color(egui::Color32::TRANSPARENT);
        }
        let response = modal.area(area).frame(frame).show(ctx, |ui| {
            if (preferences || editing) && veil != egui::Color32::TRANSPARENT {
                let screen = ctx.content_rect();
                ui.painter()
                    .with_clip_rect(screen)
                    .rect_filled(screen, 0., veil);
            }
            let background = custom.then(|| {
                let painter = ui.painter();
                [(); 2].map(|()| painter.add(egui::Shape::Noop))
            });
            let width: f32 = match &dialog {
                Dialog::Server { form, .. } => {
                    form.window.visible(ctx.content_rect().size()).x - 18.
                }
                Dialog::Preferences { window, .. } => {
                    window.visible(ctx.content_rect().size()).x - 18.
                }
                Dialog::Document(_) => 780.,
                Dialog::Quit { .. } => quit::SIZE.x - 18.,
                _ => 432.,
            };
            ui.set_width(width.min(ctx.content_rect().width() - if session { 24. } else { 32. }));
            let title = match &dialog {
                Dialog::Server {
                    mode: SessionEdit::Saved(_),
                    ..
                } => lang.pick("Session Settings", "会话设置"),
                Dialog::Server {
                    mode: SessionEdit::Defaults { .. },
                    ..
                } => lang.pick("Default Session Settings", "默认会话设置"),
                Dialog::Server { .. } => lang.pick("New Session", "新建会话"),
                Dialog::Preferences { .. } => "",
                Dialog::Rename { .. } => lang.pick("Rename Tab", "重命名标签页"),
                Dialog::Paste { .. } => lang.pick("Confirm Paste", "确认粘贴到终端"),
                Dialog::Mcp(_) => lang.pick("MCP Command Request", "MCP 命令请求"),
                Dialog::Execute { .. } => lang.pick("Confirm Command", "确认执行命令"),
                Dialog::Filer(form) => form.title(lang),
                Dialog::Login(_) => lang.pick("Sign In", "登录"),
                Dialog::Document(doc) => doc.title(lang),
                Dialog::Transfer { .. } => lang.pick("SFTP File Transfer", "SFTP 文件传输"),
                Dialog::Delete(_) => lang.pick("Delete Saved Session", "删除保存的连接"),
                Dialog::Disconnect(_) => lang.pick("Disconnect Session", "断开会话"),
                Dialog::CloseTabs(_) => lang.pick("Close Tabs", "关闭多个标签页"),
                Dialog::Quit { .. } => lang.pick("Quit WindTermPlus", "退出 WindTermPlus"),
                Dialog::ConfirmClose(_, true) => lang.pick("Close Tab", "关闭标签页"),
                Dialog::ConfirmClose(..) => lang.pick("Close Pane", "关闭当前窗格"),
                Dialog::Focus(_) => lang.pick("Focus Mode", "专注模式"),
                Dialog::Highlights { .. } => lang.pick("Highlight Text", "高亮文本"),
                Dialog::Error(_) => lang.pick("Error", "遇到问题"),
            };
            if let Dialog::Server { form, .. } = &mut dialog {
                ui.spacing_mut().item_spacing.y = 0.;
                if !editing {
                    window_heading(ui, title, Some(&mut form.window.expanded));
                }
            } else if quit {
                ui.spacing_mut().item_spacing.y = 0.;
                window_heading(ui, title, None);
            } else if preferences {
                ui.spacing_mut().item_spacing.y = 0.;
            } else {
                heading(ui, p, title);
                ui.spacing_mut().item_spacing.y = 5.;
            }
            self.dialog_body(ctx, ui, p, &mut dialog);
            if let Some([shadow, index]) = background {
                let bounds = ui.min_rect() + margin;
                ui.painter()
                    .with_clip_rect(ctx.content_rect())
                    .set(shadow, panel::shadow(ui, bounds, panel));
                ui.painter()
                    .set(index, panel::background(ui, bounds, p.raised, panel));
                if panel.titled() {
                    panel::window_rim(ui, bounds);
                } else {
                    panel::rim(ui, bounds);
                }
                match &mut dialog {
                    Dialog::Server {
                        form,
                        mode: SessionEdit::New,
                        ..
                    } => form.window.resize(ui, bounds),
                    Dialog::Preferences { window, .. } => {
                        window.resize(ui, bounds);
                        if forms::editing_engine(ctx) {
                            panel::dim(ui, bounds);
                        }
                    }
                    _ => {}
                }
            }
        });
        // A click outside must not discard what was typed.
        let stray = response.backdrop_response.clicked()
            && !response.response.should_close()
            && matches!(
                dialog,
                Dialog::Server { .. }
                    | Dialog::Preferences { .. }
                    | Dialog::Login(_)
                    | Dialog::Filer(_)
                    | Dialog::Transfer { .. }
                    | Dialog::Rename { .. }
                    | Dialog::Highlights { .. }
            );
        let mut closing = !stray && response.should_close();
        if closing && let Dialog::Document(doc) = &mut dialog {
            closing = !doc.hold();
        }
        if !closing && self.dialog.is_none() {
            self.dialog = Some(dialog);
        } else {
            if let Dialog::Mcp(pending) = dialog {
                let approved = pending.approved;
                self.resolve_mcp(pending, approved);
                ctx.request_repaint();
                return;
            }
            if matches!(dialog, Dialog::Filer(_) | Dialog::Document(_)) && self.dialog.is_none() {
                self.files.restore_focus = true;
                ctx.request_discard("restore file list focus");
            }
            if let Dialog::Quit { parent, .. } = dialog {
                if self.dialog.is_none() && !self.quitting {
                    self.dialog = parent.map(|parent| *parent);
                }
                ctx.request_repaint();
                return;
            }
            if let Dialog::Execute { id, .. } = &dialog
                && Some(*id) == self.desk.active_id()
                && self.dialog.is_none()
            {
                self.edit_command(ctx, None);
                ctx.request_discard("restore command input focus");
            }
            if session
                && let Some(Dialog::Server {
                    mode: SessionEdit::Defaults { parent },
                    ..
                }) = &mut self.dialog
            {
                *parent = Some(Box::new(dialog));
            } else if session && let Some(Dialog::Login(form)) = &mut self.dialog {
                form.parent = Some(Box::new(dialog));
            } else if let Dialog::Login(form) = dialog {
                LoginForm::forget(ctx);
                if self.dialog.is_none() {
                    self.dialog = form.parent.map(|parent| *parent);
                }
            } else if let Dialog::Server {
                mode:
                    SessionEdit::Defaults {
                        parent: Some(parent),
                    },
                ..
            } = dialog
            {
                self.dialog = Some(*parent);
            }
            if preferences {
                AssistantForm::forget(ctx);
            }
            ctx.request_repaint();
        }
    }

    fn submit_session(
        &mut self,
        ctx: &Context,
        mode: &SessionEdit,
        draft: &Server,
        form: &ConnectionForm,
        save: bool,
    ) -> Result<(), String> {
        let lang = self.cfg.language;
        if matches!(mode, SessionEdit::Defaults { .. }) {
            let mut cfg = self.cfg.clone();
            form.local_options
                .logging
                .validate()
                .map_err(|e| e.text(lang))?;
            draft
                .options
                .terminal
                .logging
                .validate()
                .map_err(|e| e.text(lang))?;
            let template = draft.trimmed();
            template
                .options
                .validate_interactive()
                .map_err(|e| e.text(lang))?;
            if template.identity != cfg.session_defaults.identity {
                template.identity_path().map_err(|e| e.text(lang))?;
            }
            if template.options.jump_host != cfg.session_defaults.ssh.jump_host
                && let Some(alias) = &template.options.jump_host
            {
                crate::SessionOptions::validate_jump_host(alias).map_err(|e| e.text(lang))?;
            }
            let directory = form.directory.trim();
            if directory != cfg.start_dir {
                session_directory(directory, lang)?;
                cfg.start_dir = directory.to_owned();
            }
            *cfg.session_defaults = crate::SessionDefaults {
                identity: template.identity,
                ssh: template.options,
                protocol: template.protocol,
                description: template.description,
                local: form.local_options.clone(),
                other: std::mem::take(&mut cfg.session_defaults.other),
            };
            return self.save(ctx, cfg);
        }

        if form.local() {
            form.local_options
                .logging
                .validate()
                .map_err(|e| e.text(lang))?;
            let path = session_directory(&form.directory, lang)?;
            self.open(
                ctx,
                Target::Local(form.shell, path, form.local_options.clone()),
                None,
            );
            if let Some(tab) = self.desk.active_tab_mut() {
                tab.custom_title = form.title.trim().into();
            }
            return Ok(());
        }

        draft
            .options
            .terminal
            .logging
            .validate()
            .map_err(|e| e.text(lang))?;
        let server = draft.trimmed();
        server
            .client_args(server.protocol)
            .map_err(|e| e.text(lang))?;
        if save {
            let mut cfg = self.cfg.clone();
            let icon = server.options.terminal.icon;
            let previous = if let SessionEdit::Saved(i) = *mode {
                let old = std::mem::replace(&mut cfg.servers[i], server);
                (old.options.terminal.icon != icon && !cfg.servers.contains(&old)).then_some(old)
            } else {
                cfg.servers.push(server);
                None
            };
            self.save(ctx, cfg)?;
            // Repaint matching tabs only after the settings write succeeds.
            // A live pane keeps the destination and options it connected with.
            if let Some(previous) = previous {
                for pane in self.desk.panes.values_mut() {
                    if let Target::Remote(_, active) = &mut pane.target
                        && *active == previous
                    {
                        active.options.terminal.icon = icon;
                    }
                }
            }
            self.docks.show_sessions();
        } else {
            match LoginForm::new(&server) {
                Some(form) => self.dialog = Some(Dialog::Login(Box::new(form))),
                None => self.connect_new(ctx, server, None),
            }
        }
        Ok(())
    }

    fn dialog_body(&mut self, ctx: &Context, ui: &mut Ui, p: Palette, dialog: &mut Dialog) {
        let lang = self.cfg.language;
        match dialog {
            Dialog::Server {
                mode,
                draft,
                error,
                focus,
                form,
            } => {
                // Enter in a one-line field submits the form, as in a native dialog.
                let typing = ui
                    .memory(|m| m.focused())
                    .filter(|&id| egui::text_edit::TextEditState::load(ctx, id).is_some());
                forms::connection(ui, p, draft, form, mode, focus, error);
                let enter = typing.is_some_and(|id| !ui.memory(|m| m.has_focus(id)))
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                warning(ui, p, error);
                let editing = !matches!(mode, SessionEdit::New);
                let defaults = matches!(mode, SessionEdit::Defaults { .. });
                // Saving the defaults stores every tab, whichever one is open.
                let ready =
                    defaults || form.local() || (form.remote() && !draft.host.trim().is_empty());
                let (footer, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 24.), egui::Sense::hover());
                let left = footer.with_max_x(
                    footer.left()
                        + if lang == crate::Language::English {
                            181.
                        } else {
                            120.
                        },
                );
                if !defaults
                    && controls::button(
                        ui,
                        p,
                        left,
                        lang.pick("&Edit Default Settings...", "编辑默认设置…"),
                        false,
                        true,
                    )
                    .clicked()
                {
                    self.run(ctx, Command::EditDefaults);
                    ui.close();
                }
                let right = footer.with_min_x(footer.right() - 80.);
                let action = if editing {
                    lang.pick("Save", "保存")
                } else {
                    lang.pick("Connect", "连接")
                };
                let submit = if ready {
                    controls::button(ui, p, right, action, true, true).clicked() || enter
                } else {
                    controls::button(ui, p, right, action, true, false);
                    false
                };
                let connect = submit && !editing;
                let mut save = submit && editing;
                let mut cancel = right.translate(vec2(-86., 0.));
                if !editing && !form.local() && ready {
                    save = controls::button(ui, p, cancel, lang.pick("Save", "保存"), false, true)
                        .clicked();
                    cancel = cancel.translate(vec2(-86., 0.));
                }
                if controls::button(ui, p, cancel, lang.pick("Cancel", "取消"), false, true)
                    .clicked()
                {
                    ui.close();
                }
                if save || connect {
                    match self.submit_session(ctx, mode, draft, form, save) {
                        Ok(()) => ui.close(),
                        Err(message) => *error = message,
                    }
                }
            }
            Dialog::Preferences {
                draft,
                error,
                page,
                assistant,
                keyboard,
                window,
            } => {
                let failed = (!error.is_empty()).then(|| {
                    (
                        draft.start_dir.clone(),
                        draft.session_defaults.ssh.jump_host.clone(),
                        draft.interface.columns.clone(),
                        draft.ai.clone(),
                        draft.shortcuts.clone(),
                    )
                });
                let settings_path = self.protected_settings().map(std::path::Path::to_owned);
                let mut commands = forms::Commands {
                    keyboard,
                    settings_path: settings_path.as_deref(),
                    saved: self.saved_commands(),
                    mcp: &mut self.mcp,
                    workspace: &self.desk,
                    clear: false,
                };
                forms::preferences(
                    ui,
                    draft,
                    page,
                    error,
                    assistant,
                    &mut commands,
                    window.visible(ctx.content_rect().size()),
                );
                if *page != Page::Shortcuts {
                    commands.keyboard.cancel();
                }
                let changed = **draft != self.cfg || assistant.has_key();
                if failed.is_some_and(|(dir, alias, cols, ai, shortcuts)| {
                    !changed
                        || dir != draft.start_dir
                        || alias != draft.session_defaults.ssh.jump_host
                        || cols != draft.interface.columns
                        || ai != draft.ai
                        || shortcuts != draft.shortcuts
                }) {
                    error.clear();
                    ctx.request_repaint();
                }
                if commands.clear
                    && let Err(e) = self.clear_saved_commands()
                {
                    *error = e.text(lang);
                }
                warning(ui, p, error);
                let (footer, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 24.), egui::Sense::hover());
                let button = footer.with_min_x(footer.right() - 80.);
                let name = if changed {
                    lang.pick("&Apply", "应用设置")
                } else {
                    lang.pick("Close", "关闭")
                };
                let submit = controls::button(ui, p, button, name, true, true).clicked();
                if (!changed && submit)
                    || (changed
                        && controls::button(
                            ui,
                            p,
                            button.translate(vec2(-86., 0.)),
                            lang.pick("&Cancel", "取消"),
                            false,
                            true,
                        )
                        .clicked())
                {
                    ui.close();
                }
                if matches!(page, Page::General | Page::LocalDefaults) {
                    let defaults = *page == Page::LocalDefaults;
                    let title = if defaults {
                        lang.pick("Back", "返回")
                    } else {
                        lang.pick("Local Shell...", "本地终端…")
                    };
                    let local = footer.with_max_x(footer.left() + 116.);
                    let defaults_button = egui::Rect::from_min_size(
                        local.right_top() + vec2(6., 0.),
                        vec2(130., 24.),
                    );
                    if controls::button(
                        ui,
                        p,
                        defaults_button,
                        lang.pick("Restore Defaults", "恢复默认设置"),
                        false,
                        true,
                    )
                    .on_hover_text(lang.pick(
                        "Sessions and their defaults, including the proxy and the wrap mode, the language, keyboard shortcuts and the AI assistant keep their settings. Nothing changes until you apply.",
                        "会话及其默认设置（包括代理和换行模式）、语言、快捷键和 AI 助手的设置保持不变。应用设置后才会生效。",
                    ))
                    .clicked()
                    {
                        draft.restore_defaults();
                    }
                    if controls::button(ui, p, local, title, false, true).clicked() {
                        *page = if defaults {
                            Page::General
                        } else {
                            Page::LocalDefaults
                        };
                    }
                }
                if *page == Page::Appearance {
                    let note = lang.pick("* Takes effect when applied", "* 应用设置后立即生效");
                    clipped(
                        ui,
                        footer.with_max_x(button.left() - if changed { 92. } else { 6. }),
                        note,
                        12.,
                        if p.dark {
                            theme::hex(0xff9900)
                        } else {
                            p.amber
                        },
                    );
                }
                match assistant.saved() {
                    Some(Ok(settings)) => {
                        // Keep the window open for edits made in the meantime.
                        let current = settings == **draft;
                        match self.save(ctx, settings) {
                            Ok(()) if current => ui.close(),
                            Ok(()) => (),
                            Err(e) => *error = e,
                        }
                    }
                    Some(Err(reason)) => {
                        *page = Page::Assistant;
                        *error = reason.text(lang);
                    }
                    None => (),
                }
                if submit && changed && !assistant.is_busy() {
                    // An unrelated edit (e.g. the application language) must
                    // still work while a configured drive is offline.
                    if draft.session_defaults.ssh.jump_host
                        != self.cfg.session_defaults.ssh.jump_host
                        && let Some(alias) = &draft.session_defaults.ssh.jump_host
                        && let Err(reason) =
                            crate::connection::SessionOptions::validate_jump_host(alias)
                    {
                        *page = Page::AppProxy;
                        *error = reason.text(lang);
                        return;
                    }
                    let columns = draft.interface.columns.trim();
                    if draft.interface.columns != self.cfg.interface.columns
                        && (columns.len() > 128
                            || (!columns.is_empty()
                                && columns
                                    .split(',')
                                    .any(|value| !matches!(value.trim().parse::<u16>(), Ok(1..)))))
                    {
                        *page = Page::Wrap;
                        *error = lang
                            .pick(
                                "Enter positive column numbers separated by commas.",
                                "请输入以逗号分隔的正整数列号。",
                            )
                            .into();
                        return;
                    }
                    if draft.start_dir != self.cfg.start_dir
                        && let Err(reason) = session_directory(&draft.start_dir, lang)
                    {
                        *page = Page::LocalDefaults;
                        *error = reason;
                        return;
                    }
                    if draft.shortcuts_changed(&self.cfg)
                        && let Err(message) = draft.validate_shortcuts(lang)
                    {
                        *page = Page::Shortcuts;
                        *error = message;
                        return;
                    }
                    if (draft.assistant_changed(&self.cfg) || assistant.has_key())
                        && let Err(reason) = draft
                            .ai
                            .validate()
                            .and_then(|()| assistant.store_key(ctx, draft))
                    {
                        *page = Page::Assistant;
                        *error = reason.text(lang);
                        return;
                    }
                    if assistant.is_busy() {
                        return;
                    }
                    match self.save(ctx, Settings::clone(draft)) {
                        Ok(()) => ui.close(),
                        Err(e) => *error = e,
                    }
                }
            }
            Dialog::Rename { id, name, focus } => {
                let input = ui.add(
                    field(
                        name,
                        lang.pick("Leave empty to use the default title", "留空则使用默认名称"),
                    )
                    .char_limit(64),
                );
                if *focus {
                    input.request_focus();
                    *focus = false;
                }
                if actions(ui, p, lang.pick("OK", "确定"))
                    || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                {
                    if let Some(tab) = self
                        .desk
                        .tabs
                        .iter_mut()
                        .find(|t| t.root.ids().contains(id))
                    {
                        tab.custom_title = name.trim().into();
                    }
                    ui.close();
                }
            }
            Dialog::Mcp(pending) => {
                self.mcp_confirmation(ui, p, pending);
            }
            Dialog::Execute { id, text } => {
                if let Some(pane) = self.desk.panes.get(id) {
                    let target = command_bar::destination(*id, &pane.target, lang);
                    ui.add(egui::Label::new(&target).truncate())
                        .on_hover_text(target);
                }
                ui.label(lang.pick(
                    "The full text and Enter will be sent. Multiple lines may run in sequence.",
                    "将发送全部内容并回车。多行命令可能连续执行，请先核对。",
                ));
                ScrollArea::vertical().max_height(160.).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text.as_str()).monospace()).wrap());
                });
                if actions(ui, p, lang.pick("Run", "确认执行")) {
                    self.execute_command(ctx, *id, text);
                    ui.close();
                }
            }
            Dialog::Paste { id, text, delivery } => {
                if let Some(options) = delivery {
                    ui.label(options.summary(lang));
                }
                ui.label(lang.pick(
                    "Review the text below. Newlines may execute commands.",
                    "请核对下方内容。换行可能会直接执行其中的命令。",
                ));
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
                    caption(ui, p, lang.pick("Only the first 850 characters are shown. Confirming will paste all the text.", "只展示前 850 个字符，确认后将粘贴全部内容。"));
                }
                if actions(ui, p, lang.pick("Paste", "确认粘贴")) {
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
            Dialog::Filer(form) => form.show(ui, p, self),
            Dialog::Login(form) => form.show(ctx, ui, p, self),
            Dialog::Document(doc) => doc.show(ui, p, self),
            Dialog::Transfer { id, draft, error } => {
                let Some(pane) = self.desk.panes.get(id) else {
                    ui.close();
                    return;
                };
                caption(ui, p, &pane.target.name());
                let upload = draft.direction == Direction::Upload;
                if upload {
                    caption(ui, p, lang.pick("Local file to upload", "要上传的本地文件"));
                    path_field(
                        ui,
                        &mut draft.local,
                        lang.pick("Choose a local file", "选择本地文件"),
                        false,
                        error,
                    );
                    caption(
                        ui,
                        p,
                        lang.pick("Remote destination (optional)", "远程目标路径（可选）"),
                    );
                    ui.add(field(
                        &mut draft.remote,
                        lang.pick("Current remote directory", "默认上传到当前远程目录"),
                    ));
                } else {
                    caption(
                        ui,
                        p,
                        lang.pick("Remote file to download", "要下载的远程文件"),
                    );
                    ui.add(field(
                        &mut draft.remote,
                        lang.pick(
                            "A file name or absolute remote path",
                            "当前目录下的文件名或远程绝对路径",
                        ),
                    ));
                    caption(ui, p, lang.pick("Save to", "保存到本地"));
                    path_field(
                        ui,
                        &mut draft.local,
                        lang.pick("Choose a download folder", "选择下载目录"),
                        true,
                        error,
                    );
                }
                caption(
                    ui,
                    p,
                    lang.pick("Wait for the sftp> prompt. Check the inserted command and path before pressing Enter. Existing files may be overwritten.", "请先确认终端已显示 sftp> 提示符。检查插入的命令和目标路径后按回车。同名文件可能被覆盖。"),
                );
                warning(ui, p, error);
                if actions(
                    ui,
                    p,
                    if upload {
                        lang.pick("Insert Upload Command", "插入上传命令")
                    } else {
                        lang.pick("Insert Download Command", "插入下载命令")
                    },
                ) {
                    if !pane.live() {
                        *error = lang
                            .pick(
                                "Session disconnected. Reconnect to continue.",
                                "会话已断开，请重新连接",
                            )
                            .into();
                        return;
                    }
                    match draft.command(lang) {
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
                ui.label(crate::language::local_format!(
                    lang,
                    "Delete “{}” from the list? Open sessions will stay connected.",
                    "从列表删除「{}」？正在运行的会话将保留。",
                    self.cfg.servers[*index].label()
                ));
                if actions(ui, p, lang.pick("Delete", "删除")) {
                    let mut cfg = self.cfg.clone();
                    cfg.servers.remove(*index);
                    if let Err(e) = self.save(ctx, cfg) {
                        self.dialog = Some(Dialog::Error(e));
                    }
                    ui.close();
                }
            }
            Dialog::Focus(profile) => {
                if profile.editor(ui, p, &self.cfg) {
                    self.enter_focus(ctx, *profile);
                    ui.close();
                }
            }
            Dialog::Disconnect(id) => {
                ui.label(lang.pick("Disconnecting ends the process. Unsaved work may be lost. The tab and scrollback will remain open.", "断开将结束当前进程，未保存的工作可能丢失。标签页及回滚历史将保留。"));
                if actions(ui, p, lang.pick("Disconnect", "断开")) {
                    if let Some(pane) = self.desk.panes.get_mut(id)
                        && let Ok(session) = &mut pane.session
                    {
                        session.disconnect();
                    }
                    ui.close();
                }
            }
            Dialog::CloseTabs(ids) => {
                ui.label(lang.pick(
                    "Some of these sessions are still running. Unsaved work may be lost.",
                    "其中有会话仍在运行。关闭后，未保存的工作可能丢失。",
                ));
                if actions(ui, p, lang.pick("Close", "关闭")) {
                    self.close_tabs(ctx, ids);
                    ui.close();
                }
            }
            Dialog::ConfirmClose(id, whole) => {
                ui.label(lang.pick(
                    "This session is still running. Unsaved work may be lost.",
                    "会话仍在运行。关闭后，未保存的工作可能丢失。",
                ));
                if actions(ui, p, lang.pick("Close", "关闭")) {
                    self.close(ctx, *id, *whole);
                    ui.close();
                }
            }
            Dialog::Quit { silence, .. } => self.quit_dialog(ctx, ui, p, silence),
            Dialog::Highlights { serial, texts } => {
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 190.).max(155.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (rgb, value) in popup::COLORS.into_iter().zip(texts.iter_mut()) {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(18., 22.),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(rect.center(), 5.5, theme::hex(rgb));
                                ui.add(
                                    field(value, lang.pick("Text to highlight", "要高亮的文本"))
                                        .char_limit(1024),
                                );
                            });
                        }
                    });
                if actions(ui, p, lang.pick("OK", "确定")) {
                    if let Some(session) = self
                        .desk
                        .panes
                        .values_mut()
                        .filter_map(|pane| pane.session.as_mut().ok())
                        .find(|s| s.serial == *serial)
                    {
                        session.highlights = std::mem::take(texts);
                    }
                    ui.close();
                }
            }
            Dialog::Error(e) => {
                ui.label(e.as_str());
                if ui.button(lang.pick("OK", "知道了")).clicked() {
                    ui.close();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_start_directory_without_traversal_permission_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        let value = blocked.to_str().unwrap();
        assert!(session_directory(value, crate::Language::English).is_ok());
        std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::metadata(blocked.join(".")).is_ok() {
            return; // A privileged account may still enter the directory.
        }
        assert!(session_directory(value, crate::Language::English).is_err());
    }

    fn setup() -> (Context, TerminalApp) {
        let ctx = Context::default();
        let app = TerminalApp::start(
            &ctx,
            Settings {
                language: crate::Language::SimplifiedChinese,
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
            assert!(visible(&ctx, &mut app, h, "取消"));
            assert!(!visible(&ctx, &mut app, h, "保存"));
            let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
                panic!("session editor closed unexpectedly");
            };
            draft.host = "node.test".into();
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
