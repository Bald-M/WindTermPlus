//! Popup menus size themselves to their labels and any shortcut column.
use super::{theme::Palette, widgets::*, *};
use egui::{
    Align2, EventFilter, Frame, Modifiers, Popup, Response, Sense, Stroke, Ui,
    containers::menu::{MenuState, SubMenu},
    vec2,
};

pub(super) const ROW: f32 = 28.;

pub(super) const COLORS: [u32; 7] = [
    0xe00000, 0xdb9100, 0xd4d900, 0x007800, 0x3655bf, 0x00d0cf, 0x770070,
];

pub(super) enum Row<T> {
    Item(Item<T>),
    Rule,
    Title(String),
    Colors(fn(usize) -> T),
}

/// `&` in the label marks the mnemonic. An item without a command or a
/// submenu is disabled.
pub(super) struct Item<T> {
    label: String,
    keys: String,
    /// The original's shortcut where this app has no equivalent. It only
    /// keeps the column as wide as in the original.
    room: &'static str,
    checked: Option<bool>,
    icon: bool,
    arrow: bool,
    drop: f32,
    command: Option<T>,
    submenu: Vec<Row<T>>,
}

pub(super) fn item<T>(
    label: impl Into<String>,
    keys: impl Into<String>,
    command: impl Into<Option<T>>,
) -> Item<T> {
    Item {
        label: label.into(),
        keys: keys.into(),
        room: "",
        checked: None,
        icon: false,
        arrow: false,
        drop: 0.,
        command: command.into(),
        submenu: Vec::new(),
    }
}

pub(super) fn submenu<T>(label: impl Into<String>, rows: Vec<Row<T>>) -> Item<T> {
    Item {
        submenu: rows,
        arrow: true,
        ..item(label, "", None)
    }
}

impl<T> Item<T> {
    pub fn check(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// The original draws a mark on the selected choice only.
    pub fn choice(mut self, on: bool) -> Self {
        self.checked = on.then_some(true);
        self
    }

    /// Reserves the icon column. The original leaves the column itself blank.
    pub fn icon(mut self) -> Self {
        self.icon = true;
        self
    }

    pub fn with(mut self, rows: Vec<Row<T>>) -> Self {
        self.submenu = rows;
        self.arrow = true;
        self
    }

    pub fn room(mut self, keys: &'static str) -> Self {
        self.room = keys;
        self
    }

    /// The original fills this submenu while it opens and shows it one point
    /// lower than the others.
    pub fn dynamic(mut self) -> Self {
        self.drop = 1.;
        self
    }

    /// A submenu that is not available yet.
    pub fn parent(mut self) -> Self {
        self.arrow = true;
        self
    }

    fn enabled(&self) -> bool {
        self.command.is_some() || !self.submenu.is_empty()
    }

    fn plain(&self) -> String {
        self.label.replacen('&', "", 1)
    }

    fn mnemonic(&self) -> Option<Key> {
        let next = self.label.split_once('&')?.1.chars().next()?;
        Key::from_name(&next.to_ascii_uppercase().to_string())
    }
}

impl<T> From<Item<T>> for Row<T> {
    fn from(item: Item<T>) -> Self {
        Self::Item(item)
    }
}

fn has_icons<T>(rows: &[Row<T>]) -> bool {
    rows.iter()
        .any(|row| matches!(row, Row::Item(item) if item.icon))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    MenuBar,
    Popup,
}

/// Outer width of the menu and the widest shortcut.
fn measure<T>(ui: &Ui, rows: &[Row<T>], kind: MenuKind) -> (f32, f32) {
    let mut keys = 0_f32;
    let mut label = 0_f32;
    let icons = has_icons(rows);
    for row in rows {
        if matches!(row, Row::Colors(_)) {
            label = label.max(278.);
        }
        if let Row::Item(item) = row {
            let shortcut = match kind {
                MenuKind::MenuBar => "",
                MenuKind::Popup if item.keys.is_empty() => item.room,
                MenuKind::Popup => item.keys.as_str(),
            };
            let mut width = label_width(ui, &item.plain()).ceil();
            if !shortcut.is_empty() {
                keys = keys.max(label_width(ui, &command::keys(shortcut)));
                width += 12.;
            }
            if item.checked.is_some() {
                width += 24.;
            } else if icons && (kind == MenuKind::MenuBar || !item.label.is_ascii()) {
                // Without a shortcut column, even English labels need the
                // full icon inset to stay clear of the submenu arrow.
                width += 20.;
            }
            label = label.max(width);
        }
    }
    ((38. + keys + label).round(), keys)
}

/// Text on a highlighted row. The dark theme keeps its usual ink.
pub(super) fn hot_ink(p: Palette) -> egui::Color32 {
    if p.dark { p.text } else { p.on_accent }
}

pub(super) fn frame(p: Palette) -> Frame {
    Frame::NONE.fill(p.field).stroke(Stroke::new(1_f32, p.line))
}

/// A menu whose corner is `shift` away from the lower left of its button.
pub(super) fn below(button: &Response, shift: (f32, f32)) -> Popup<'_> {
    Popup::menu(button)
        .anchor(button.rect.left_bottom() + vec2(shift.0, shift.1))
        .gap(0.)
}

