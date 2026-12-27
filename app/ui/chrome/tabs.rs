use super::*;
use alacritty_terminal::grid::Dimensions;
use egui::{ScrollArea, Sense, Stroke, StrokeKind};

#[derive(Clone, Copy)]
struct View {
    group: Group,
    id: Option<u64>,
    ordinal: usize,
}

impl TerminalApp {
    pub(super) fn session_items(&self, ui: &mut Ui, pending: &mut Option<Command>) {
        menu_items(
            ui,
            pending,
            &[
                ("新建会话…    ⌘N", Command::Connect),
                ("默认终端    ⌘T", Command::New),
                ("在文件夹中打开…", Command::Folder),
            ],
        );
        ui.separator();
        for shell in Shell::installed() {
            menu_items(ui, pending, &[(&shell.label(), Command::NewShell(shell))]);
        }
        if !self.cfg.servers.is_empty() {
            ui.separator();
        }
        for (i, server) in self.cfg.servers.iter().enumerate() {
            menu_items(
                ui,
                pending,
                &[(server.label(), Command::Saved(i, server.protocol))],
            );
        }
    }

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
            let bar = top(&mut rect, if p.dark { 27. } else { 30. });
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
        let footer_height = if p.dark { 23. } else { 29. };
        if !self.docks.layout.toolbar
            || rect.height()
                < toolbar_height + footer_height + screen::row_height(self.cfg.font_size)
            || rect.width() < 210.
        {
            return;
        }
        let toolbar = top(rect, toolbar_height);
        self.toolbar(ui, p, toolbar, id, pending);
        if let Some(id) = id {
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
                let label = super::super::resources::LABEL;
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
                button.center(),
                Align2::CENTER_CENTER,
                "Sysmon",
                12.,
                p.text,
            );
            egui::Popup::menu(&info).show(|ui| {
                let pane = &self.desk.panes[&id];
                ui.label(pane.target.name());
                if let Ok(s) = &pane.session {
                    ui.label(format!(
                        "{} × {}    UTF-8",
                        s.size.num_cols, s.size.num_lines
                    ));
                    ui.label(format!("回滚历史  {} 行", s.grid.lock().history_size()));
                }
                self.transfer_items(ui, pending);
            });
        }
    }

    fn tabs(&self, ui: &mut Ui, p: Palette, bar: Rect, view: View, pending: &mut Option<Command>) {
        let group = view.group;
        let dock = group == Group::Shell;
        let split = !dock
            && self
                .desk
                .current(group)
                .is_some_and(|t| matches!(t.root, Node::Split { .. }));
        let mut tabs_rect = bar.with_max_x(bar.right() - if dock { 42. } else { 63. });
        let side = |offset| bar.right_center() - vec2(offset, 0.);
        let list = tool(ui, p, side(10.), ico::LIST, "标签页列表", 11.);
        egui::Popup::menu(&list).show(|ui| {
            for tab in self.desk.tabs.iter().filter(|t| t.group == group) {
                let ids = tab.root.ids();
                for (i, &id) in ids.iter().enumerate() {
                    let mut name = tab.title(&self.desk.panes[&id]);
                    if ids.len() > 1 {
                        name.push_str(&format!(" · 窗格 {}", i + 1));
                    }
                    menu_items(ui, pending, &[(&name, Command::Focus(id))]);
                }
            }
            ui.separator();
            if dock {
                menu_items(ui, pending, &[("添加 Shell", Command::DockShell)])
            } else {
                self.session_items(ui, pending)
            }
        });
        if tool(ui, p, side(29.), ico::PLUS, "添加标签", 12.).clicked() {
            *pending = Some(if dock {
                Command::DockShell
            } else {
                Command::New
            });
        }
        if !dock {
            let letter = ((view.ordinal % 26) as u8 + b'A') as char;
            let a = tool(
                ui,
                p,
                side(51.),
                &letter.to_string(),
                &format!("分组 {letter}"),
                12.,
            );
            egui::Popup::menu(&a).show(|ui| {
                if view.id.is_none() {
                    ui.disable();
                }
                menu_items(
                    ui,
                    pending,
                    &[
                        ("左右分屏    ⌘D", Command::Split(Axis::Across)),
                        ("上下分屏    ⇧⌘D", Command::Split(Axis::Down)),
                        ("下一个窗格    ⌘]", Command::NextPane),
                        ("最大化或还原窗格", Command::Maximize),
                    ],
                )
            });
        }
        if !tabs_rect.is_positive() {
            return;
        }
        if dock {
            tabs_rect.min.y += 1.;
        }
        let list = &mut sub_ui(ui, tabs_rect, "tabs");
        list.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ScrollArea::horizontal()
            .id_salt("tabs-scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(list, |ui| {
                ui.horizontal(|ui| {
                    for (n, (index, tab)) in self
                        .desk
                        .tabs
                        .iter()
                        .enumerate()
                        .filter(|(i, t)| {
                            t.group == group
                                && (view.ordinal == 0 || self.desk.index(group) == Some(*i))
                        })
                        .enumerate()
                    {
                        let selected = self.desk.index(group) == Some(index);
                        let id = if selected {
                            view.id.unwrap_or(tab.active)
                        } else {
                            tab.active
                        };
                        let pane = &self.desk.panes[&id];
                        let name = tab.title(pane);
                        let label = if n < 9 {
                            format!("{}.{}", n + 1, name)
                        } else {
                            name.clone()
                        };
                        let close_tab = !(selected && split);
                        let width = (label.chars().count() as f32 * 7.2 + 71.5).clamp(100., 196.);
                        let (r, _) =
                            ui.allocate_exact_size(vec2(width, tabs_rect.height()), Sense::hover());
                        if selected && self.reveal_tab {
                            ui.scroll_to_rect(r, None);
                        }
                        let hover = ui.rect_contains_pointer(r);
                        if !selected {
                            ui.painter().rect_filled(
                                r,
                                0.,
                                if hover { p.hover } else { p.inactive_tab },
                            );
                            rule(
                                ui,
                                p,
                                Rect::from_min_size(
                                    r.right_top() - vec2(1., 0.),
                                    vec2(1., r.height()),
                                ),
                            );
                        } else {
                            ui.painter().rect_filled(r, 0., p.tab());
                            let pos = if dock {
                                r.left_bottom() - vec2(0., 2.)
                            } else {
                                r.min
                            };
                            ui.painter().rect_filled(
                                Rect::from_min_size(pos, vec2(r.width(), 2.)),
                                0.,
                                if split && self.desk.active_id() != Some(id) {
                                    p.accent.lerp_to_gamma(p.panel, 0.5)
                                } else {
                                    p.accent
                                },
                            );
                        }
                        target_icon(ui, r.left_center() + vec2(14., 0.), &pane.target);
                        clipped(
                            ui,
                            Rect::from_min_max(r.min + vec2(27., 0.), r.max - vec2(23., 0.)),
                            &label,
                            12.,
                            if !pane.live() {
                                p.amber
                            } else if hover {
                                p.accent
                            } else {
                                p.text
                            },
                        );
                        let main = hit(ui, r.with_max_x(r.right() - 22.), &label);

                        if double_click(&main, id) {
                            *pending = Some(Command::Rename(id));
                        } else if main.clicked() {
                            *pending = Some(Command::Focus(id));
                        } else if main.middle_clicked() {
                            *pending = Some(Command::Close(id, close_tab));
                        }
                        let title = pane
                            .session
                            .as_ref()
                            .map(|s| s.title.as_str())
                            .unwrap_or_default();
                        main.on_hover_text(format!("{name}  {title}\n双击重命名，右键查看更多"))
                            .context_menu(|ui| {
                                menu_items(
                                    ui,
                                    pending,
                                    &[
                                        ("重命名…", Command::Rename(id)),
                                        ("复制会话", Command::Duplicate(id)),
                                        ("关闭标签页", Command::Close(id, close_tab)),
                                    ],
                                );
                            });
                        if (selected || hover)
                            && tool(
                                ui,
                                p,
                                r.right_center() - vec2(14., 0.),
                                ico::X,
                                if close_tab {
                                    "关闭标签页    ⇧⌘W"
                                } else {
                                    "关闭窗格    ⌘W"
                                },
                                12.,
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
        let ui = &mut sub_ui(ui, r, "toolbar");
        let at = |x| r.left_center() + vec2(x, 0.);
        for x in [6., 9.] {
            for y in [-8., -5., -2., 1., 4., 7.] {
                ui.painter()
                    .circle_filled(at(x) + vec2(0., y), 0.75, p.muted);
            }
        }

        let live = active.is_some_and(|id| self.desk.panes[&id].live());
        for (offset, hint, mark, action) in [
            (24., "新建会话    ⌘N", "+", Some(Command::Connect)),
            (
                62.,
                "断开会话",
                "×",
                active.filter(|_| live).map(Command::Disconnect),
            ),
            (
                88.,
                if live {
                    "会话已连接"
                } else {
                    "重新连接会话"
                },
                "○",
                active.filter(|_| !live).map(Command::Reconnect),
            ),
        ] {
            let button = hit(ui, Rect::from_center_size(at(offset), vec2(23., 24.)), hint);
            if button.hovered() {
                ui.painter().rect_filled(button.rect, 0., p.hover);
            }
            let icon = Rect::from_center_size(at(offset) - vec2(1., -1.), vec2(10., 13.));
            ui.painter()
                .rect_stroke(icon, 1.5, Stroke::new(1_f32, p.muted), StrokeKind::Inside);
            let corner = icon.right_top() + vec2(1., 0.);
            ui.painter().rect_filled(
                Rect::from_center_size(corner, vec2(8., 8.)),
                0.,
                if button.hovered() { p.hover } else { p.panel },
            );
            let stroke = Stroke::new(1_f32, p.muted);
            if mark == "○" {
                ui.painter().circle_stroke(corner, 2.4, stroke);
            } else {
                let arms = if mark == "+" {
                    [vec2(2.5, 0.), vec2(0., 2.5)]
                } else {
                    [vec2(2., 2.), vec2(-2., 2.)]
                };
                for arm in arms {
                    ui.painter()
                        .line_segment([corner - arm, corner + arm], stroke);
                }
            }
            if button.on_hover_text(hint).clicked() {
                *pending = action;
            }
        }
        let recent = hit(
            ui,
            Rect::from_center_size(at(43.), vec2(14., 24.)),
            "打开会话",
        );
        text(ui, at(43.), Align2::CENTER_CENTER, "▼", 9., p.muted);
        egui::Popup::menu(&recent).show(|ui| self.session_items(ui, pending));
        let more = tool(
            ui,
            p,
            r.right_center() - vec2(15., 0.),
            ico::DOTS_THREE_VERTICAL,
            "显示更多工具",
            16.,
        );
        egui::Popup::menu(&more).show(|ui| {
            ui.add_enabled_ui(active.is_some(), |ui| {
                menu_items(
                    ui,
                    pending,
                    &[
                        ("复制", Command::Copy),
                        ("粘贴", Command::Paste),
                        ("查找…", Command::Find),
                        ("左右分屏", Command::Split(Axis::Across)),
                        ("上下分屏", Command::Split(Axis::Down)),
                    ],
                );
            });
            menu_items(ui, pending, &[("切换全屏", Command::Fullscreen)]);
            ui.separator();
            if active.is_some() {
                self.transfer_items(ui, pending);
            } else {
                menu_items(ui, pending, &[("新建 SSH / SFTP 会话…", Command::Connect)]);
            }
        });
        let address = Rect::from_min_max(r.min + vec2(103., 3.), r.max - vec2(30., 5.));
        if address.width() > 88. {
            self.address_bar(ui, p, address, active, pending);
        }
    }

    fn address_bar(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        r: Rect,
        active: Option<u64>,
        pending: &mut Option<Command>,
    ) {
        let id = ui.make_persistent_id("address-bar");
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
            "会话信息",
            18.,
        );
        egui::Popup::menu(&info).show(|ui| {
            if let Some(pane) = current {
                ui.label(format!("{}   {}", pane.target.kind(), pane.target.name()));
                ui.label("xterm-256color   UTF-8");
            }
            menu_items(
                ui,
                pending,
                &[
                    ("新建会话…", Command::Connect),
                    ("偏好设置…", Command::Settings),
                ],
            );
        });
        rule(
            ui,
            p,
            Rect::from_center_size(r.left_center() + vec2(32., 0.), vec2(1., 14.)),
        );
        let dropdown = tool(
            ui,
            p,
            r.right_center() - vec2(12., 0.),
            ico::CARET_DOWN,
            "会话列表",
            12.,
        );
        egui::Popup::menu(&dropdown).show(|ui| self.session_items(ui, pending));
        let go = tool(
            ui,
            p,
            r.right_center() - vec2(36., 0.),
            if current.is_some() || editing {
                ico::CARET_RIGHT
            } else {
                ico::ARROW_CLOCKWISE
            },
            "打开会话",
            16.,
        );
        let field = Rect::from_min_max(r.min + vec2(36., 1.), r.max - vec2(50., 1.));
        let hint = if let Some(pane) = current.filter(|_| !editing) {
            let name = pane.target.name();
            match &pane.target {
                Target::Local(..) if field.width() > 195. => {
                    format!("▸  shell  ▸  shell sessions  ▸  {name}")
                }
                Target::Local(..) if field.width() > 82. => format!("«  sh  ▸  {name}"),
                Target::Local(..) => name,
                Target::Remote(protocol, ..) => {
                    format!("▸  {}  ▸  {name}", protocol.label().to_lowercase())
                }
            }
        } else {
            "搜索或输入地址".to_owned()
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
                .margin(egui::Margin::symmetric(3, 3))
                .frame(false)
                .char_limit(512)
                .hint_text(RichText::new(hint).color(if current.is_none() && p.dark {
                    theme::hex(0x444444)
                } else {
                    p.text
                })),
        );
        if !editing && edit.gained_focus() {
            self.docks.address = blank;
        }
        if editing && (ui.input(|i| i.key_pressed(Key::Enter)) || go.is_pointer_button_down_on()) {
            self.submit_address(ui.ctx(), pending);
            edit.surrender_focus();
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
            let draft = Server {
                user: user.into(),
                host: host.into(),
                ..Default::default()
            };
            self.run(ctx, Command::Connect);
            if let Some(Dialog::Server { draft: server, .. }) = &mut self.dialog {
                *server = draft;
            }
        }
    }
}
