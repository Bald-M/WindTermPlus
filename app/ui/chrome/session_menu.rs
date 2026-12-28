//! The Session menu uses the same 28-point rows and mnemonic labels as
//! WindTerm's Preferences submenu. Leave submenu focus and dismissal to egui.
use super::*;
use egui::{Popup, Response, Sense, Stroke, containers::menu::SubMenu};

struct Menu<'a> {
    ui: &'a mut Ui,
    p: Palette,
    pending: &'a mut Option<Command>,
    inset: f32,
    shortcut: f32,
}

enum MenuKind {
    Session,
    Saved,
    Submenu,
}

impl<'a> Menu<'a> {
    fn new(ui: &'a mut Ui, p: Palette, pending: &'a mut Option<Command>, kind: MenuKind) -> Self {
        ui.spacing_mut().item_spacing.y = 0.;
        ui.spacing_mut().menu_margin = egui::Margin::ZERO;
        let visuals = ui.visuals_mut();
        visuals.window_fill = p.field;
        visuals.window_stroke = Stroke::new(1_f32, p.line);
        visuals.menu_corner_radius = egui::CornerRadius::ZERO;
        let (width, inset, shortcut) = match kind {
            MenuKind::Session => (278., 32., 167.),
            MenuKind::Saved => (188., 32., 91.),
            MenuKind::Submenu => (231., 12., 167.),
        };
        ui.set_width(width);
        Self {
            ui,
            p,
            pending,
            inset,
            shortcut,
        }
    }

    fn separator(&mut self) {
        let (r, _) = self
            .ui
            .allocate_exact_size(vec2(self.ui.available_width(), 1.), Sense::hover());
        self.ui
            .painter()
            .rect_filled(r, 0., self.p.line.lerp_to_gamma(self.p.text, 1. / 7.));
    }

    fn row(&mut self, label: &str, shortcut: &str, enabled: bool) -> Response {
        let (r, _) = self
            .ui
            .allocate_exact_size(vec2(self.ui.available_width(), 28.), Sense::hover());
        let plain = label.replace('&', "");
        let response = if enabled {
            hit(self.ui, r, &plain)
        } else {
            self.ui.interact(r, self.ui.next_auto_id(), Sense::hover())
        };
        let hot = enabled && (response.hovered() || response.has_focus());
        if hot {
            self.ui.painter().rect_filled(r, 0., self.p.accent);
        }
        let color = if !enabled {
            self.p.field.lerp_to_gamma(self.p.text, 0.25)
        } else if hot {
            self.p.on_accent
        } else {
            self.p.text
        };
        mnemonic(
            self.ui,
            r.left_center() + vec2(self.inset, 0.),
            label,
            color,
        );
        if !shortcut.is_empty() {
            let shortcut = crate::ui::command::keys(shortcut);
            let advance = if plain.is_ascii() {
                theme::UI_ADVANCE
            } else {
                12.
            };
            let start = self
                .shortcut
                .max(self.inset + advance * plain.chars().count() as f32 + 2.);
            text(
                self.ui,
                r.left_center() + vec2(start, 0.),
                Align2::LEFT_CENTER,
                &shortcut,
                12.,
                color,
            );
        }
        response
    }

    fn action(&mut self, label: &str, shortcut: &str, command: Option<Command>) {
        if self.row(label, shortcut, command.is_some()).clicked() {
            *self.pending = command;
            self.ui.close();
        }
    }

    fn submenu(&mut self, label: &str, content: impl FnOnce(&mut Ui, &mut Option<Command>)) {
        let response = self.row(label, "", true);
        icons::triangle(
            self.ui,
            response.rect.right_center() - vec2(17., 0.),
            false,
            self.p.muted,
        );
        SubMenu::new().show(self.ui, &response, |ui| content(ui, self.pending));
    }
}

impl TerminalApp {
    #[cfg(target_os = "macos")]
    pub(in crate::ui) fn saved_menu_index(&self, ctx: &Context) -> Option<usize> {
        (0..self.cfg.servers.len())
            .find(|i| Popup::is_id_open(ctx, egui::Id::new(("saved-session", i))))
    }