fn show_below<T>(
    popup: Popup<'_>,
    p: Palette,
    kind: MenuKind,
    head: impl FnOnce(&mut Ui),
    rows: impl FnOnce() -> Vec<Row<T>>,
) -> Option<T> {
    popup
        .frame(frame(p))
        .show(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            head(ui);
            let rows = rows();
            let available = ui.ctx().content_rect().height() - 4.;
            if rows.iter().any(|row| matches!(row, Row::Colors(_)))
                && rows.iter().map(row_height).sum::<f32>() > available
            {
                ui.set_width(measure(ui, &rows, kind).0 - 2.);
                egui::ScrollArea::vertical()
                    .max_height(available)
                    .show(ui, |ui| list(ui, p, rows, kind, false))
                    .inner
            } else {
                list(ui, p, rows, kind, false)
            }
        })
        .and_then(|shown| shown.inner)
}

/// Show `rows` in `popup` and return the command of the chosen item.
pub(super) fn show<T>(
    popup: Popup<'_>,
    p: Palette,
    rows: impl FnOnce() -> Vec<Row<T>>,
) -> Option<T> {
    show_below(popup, p, MenuKind::Popup, |_| (), rows)
}

/// Menu bar entries can also appear in other popups with shortcut hints.
pub(super) fn show_menu_bar<T>(
    popup: Popup<'_>,
    p: Palette,
    head: impl FnOnce(&mut Ui),
    rows: impl FnOnce() -> Vec<Row<T>>,
) -> Option<T> {
    show_below(popup, p, MenuKind::MenuBar, head, rows)
}

/// A popup with its own contents in the frame of a menu.
pub(super) fn panel<R>(
    popup: Popup<'_>,
    p: Palette,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    popup
        .frame(frame(p))
        .show(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            contents(ui)
        })
        .map(|shown| shown.inner)
}

fn row_height<T>(row: &Row<T>) -> f32 {
    match row {
        Row::Item(_) => ROW,
        Row::Rule => 1.,
        Row::Title(_) => 20.,
        Row::Colors(_) => 22.,
    }
}

