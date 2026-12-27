use super::{widgets::*, *};
use egui::{Align2, Rect, ScrollArea, Sense, Ui, pos2, vec2};
use egui_phosphor::regular as ico;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Panel {
    Explorer,
    Files,
    Sessions,
    History,
}

impl Panel {
    pub const ALL: [Self; 4] = [Self::Explorer, Self::Files, Self::Sessions, Self::History];
    pub fn label(self, lang: crate::Language) -> &'static str {
        match self {
            Self::Explorer => lang.pick("Explorer", "资源管理器"),
            Self::Files => lang.pick("Filer", "文件管理器"),
            Self::Sessions => lang.pick("Session", "会话"),
            Self::History => lang.pick("Outline", "历史命令"),
        }
    }
    pub fn color(self) -> u32 {
        match self {
            Self::Explorer => 0xf08080,
            Self::Files => 0x5461a1,
            Self::Sessions => 0x1e90ff,
            Self::History => 0xa0d9f6,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct DockLayout {
    pub visible: [bool; 4],
    pub menu: bool,
    pub toolbar: bool,
    pub status: bool,
    pub quick: bool,
    pub bottom: bool,
    pub expanded: bool,
    pub sending: bool,
}

pub(super) struct Docks {
    pub layout: DockLayout,
    widths: [f32; 2],
    splits: [f32; 2],
    height: f32,
    pub timestamp: bool,
    pub numbers: bool,
    pub address: String,
    pub filters: [String; 4],
    shells_open: bool,
    shells: Vec<Shell>,
}

impl Default for Docks {
    fn default() -> Self {
        Self {
            layout: DockLayout {
                visible: [true; 4],
                menu: true,
                toolbar: true,
                status: true,
                quick: true,
                bottom: true,
                sending: false,
                expanded: false,
            },
            widths: [1. / 6.; 2],
            splits: [0.5; 2],
            height: 1. / 3.,
            timestamp: true,
            numbers: true,
            address: String::new(),
            filters: Default::default(),
            shells_open: false,
            shells: Shell::installed().collect(),
        }
    }
}

impl Docks {
    pub fn toggle_side(&mut self, left: bool) {
        let start = if left { 0 } else { 2 };
        let pair = &mut self.layout.visible[start..start + 2];
        pair.fill(!pair.iter().any(|v| *v));
    }

    pub fn toggle_panel(&mut self, panel: Panel) {
        self.layout.visible[panel as usize] ^= true;
    }

    pub fn show_sessions(&mut self) {
        self.layout.visible[Panel::Sessions as usize] = true;
        self.filters[Panel::Sessions as usize].clear();
    }
}

// The one-point separator has a wider drag target. Keep the ratios when resizing the window.
pub(super) fn split(
    ui: &mut Ui,
    p: Palette,
    rect: Rect,
    fraction: &mut f32,
    axis: Axis,
    limits: std::ops::RangeInclusive<f32>,
) -> (Rect, Rect) {
    let across = axis == Axis::Across;
    let extent = if across { rect.width() } else { rect.height() };
    let mut cut = (*fraction * (extent - 1.))
        .round()
        .clamp(*limits.start(), *limits.end());
    let line = |n: f32| {
        if across {
            Rect::from_min_size(rect.min + vec2(n, 0.), vec2(1., rect.height()))
        } else {
            Rect::from_min_size(rect.min + vec2(0., n), vec2(rect.width(), 1.))
        }
    };
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui
        .interact(line(cut).expand(2.), id, Sense::drag())
        .on_hover_cursor(if across {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        });
    if response.dragged()
        && let Some(pt) = response.interact_pointer_pos()
    {
        let delta = pt - rect.min;
        cut = (if across { delta.x } else { delta.y })
            .round()
            .clamp(*limits.start(), *limits.end());
        *fraction = cut / (extent - 1.).max(1.);
    }
    let bar = line(cut);
    ui.painter().rect_filled(
        bar,
        0.,
        if response.hovered() || response.dragged() {
            p.accent
        } else {
            p.line
        },
    );
    if across {
        (
            Rect::from_min_max(rect.min, bar.left_bottom()),
            Rect::from_min_max(bar.right_top(), rect.max),
        )
    } else {
        (
            Rect::from_min_max(rect.min, bar.right_top()),
            Rect::from_min_max(bar.left_bottom(), rect.max),
        )
    }
}

impl TerminalApp {
    pub(super) fn work_area(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut rect: Rect,
        pending: &mut Option<Command>,
    ) {
        if self.docks.layout.bottom {
            let lower = if self.docks.layout.expanded {
                rect
            } else {
                let mut ratio = 1. - self.docks.height;
                let minimum = (screen::row_height(self.cfg.font_size) + 57.).max(99.);
                let (upper, lower) = split(
                    ui,
                    p,
                    rect,
                    &mut ratio,
                    Axis::Down,
                    140. ..=(rect.height() - minimum).max(140.),
                );
                self.docks.height = 1. - ratio;
                rect = upper;
                lower
            };
            self.tool_pane(ui, p, lower, pending);
            if self.docks.layout.expanded {
                return;
            }
        }
        let width = rect.width();
        let min = 151_f32.min((width - 240.).max(0.) / 2.);
        let max = (width - 260. - min).max(min);
        for (side, panels) in [
            [Panel::Explorer, Panel::Files],
            [Panel::Sessions, Panel::History],
        ]
        .into_iter()
        .enumerate()
        {
            let [upper, lower] = panels.map(|v| self.docks.layout.visible[v as usize]);
            if !upper && !lower {
                continue;
            }
            let remaining = if side == 0 {
                max
            } else {
                (rect.width() - 260.).max(min)
            };
            let range = if side == 0 {
                min..=remaining
            } else {
                (rect.width() - remaining)..=(rect.width() - min)
            };
            let desired = width * self.docks.widths[side];
            let initial = if side == 0 {
                desired
            } else {
                rect.width() - desired - 1.
            } / (rect.width() - 1.).max(1.);
            let mut ratio = initial;
            let (a, b) = split(ui, p, rect, &mut ratio, Axis::Across, range);
            if ratio != initial {
                self.docks.widths[side] = if side == 0 { a.width() } else { b.width() } / width;
            }
            let column = if side == 0 {
                rect = b;
                a
            } else {
                rect = a;
                b
            };
            match (upper, lower) {
                (true, true) => {
                    let (a, b) = split(
                        ui,
                        p,
                        column,
                        &mut self.docks.splits[side],
                        Axis::Down,
                        60. ..=(column.height() - 60.).max(60.),
                    );
                    self.panel(ui, p, a, panels[0], pending);
                    self.panel(ui, p, b, panels[1], pending);
                }
                _ => self.panel(ui, p, column, panels[usize::from(lower)], pending),
            }
        }
        self.group(ui, p, rect, Group::Main, pending);
    }

    fn tool_pane(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut rect: Rect,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let bar = top(&mut rect, if p.dark { 24. } else { 26. });
        let y = bar.center().y;
        let sender_width = if lang == crate::Language::English {
            93.
        } else {
            72.
        };
        for (sender, offset, w, label, color, cmd) in [
            (
                true,
                0.,
                sender_width,
                lang.pick("Sender", "发送"),
                0x9370db,
                Command::ShowSender,
            ),
            (
                false,
                sender_width,
                84.,
                "Shell",
                0xff1493,
                Command::ShowShell,
            ),
        ] {
            let area = Rect::from_min_size(bar.min + vec2(offset, 0.), vec2(w, bar.height()));
            let response = hit(ui, area, label);
            ui.painter().rect_filled(
                area,
                0.,
                if sender != self.docks.layout.sending || response.hovered() {
                    p.inactive_tab
                } else {
                    p.tab()
                },
            );
            marker(ui, area.left_center() + vec2(14.5, -0.5), color);
            text(
                ui,
                area.left_center() + vec2(27., 0.),
                Align2::LEFT_CENTER,
                label,
                12.,
                p.text,
            );
            if response.clicked() {
                *pending = Some(cmd);
            }
        }
        let glyph = if self.docks.layout.expanded {
            ico::CARET_DOWN
        } else {
            ico::CARET_UP
        };
        if tool(
            ui,
            p,
            pos2(bar.right() - 48., y),
            glyph,
            lang.pick("Expand or Restore Bottom Panel", "展开或还原底部窗格"),
            11.,
        )
        .clicked()
        {
            self.docks.layout.expanded ^= true;
            if self.docks.layout.expanded && !self.docks.layout.sending {
                self.desk.focused = Group::Shell;
            }
        }
        let config = tool(
            ui,
            p,
            pos2(bar.right() - 29., y),
            ico::GEAR_SIX,
            lang.pick("Config", "配置"),
            12.,
        );
        egui::Popup::menu(&config).show(|ui| self.layout_menu(ui, pending));
        if tool(
            ui,
            p,
            pos2(bar.right() - 10., y),
            ico::X,
            lang.pick("Close Bottom Panel    ⇧⌘B", "关闭底部窗格    ⇧⌘B"),
            10.,
        )
        .clicked()
        {
            *pending = Some(Command::DismissTool);
        }
        if self.docks.layout.sending {
            self.sender_pane(ui, p, rect);
        } else {
            self.group(ui, p, rect, Group::Shell, pending);
        }
    }

    fn panel(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut rect: Rect,
        panel: Panel,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let ui = &mut sub_ui(ui, rect, panel as usize);
        let bar = top(&mut rect, if p.dark { 24. } else { 26. });
        let title_width = match panel {
            Panel::Explorer | Panel::Files => 106.,
            Panel::Sessions => 71.,
            Panel::History => 94.,
        };
        ui.painter().rect_filled(
            Rect::from_min_size(bar.min, vec2(title_width, bar.height())),
            0.,
            p.tab(),
        );
        marker(ui, bar.left_center() + vec2(14.5, -0.5), panel.color());
        text(
            ui,
            bar.left_center() + vec2(27., 0.),
            Align2::LEFT_CENTER,
            panel.label(lang),
            12.,
            p.text,
        );
        let config = tool(
            ui,
            p,
            bar.right_center() - vec2(29., 0.),
            ico::GEAR_SIX,
            lang.pick("Config", "配置"),
            12.,
        );
        egui::Popup::menu(&config).show(|ui| {
            if panel == Panel::Sessions {
                menu_items(
                    ui,
                    pending,
                    &[
                        (lang.pick("New Session...", "新建会话…"), Command::Connect),
                        (lang.pick("New Local Shell", "新建本地终端"), Command::New),
                    ],
                );
                ui.separator();
            }
            self.layout_menu(ui, pending)
        });
        if tool(
            ui,
            p,
            bar.right_center() - vec2(10., 0.),
            ico::X,
            lang.pick("Close Pane", "关闭窗格"),
            10.,
        )
        .clicked()
        {
            *pending = Some(Command::TogglePanel(panel));
        }
        if panel == Panel::Files {
            self.file_pane(ui, p, rect, pending);
            return;
        }
        let mut filter = top(&mut rect, if p.dark { 31. } else { 37. }).shrink2(vec2(4., 3.));
        if panel == Panel::Explorer {
            filter.max.y -= 3.;
            filter = filter.expand2(vec2(2., 0.));
        } else {
            filter.min.y += 2.;
            filter.max.y -= 1.;
        }
        if panel == Panel::History {
            filter.max.x -= 26.;
            let more = tool(
                ui,
                p,
                filter.right_center() + vec2(14., 0.),
                ico::DOTS_THREE_VERTICAL,
                lang.pick("More", "更多"),
                14.,
            );
            egui::Popup::menu(&more).show(|ui| {
                if let Some(tab) = self.desk.current(Group::Main) {
                    let id = tab.active;
                    let mut action = None;
                    menu_items(
                        ui,
                        &mut action,
                        &[
                            (lang.pick("Find...", "查找…"), Command::Find),
                            (
                                lang.pick("Clear Scrollback", "清除回滚历史"),
                                Command::Clear,
                            ),
                        ],
                    );
                    if let Some(command) = action {
                        self.run(ui.ctx(), Command::Focus(id));
                        *pending = Some(command);
                    }
                } else {
                    menu_items(
                        ui,
                        pending,
                        &[(lang.pick("New Session...", "新建会话…"), Command::Connect)],
                    );
                }
            });
        }
        filter_edit(
            ui,
            p,
            filter,
            &mut self.docks.filters[panel as usize],
            lang.pick("Filter", "筛选"),
        );
        let filter = self.docks.filters[panel as usize].trim().to_lowercase();
        let body = &mut sub_ui(ui, rect, "list");
        body.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let main = self
            .desk
            .current(Group::Main)
            .map(|t| &self.desk.panes[&t.active]);
        if panel == Panel::Sessions || (panel == Panel::History && main.is_some()) {
            body.painter().rect_filled(rect, 0., p.canvas);
        }
        let empty = match panel {
            Panel::Explorer if main.is_none() => {
                Some(lang.pick("No session opened", "没有打开会话"))
            }
            Panel::History if main.is_none_or(|pane| pane.session.is_err()) => {
                Some(lang.pick("No outline available", "没有可用的历史命令"))
            }
            _ => None,
        };
        if let Some(label) = empty {
            text(
                body,
                rect.center() - vec2(0., if panel == Panel::Explorer { 2. } else { 0. }),
                Align2::CENTER_CENTER,
                label,
                12.,
                p.text,
            );
            return;
        }
        body.spacing_mut().scroll = egui::style::ScrollStyle {
            bar_width: 8.,
            ..egui::style::ScrollStyle::solid()
        };
        if p.dark {
            body.visuals_mut().widgets.inactive.bg_fill = theme::hex(0x454545);
            body.visuals_mut().widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
        }
        ScrollArea::vertical()
            .stick_to_bottom(panel == Panel::History)
            .auto_shrink([false, false])
            .show(body, |ui| match panel {
                Panel::Explorer => self.explorer(ui, p, &filter, pending),
                Panel::Sessions => self.sessions(ui, p, &filter, pending),
                Panel::History => self.history(ui, p, &filter),
                Panel::Files => unreachable!(),
            });
    }

    fn explorer(&self, ui: &mut Ui, p: Palette, filter: &str, pending: &mut Option<Command>) {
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

    fn sessions(&mut self, ui: &mut Ui, p: Palette, filter: &str, pending: &mut Option<Command>) {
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
                response.on_hover_text(hint).context_menu(|ui| {
                    let protocols = [
                        (
                            lang.pick("Open SSH", "打开 SSH"),
                            Command::Saved(index, Protocol::Ssh),
                        ),
                        (
                            lang.pick("Open SFTP", "打开 SFTP"),
                            Command::Saved(index, Protocol::Sftp),
                        ),
                    ];
                    menu_items(
                        ui,
                        pending,
                        if server.options.sftp {
                            &protocols
                        } else {
                            &protocols[..1]
                        },
                    );
                    menu_items(
                        ui,
                        pending,
                        &[
                            (
                                lang.pick("Edit Session...", "编辑连接…"),
                                Command::Edit(index),
                            ),
                            (
                                lang.pick("Delete Session...", "删除连接…"),
                                Command::Delete(index),
                            ),
                        ],
                    )
                });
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

    fn history(&self, ui: &mut Ui, p: Palette, filter: &str) {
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

pub(super) fn filter_edit(
    ui: &mut Ui,
    p: Palette,
    rect: Rect,
    value: &mut String,
    hint: &str,
) -> egui::Response {
    let hint = egui::RichText::new(hint).color(if p.dark { theme::hex(0x444444) } else { p.text });
    let response = ui.place(
        rect,
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .frame(false)
            .desired_width(rect.width())
            .margin(egui::Margin::symmetric(4, 3))
            .char_limit(1024),
    );
    let color = if response.has_focus() {
        p.accent
    } else {
        p.line
    };
    ui.painter().rect_filled(
        Rect::from_min_size(rect.left_bottom() - vec2(0., 1.), vec2(rect.width(), 1.)),
        0.,
        color,
    );
    response
}
