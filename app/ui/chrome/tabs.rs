use super::*;
use crate::ui::popup;
use crate::workspace::Tab;
use alacritty_terminal::grid::Dimensions;
use egui::{ScrollArea, Sense, Stroke, StrokeKind};

#[derive(Clone, Copy)]
struct View {
    group: Group,
    id: Option<u64>,
    ordinal: usize,
}

fn selected_tab(ui: &Ui, p: Palette, r: Rect, dock: bool) {
    let fill = if !dock && !p.dark {
        r.with_max_y(r.bottom() - 1.)
    } else {
        r
    };
    ui.painter().rect_filled(fill, 0., p.tab());
    let accent = if p.dark {
        p.accent
    } else {
        theme::hex(0x1e90ff)
    };
    let start = if dock {
        r.left_bottom() - vec2(0., 2.)
    } else {
        r.min
    };
    let inset = if p.dark { 1. } else { 0. };
    if p.dark && !dock {
        icons::tab_tip(ui, start, accent);
    }
    ui.painter().rect_filled(
        Rect::from_min_size(start + vec2(inset, 0.), vec2(r.width() - inset, 2.)),
        0.,
        accent,
    );
}

/// The place of the open session, in the empty address field.
fn breadcrumbs(ui: &Ui, p: Palette, field: Rect, target: &Target) {
    let parts = match target {
        Target::Local(shell, ..) => vec!["shell".into(), "shell sessions".into(), shell.label()],
        Target::Remote(protocol, server) => {
            let mut parts = vec![protocol.label().to_ascii_lowercase()];
            if !server.group.is_empty() {
                parts.push(server.group.clone());
            }
            parts.push(server.label().to_owned());
            parts
        }
    };
    let paint = ui.painter().with_clip_rect(
        field
            .with_max_x(field.right() - 50.)
            .intersect(ui.clip_rect()),
    );
    let parent = if p.dark { p.text } else { egui::Color32::BLACK };
    let mut x = field.left() + if p.dark { 45.5 } else { 46.5 };
    let step = |part: &str| (theme::ui_width(part) + 0.02).ceil() + 32.15;
    let last = parts.len() - 1;
    let room = field.right() - 50. - x;
    // Without enough room, the parents keep two letters each and the
    // outer ones give way to a mark.
    let narrow = step("sh");
    let short = parts.iter().map(|part| step(part)).sum::<f32>() > room;
    let mut skip = 0;
    while short && skip < last && (last - skip) as f32 * narrow + step(&parts[last]) > room {
        skip += 1;
    }
    for (i, part) in parts.iter().enumerate().skip(skip) {
        let tip = pos2(
            x + if i == skip { 3.6 } else { 4.6 },
            field.center().y + 1.2,
        );
        if i == skip && skip > 0 {
            let mark = Rect::from_min_size(pos2(x - 2., field.top()), vec2(10., field.height()));
            clipped(ui, mark, "«", 12., parent);
        } else {
            paint.add(egui::Shape::convex_polygon(
                vec![tip, tip + vec2(-3.5, 1.7), tip + vec2(-3.5, -1.7)],
                parent,
                egui::Stroke::NONE,
            ));
        }
        let at = field.with_min_x(x + 19.);
        if i == last {
            clipped(ui, at.intersect(paint.clip_rect()), part, 12., p.text);
            break;
        }
        if short && step(part) > narrow {
            let width = narrow - 32.15;
            let cut = at.with_max_x(at.left() + width).intersect(ui.clip_rect());
            let two: String = part.chars().take(2).collect();
            clipped(ui, cut.expand2(vec2(1., 0.)), &two, 12., parent);
            fade(ui, p, cut.shrink2(vec2(0., 4.)));
            x += narrow;
        } else {
            clipped(ui, at.intersect(paint.clip_rect()), part, 12., parent);
            x += step(part);
        }
    }
}

