use super::{widgets::*, *};
use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use egui_phosphor::regular as ico;

fn layout(ui: &mut Ui, node: &mut Node, area: Rect, regions: &mut Vec<(u64, Rect)>, p: Palette) {
    match node {
        Node::Pane(id) => regions.push((*id, area)),
        Node::Split {
            axis,
            fraction,
            first,
            second,
        } => {
            let across = *axis == Axis::Across;
            let size = if across { area.width() } else { area.height() };
            let min = if across { 135. } else { 84. };
            let limit = (min / size.max(1.)).min(0.5);
            let mut split = fraction.clamp(limit, 1. - limit) * size;
            let line = |distance: f32, width: f32| {
                if across {
                    Rect::from_center_size(
                        area.left_center() + vec2(distance, 0.),
                        vec2(width, area.height()),
                    )
                } else {
                    Rect::from_center_size(
                        area.center_top() + vec2(0., distance),
                        vec2(area.width(), width),
                    )
                }
            };
            let id = ui.next_auto_id();
            ui.skip_ahead_auto_ids(1);
            let handle = ui
                .interact(line(split, 8.), id, Sense::drag())
                .on_hover_cursor(if across {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                });
            if handle.dragged()
                && let Some(pos) = handle.interact_pointer_pos()
            {
                let delta = pos - area.min;
                *fraction = ((if across { delta.x } else { delta.y }) / size.max(1.))
                    .clamp(limit, 1. - limit);
                split = *fraction * size;
            }
            let bar = line(split.round() + 0.5, 1.);
            ui.painter().rect_filled(
                bar,
                0.,
                if handle.hovered() || handle.dragged() {
                    p.accent
                } else {
                    p.line
                },
            );
            let mut a = area;
            let mut b = area;
            if across {
                a.max.x = bar.left();
                b.min.x = bar.right();
            } else {
                a.max.y = bar.top();
                b.min.y = bar.bottom();
            }
            layout(ui, first, a, regions, p);
            layout(ui, second, b, regions, p);
        }
    }
}

fn pane_header(
    ui: &mut Ui,
    rect: Rect,
    p: Palette,
    target: &Target,
    maximized: bool,
    active: bool,
) -> Option<Command> {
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
    let expand = if maximized {
        ico::ARROWS_IN_SIMPLE
    } else {
        ico::ARROWS_OUT_SIMPLE
    };
    if tool(
        ui,
        p,
        r.right_center() - vec2(33., 0.),
        expand,
        "切换窗格最大化    ⌘回车",
        13.,
    )
    .clicked()
    {
        return Some(Command::Maximize);
    }
    if tool(
        ui,
        p,
        r.right_center() - vec2(12., 0.),
        ico::X,
        "关闭窗格    ⌘W",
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
        let ctx = ui.ctx().clone();
        let tab = &mut self.desk.tabs[index];
        let group = tab.group;
        let maximized = tab.maximized;
        let multi = matches!(tab.root, Node::Split { .. });
        let mut regions = Vec::new();
        if tab.maximized {
            regions.push((tab.active, area));
        } else {
            layout(ui, &mut tab.root, area, &mut regions, p);
        }
        let can_type = self.dialog.is_none() && !egui::Popup::is_any_open(&ctx);
        for (ordinal, (id, rect)) in regions.into_iter().enumerate() {
            if rect.height() < 16. || rect.width() < 20. {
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
            if multi && group == Group::Shell {
                if let Some(cmd) = pane_header(ui, rect, p, &pane.target, maximized, active) {
                    if cmd == Command::Maximize {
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
            if body.height() < 16. || body.width() < 20. {
                continue;
            }
            let status = match &pane.session {
                Err(message) => Some(message.clone()),
                Ok(session) => session.status.clone(),
            };
            if let Some(message) = status {
                let r = Rect::from_min_max(pos2(body.left(), body.bottom() - 42.), body.max);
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
                if ui.place(retry, egui::Button::new("重新打开")).clicked() {
                    *pending = Some(Command::Reconnect(id));
                }
                body.max.y = r.top();
            }
            if let Ok(s) = &mut pane.session {
                let response = screen::show(
                    ui,
                    id,
                    body,
                    s,
                    screen::Display {
                        palette: p,
                        font_size: self.cfg.font_size,
                        timestamp: self.docks.timestamp,
                        numbers: self.docks.numbers,
                        focused: self.last_focus == Some(id),
                        enabled: can_type,
                        preedit: if active { &self.preedit } else { "" },
                        blink_elapsed: self.blink_start.elapsed(),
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
                if !s.mode().intersects(TermMode::MOUSE_MODE) || ctx.input(|i| i.modifiers.shift) {
                    response.context_menu(|ui| {
                        for (label, cmd) in [
                            ("复制", Command::Copy),
                            ("粘贴", Command::Paste),
                            ("全选", Command::SelectAll),
                            ("查找", Command::Find),
                            ("清除回滚历史", Command::Clear),
                        ] {
                            if ui.button(label).clicked() {
                                *pending = Some(cmd);
                                ui.close();
                            }
                        }
                        ui.separator();
                        for (label, cmd) in [
                            ("左右分屏", Command::Split(Axis::Across)),
                            ("上下分屏", Command::Split(Axis::Down)),
                            ("复制会话", Command::Duplicate(id)),
                        ] {
                            if ui.button(label).clicked() {
                                *pending = Some(cmd);
                                ui.close();
                            }
                        }
                        if matches!(pane.target, Target::Remote(Protocol::Ssh, _))
                            && ui.button("打开 SFTP").clicked()
                        {
                            *pending = Some(Command::Sftp);
                            ui.close();
                        }
                        if matches!(pane.target, Target::Remote(Protocol::Sftp, _)) {
                            if ui.button("上传文件…").clicked() {
                                *pending = Some(Command::Upload);
                                ui.close();
                            }
                            if ui.button("下载文件…").clicked() {
                                *pending = Some(Command::Download);
                                ui.close();
                            }
                        }
                        if ui.button("关闭窗格").clicked() {
                            *pending = Some(Command::Close(id, false));
                            ui.close();
                        }
                    });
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
                    "无法打开会话",
                    16.,
                    p.muted,
                );
            }
        }
    }
}
