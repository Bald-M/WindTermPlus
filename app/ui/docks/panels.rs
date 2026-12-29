use super::*;
use crate::session::Console;

impl TerminalApp {
    pub(super) fn explorer(
        &self,
        ui: &mut Ui,
        p: Palette,
        filter: &str,
        pending: &mut Option<Command>,
    ) {
        ui.add_space(1.);
        for tab in self.desk.tabs.iter().filter(|t| t.group == Group::Main) {
            for id in tab.root.ids() {
                let pane = &self.desk.panes[&id];
                let name = tab.title(pane);
                if !name.to_lowercase().contains(filter) {
                    continue;
                }
                let response = row_of(ui, p, &name, false, 22.);
                let row = response.rect;
                target_icon(ui, row.left_center() + vec2(20., 0.), &pane.target);
                clipped(
                    ui,
                    row.with_min_x(row.left() + 34.),
                    &name,
                    12.,
                    p.alert(pane).unwrap_or(p.tree_ink()),
                );
                if response.clicked() {
                    *pending = Some(Command::Focus(id));
                }
                let menu = egui::Popup::context_menu(&response);
                if let Some(command) = popup::show(menu, p, || self.view_menu(id, true, false)) {
                    *pending = Some(command);
                }
            }
        }
    }

    /// Returns the width that the longest row needs.
    pub(super) fn sessions(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        filter: &str,
        pending: &mut Option<Command>,
    ) -> f32 {
        let lang = self.cfg.language;
        const ICON_X: f32 = 26.;
        const LABEL_X: f32 = 37.;
        const INDENT: f32 = 20.;
        let mut width = 0_f32;
        let row_width =
            |ui: &Ui, indent, label: &str| LABEL_X + indent + label_width(ui, label) + 10.;
        let paint_folder = |ui: &Ui, row: Rect, label: &str, open| {
            let center = row.left_center();
            icons::disclosure(ui, center + vec2(8., 0.), open, false);
            folder_icon(ui, center + vec2(ICON_X, 0.));
            clipped(
                ui,
                row.with_min_x(center.x + LABEL_X),
                label,
                12.,
                p.tree_ink(),
            );
        };
        let active = self
            .desk
            .current(Group::Main)
            .map(|t| &self.desk.panes[&t.active].target);
        let matches = |s: &str| s.to_lowercase().contains(filter);
        let group_name = lang.pick("Shell sessions", "Shell 会话");
        let group_match = matches(group_name);
        let shells = &self.docks.shells;
        if group_match || shells.iter().any(|s| matches(&s.label())) {
            let folder = list_row(ui, p, group_name, false);
            if folder.clicked() {
                self.docks.shells_open ^= true;
            }
            let menu = egui::Popup::context_menu(&folder);
            if let Some(command) = popup::show(menu, p, || self.shell_rows(None)) {
                *pending = Some(command);
            }
            let open = self.docks.shells_open || !filter.is_empty();
            paint_folder(ui, folder.rect, group_name, open);
            width = width.max(row_width(ui, 0., group_name));
            if open {
                for &shell in shells {
                    let name = shell.label();
                    if !group_match && !matches(&name) {
                        continue;
                    }
                    let selected =
                        matches!(active, Some(Target::Local(s, ..)) if s.label() == name);
                    let item = list_row(ui, p, &name, selected);
                    let row = item.rect;
                    shell_icon(ui, row.left_center() + vec2(ICON_X + INDENT, 0.), &name);
                    clipped(
                        ui,
                        row.with_min_x(row.left() + LABEL_X + INDENT),
                        &name,
                        12.,
                        p.tree_ink(),
                    );
                    width = width.max(row_width(ui, INDENT, &name));
                    if double_click(&item, &name) {
                        *pending = Some(Command::NewShell(shell));
                    }
                    let menu = egui::Popup::context_menu(&item);
                    if let Some(command) = popup::show(menu, p, || self.shell_rows(Some(shell))) {
                        *pending = Some(command);
                    }
                    item.on_hover_text(
                        lang.pick("Double-click to open a local shell", "双击打开本地会话"),
                    );
                }
            }
        }

        // Folders precede loose sessions without changing saved server indices.
        let mut groups = std::collections::BTreeMap::new();
        for (index, server) in self.cfg.servers.iter().enumerate() {
            if matches(server.label())
                || matches(&server.host)
                || matches(&server.group)
                || matches(&server.description)
            {
                groups
                    .entry((server.group.is_empty(), server.group.as_str()))
                    .or_insert_with(Vec::new)
                    .push((index, server));
            }
        }
        for ((ungrouped, group), servers) in groups {
            let grouped = !ungrouped;
            if grouped {
                let key = ui.make_persistent_id(("collapsed", group));
                let mut closed = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                let folder = list_row(ui, p, group, false);
                if folder.clicked() {
                    closed = !closed;
                    ui.data_mut(|d| d.insert_temp(key, closed));
                }
                let menu = egui::Popup::context_menu(&folder);
                if let Some(command) = popup::show(menu, p, || self.shell_rows(None)) {
                    *pending = Some(command);
                }
                let open = !closed || !filter.is_empty();
                paint_folder(ui, folder.rect, group, open);
                width = width.max(row_width(ui, 0., group));
                if !open {
                    continue;
                }
            }
            let indent = if grouped { INDENT } else { 0. };
            for (index, server) in servers {
                width = width.max(row_width(ui, indent, server.label()));
                let target = Target::Remote(server.protocol, server.clone());
                let response = list_row(ui, p, server.label(), active == Some(&target));
                let row = response.rect;
                target_icon(ui, row.left_center() + vec2(ICON_X + indent, 0.), &target);
                clipped(
                    ui,
                    row.with_min_x(row.left() + LABEL_X + indent),
                    server.label(),
                    12.,
                    p.tree_ink(),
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
        width
    }

    pub(super) fn history(&mut self, ui: &mut Ui, p: Palette, filter: &str) {
        #[derive(Clone, Copy)]
        enum Action {
            Goto,
            Copy,
            Insert,
            Execute,
        }
        let lang = self.cfg.language;
        let mut chosen = None;
        let Some((id, session)) = self.desk.current(Group::Main).and_then(|tab| {
            Some((
                tab.active,
                self.desk.panes[&tab.active].session.as_ref().ok()?,
            ))
        }) else {
            return;
        };
        for (line, command) in session.commands() {
            if !command.to_lowercase().contains(filter) {
                continue;
            }
            let item = list_row(ui, p, &command, command == "...");
            let row = item.rect;
            icons::history_dot(ui, row.left_center() + vec2(14., 0.));
            clipped(
                ui,
                row.with_min_x(row.left() + 25.),
                &command,
                12.,
                p.tree_ink(),
            );
            if item.clicked() {
                session.scroll_to(line);
            }
            // The last row stands for the line being edited.
            // A long command is cut off.
            let real = command != "..." && command.len() < 1024;
            let rows = || {
                let one = |action| real.then_some(action);
                vec![
                    popup::item(lang.pick("&Goto Symbol", "转到符号"), "", Action::Goto)
                        .room("Meta+G")
                        .into(),
                    popup::item(lang.pick("&Preview Symbol", "预览符号"), "Meta+P", None).into(),
                    popup::Row::Rule,
                    popup::item(lang.pick("&Copy", "复制"), "", one(Action::Copy))
                        .icon()
                        .into(),
                    popup::item(
                        lang.pick("Copy To &Terminal", "复制到终端"),
                        "",
                        one(Action::Insert),
                    )
                    .into(),
                    popup::Row::Rule,
                    popup::item(lang.pick("&Copy Output", "复制输出"), "Meta+Shift+C", None).into(),
                    popup::Row::Rule,
                    popup::item(lang.pick("&Execute", "执行"), "", one(Action::Execute)).into(),
                    popup::item(
                        lang.pick("&Repeatedly Execute", "重复执行"),
                        "Shift+Return",
                        None,
                    )
                    .into(),
                ]
            };
            let popup = egui::Popup::context_menu(&item);
            if let Some(action) = popup::show(popup, p, rows) {
                chosen = Some((action, line, command.clone()));
            }
            item.on_hover_text(command);
        }
        let Some((action, line, command)) = chosen else {
            return;
        };
        match action {
            Action::Goto => session.scroll_to(line),
            Action::Copy => ui.ctx().copy_text(command),
            Action::Insert => {
                self.run(ui.ctx(), Command::Focus(id));
                self.paste(command);
            }
            Action::Execute => {
                self.run(ui.ctx(), Command::Focus(id));
                let Ok(session) = &self.desk.panes[&id].session else {
                    return;
                };
                match session.console() {
                    _ if self.sender.running() => self.notify(
                        lang.pick("Wait until the Sender has finished", "请等待批量发送结束"),
                    ),
                    Console::Line(line) if line.text.is_empty() && line.confirmed => {
                        if !session.send_command(&command) {
                            self.notify(lang.pick("Session disconnected.", "会话已断开"));
                        }
                    }
                    // Nothing tells whether a shell waits for a command.
                    Console::Line(line) if line.text.is_empty() => {
                        self.edit_command(ui.ctx(), Some(&command));
                    }
                    Console::Unknown => self.edit_command(ui.ctx(), Some(&command)),
                    _ => self.notify(lang.pick(
                        "The terminal is not at an empty prompt",
                        "终端当前不在空的命令提示符处",
                    )),
                }
            }
        }
    }
}
