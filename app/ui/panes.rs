use super::{widgets::*, *};
use egui::{Align2, Rect, Ui, Vec2, vec2};
use egui_phosphor::regular as ico;

fn minimum(node: &Node, leaf: Vec2) -> Vec2 {
    match node {
        Node::Pane(_) => leaf,
        Node::Split {
            axis,
            first,
            second,
            ..
        } => {
            let a = minimum(first, leaf);
            let b = minimum(second, leaf);
            match axis {
                Axis::Across => vec2(a.x + 1. + b.x, a.y.max(b.y)),
                Axis::Down => vec2(a.x.max(b.x), a.y + 1. + b.y),
            }
        }
    }
}

fn layout(
    ui: &mut Ui,
    node: &mut Node,
    area: Rect,
    regions: &mut Vec<(u64, Rect)>,
    p: Palette,
    leaf: Vec2,
) {
    match node {
        Node::Pane(id) => regions.push((*id, area)),
        Node::Split {
            axis,
            fraction,
            first,
            second,
        } => {
            let a = minimum(first, leaf);
            let b = minimum(second, leaf);
            let limits = match axis {
                Axis::Across => a.x..=(area.width() - 1. - b.x).max(a.x),
                Axis::Down => a.y..=(area.height() - 1. - b.y).max(a.y),
            };
            let (left, right) = docks::split(ui, p, area, fraction, *axis, limits);
            layout(ui, first, left, regions, p, leaf);
            layout(ui, second, right, regions, p, leaf);
        }
    }
}

fn pane_header(
    ui: &mut Ui,
    rect: Rect,
    p: Palette,
    target: &Target,
    maximized: Option<bool>,
    active: bool,
) -> Option<Command> {
    let lang = crate::Language::current(ui.ctx());
    let r = Rect::from_min_size(rect.min, vec2(rect.width(), 26.));
    ui.painter()
        .rect_filled(r, 0., if active { p.selected } else { p.inactive_tab });
    let label = Rect::from_min_max(r.min + vec2(10., 0.), r.max - vec2(68., 0.));
    clipped(
        ui,
        label,
        &target.name(),
        13.,
        if active { p.text } else { p.muted },
    );
    let (icon, hint, command) = if let Some(maximized) = maximized {
        let icon = if maximized {
            ico::ARROWS_IN_SIMPLE
        } else {
            ico::ARROWS_OUT_SIMPLE
        };
        (
            icon,
            lang.pick(
                "Maximize or Restore Pane    ⌘Enter",
                "切换窗格最大化    ⌘回车",
            ),
            Command::Maximize,
        )
    } else {
        (
            ico::ARROW_RIGHT,
            lang.pick(
                "Not enough space. Switch to the next pane    ⌘]",
                "空间不足，切换到下一个窗格    ⌘]",
            ),
            Command::NextPane,
        )
    };
    if tool(ui, p, r.right_center() - vec2(33., 0.), icon, hint, 13.).clicked() {
        return Some(command);
    }
    if tool(
        ui,
        p,
        r.right_center() - vec2(12., 0.),
        ico::X,
        lang.pick("Close Pane    ⌘W", "关闭窗格    ⌘W"),
        12.,
    )
    .clicked()
    {
        return Some(Command::ClosePane);
    }
    None
}