fn list<T>(ui: &mut Ui, p: Palette, rows: Vec<Row<T>>, kind: MenuKind, nested: bool) -> Option<T> {
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    ui.spacing_mut().menu_margin = egui::Margin::ZERO;
    let visuals = ui.visuals_mut();
    visuals.window_fill = p.field;
    visuals.window_stroke = Stroke::new(1_f32, p.line);
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    let (width, keys) = measure(ui, &rows, kind);
    ui.set_width(width - 2.);
    let shortcut = width - 26. - keys.ceil();
    let icons = has_icons(&rows);

    let mut chosen = None;
    let mut places: Vec<Option<Response>> = Vec::new();
    for row in &rows {
        let height = row_height(row);
        let (r, _) = ui.allocate_exact_size(vec2(width - 2., height), Sense::hover());
        places.push(match row {
            Row::Item(item) if item.enabled() => Some(hit(ui, r, &item.plain())),
            Row::Item(item) => {
                let response = ui.interact(r, ui.next_auto_id(), Sense::hover());
                ui.skip_ahead_auto_ids(1);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, false, item.plain())
                });
                Some(response)
            }
            Row::Rule => {
                let ink = if p.dark {
                    p.line.lerp_to_gamma(p.text, 1. / 7.)
                } else {
                    p.line
                };
                ui.painter().rect_filled(r, 0., ink);
                None
            }
            Row::Colors(command) => {
                ui.painter().rect_filled(r, 0., p.canvas);
                let step = (r.width() - 62.) / 6.;
                for (i, rgb) in COLORS.into_iter().enumerate() {
                    let center = r.left_center() + vec2(31. + step * i as f32, 0.);
                    let area = egui::Rect::from_center_size(center, vec2(step, r.height()));
                    let response =
                        ui.interact(area, ui.id().with(("highlight", i)), Sense::click());
                    if response.hovered() || response.has_focus() {
                        ui.painter()
                            .circle_stroke(center, 8., Stroke::new(1_f32, p.text));
                    }
                    ui.painter().circle_filled(center, 5.5, theme::hex(rgb));
                    if response.clicked() {
                        chosen = Some(command(i));
                        ui.close();
                    }
                }
                None
            }
            Row::Title(title) => {
                ui.painter().rect_filled(r, 0., p.canvas);
                text(
                    ui,
                    r.center() - vec2(0.5, 0.),
                    Align2::CENTER_CENTER,
                    title,
                    12.,
                    p.text,
                );
                None
            }
        });
    }
    let items: Vec<(Item<T>, Response)> = rows
        .into_iter()
        .zip(places)
        .filter_map(|(row, place)| match row {
            Row::Item(item) => place.map(|place| (item, place)),
            _ => None,
        })
        .collect();

    let open = MenuState::from_ui(ui, |state, _| state.open_item);
    let is_open = |r: &Response| open == Some(SubMenu::id_from_widget_id(r.id));
    let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    let focus = |items: &[(Item<T>, Response)]| items.iter().position(|(_, r)| r.has_focus());
    if moved {
        // The pointer and the arrow keys move the same highlight.
        match items.iter().find(|(item, r)| item.enabled() && r.hovered()) {
            Some((_, r)) => r.request_focus(),
            None if open.is_none() => {
                if let Some(i) = focus(&items) {
                    items[i].1.surrender_focus();
                }
            }
            None => (),
        }
    }

    let mut toggled = None;
    if open.is_none() {
        let step = ui.input_mut(|i| {
            i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize
                - i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize
        });
        let current = focus(&items);
        if step != 0 {
            // egui would move the focus once more for the same key.
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            let count = items.len() as isize;
            let mut next = current.map_or(if step > 0 { -1 } else { count }, |i| i as isize);
            for _ in 0..count {
                next = (next + step.signum()).rem_euclid(count);
                if items[next as usize].0.enabled() {
                    items[next as usize].1.request_focus();
                    break;
                }
            }
        }
        if let Some(i) = current
            && !items[i].0.submenu.is_empty()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight))
        {
            toggled = Some(i);
        }
        if nested && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
            ui.close();
        }
        for (i, (item, _)) in items.iter().enumerate() {
            if item.enabled()
                && let Some(key) = item.mnemonic()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
            {
                toggled = Some(i);
            }
        }
    }
    if let Some(i) = focus(&items) {
        let filter = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(items[i].1.id, filter));
    }

    let focused = focus(&items);
    for (i, (item, response)) in items.into_iter().enumerate() {
        let r = response.rect;
        let enabled = item.enabled();
        let hot = enabled
            && (is_open(&response)
                || focused == Some(i)
                || (focused.is_none() && response.hovered()));
        if hot {
            ui.painter().rect_filled(r, 0., p.accent);
        }
        let ink = if !enabled {
            if p.dark {
                p.field.lerp_to_gamma(p.text, 0.25)
            } else {
                egui::Color32::from_gray(128)
            }
        } else if hot {
            hot_ink(p)
        } else {
            p.text
        };
        let inset = if icons || item.checked.is_some() {
            32.
        } else {
            12.
        };
        // Paint the shortcut under the label to match WindTerm's edge
        // rounding where the two runs overlap.
        if kind == MenuKind::Popup && !item.keys.is_empty() {
            text(
                ui,
                r.left_center() + vec2(shortcut, 0.),
                Align2::LEFT_CENTER,
                &command::keys(&item.keys),
                12.,
                ink,
            );
        }
        mnemonic(ui, r.left_center() + vec2(inset, 0.), &item.label, ink);
        if let Some(on) = item.checked {
            let ink = match (enabled && !hot, p.dark) {
                (false, _) => ink,
                (true, true) => p.muted,
                (true, false) => egui::Color32::BLACK,
            };
            icons::checkbox(ui, r.min + vec2(0.5, 2.), on, ink, false);
        }
        if item.arrow {
            icons::triangle(
                ui,
                r.right_center() - vec2(16.5, -0.5),
                false,
                if hot {
                    ink
                } else {
                    egui::Color32::from_gray(if p.dark { 136 } else { 127 })
                },
            );
        }
        if item.submenu.is_empty() {
            if response.clicked() || (toggled == Some(i) && item.command.is_some()) {
                chosen = item.command;
                ui.close();
            }
            continue;
        }
        // An item that also has its own command opens its submenu at the arrow.
        let arrow = item.command.is_none()
            || response
                .interact_pointer_pos()
                .is_some_and(|pos| pos.x >= r.right() - 28.);
        if response.clicked() && !arrow {
            chosen = item.command;
            ui.close();
            continue;
        }
        if toggled == Some(i) {
            MenuState::from_ui(ui, |state, _| {
                state.open_item = Some(SubMenu::id_from_widget_id(response.id));
            });
        }
        // The child overlaps the frame of its parent by one point.
        let mut anchor = response.clone();
        anchor.interact_rect = r.with_max_x(r.right() - 4.).translate(vec2(0., item.drop));
        let shown = SubMenu::new().show(ui, &anchor, |ui| list(ui, p, item.submenu, kind, true));
        if let Some(command) = shown.and_then(|shown| shown.inner) {
            chosen = Some(command);
        }
    }
    chosen
}
