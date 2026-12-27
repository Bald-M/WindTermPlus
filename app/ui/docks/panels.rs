use super::*;

impl TerminalApp {
    pub(super) fn explorer(
        &self,
        ui: &mut Ui,
        p: Palette,
        filter: &str,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        for tab in self.desk.tabs.iter().filter(|t| t.group == Group::Main) {
            for id in tab.root.ids() {
                let pane = &self.desk.panes[&id];
                let name = tab.title(pane);
                if !name.to_lowercase().contains(filter) {
                    continue;
                }
                let response = list_row(ui, p, &name, false);
                let row = response.rect;
                target_icon(ui, row.left_center() + vec2(20., 0.), &pane.target);
                clipped(ui, row.with_min_x(row.left() + 34.), &name, 12., p.text);
                if response.clicked() {
                    *pending = Some(Command::Focus(id));
                }
                response.context_menu(|ui| {
                    menu_items(
                        ui,
                        pending,
                        &[
                            (
                                lang.pick("Duplicate Session", "复制会话"),
                                Command::Duplicate(id),
                            ),
                            (
                                lang.pick("Close Pane", "关闭窗格"),
                                Command::Close(id, false),
                            ),
                        ],
                    )
                });
            }
        }
    }

    pub(super) fn sessions(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        filter: &str,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let active = self
            .desk
            .current(Group::Main)
            .map(|t| &self.desk.panes[&t.active].target);
        let matches = |s: &str| s.to_lowercase().contains(filter);
        let mut groups = std::collections::BTreeMap::new();
        for (index, server) in self.cfg.servers.iter().enumerate() {
            if matches(server.label())
                || matches(&server.host)
                || matches(&server.group)
                || matches(&server.description)
            {
                groups
                    .entry(server.group.as_str())
                    .or_insert_with(Vec::new)
                    .push((index, server));
            }
        }
        for (group, servers) in groups {
            let grouped = !group.is_empty();
            if grouped {
                let key = ui.make_persistent_id(("collapsed", group));
                let mut closed = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                let folder = list_row(ui, p, group, false);
                if folder.clicked() {
                    closed = !closed;
                    ui.data_mut(|d| d.insert_temp(key, closed));
                }
                let center = folder.rect.left_center();
                let open = !closed || !filter.is_empty();
                icons::triangle(
                    ui,
                    center + vec2(10., 0.),
                    open,
                    if p.dark {
                        theme::hex(0x7f7f7f)
                    } else {
                        p.muted
                    },
                );
                folder_icon(ui, center + vec2(28., 0.));
                clipped(
                    ui,
                    folder.rect.with_min_x(center.x + 39.),
                    group,
                    12.,
                    p.text,
                );
                if !open {
                    continue;
                }
            }
            let indent = if grouped { 20. } else { 0. };
            for (index, server) in servers {
                let target = Target::Remote(server.protocol, server.clone());
                let response = list_row(ui, p, server.label(), active == Some(&target));
                let row = response.rect;
                target_icon(ui, row.left_center() + vec2(27. + indent, 0.), &target);
                clipped(
                    ui,
                    row.with_min_x(row.left() + 41. + indent),
                    server.label(),
                    12.,
                    p.text,
                );
                if response.clicked() {
                    *pending = Some(Command::Saved(index, server.protocol));
                }
                let mut hint = format!("{}  ·  {}", server.protocol.label(), server.host);
                if !server.description.is_empty() {
                    hint.push('\n');
                    hint.push_str(&server.description);
                }
                self.saved_menu(&response.on_hover_text(hint), index, p, pending);
            }
        }
        let group_name = lang.pick("Shell sessions", "Shell 会话");
        let group_match = matches(group_name);
        let shells = &self.docks.shells;
        if !group_match && !shells.iter().any(|s| matches(&s.label())) {
            return;
        }
        let folder = list_row(ui, p, group_name, false);
        if folder.clicked() {
            self.docks.shells_open ^= true;
        }
        let open = self.docks.shells_open || !filter.is_empty();
        let center = folder.rect.left_center();
        icons::triangle(
            ui,
            center + vec2(10., 0.),
            open,
            if p.dark {
                theme::hex(0x7f7f7f)
            } else {
                p.muted
            },
        );
        folder_icon(ui, center + vec2(28., 0.));
        clipped(
            ui,
            folder.rect.with_min_x(center.x + 39.),
            group_name,
            12.,
            p.text,
        );
        if !open {
            return;
        }
        for &shell in shells {
            let name = shell.label();
            if !group_match && !matches(&name) {
                continue;
            }
            let selected = matches!(active, Some(Target::Local(s, ..)) if s.label() == name);
            let item = list_row(ui, p, &name, selected);
            let row = item.rect;
            shell_icon(ui, row.left_center() + vec2(48., 0.), &name);
            clipped(ui, row.with_min_x(row.left() + 59.), &name, 12., p.text);
            if double_click(&item, &name) {
                *pending = Some(Command::NewShell(shell));
            }
            item.on_hover_text(lang.pick("Double-click to open a local shell", "双击打开本地会话"));
        }
    }

    pub(super) fn history(&self, ui: &mut Ui, p: Palette, filter: &str) {
        let Some(session) = self
            .desk
            .current(Group::Main)
            .and_then(|tab| self.desk.panes[&tab.active].session.as_ref().ok())
        else {
            return;
        };
        for (line, command) in session.commands() {
            if !command.to_lowercase().contains(filter) {
                continue;
            }
            let item = list_row(ui, p, &command, command == "...");
            let row = item.rect;
            ui.painter().circle_filled(
                row.left_center() + vec2(14., 0.),
                2.5,
                theme::hex(0x6495ed),
            );
            clipped(ui, row.with_min_x(row.left() + 26.), &command, 12., p.text);
            if item.clicked() {
                session.scroll_to(line);
            }
            item.on_hover_text(command);
        }
    }
}