    pub(in crate::ui) fn saved_menu(
        &self,
        response: &Response,
        index: usize,
        p: Palette,
        pending: &mut Option<Command>,
    ) {
        use Command::*;
        use egui::{Key, Modifiers};
        let l = self.cfg.language;
        let server = &self.cfg.servers[index];
        let frame = Frame::NONE.fill(p.field).stroke(Stroke::new(1_f32, p.line));
        Popup::context_menu(response)
            .id(egui::Id::new(("saved-session", index)))
            .width(190.)
            .frame(frame)
            .show(|ui| {
                let mut menu = Menu::new(ui, p, pending, MenuKind::Saved);
                let open = Saved(index, server.protocol);
                let pressed = menu.ui.input_mut(|input| {
                    [
                        (Modifiers::ALT, Key::Enter, Edit(index)),
                        (Modifiers::COMMAND, Key::D, DuplicateSaved(index)),
                        (Modifiers::NONE, Key::Delete, Delete(index)),
                    ]
                    .into_iter()
                    .find_map(|(mods, key, cmd)| input.consume_key(mods, key).then_some(cmd))
                });
                if let Some(cmd) = pressed {
                    *menu.pending = Some(cmd);
                    menu.ui.close();
                }
                let first = menu.row(l.pick("&Open", "打开"), "Return", true);
                let arrow = server.options.sftp
                    && first
                        .interact_pointer_pos()
                        .is_some_and(|pos| pos.x >= first.rect.right() - 28.);
                if first.clicked() && !arrow {
                    *menu.pending = Some(open);
                    menu.ui.close();
                }
                if server.options.sftp {
                    icons::triangle(
                        menu.ui,
                        first.rect.right_center() - vec2(17., 0.),
                        false,
                        p.muted,
                    );
                    SubMenu::new().show(menu.ui, &first, |ui| {
                        let mut list = Menu::new(ui, p, menu.pending, MenuKind::Submenu);
                        list.action(
                            l.pick("Open &SSH", "打开 SSH"),
                            "",
                            Some(Saved(index, Protocol::Ssh)),
                        );
                        list.action(
                            l.pick("Open S&FTP", "打开 SFTP"),
                            "",
                            Some(Saved(index, Protocol::Sftp)),
                        );
                    });
                }
                menu.separator();
                menu.action(
                    l.pick("&Duplicate", "复制会话"),
                    "Meta+D",
                    Some(DuplicateSaved(index)),
                );
                menu.action(l.pick("&Move To...", "移动到…"), "", Some(MoveSaved(index)));
                menu.action(l.pick("&Remove", "移除"), "Del", Some(Delete(index)));
                menu.separator();
                menu.action(l.pick("&New Session", "新建会话"), "", Some(Connect));
                let import = menu.row(l.pick("&Import", "导入"), "", false);
                icons::triangle(
                    menu.ui,
                    import.rect.right_center() - vec2(17., 0.),
                    false,
                    p.muted,
                );
                import
                    .on_hover_text(l.pick("Session import is unavailable.", "暂不支持导入会话。"));
                menu.separator();
                menu.action(l.pick("&Property", "属性"), "Alt+Return", Some(Edit(index)));
                // A focused item (including the protocol submenu) owns Return.
                if menu.pending.is_none()
                    && menu.ui.memory(|m| m.focused().is_none())
                    && menu
                        .ui
                        .input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
                {
                    *menu.pending = Some(open);
                    menu.ui.close();
                }
            });
    }

    fn session_settings(&self) -> Option<Command> {
        let Target::Remote(_, active) = &self.desk.active()?.target else {
            return None;
        };
        // Don't resolve a session by display name or host alone. Both can be
        // shared by distinct accounts and by connections opened without saving.
        let mut matches = self
            .cfg
            .servers
            .iter()
            .enumerate()
            .filter(|(_, s)| *s == active);
        let (index, _) = matches.next()?;
        matches.next().is_none().then_some(Command::Edit(index))
    }

    pub(super) fn session_menu(&self, popup: Popup<'_>, p: Palette, pending: &mut Option<Command>) {
        use Command::*;
        let l = self.cfg.language;
        let frame = Frame::NONE.fill(p.field).stroke(Stroke::new(1_f32, p.line));
        popup.frame(frame).show(|ui| {
            let mut menu = Menu::new(ui, p, pending, MenuKind::Session);
            let active = self.desk.active_id();
            let live = self.desk.active().is_some_and(Pane::live);
            menu.action(l.pick("&New Session", "新建会话…"), "Meta+N", Some(Connect));
            menu.action(
                l.pick("New &Local Shell", "新建本地终端"),
                "Meta+T",
                Some(New),
            );
            menu.separator();
            menu.action(
                l.pick("&Disconnect Session", "断开会话"),
                "",
                active.filter(|_| live).map(Disconnect),
            );
            menu.action(
                l.pick("&Reconnect Session", "重新连接会话"),
                "",
                active.filter(|_| !live).map(Reconnect),
            );
            menu.separator();
            menu.action(
                l.pick("&Open in Folder...", "在文件夹中打开…"),
                "Meta+O",
                Some(Folder),
            );
            menu.submenu(l.pick("Open &Session", "打开会话"), |ui, pending| {
                self.session_items(ui, pending)
            });
            menu.separator();
            menu.action(
                l.pick("Rename &Tab...", "重命名标签页…"),
                "",
                active.map(Rename),
            );
            menu.action(
                l.pick("Copy Select&ion", "复制选中内容"),
                "Meta+C",
                active.map(|_| Copy),
            );
            menu.separator();
            menu.submenu(l.pick("&Transfer", "文件传输"), |ui, pending| {
                self.transfer_items(ui, pending)
            });
            menu.separator();
            menu.submenu(l.pick("&Preferences", "偏好设置"), |ui, pending| {
                let mut sub = Menu::new(ui, p, pending, MenuKind::Submenu);
                sub.action(l.pick("&Settings...", "设置…"), "", Some(Settings));
                sub.action(
                    l.pick("Session &Settings...", "会话设置…"),
                    "",
                    self.session_settings(),
                );
                sub.action(
                    l.pick("&Default Session Settings...", "默认会话设置…"),
                    "",
                    Some(EditDefaults),
                );
                sub.separator();
                sub.action(
                    l.pick("&Profiles Directory...", "配置目录…"),
                    "",
                    self.path
                        .as_ref()
                        .and_then(|path| path.parent())
                        .filter(|dir| dir.is_dir())
                        .map(|_| ProfilesDirectory),
                );
            });
            menu.separator();
            menu.action(
                l.pick("&Close View", "关闭当前窗格"),
                "Meta+W",
                active.map(|_| ClosePane),
            );
            menu.action(
                l.pick("Close Ta&b", "关闭标签页"),
                "Meta+Shift+W",
                active.map(|_| CloseTab),
            );
            menu.action(l.pick("Close &Window", "关闭窗口"), "", Some(Quit));
            menu.separator();
            menu.action(l.pick("E&xit", "退出"), "Meta+Q", Some(Quit));
        });
    }
}
