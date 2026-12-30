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
    cfg: &Settings,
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
            lang.pick("Maximize or Restore Pane", "切换窗格最大化"),
            Command::Maximize,
        )
    } else {
        (
            ico::ARROW_RIGHT,
            lang.pick(
                "Not enough space. Switch to the next pane",
                "空间不足，切换到下一个窗格",
            ),
            Command::NextPane,
        )
    };
    if tool(
        ui,
        p,
        r.right_center() - vec2(33., 0.),
        icon,
        &cfg.hint(command, hint),
        13.,
    )
    .clicked()
    {
        return Some(command);
    }
    if tool(
        ui,
        p,
        r.right_center() - vec2(12., 0.),
        ico::X,
        &cfg.hint(Command::ClosePane, lang.pick("Close Pane", "关闭窗格")),
        12.,
    )
    .clicked()
    {
        return Some(Command::ClosePane);
    }
    None
}

/// Tells that a session ended and how to open it again. Returns whether
/// the notice was closed.
fn ended_bar(ui: &mut Ui, p: Palette, r: Rect, reason: &str, failed: bool) -> bool {
    let lang = crate::Language::current(ui.ctx());
    let (line, fill, end) = if p.dark {
        (theme::hex(0x333333), p.panel, theme::hex(0x333333))
    } else {
        (p.line, theme::hex(0xffffe1), p.panel)
    };
    // The bar shares the line under the address bar.
    let frame = r.with_min_y(r.top() - 1.);
    let r = r.translate(vec2(0., -1.));
    let bottom = if p.dark { r.bottom() } else { frame.bottom() };
    let paint = ui.painter().clone();
    paint.rect_filled(frame, 0., fill);
    paint.rect_filled(frame.with_max_y(frame.top() + 1.), 0., line);
    let edge = Rect::from_x_y_ranges(r.x_range(), bottom - 1.0..=bottom);
    paint.rect_filled(edge, 0., end);
    let at = r.left_top() + vec2(17., 12.);
    paint.circle_filled(at, 7.3, theme::hex(0xe62129));
    for side in [-3.25, 3.25] {
        paint.line_segment(
            [at + vec2(-3.25, -side), at + vec2(3.25, side)],
            egui::Stroke::new(1_f32, egui::Color32::WHITE),
        );
    }
    let label = r.with_min_x(r.left() + 31.).with_max_x(r.right() - 36.);
    let hint = if failed {
        reason
    } else {
        lang.pick(
            "The session is disconnected, press Enter to reconnect.",
            "会话已断开，按 Enter 重新连接。",
        )
    };
    clipped(ui, label, hint, 12., p.text);
    ui.interact(label, ui.id().with("ended"), egui::Sense::hover())
        .on_hover_text(reason);
    tinted_tool(
        ui,
        p,
        r.right_top() + vec2(-18.5, 11.5),
        icons::Symbol::CloseTab,
        lang.pick("Close", "关闭"),
        12.,
        (!p.dark).then_some(egui::Color32::BLACK),
    )
    .clicked()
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
                    &self.cfg,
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
            if let Some(message) = status.filter(|_| !pane.dismissed) {
                let area = top(&mut body, 24.);
                if ended_bar(ui, p, area, &message, pane.session.is_err()) {
                    pane.dismissed = true;
                }
                if body.height() < row {
                    continue;
                }
            }
            if let Ok(s) = &mut pane.session {
                let serial = s.serial;
                let plain = pane.plain;
                let response = screen::show(
                    ui,
                    id,
                    body,
                    s,
                    screen::Display {
                        correction: self
                            .correction
                            .as_mut()
                            .filter(|_| self.last_focus == Some(id)),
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
                        plain,
                        preedit: if active { &self.preedit } else { "" },
                        blink_elapsed: self.blink_start.elapsed(),
                        hide_pointer: self.typing && self.cfg.interface.hide_pointer,
                    },
                );
                // The view has a one-point frame at its sides and bottom.
                for edge in [
                    body.with_max_x(body.left() + 1.),
                    body.with_min_x(body.right() - 1.),
                    body.with_min_y(body.bottom() - 1.),
                ] {
                    ui.painter().rect_filled(edge, 0., p.panel);
                }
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
                let menu = !self.cfg.interface.mouse_buttons[2]
                    || !s.mode().intersects(TermMode::MOUSE_MODE)
                    || ctx.input(|i| i.modifiers.shift);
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
                let click = self.cfg.interface.terminal_click;
                if menu && click != crate::RightClick::Menu {
                    // A pane that was not active only takes the focus.
                    if active && response.secondary_clicked() {
                        let copy =
                            click == crate::RightClick::CopyOrPaste && s.selected_text().is_some();
                        *pending = Some(if copy { Command::Copy } else { Command::Paste });
                    }
                } else if menu {
                    let popup = egui::Popup::context_menu(&response);
                    if let Some(command) = popup::show(popup, p, || {
                        self.terminal_rows(
                            id,
                            ctx.data(|d| d.get_temp(response.id.with("command-line"))),
                        )
                    }) {
                        *pending = Some(command);
                    }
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
