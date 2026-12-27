use super::{widgets::*, *};
use egui::{Align2, CentralPanel, Frame, Rect, Sense, Ui, UiBuilder, pos2, vec2};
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
            let bar = line(split, 3.);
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

fn empty(ui: &mut Ui, p: Palette, pending: &mut Option<Command>) {
    let c = ui.max_rect().center();
    mark(
        ui,
        p,
        Rect::from_center_size(c - vec2(0., 79.), vec2(50., 50.)),
    );
    text(
        ui,
        c - vec2(0., 26.),
        Align2::CENTER_CENTER,
        "WindTerm Plus",
        23.,
        p.text,
    );
    text(
        ui,
        c + vec2(0., 8.),
        Align2::CENTER_CENTER,
        "打开本地终端，或连接到远程主机",
        14.,
        p.muted,
    );
    let actions = Rect::from_center_size(c + vec2(0., 63.), vec2(316., 38.));
    let mut controls = ui.new_child(UiBuilder::new().max_rect(actions));
    controls.horizontal(|ui| {
        if primary(ui, p, "本地终端    ⌘T", vec2(154., 38.)).clicked() {
            *pending = Some(Command::New);
        }
        if ui
            .add_sized([154., 38.], egui::Button::new("新建连接    ⌘N"))
            .clicked()
        {
            *pending = Some(Command::Connect);
        }
    });
}

fn pane_header(
    ui: &mut Ui,
    rect: Rect,
    p: Palette,
    target: &Target,
    maximized: bool,
    active: bool,
) -> Option<Command> {
    let r = Rect::from_min_size(rect.min, vec2(rect.width(), 31.));
    ui.painter()
        .rect_filled(r, 0., if active { p.selected } else { p.panel });
    let label = Rect::from_min_max(r.min + vec2(10., 0.), r.max - vec2(68., 0.));
    clipped(
        ui,
        label,
        &target.name(),
        13.,
        if active { p.accent } else { p.muted },
    );
    let expand = if maximized {
        ico::ARROWS_IN_SIMPLE
    } else {
        ico::ARROWS_OUT_SIMPLE
    };
    if icon(
        ui,
        p,
        r.right_center() - vec2(47., 0.),
        expand,
        "切换窗格最大化    ⌘回车",
    )
    .clicked()
    {
        return Some(Command::Maximize);
    }
    if icon(
        ui,
        p,
        r.right_center() - vec2(16., 0.),
        ico::X,
        "关闭窗格    ⌘W",
    )
    .clicked()
    {
        return Some(Command::ClosePane);
    }
    None
}

impl TerminalApp {
    pub(super) fn panes(&mut self, ctx: &Context, p: Palette, pending: &mut Option<Command>) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(p.canvas))
            .show(ctx, |ui| {
                let Some(tab) = self.desk.tabs.get_mut(self.desk.selected) else {
                    empty(ui, p, pending);
                    return;
                };
                let multi = matches!(tab.root, Node::Split { .. });
                let mut regions = Vec::new();
                if tab.maximized {
                    regions.push((tab.active, ui.max_rect()));
                } else {
                    layout(ui, &mut tab.root, ui.max_rect(), &mut regions, p);
                }
                let can_type = self.dialog.is_none() && !egui::Popup::is_any_open(ctx);
                for (id, rect) in regions {
                    let active = tab.active == id;
                    let pane = self
                        .desk
                        .panes
                        .get_mut(&id)
                        .expect("the layout always refers to a pane");
                    let mut body = rect;
                    let mut child =
                        ui.new_child(UiBuilder::new().id_salt(("pane", id)).max_rect(rect));
                    child.set_clip_rect(rect);
                    let ui = &mut child;
                    if multi {
                        if let Some(cmd) =
                            pane_header(ui, rect, p, &pane.target, tab.maximized, active)
                        {
                            if cmd == Command::Maximize {
                                tab.active = id;
                                *pending = Some(cmd);
                            } else {
                                *pending = Some(Command::Close(id, false));
                            }
                        }
                        let header =
                            Rect::from_min_size(rect.min, vec2((rect.width() - 65.).max(0.), 31.));
                        if hit(ui, header, &pane.target.name()).clicked() {
                            *pending = Some(Command::Focus(id));
                        }
                        body.min.y += 31.;
                    }
                    if body.height() < 16. || body.width() < 20. {
                        continue;
                    }
                    let status = match &pane.session {
                        Err(message) => Some(message.clone()),
                        Ok(session) => session.status.clone(),
                    };
                    if let Some(message) = status {
                        let r =
                            Rect::from_min_max(pos2(body.left(), body.bottom() - 42.), body.max);
                        ui.painter().rect_filled(r, 0., p.raised);
                        let retry = Rect::from_center_size(
                            r.right_center() - vec2(51., 0.),
                            vec2(82., 29.),
                        );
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
                            && (!active || self.find.is_some())
                        {
                            *pending = Some(Command::Focus(id));
                            self.find = None;
                        }
                        if !s.mode().intersects(TermMode::MOUSE_MODE)
                            || ctx.input(|i| i.modifiers.shift)
                        {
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
            });
    }
}