/// Lets a cut label run out into the field behind it.
fn fade(ui: &Ui, p: Palette, r: Rect) {
    let stops = if p.dark {
        [(1.5, 0.03), (6., 0.11), (8.5, 0.28), (13.5, 0.89)]
    } else {
        [(1.5, 0.13), (6., 0.55), (8.5, 0.72), (13.5, 0.96)]
    };
    let mut mesh = egui::Mesh::default();
    for (i, (x, cover)) in stops.into_iter().enumerate() {
        let color = p.field.gamma_multiply(cover);
        mesh.colored_vertex(pos2(r.left() + x, r.top()), color);
        mesh.colored_vertex(pos2(r.left() + x, r.bottom()), color);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

impl TerminalApp {
    pub(in crate::ui) fn group(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut rect: Rect,
        group: Group,
        pending: &mut Option<Command>,
    ) {
        if !rect.is_positive() {
            return;
        }
        let ui = &mut sub_ui(ui, rect, ("group", group as usize));
        let index = self.desk.index(group);
        if group == Group::Shell {
            let id = self.desk.current(group).map(|t| t.active);
            let view = View {
                group,
                id,
                ordinal: 0,
            };
            let bar = top(&mut rect, if p.dark { 27. } else { 29. });
            self.tabs(ui, p, bar, view, pending);
        } else if index.is_none() {
            self.view_header(ui, p, &mut rect, None, 0, pending);
        }
        if let Some(index) = index {
            self.panes(ui, p, rect, index, pending);
        }
    }

    pub(in crate::ui) fn view_header(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        rect: &mut Rect,
        id: Option<u64>,
        ordinal: usize,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let view = View {
            group: Group::Main,
            id,
            ordinal,
        };
        let height = if id.is_none() {
            20.
        } else if p.dark {
            27.
        } else {
            29.
        };
        let bar = top(rect, height);
        self.tabs(ui, p, bar, view, pending);
        let toolbar_height = if p.dark { 34. } else { 36. };
        let monitor = id.filter(|id| self.desk.panes[id].target.show_sysmon());
        let footer_height = if monitor.is_none() {
            0.
        } else if p.dark {
            23.
        } else {
            28.
        };
        if !self.docks.layout.toolbar
            || rect.height()
                < toolbar_height + footer_height + screen::row_height(self.cfg.font_size)
            || rect.width() < 210.
        {
            return;
        }
        let toolbar = top(rect, toolbar_height);
        self.toolbar(ui, p, toolbar, id, pending);
        if let Some(id) = monitor {
            let foot = bottom(rect, footer_height);
            ui.painter().rect_filled(foot, 0., p.canvas);
            let button =
                Rect::from_center_size(foot.right_center() - vec2(44., 0.), vec2(63., 22.));
            if let Some(pane) = self.desk.panes.get_mut(&id)
                && pane.live()
                && let Ok(session) = &mut pane.session
                && let Some(monitor) = &mut session.monitor
            {
                let area = button.translate(vec2(-77., 0.)).expand2(vec2(6., 0.));
                let label = super::super::resources::label(self.cfg.language);
                let toggle = hit(ui, area, label);
                if toggle.clicked() {
                    monitor.open = !monitor.open || monitor.hidden;
                    monitor.hidden = false;
                    *pending = Some(Command::Focus(id));
                }
                if (monitor.open && !monitor.hidden) || toggle.hovered() {
                    ui.painter().rect_filled(area, 3., p.selected);
                }
                text(ui, area.center(), Align2::CENTER_CENTER, label, 12., p.text);
            }
            let info = hit(ui, button, "Sysmon");
            text(
                ui,
                button.center()
                    + if p.dark {
                        vec2(0.5, 0.)
                    } else {
                        vec2(-2., 0.5)
                    },
                Align2::CENTER_CENTER,
                "Sysmon",
                12.,
                if self.desk.panes[&id].live() {
                    p.text
                } else {
                    theme::hex(if p.dark { 0x606060 } else { 0x808080 })
                },
            );
            popup::panel(egui::Popup::menu(&info), p, |ui| {
                Frame::new().inner_margin(8).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.;
                    let pane = &self.desk.panes[&id];
                    ui.label(pane.target.name());
                    if let Ok(s) = &pane.session {
                        ui.label(format!(
                            "{} × {}    UTF-8",
                            s.size.num_cols, s.size.num_lines
                        ));
                        ui.label(crate::language::local_format!(
                            lang,
                            "Scrollback: {} lines",
                            "回滚历史  {} 行",
                            s.grid.lock().history_size()
                        ));
                    }
                });
            });
        }
    }

    fn tabs(&self, ui: &mut Ui, p: Palette, bar: Rect, view: View, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        let group = view.group;
        let dock = group == Group::Shell;
        let split = !dock
            && self
                .desk
                .current(group)
                .is_some_and(|t| matches!(t.root, Node::Split { .. }));
        let mut tabs_rect = bar.with_max_x(bar.right() - if dock { 42. } else { 63. });
        // The empty group header has an even height. The tab strip has
        // an odd height, with its tools on the next whole-point row.
        let baseline = if dock || view.id.is_some() { 0.5 } else { 0. };
        let side = |offset: f32| bar.right_center() + vec2(-offset, baseline);
        let list = tool(
            ui,
            p,
            side(10.),
            ico::LIST,
            lang.pick("List Tab", "标签页列表"),
            11.,
        );
        self.tab_list(&list, p, group, pending);
        let add = tool(
            ui,
            p,
            side(29.),
            ico::PLUS,
            lang.pick("Add Tab", "添加标签"),
            12.,
        );
        if let Some(command) =
            popup::show(popup::below(&add, (0.5, 1.5)), p, || self.add_rows(dock))
        {
            *pending = Some(command);
        }
        if !dock {
            let letter = ((view.ordinal % 26) as u8 + b'A') as char;
            let a = tool(
                ui,
                p,
                bar.right_center() - vec2(50.5, 0.5),
                &letter.to_string(),
                &crate::language::local_format!(lang, "Group {letter}", "分组 {letter}"),
                12.,
            );
            let popup = egui::Popup::menu(&a);
            if let Some(command) = popup::show(popup, p, || self.group_rows(view.id)) {
                *pending = Some(command);
            }
        }
        if !tabs_rect.is_positive() {
            return;
        }
        if dock {
            tabs_rect.max.y -= 1.;
        }
        let shown = |(i, tab): &(usize, &Tab)| {
            tab.group == group && (view.ordinal == 0 || self.desk.index(group) == Some(*i))
        };
        let count = self.desk.tabs.iter().enumerate().filter(shown).count();
        let list = &mut sub_ui(ui, tabs_rect, "tabs");
        list.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ScrollArea::horizontal()
            .id_salt("tabs-scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(list, |ui| {
                ui.horizontal(|ui| {
                    for (n, (index, tab)) in
                        self.desk.tabs.iter().enumerate().filter(shown).enumerate()
                    {
                        let selected = self.desk.index(group) == Some(index);
                        let id = if selected {
                            view.id.unwrap_or(tab.active)
                        } else {
                            tab.active
                        };
                        let pane = &self.desk.panes[&id];
                        let name = tab.title(pane);
                        let numbered = match self.cfg.interface.numbers {
                            crate::TabNumbers::FirstNine => n < 9,
                            crate::TabNumbers::All => true,
                            crate::TabNumbers::None => false,
                        };
                        let label = if numbered {
                            format!("{}.{}", n + 1, name)
                        } else {
                            name.clone()
                        };
                        let close_tab = !(selected && split);
                        // Only the selected tab keeps room for its close button.
                        let text = label.chars().count() as f32 * theme::UI_ADVANCE;
                        let width = if selected {
                            // A light tab ends in a rule unless it is the last one.
                            let end = if p.dark || (!dock && n + 1 < count) {
                                0.
                            } else {
                                1.
                            };
                            (text + 72.).ceil().clamp(100., 196.) - end
                        } else if dock {
                            (text + 49.).ceil().min(196.) - if p.dark { 0. } else { 1. }
                        } else {
                            (text + 49.).ceil().clamp(97., 196.)
                        };
                        let (r, _) =
                            ui.allocate_exact_size(vec2(width, tabs_rect.height()), Sense::hover());
                        if selected && self.reveal_tab {
                            ui.scroll_to_rect(r, None);
                        }
                        let hover = ui.rect_contains_pointer(r);
                        if !selected {
                            let mut face = r;
                            if !dock && p.dark {
                                face.max.y -= 3.;
                                face.min.x += if n > 0 { 1. } else { 0. };
                            } else if !dock {
                                face.max.y -= 2.;
                                rule(ui, p, face);
                                face.max -= vec2(1., 1.);
                            }
                            let fill = match (hover, dock, p.dark) {
                                (true, ..) => p.hover,
                                (_, true, true) => p.panel,
                                (_, true, false) => theme::hex(0xf0f0f0),
                                (_, false, true) => p.inactive_tab,
                                (_, false, false) => theme::hex(0xdcdcdc),
                            };
                            ui.painter().rect_filled(face, 0., fill);
                        } else {
                            selected_tab(ui, p, r, dock);
                            if !p.dark && !dock && n + 1 < count {
                                let edge = r.with_min_x(r.right() - 1.);
                                rule(ui, p, edge.with_max_y(r.bottom() - 2.));
                            }
                        }
                        let lowered = !p.dark && !dock && count > 1;
                        let label_y = if dock || lowered { 0. } else { -0.5 };
                        let icon_y = label_y - if lowered { 0.5 } else { 1. };
                        let at = r.left_center() + vec2(14., icon_y);
                        if dock
                            && matches!(pane.target, Target::Local(..))
                            && pane.target.terminal_options().icon.is_none()
                        {
                            icons::draw(ui, at, icons::Symbol::ShellCommand, theme::hex(0xb22222));
                        } else {
                            target_icon(ui, at, &pane.target);
                        }
                        clipped(
                            ui,
                            Rect::from_min_max(r.min + vec2(27., 0.), r.max - vec2(23., 0.))
                                .translate(vec2(0., label_y)),
                            &label,
                            12.,
                            p.alert(pane)
                                .unwrap_or(if hover { p.accent } else { p.text }),
                        );
                        let main = hit(ui, r.with_max_x(r.right() - 22.), &label);

                        let tab_action = |action| match action {
                            crate::TabAction::Rename => Some(Command::Rename(id)),
                            crate::TabAction::Close => Some(Command::Close(id, close_tab)),
                            crate::TabAction::None => None,
                        };
                        if double_click(&main, id) {
                            *pending = tab_action(self.cfg.interface.double_click);
                        } else if main.clicked() {
                            *pending = Some(Command::Focus(id));
                        } else if main.middle_clicked() {
                            *pending = tab_action(self.cfg.interface.middle_click);
                        }
                        let title = pane
                            .session
                            .as_ref()
                            .map(|s| s.title.as_str())
                            .unwrap_or_default();
                        let menu = main.on_hover_text(crate::language::local_format!(
                            lang,
                            "{name}  {title}\nRight-click for more options.",
                            "{name}  {title}\n右键查看更多"
                        ));
                        let chosen = popup::show(egui::Popup::context_menu(&menu), p, || {
                            self.view_menu(id, false, close_tab)
                        });
                        if chosen.is_some() {
                            *pending = chosen;
                        }
                        if (selected || hover)
                            && tinted_tool(
                                ui,
                                p,
                                r.right_center()
                                    + vec2(
                                        if p.dark { -15. } else { -14. },
                                        if dock { 0.5 } else { 0. },
                                    ),
                                icons::Symbol::CloseTab,
                                if close_tab {
                                    lang.pick("Close Tab    ⇧⌘W", "关闭标签页    ⇧⌘W")
                                } else {
                                    lang.pick("Close Pane    ⌘W", "关闭窗格    ⌘W")
                                },
                                12.,
                                p.alert(pane),
                            )
                            .clicked()
                        {
                            *pending = Some(Command::Close(id, close_tab));
                        }
                    }
                });
            });
    }

    fn toolbar(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        r: Rect,
        active: Option<u64>,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let ui = &mut sub_ui(ui, r, "toolbar");
        let at = |x| r.left_center() + vec2(x, 0.);
        icons::grip(ui, at(5.) - vec2(0., 10.));
        let live = active.is_some_and(|id| self.desk.panes[&id].live());
        for (offset, hint, symbol, action) in [
            (
                24.,
                lang.pick("New Session    ⌘N", "新建会话    ⌘N"),
                icons::Symbol::New,
                Some(Command::Connect),
            ),
            (
                62.,
                lang.pick("Disconnect Session", "断开会话"),
                if active.is_some() {
                    icons::Symbol::Disconnect
                } else {
                    icons::Symbol::DisconnectDim
                },
                active.filter(|_| live).map(Command::Disconnect),
            ),
            (
                88.,
                if live {
                    lang.pick("Session connected", "会话已连接")
                } else {
                    lang.pick("Reconnect Session", "重新连接会话")
                },
                if active.is_some() {
                    icons::Symbol::Connect
                } else {
                    icons::Symbol::ConnectDim
                },
                active.filter(|_| !live).map(Command::Reconnect),
            ),
        ] {
            let button = hit(ui, Rect::from_center_size(at(offset), vec2(23., 24.)), hint);
            if button.hovered() {
                ui.painter().rect_filled(button.rect, 0., p.hover);
            }
            icons::draw(
                ui,
                at(offset) + vec2(0.5, -1.5),
                symbol,
                if button.hovered() {
                    p.text
                } else {
                    p.tool_ink()
                },
            );
            if button.on_hover_text(hint).clicked() {
                *pending = action;
            }
        }
        let recent = hit(
            ui,
            Rect::from_center_size(at(43.), vec2(14., 24.)),
            lang.pick("Open Session", "打开会话"),
        );
        icons::recent_arrow(
            ui,
            at(43.) - vec2(0., 1.5),
            if p.dark {
                theme::hex(0x7f7f7f)
            } else {
                theme::hex(0x787878)
            },
        );
        if let Some(command) =
            popup::show(popup::below(&recent, (-23., -2.)), p, || self.recent_rows())
        {
            *pending = Some(command);
        }
        let more = tool(
            ui,
            p,
            r.right_center() - vec2(15., 0.),
            ico::DOTS_THREE_VERTICAL,
            lang.pick("More Tools", "显示更多工具"),
            16.,
        );
        if let Some(command) = popup::show(popup::below(&more, (0., -0.5)), p, || {
            self.more_rows(active)
        }) {
            *pending = Some(command);
        }
        let address = Rect::from_min_max(r.min + vec2(103., 3.), r.max - vec2(30., 5.));
        if address.width() > 88. {
            self.address_bar(ui, p, address, r.x_range(), active, pending);
        }
    }

    fn address_bar(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        r: Rect,
        span: egui::Rangef,
        active: Option<u64>,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let id = address_id(active);
        let editing = ui.memory(|m| m.has_focus(id));
        ui.painter().rect_filled(r, 0., p.field);
        if !p.dark || editing {
            ui.painter().rect_stroke(
                r,
                0.,
                Stroke::new(1_f32, if editing { p.accent } else { p.line }),
                StrokeKind::Inside,
            );
        }
        let current = active.map(|id| &self.desk.panes[&id]);
        let info = tool(
            ui,
            p,
            r.left_center() + vec2(15., 0.),
            ico::INFO,
            lang.pick("Session Information", "会话信息"),
            18.,
        );
        if let Some(pane) = current {
            let popup = egui::Popup::menu(&info)
                .anchor(pos2(r.left() + 1., r.center().y + 12.))
                .gap(0.);
            session_info(popup, p, lang, pane);
        }
        let baseline = if ui.ctx().pixels_per_point() == 1. {
            0.
        } else {
            -0.5
        };
        for (offset, gray) in if p.dark {
            [(32., 62), (33., 75)]
        } else {
            [(32., 175), (33., 211)]
        } {
            ui.painter().rect_filled(
                Rect::from_center_size(
                    r.left_center() + vec2(offset, baseline),
                    vec2(1., r.height() - 14.),
                ),
                0.,
                egui::Color32::from_gray(gray),
            );
        }
        let dropdown = tool(
            ui,
            p,
            r.right_center() - vec2(12., 0.),
            ico::CARET_DOWN,
            lang.pick("Session List", "会话列表"),
            12.,
        );
        let popup = egui::Popup::menu(&dropdown)
            .anchor(pos2(span.min, r.bottom() + 4.))
            .gap(0.);
        self.address_list(popup, p, span.span(), pending);
        let ended = active.filter(|_| !editing && !current.is_some_and(Pane::live));
        let go = tool(
            ui,
            p,
            r.right_center() - vec2(36., 0.),
            if current.is_some_and(Pane::live) || editing {
                ico::CARET_RIGHT
            } else {
                ico::ARROW_CLOCKWISE
            },
            if ended.is_some() {
                lang.pick("Reconnect Session", "重新连接会话")
            } else {
                lang.pick("Open Session", "打开会话")
            },
            16.,
        );
        let field = Rect::from_min_max(r.min + vec2(36., 1.), r.max - vec2(50., 1.));
        let crumbs = current.filter(|_| !editing);
        if let Some(pane) = crumbs {
            breadcrumbs(ui, p, r, &pane.target);
        }
        let hint = if crumbs.is_some() {
            ""
        } else {
            lang.pick("Search or enter address", "搜索或输入地址")
        };
        let mut blank = String::new();
        let buffer = if editing {
            &mut self.docks.address
        } else {
            &mut blank
        };
        let edit = ui.place(
            field,
            egui::TextEdit::singleline(buffer)
                .id(id)
                .desired_width((field.width() - 6.).max(1.))
                .margin(if p.dark {
                    egui::Margin::symmetric(2, 4)
                } else if current.is_some() {
                    egui::Margin {
                        left: 3,
                        right: 4,
                        top: 5,
                        bottom: 3,
                    }
                } else {
                    egui::Margin {
                        left: 5,
                        right: 2,
                        top: 6,
                        bottom: 2,
                    }
                })
                .frame(false)
                .char_limit(512)
                .hint_text(RichText::new(hint).color(p.line)),
        );
        if !editing && edit.gained_focus() {
            self.docks.address = blank;
        }
        if editing && (ui.input(|i| i.key_pressed(Key::Enter)) || go.is_pointer_button_down_on()) {
            self.submit_address(ui.ctx(), pending);
            edit.surrender_focus();
        } else if go.clicked()
            && let Some(id) = ended
        {
            *pending = Some(Command::Reconnect(id));
        } else if go.clicked() && !editing {
            self.docks.address.clear();
            edit.request_focus();
        }
    }

    fn submit_address(&mut self, ctx: &Context, pending: &mut Option<Command>) {
        let query = self.docks.address.trim();
        if query.is_empty() {
            return;
        }
        if !query.contains('@')
            && let Some((index, server)) = self
                .cfg
                .servers
                .iter()
                .enumerate()
                .find(|(_, s)| s.label().eq_ignore_ascii_case(query))
        {
            *pending = Some(Command::Saved(index, server.protocol));
        } else if let Some(shell) = Shell::installed().find(|v| v.label() == query) {
            *pending = Some(Command::NewShell(shell));
        } else {
            let (user, host) = query.split_once('@').unwrap_or(("", query));
            let (user, host) = (user.to_owned(), host.to_owned());
            self.run(ctx, Command::Connect);
            if let Some(Dialog::Server { draft: server, .. }) = &mut self.dialog {
                server.user = user;
                server.host = host;
            }
        }
    }
}