impl TerminalApp {
    pub(super) fn panes(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        area: Rect,
        index: usize,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let ctx = ui.ctx().clone();
        let theme = self.theme();
        let tab = &mut self.desk.tabs[index];
        let group = tab.group;
        let row = screen::row_height(self.cfg.font_size, self.cfg.interface.line_spacing);
        let leaf = vec2(135., 30. + row.max(30.));
        let min = minimum(&tab.root, leaf);
        // Preserve every split and drag ratio while a small viewport only fits the active PTY.
        let compact = area.width() < min.x || area.height() < min.y;
        let maximized = tab.maximized || compact;
        let multi = matches!(tab.root, Node::Split { .. });
        let mut regions = Vec::new();
        if maximized {
            regions.push((tab.active, area));
        } else {
            layout(ui, &mut tab.root, area, &mut regions, p, leaf);
        }
        let can_type = self.dialog.is_none() && !egui::Popup::is_any_open(&ctx);
        for (ordinal, (id, rect)) in regions.into_iter().enumerate() {
            if rect.height() < row || rect.width() < 20. {
                continue;
            }
            let active = self.desk.active_id() == Some(id);
            let mut body = rect;
            let ui = &mut sub_ui(ui, rect, ("pane", id));
            if group == Group::Main {
                if !active
                    && can_type
                    && ui.rect_contains_pointer(rect)
                    && ui.input(|i| i.pointer.any_pressed())
                {
                    *pending = Some(Command::Focus(id));
                }
                self.view_header(ui, p, &mut body, Some(id), ordinal, pending);
            }
            let pane = self
                .desk
                .panes
                .get_mut(&id)
                .expect("the layout always refers to a pane");
            if multi && group == Group::Shell && rect.height() >= 26. + row {
                if let Some(cmd) = pane_header(
                    ui,
                    rect,
                    p,
                    &pane.target,
                    (!compact).then_some(maximized),
                    active,
                ) {
                    if matches!(cmd, Command::Maximize | Command::NextPane) {
                        self.desk.tabs[index].active = id;
                        self.desk.focused = group;
                        *pending = Some(cmd);
                    } else {
                        *pending = Some(Command::Close(id, false));
                    }
                }
                let header = Rect::from_min_size(rect.min, vec2((rect.width() - 65.).max(0.), 26.));
                if hit(ui, header, &pane.target.name()).clicked() {
                    *pending = Some(Command::Focus(id));
                }
                body.min.y += 26.;
            }
            if body.height() < row || body.width() < 20. {
                continue;
            }
            let status = match &pane.session {
                Err(error) => Some(error.text(lang)),
                Ok(session) => session.status(lang),
            };
            if let Some(message) = status {
                let r = bottom(&mut body, 42.);
                ui.painter().rect_filled(r, 0., p.raised);
                let retry =
                    Rect::from_center_size(r.right_center() - vec2(51., 0.), vec2(82., 29.));
                clipped(
                    ui,
                    Rect::from_min_max(r.min + vec2(12., 0.), r.max - vec2(100., 0.)),
                    &message,
                    13.,
                    p.amber,
                );
                if ui
                    .place(retry, egui::Button::new(lang.pick("Reopen", "重新打开")))
                    .clicked()
                {
                    *pending = Some(Command::Reconnect(id));
                }
                if body.height() < row {
                    continue;
                }
            }
            if let Ok(s) = &mut pane.session {
                let serial = s.serial;
                let response = screen::show(
                    ui,
                    id,
                    body,
                    s,
                    screen::Display {
                        ghost: (self.last_focus == Some(id))
                            .then(|| self.suggestions.ghost(serial))
                            .flatten(),
                        palette: p.terminal(theme),
                        preferences: &self.cfg.interface,
                        font_size: self.cfg.font_size,
                        timestamp: self.docks.timestamp,
                        numbers: self.docks.numbers,
                        focused: self.last_focus == Some(id),
                        enabled: can_type,
                        preedit: if active { &self.preedit } else { "" },
                        blink_elapsed: self.blink_start.elapsed(),
                        hide_pointer: self.typing && self.cfg.interface.hide_pointer,
                    },
                );
                if can_type
                    && (response.is_pointer_button_down_on()
                        || response.clicked()
                        || response.secondary_clicked())
                    && (!active || self.find.is_some() || Self::editing(&ctx))
                {
                    *pending = Some(Command::Focus(id));
                    self.find = None;
                    if let Some(focus) = ctx.memory(|m| m.focused()) {
                        ctx.memory_mut(|m| m.surrender_focus(focus));
                    }
                }
                if !self.cfg.interface.mouse_buttons[2]
                    || !s.mode().intersects(TermMode::MOUSE_MODE)
                    || ctx.input(|i| i.modifiers.shift)
                {
                    use crate::RightClick;
                    let click = self.cfg.interface.terminal_click;
                    if click != RightClick::Menu && response.secondary_clicked() {
                        let copy = click == RightClick::CopyOrPaste
                            && s.copy().is_some_and(|text| !text.is_empty());
                        // A pane that was not active only takes the focus.
                        if active {
                            *pending = Some(if copy { Command::Copy } else { Command::Paste });
                        }
                    }
                    let menu = |ui: &mut Ui| {
                        for (label, cmd) in [
                            (lang.pick("Copy", "复制"), Command::Copy),
                            (lang.pick("Paste", "粘贴"), Command::Paste),
                            (lang.pick("Select All", "全选"), Command::SelectAll),
                            (lang.pick("Find", "查找"), Command::Find),
                            (
                                lang.pick("Clear Scrollback", "清除回滚历史"),
                                Command::Clear,
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                *pending = Some(cmd);
                                ui.close();
                            }
                        }
                        let engines = &self.cfg.search_engines;
                        let selected = s.copy().is_some_and(|text| !text.trim().is_empty());
                        if selected && !engines.is_empty() {
                            ui.menu_button(lang.pick("Search Online", "在线搜索"), |ui| {
                                for (i, engine) in engines.iter().enumerate() {
                                    if ui.button(&engine.name).clicked() {
                                        *pending = Some(Command::SearchOnline(i));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        ui.separator();
                        for (label, cmd) in [
                            (
                                lang.pick("Split Vertically", "左右分屏"),
                                Command::Split(Axis::Across),
                            ),
                            (
                                lang.pick("Split Horizontally", "上下分屏"),
                                Command::Split(Axis::Down),
                            ),
                            (
                                lang.pick("Duplicate Session", "复制会话"),
                                Command::Duplicate(id),
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                *pending = Some(cmd);
                                ui.close();
                            }
                        }
                        if pane.target.sftp_source().is_some()
                            && ui.button(lang.pick("Open SFTP", "打开 SFTP")).clicked()
                        {
                            *pending = Some(Command::Sftp);
                            ui.close();
                        }
                        if matches!(pane.target, Target::Remote(Protocol::Sftp, _)) {
                            if ui
                                .button(lang.pick("Upload File...", "上传文件…"))
                                .clicked()
                            {
                                *pending = Some(Command::Upload);
                                ui.close();
                            }
                            if ui
                                .button(lang.pick("Download File...", "下载文件…"))
                                .clicked()
                            {
                                *pending = Some(Command::Download);
                                ui.close();
                            }
                        }
                        if ui.button(lang.pick("Close Pane", "关闭窗格")).clicked() {
                            *pending = Some(Command::Close(id, false));
                            ui.close();
                        }
                    };
                    if click == RightClick::Menu {
                        response.context_menu(menu);
                    }
                }
                if s.bell
                    .is_some_and(|at| at.elapsed() < Duration::from_millis(160))
                {
                    ui.painter().rect_stroke(
                        body,
                        0.,
                        egui::Stroke::new(2_f32, p.amber),
                        egui::StrokeKind::Inside,
                    );
                    ctx.request_repaint_after(Duration::from_millis(165));
                }
            } else {
                text(
                    ui,
                    body.center(),
                    Align2::CENTER_CENTER,
                    lang.pick("Unable to Open Session", "无法打开会话"),
                    16.,
                    p.muted,
                );
            }
        }
    }
}
