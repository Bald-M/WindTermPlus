use super::*;
use alacritty_terminal::grid::Dimensions;
use egui::{ScrollArea, Sense, Stroke, StrokeKind};

#[derive(Clone, Copy)]
struct View {
    group: Group,
    id: Option<u64>,
    ordinal: usize,
}

fn selected_tab(ui: &Ui, p: Palette, r: Rect, dock: bool, dimmed: bool) {
    let fill = if !dock && !p.dark {
        r.with_max_y(r.bottom() - 1.)
    } else {
        r
    };
    ui.painter().rect_filled(fill, 0., p.tab());
    let mut accent = if p.dark {
        p.accent
    } else {
        theme::hex(0x1e90ff)
    };
    if dimmed {
        accent = accent.lerp_to_gamma(p.panel, 0.5);
    }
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

#[test]
fn tab_names_are_shortened_where_preferences_say() {
    use crate::Elide::*;
    for (mode, expected) in [
        (None, "1.production-server"),
        (Left, "…n-server"),
        (Middle, "1.pr…rver"),
        (Right, "1.produc…"),
    ] {
        assert_eq!(elide("1.production-server", 9, mode), expected, "{mode:?}");
    }
    assert_eq!(elide("会话名称", 6, Middle), "会…称");
    assert_eq!(elide("short", 5, Middle), "short");
}

/// The tab under the pointer, and since when it waits to be activated.
#[derive(Clone)]
struct Hover {
    pane: u64,
    since: Option<f64>,
}

impl Hover {
    fn new(pane: u64, now: f64, moved: bool) -> Self {
        let since = moved.then_some(now);
        Self { pane, since }
    }
}

impl TerminalApp {
    pub(super) fn session_items(&self, ui: &mut Ui, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        menu_items(
            ui,
            pending,
            &[
                (
                    lang.pick("New Session...    ⌘N", "新建会话…    ⌘N"),
                    Command::Connect,
                ),
                (
                    lang.pick("Default Shell    ⌘T", "默认终端    ⌘T"),
                    Command::New,
                ),
                (
                    lang.pick("Open in Folder...", "在文件夹中打开…"),
                    Command::Folder,
                ),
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
            29.
        };
        if !self.docks.layout.toolbar
            || rect.height()
                < toolbar_height
                    + footer_height
                    + screen::row_height(self.cfg.font_size, self.cfg.interface.line_spacing)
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
                    ui.label(crate::language::local_format!(
                        lang,
                        "Scrollback: {} lines",
                        "回滚历史  {} 行",
                        s.grid.lock().history_size()
                    ));
                }
                self.transfer_items(ui, pending);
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
        egui::Popup::menu(&list).show(|ui| {
            for tab in self.desk.tabs.iter().filter(|t| t.group == group) {
                let ids = tab.root.ids();
                for (i, &id) in ids.iter().enumerate() {
                    let mut name = tab.title(&self.desk.panes[&id]);
                    if ids.len() > 1 {
                        name.push_str(&crate::language::local_format!(
                            lang,
                            " · Pane {}",
                            " · 窗格 {}",
                            i + 1
                        ));
                    }
                    menu_items(ui, pending, &[(&name, Command::Focus(id))]);
                }
            }
            ui.separator();
            if dock {
                menu_items(
                    ui,
                    pending,
                    &[(lang.pick("Add Shell", "添加 Shell"), Command::DockShell)],
                )
            } else {
                self.session_items(ui, pending)
            }
        });
        if tool(
            ui,
            p,
            side(29.),
            ico::PLUS,
            lang.pick("Add Tab", "添加标签"),
            12.,
        )
        .clicked()
        {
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
                bar.right_center() - vec2(50.5, 0.5),
                &letter.to_string(),
                &crate::language::local_format!(lang, "Group {letter}", "分组 {letter}"),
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
                        (
                            lang.pick("Split Vertically    ⌘D", "左右分屏    ⌘D"),
                            Command::Split(Axis::Across),
                        ),
                        (
                            lang.pick("Split Horizontally    ⇧⌘D", "上下分屏    ⇧⌘D"),
                            Command::Split(Axis::Down),
                        ),
                        (
                            lang.pick("Next Pane    ⌘]", "下一个窗格    ⌘]"),
                            Command::NextPane,
                        ),
                        (
                            lang.pick("Maximize or Restore Pane", "最大化或还原窗格"),
                            Command::Maximize,
                        ),
                    ],
                )
            });
        }
        if !tabs_rect.is_positive() {
            return;
        }
        if dock {
            tabs_rect.max.y -= 1.;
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
                        let width = (label.chars().count() as f32 * theme::UI_ADVANCE + 72.)
                            .round()
                            .clamp(100., 196.)
                            - if p.dark { 0. } else { 1. };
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
                            selected_tab(
                                ui,
                                p,
                                r,
                                dock,
                                split && self.desk.active_id() != Some(id),
                            );
                        }
                        let label_y = if dock { 0. } else { -0.5 };
                        let at = r.left_center() + vec2(14., label_y - 1.);
                        if dock
                            && matches!(pane.target, Target::Local(..))
                            && pane.target.terminal_options().icon.is_none()
                        {
                            icons::draw(ui, at, icons::Symbol::ShellCommand, theme::hex(0xb22222));
                        } else {
                            target_icon(ui, at, &pane.target);
                        }
                        let columns = ((r.width() - 50.) / theme::UI_ADVANCE) as usize;
                        let area = Rect::from_min_max(r.min + vec2(27., 0.), r.max - vec2(23., 0.))
                            .translate(vec2(0., label_y));
                        let ink = if !pane.live() {
                            p.amber
                        } else if hover {
                            p.accent
                        } else {
                            p.text
                        };
                        let mode = self.cfg.interface.elide;
                        if mode == crate::Elide::None {
                            ui.painter_at(area).text(
                                area.left_center(),
                                egui::Align2::LEFT_CENTER,
                                &label,
                                egui::FontId::proportional(12.),
                                ink,
                            );
                        } else {
                            clipped(ui, area, &elide(&label, columns, mode), 12., ink);
                        }
                        let main = hit(ui, r.with_max_x(r.right() - 22.), &label);

                        let tab_action = |action| match action {
                            crate::TabAction::Rename => Some(Command::Rename(id)),
                            crate::TabAction::Close => Some(Command::Close(id, close_tab)),
                            crate::TabAction::Duplicate => Some(Command::Duplicate(id)),
                            crate::TabAction::None => None,
                        };
                        if double_click(&main, id) {
                            *pending = tab_action(self.cfg.interface.double_click);
                        } else if main.clicked() {
                            *pending = Some(Command::Focus(id));
                        } else if main.middle_clicked() {
                            *pending = tab_action(self.cfg.interface.middle_click);
                        } else if main.secondary_clicked() {
                            *pending = tab_action(self.cfg.interface.right_click);
                        } else if self.hover_opens(ui, &main, id, selected) {
                            *pending = Some(Command::Focus(id));
                        }
                        let title = pane
                            .session
                            .as_ref()
                            .map(|s| s.title.as_str())
                            .unwrap_or_default();
                        let menu_opens = self.cfg.interface.right_click == crate::TabAction::None;
                        let main = main.on_hover_text(if menu_opens {
                            crate::language::local_format!(
                                lang,
                                "{name}  {title}\nRight-click for more options.",
                                "{name}  {title}\n右键查看更多"
                            )
                        } else {
                            format!("{name}  {title}")
                        });
                        let menu = |ui: &mut Ui| {
                            menu_items(
                                ui,
                                pending,
                                &[
                                    (lang.pick("Rename...", "重命名…"), Command::Rename(id)),
                                    (
                                        lang.pick("Duplicate Session", "复制会话"),
                                        Command::Duplicate(id),
                                    ),
                                    (
                                        lang.pick("Close Tab", "关闭标签页"),
                                        Command::Close(id, close_tab),
                                    ),
                                ],
                            );
                        };
                        if menu_opens {
                            main.context_menu(menu);
                        }
                        if (selected || hover)
                            && tool(
                                ui,
                                p,
                                r.right_center()
                                    + vec2(
                                        if p.dark { -15. } else { -14. },
                                        if dock { 0.5 } else { 0. },
                                    ),
                                ico::X,
                                if close_tab {
                                    lang.pick("Close Tab    ⇧⌘W", "关闭标签页    ⇧⌘W")
                                } else {
                                    lang.pick("Close Pane    ⌘W", "关闭窗格    ⌘W")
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

    /// A pointer that moved onto a tab and rests there activates it once, but not
    /// while something else is open. A tab that comes under a still pointer, or that
    /// was left by the keyboard, stays as it is until the pointer returns.
    fn hover_opens(&self, ui: &Ui, tab: &egui::Response, pane: u64, selected: bool) -> bool {
        let delay = self.cfg.interface.hover_tab;
        let id = egui::Id::new("tab-hover");
        let ctx = ui.ctx();
        if delay <= 0. || !tab.hovered() || self.dialog.is_some() || egui::Popup::is_any_open(ctx) {
            ctx.data_mut(|d| {
                if d.get_temp::<Hover>(id).is_some_and(|h| h.pane == pane) {
                    d.remove::<Hover>(id);
                }
            });
            return false;
        }
        let (now, moved) = ui.input(|i| {
            let moves = |e: &egui::Event| matches!(e, egui::Event::PointerMoved(_));
            (i.time, i.events.iter().any(moves))
        });
        let left = ctx.data_mut(|d| {
            let hover = d.get_temp_mut_or_insert_with(id, || Hover::new(pane, now, moved));
            if hover.pane != pane {
                *hover = Hover::new(pane, now, moved);
            }
            if selected {
                hover.since = None;
            }
            let left = hover.since.map(|since| f64::from(delay) - (now - since))?;
            if left <= 0. {
                hover.since = None;
            }
            Some(left)
        });
        if let Some(left) = left.filter(|left| *left > 0.) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(0.1)));
        }
        left.is_some_and(|left| left <= 0.)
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
        egui::Popup::menu(&recent).show(|ui| self.session_items(ui, pending));
        let more = tool(
            ui,
            p,
            r.right_center() - vec2(15., 0.),
            ico::DOTS_THREE_VERTICAL,
            lang.pick("More Tools", "显示更多工具"),
            16.,
        );
        egui::Popup::menu(&more).show(|ui| {
            ui.add_enabled_ui(active.is_some(), |ui| {
                menu_items(
                    ui,
                    pending,
                    &[
                        (lang.pick("Copy", "复制"), Command::Copy),
                        (lang.pick("Paste", "粘贴"), Command::Paste),
                        (lang.pick("Find...", "查找…"), Command::Find),
                        (
                            lang.pick("Split Vertically", "左右分屏"),
                            Command::Split(Axis::Across),
                        ),
                        (
                            lang.pick("Split Horizontally", "上下分屏"),
                            Command::Split(Axis::Down),
                        ),
                    ],
                );
            });
            menu_items(
                ui,
                pending,
                &[(
                    lang.pick("Toggle Full Screen", "切换全屏"),
                    Command::Fullscreen,
                )],
            );
            ui.separator();
            if active.is_some() {
                self.transfer_items(ui, pending);
            } else {
                menu_items(
                    ui,
                    pending,
                    &[(
                        lang.pick("New SSH / SFTP Session...", "新建 SSH / SFTP 会话…"),
                        Command::Connect,
                    )],
                );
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
        let lang = self.cfg.language;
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
            lang.pick("Session Information", "会话信息"),
            18.,
        );
        egui::Popup::menu(&info).show(|ui| {
            if let Some(pane) = current {
                ui.label(format!(
                    "{}   {}",
                    pane.target.kind(lang),
                    pane.target.name()
                ));
                ui.label("xterm-256color   UTF-8");
            }
            menu_items(
                ui,
                pending,
                &[
                    (lang.pick("New Session...", "新建会话…"), Command::Connect),
                    (lang.pick("Preferences...", "偏好设置…"), Command::Settings),
                ],
            );
        });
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
            lang.pick("Open Session", "打开会话"),
            16.,
        );
        let field = Rect::from_min_max(r.min + vec2(36., 1.), r.max - vec2(50., 1.));
        let hint = lang.pick("Search or enter address", "搜索或输入地址");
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
