use super::{popup, widgets::*, *};
use egui::{Align2, Rect, ScrollArea, Sense, Ui, pos2, vec2};
use egui_phosphor::regular as ico;

mod panels;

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
    pub(super) widths: [f32; 2],
    splits: [f32; 2],
    height: f32,
    pub timestamp: bool,
    pub numbers: bool,
    pub address: String,
    pub filters: [String; 4],
    /// Move the focus to the session filter in the next frame.
    pub focus_filter: bool,
    shells_open: bool,
    pub shells: Vec<Shell>,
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
            focus_filter: false,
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
        self.layout.expanded = false;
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

pub(super) fn open_monitor(desk: &mut Workspace) -> Option<&mut crate::monitor::Monitor> {
    let id = desk.current(Group::Main)?.active;
    let pane = desk.panes.get_mut(&id)?;
    if !pane.live() {
        return None;
    }
    pane.session
        .as_mut()
        .ok()?
        .monitor
        .as_deref_mut()
        .filter(|m| m.open)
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
                rule(ui, p, top(&mut rect, 1.));
                rect
            } else {
                let mut ratio = 1. - self.docks.height;
                let minimum =
                    (screen::row_height(self.cfg.font_size, self.cfg.interface.line_spacing) + 57.)
                        .max(99.);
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
        let half = (width - 240.).max(0.) / 2.;
        let min = 151_f32.min(half);
        let max = (width - 260. - min).max(min);
        for (side, panels) in [
            [Panel::Explorer, Panel::Files],
            [Panel::Sessions, Panel::History],
        ]
        .into_iter()
        .enumerate()
        {
            let [upper, lower] = panels.map(|v| self.docks.layout.visible[v as usize]);
            let resources = if side == 0 {
                open_monitor(&mut self.desk)
            } else {
                None
            };
            if resources.as_ref().is_some_and(|m| m.hidden)
                || (resources.is_none() && !upper && !lower)
            {
                continue;
            }
            let remaining = if side == 0 {
                max
            } else {
                (rect.width() - 260.).max(min)
            };
            let range = if side == 0 {
                let least = if lower { self.files.least } else { 0. };
                let least = least.min(half).max(min);
                least..=remaining.max(least)
            } else {
                let least = rect.width() - remaining;
                least..=(rect.width() - min - 1.).max(least)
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
            if let Some(monitor) = resources {
                super::resources::show(ui, p, column, monitor);
                continue;
            }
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
        let divider = (!p.dark).then(|| top(&mut rect, 1.));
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
            let inactive = sender != self.docks.layout.sending || response.hovered();
            let fill = match (inactive, p.dark) {
                (true, false) => theme::hex(0xdcdcdc),
                (true, true) => p.inactive_tab,
                _ => p.tab(),
            };
            ui.painter().rect_filled(area, 0., fill);
            if let Some(divider) = divider {
                if inactive {
                    rule(ui, p, area.with_min_x(area.right() - 1.));
                }
                if sender != self.docks.layout.sending {
                    rule(
                        ui,
                        p,
                        divider.with_min_x(area.left()).with_max_x(area.right()),
                    );
                }
            }
            let label_y = if p.dark { 0. } else { 0.5 };
            marker(
                ui,
                area.left_center() + vec2(14.5, if p.dark { -0.5 } else { 0.5 }),
                color,
            );
            text(
                ui,
                area.left_center() + vec2(27., label_y),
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
            icons::Symbol::Restore
        } else {
            icons::Symbol::Expand
        };
        if symbol_tool(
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
        let own = [Command::ToggleTool(true), Command::ToggleTool(false)];
        if let Some(command) = popup::show(popup::below(&config, (0.5, 1.5)), p, || {
            self.dock_rows(&own)
        }) {
            *pending = Some(command);
        }
        if tool(
            ui,
            p,
            pos2(bar.right() - 10., y),
            ico::X,
            &self.cfg.hint(
                Command::ToggleBottom,
                lang.pick("Close Bottom Panel", "关闭底部窗格"),
            ),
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
        let title = panel.label(lang);
        let title_width = if title.is_ascii() {
            48. + (title.len() as f32 * theme::UI_ADVANCE).ceil()
        } else {
            48. + (title.chars().count() as f32 * 11.5).round()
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
            title,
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
        let own = [Command::TogglePanel(panel)];
        if let Some(command) = popup::show(popup::below(&config, (0.5, 1.5)), p, || {
            self.dock_rows(&own)
        }) {
            *pending = Some(command);
        }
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
                filter.right_center() + vec2(15., 1.),
                ico::DOTS_THREE_VERTICAL,
                lang.pick("More", "更多"),
                14.,
            );
            // There is no preview of a command's output yet.
            let rows = || {
                let label = lang.pick("Enable &Symbol Preview", "启用符号预览");
                vec![popup::item::<Command>(label, "", None).check(false).into()]
            };
            popup::show(popup::below(&more, (-1., -0.5)), p, rows);
        }
        if panel == Panel::Sessions && std::mem::take(&mut self.docks.focus_filter) {
            let id = ui.next_auto_id();
            ui.memory_mut(|m| m.request_focus(id));
        }
        filter_edit(
            ui,
            p,
            filter,
            &mut self.docks.filters[panel as usize],
            lang.pick("Filter", "筛选"),
        );
        let main = self
            .desk
            .current(Group::Main)
            .map(|t| &self.desk.panes[&t.active]);
        if panel == Panel::Explorer && main.is_some() {
            // The explorer list begins just below its shorter filter.
            rect.min.y = (filter.bottom() + 1.).min(rect.bottom());
        }
        let filter = self.docks.filters[panel as usize].trim().to_lowercase();
        let body = &mut sub_ui(ui, rect, "list");
        body.spacing_mut().item_spacing = egui::Vec2::ZERO;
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
        dock_scrollbars(body, p);
        if panel == Panel::Sessions {
            let size_id = body.make_persistent_id("session-rows");
            let (count, wide) = body
                .data(|d| d.get_temp::<(usize, f32)>(size_id))
                .unwrap_or_default();
            ScrollArea::both()
                .scroll_source(widgets::NO_DRAG)
                .auto_shrink([false, false])
                .min_scrolled_height(0.)
                .min_scrolled_width(0.)
                .show_viewport(body, |ui, view| {
                    // Filtering and collapsing groups change the row count.
                    // Measure the actual list, including partial rows.
                    let y = DockScroll::rows(view.height(), count).offset(view.top());
                    let left =
                        rect.left() - DockScroll::pixels(view.width(), wide).offset(view.left());
                    let area = rect
                        .with_min_y(rect.top() - y)
                        .with_min_x(left)
                        .with_max_x(left + view.width().max(wide));
                    let rows = &mut sub_ui(ui, area, "sessions");
                    let needed = self.sessions(rows, p, &filter, pending);
                    let n = (rows.min_size().y / ROW_HEIGHT).round() as usize;
                    if (n, needed) != (count, wide) {
                        ui.data_mut(|d| d.insert_temp(size_id, (n, needed)));
                        ui.ctx().request_repaint();
                    }
                    ui.set_height(DockScroll::rows(view.height(), n).extent);
                    if needed > view.width() {
                        ui.set_width(DockScroll::pixels(view.width(), needed).extent);
                    }
                });
            return;
        }
        ScrollArea::vertical()
            .scroll_source(widgets::NO_DRAG)
            .stick_to_bottom(panel == Panel::History)
            .auto_shrink([false, false])
            .show(body, |ui| match panel {
                Panel::Explorer => self.explorer(ui, p, &filter, pending),
                Panel::History => self.history(ui, p, &filter),
                Panel::Sessions | Panel::Files => unreachable!(),
            });
    }
}

pub(super) fn filter_edit(
    ui: &mut Ui,
    p: Palette,
    rect: Rect,
    value: &mut String,
    hint: &str,
) -> egui::Response {
    let hint = egui::RichText::new(hint).color(p.line);
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let length = value.chars().count();
    let edit = egui::TextEdit::singleline(value)
        .font(egui::FontId::monospace(12.))
        .hint_text(hint)
        .char_limit(1024);
    let top = rect.top() + if p.dark { 3. } else { 6. };
    let area = line_edit::row(ui, rect.shrink(4.).x_range(), top);
    let response = line_edit::show(ui, area, p.panel, id, length, edit);
    let color = if response.has_focus() {
        p.focus()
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
