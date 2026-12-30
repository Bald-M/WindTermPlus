use super::{
    Target, egui, icons,
    theme::{self, Palette, hex},
};
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Ui, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;

mod table;
pub(super) use table::table_header;

mod scroll;
pub(super) use scroll::{DockScroll, ROW_HEIGHT, dock_scrollbars};

pub fn hit(ui: &mut Ui, rect: Rect, label: &str) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
}

/// The raised look of a small button inside a field, under the pointer.
pub(super) fn raise_side_button(ui: &Ui, p: Palette, rect: Rect) {
    let face = hex(if p.dark { 0x373737 } else { 0xe0e0e0 });
    ui.painter().rect_filled(rect, 0., hex(0xacacac));
    ui.painter().rect_filled(rect.shrink(1.), 0., face);
}

pub fn text(ui: &Ui, at: Pos2, align: Align2, label: &str, size: f32, color: Color32) -> Rect {
    // Qt centers the unrounded fixed-point text run. Aligning the rounded
    // egui galley instead can move glyphs by half a device pixel.
    let (at, align) = if size == 12. && label.is_ascii() && align.y() == egui::Align::Center {
        let width = theme::ui_width(label);
        (
            at - vec2(width * align.x().to_factor(), 0.),
            Align2::LEFT_CENTER,
        )
    } else {
        (at, align)
    };
    ui.painter()
        .text(at, align, label, FontId::proportional(size), color)
}

/// The width of a label, whose Chinese characters come from a fallback face.
pub(super) fn label_width(ui: &Ui, label: &str) -> f32 {
    if label.is_ascii() {
        return theme::ui_width(label);
    }
    let font = FontId::proportional(12.);
    let galley = ui
        .painter()
        .layout_no_wrap(label.into(), font, Color32::PLACEHOLDER);
    galley.size().x
}

pub(super) fn mnemonic(ui: &Ui, left: Pos2, name: &str, ink: Color32) {
    let Some((head, tail)) = name.split_once('&') else {
        text(ui, left, Align2::LEFT_CENTER, name, 12., ink);
        return;
    };
    let full = format!("{head}{tail}");
    text(ui, left, Align2::LEFT_CENTER, &full, 12., ink);
    let start = left.x + label_width(ui, head);
    let x = start.floor();
    let end = (start + theme::glyph_advance(tail.chars().next().unwrap_or(' '), 12.)).floor();
    let y = left.y + 7.;
    // The 1x mnemonic is a single row with fractional pen coverage.
    let (y, height, ink) = if ui.ctx().pixels_per_point() == 1. {
        (y.floor(), 1., ink.gamma_multiply_u8(147))
    } else {
        (y, 0.5, ink)
    };
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(x, y), pos2(end, y + height)),
        0.,
        ink,
    );
}

/// Shorten a tab name to a number of columns.
pub fn elide(name: &str, columns: usize, mode: crate::Elide) -> String {
    use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
    if mode == crate::Elide::None || name.width() <= columns {
        return name.into();
    }
    let room = columns.saturating_sub(1);
    let (head, tail) = match mode {
        crate::Elide::Left => (0, room),
        // Qt takes as much from both ends.
        crate::Elide::Middle => (room / 2, room / 2),
        _ => (room, 0),
    };
    let fit = |chars: &mut dyn Iterator<Item = char>, columns| {
        let mut used = 0;
        chars
            .take_while(|c| {
                used += c.width().unwrap_or(0);
                used <= columns
            })
            .collect::<Vec<_>>()
    };
    let start = fit(&mut name.chars(), head);
    let end = fit(&mut name.chars().rev(), tail);
    start
        .into_iter()
        .chain(std::iter::once('…'))
        .chain(end.into_iter().rev())
        .collect()
}

/// Lists scroll with the wheel and their bars. Dragging a row does not move them.
pub const NO_DRAG: egui::scroll_area::ScrollSource = egui::scroll_area::ScrollSource {
    drag: false,
    ..egui::scroll_area::ScrollSource::ALL
};

pub fn clipped(ui: &Ui, rect: Rect, label: &str, size: f32, color: Color32) {
    let font = FontId::proportional(size);
    clipped_label(ui, rect, label, font, color, color);
}

/// The contents of a field. Like the original's, it never joins ligatures.
pub fn field_text(ui: &Ui, rect: Rect, contents: &str, color: Color32) {
    let contents = &shortened(contents, rect.width());
    clipped_label(ui, rect, contents, FontId::monospace(12.), color, color);
}

/// Cut a long ASCII text to the letters that fit by their exact advances.
/// egui rounds advances to whole pixels, which changes how many fit.
pub fn shortened(contents: &str, width: f32) -> std::borrow::Cow<'_, str> {
    if !contents.is_ascii() || theme::ui_width(contents) <= width {
        return contents.into();
    }
    let columns = (width / theme::UI_ADVANCE) as usize;
    elide(contents, columns, crate::Elide::Right).into()
}

/// Keep the glyph coverage independent of the surrounding panel's ink
/// when drawing a label on an active or hovered row.
pub(super) fn highlighted_label(ui: &Ui, rect: Rect, label: &str, ink: Color32) {
    let font = FontId::proportional(12.);
    clipped_label(ui, rect, label, font, Color32::PLACEHOLDER, ink);
}

fn clipped_label(
    ui: &Ui,
    rect: Rect,
    label: &str,
    font: FontId,
    color: Color32,
    fallback: Color32,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(label.into(), font, color);
    job.wrap.max_width = rect.width().max(0.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    // Outlines can start slightly before the origin of the text.
    let clip = rect.with_min_x(rect.left() - 1.);
    ui.painter_at(clip).galley(
        pos2(rect.left(), rect.center().y - galley.size().y / 2.),
        galley,
        fallback,
    );
}

fn tool_area(ui: &mut Ui, p: Palette, center: Pos2, hint: &str, size: f32) -> (Response, bool) {
    let rect = Rect::from_center_size(center, vec2(if size > 14. { 24. } else { 19. }, 21.));
    let response = hit(ui, rect, &super::command::keys(hint));
    let hover = response.hovered() || response.has_focus();
    if hover {
        ui.painter().rect_filled(rect, 0., p.hover);
    }
    (response.on_hover_text(hint), hover)
}

pub fn symbol_tool(
    ui: &mut Ui,
    p: Palette,
    center: Pos2,
    symbol: icons::Symbol,
    hint: &str,
    size: f32,
) -> Response {
    tinted_tool(ui, p, center, symbol, hint, size, None)
}

pub fn tinted_tool(
    ui: &mut Ui,
    p: Palette,
    center: Pos2,
    symbol: icons::Symbol,
    hint: &str,
    size: f32,
    tint: Option<Color32>,
) -> Response {
    use icons::Symbol::*;
    let (response, hover) = tool_area(ui, p, center, hint, size);
    let ink = match symbol {
        _ if tint.is_some() => tint.unwrap(),
        _ if hover => p.text,
        CloseTab => Color32::from_gray(if p.dark { 211 } else { 105 }),
        _ => p.tool_ink(),
    };
    let delta = match symbol {
        Layout | Find | Menu | Plus | Left => vec2(0., -0.5),
        Dots => vec2(0., -1.),
        _ => egui::Vec2::ZERO,
    };
    icons::draw(ui, center + delta, symbol, ink);
    response
}

pub fn tool(ui: &mut Ui, p: Palette, center: Pos2, glyph: &str, hint: &str, size: f32) -> Response {
    use icons::Symbol::*;
    let symbol = match glyph {
        ico::GEAR_SIX => Some(Settings),
        ico::LIST => Some(Menu),
        ico::X if size >= 12. => Some(CloseTab),
        ico::X => Some(Close),
        ico::PLUS => Some(Plus),
        ico::BROWSER => Some(Layout),
        ico::MAGNIFYING_GLASS => Some(Find),
        ico::DOTS_THREE_VERTICAL => Some(Dots),
        ico::INFO => Some(Info),
        ico::ARROW_LEFT => Some(Left),
        ico::ARROWS_CLOCKWISE => Some(Sync),
        ico::ARROW_CLOCKWISE => Some(Reload),
        ico::FOLDER_OPEN => Some(FolderArrow),
        ico::MAP_PIN => Some(Pin),
        ico::MAP_PIN_LINE => Some(PinBase),
        ico::BACKSPACE => Some(ClearPath),
        ico::CARET_RIGHT => Some(OpenSession),
        ico::CARET_DOWN if size >= 12. => Some(Chevron),
        _ => None,
    };
    if let Some(symbol) = symbol {
        return symbol_tool(ui, p, center, symbol, hint, size);
    }
    let (response, hover) = tool_area(ui, p, center, hint, size);
    if glyph == ico::CARET_DOWN {
        let ink = if hover {
            p.text
        } else if p.dark {
            hex(0x7f7f7f)
        } else {
            hex(0x787878)
        };
        icons::recent_arrow(ui, center, ink);
    } else {
        let ink = if hover || (glyph.len() == 1 && glyph.is_ascii()) {
            p.text
        } else {
            p.muted
        };
        text(ui, center, Align2::CENTER_CENTER, glyph, size, ink);
    }
    response
}

pub fn sub_ui(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash) -> Ui {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child
}

pub fn top(rect: &mut Rect, height: f32) -> Rect {
    let strip = Rect::from_min_size(
        rect.min,
        vec2(rect.width(), height.min(rect.height()).max(0.)),
    );
    rect.min.y = strip.bottom();
    strip
}

pub fn bottom(rect: &mut Rect, height: f32) -> Rect {
    let height = height.min(rect.height()).max(0.);
    rect.max.y -= height;
    Rect::from_min_size(rect.left_bottom(), vec2(rect.width(), height))
}

pub fn rule(ui: &Ui, p: Palette, r: Rect) {
    ui.painter().rect_filled(r, 0., p.line);
}

pub(super) fn title_shadow(ui: &Ui, rect: Rect, base: u8) {
    let rows: &[u8] = if ui.ctx().pixels_per_point() == 1. {
        &[38]
    } else {
        &[38, 13]
    };
    let height = 1. / rows.len() as f32;
    for (i, &amount) in rows.iter().enumerate() {
        ui.painter().rect_filled(
            Rect::from_min_size(
                rect.min + vec2(0., i as f32 * height),
                vec2(rect.width(), height),
            ),
            0.,
            Color32::from_gray(base.saturating_sub(amount)),
        );
    }
}

pub fn marker(ui: &Ui, at: Pos2, color: u32) {
    icons::badge(ui, at, hex(color));
}

pub fn target_icon(ui: &Ui, center: Pos2, target: &Target) {
    if let Some(icon) = target.terminal_options().icon {
        return icons::session::paint_row(ui, center, icon);
    }
    match target {
        Target::Local(shell, ..) => shell_icon(ui, center, &shell.label()),
        Target::Remote(..) => icons::session::paint_row(ui, center, crate::SessionIcon::DEFAULT),
    }
}

pub fn shell_icon(ui: &Ui, center: Pos2, label: &str) {
    icons::session::paint_row(ui, center, icons::session::for_shell(label));
}

/// Scalable form of the sh and bash marks for fractional zoom factors.
pub fn shell_outline(ui: &Ui, center: Pos2, bash: bool) {
    let paint = ui.painter();
    if bash {
        for (x, y, c) in [
            (0., -4., 0xff8080),
            (4., 0., 0x8dd25f),
            (0., 4., 0xffe681),
            (-4., 0., 0x80b3ff),
        ] {
            let at = center + vec2(x, y);
            let points =
                [(-3.6, 0.), (0., -3.6), (3.6, 0.), (0., 3.6)].map(|(x, y)| at + vec2(x, y));
            paint.add(egui::Shape::convex_polygon(
                points.to_vec(),
                hex(c),
                egui::Stroke::NONE,
            ));
        }
        let branch = hex(0x2d2d2d);
        let node = center + vec2(0.2, -2.6);
        let side = center + vec2(3.2, 0.2);
        let end = center + vec2(0., 3.2);
        let pen = egui::Stroke::new(1_f32, branch);
        paint.line_segment([center - vec2(2.8, 5.6), side], pen);
        paint.line_segment([node, end], pen);
        for at in [node, end, side] {
            paint.circle_filled(at, 1.2, branch);
        }
    } else {
        let points =
            [(-5., -4.9), (7.5, -4.9), (5.4, 5.), (-7.5, 5.)].map(|(x, y)| center + vec2(x, y));
        paint.add(egui::Shape::convex_polygon(
            points.to_vec(),
            hex(0x1470b8),
            egui::Stroke::NONE,
        ));
        let stroke = egui::Stroke::new(1.35_f32, Color32::WHITE);
        paint.add(egui::Shape::line(
            vec![
                center + vec2(-2.4, -3.5),
                center + vec2(1.2, -0.1),
                center + vec2(-4.4, 3.5),
            ],
            stroke,
        ));
        paint.line_segment(
            [center + vec2(-0.6, 3.15), center + vec2(3.3, 3.15)],
            stroke,
        );
    }
}

pub fn folder_icon(ui: &Ui, center: Pos2) {
    icons::color_symbol(
        ui,
        center,
        icons::ColorSymbol::Folder,
        ico::FOLDER,
        hex(0x54d2ff),
    );
}

// egui counts rapid clicks across widgets. Require both releases on the same item,
// even when the preceding click expanded a folder or changed the sort order.
pub fn double_click(response: &Response, item: impl std::hash::Hash) -> bool {
    if !response.clicked() {
        return false;
    }
    let key = egui::Id::new("last-list-click");
    let item = response.id.with(item).value();
    let now = response.ctx.input(|i| i.time);
    let delay = response
        .ctx
        .options(|o| o.input_options.max_double_click_delay);
    response.ctx.data_mut(|data| {
        let last = data.remove_temp::<(u64, f64)>(key);
        if last.is_some_and(|(id, time)| id == item && now - time < delay) {
            true
        } else {
            data.insert_temp(key, (item, now));
            false
        }
    })
}

pub fn list_row(ui: &mut Ui, p: Palette, title: &str, selected: bool) -> Response {
    sensed_row(ui, p, title, selected, ROW_HEIGHT, Sense::click())
}

pub fn row_of(ui: &mut Ui, p: Palette, title: &str, selected: bool, height: f32) -> Response {
    sensed_row(ui, p, title, selected, height, Sense::click())
}

/// A row of a tree that is a single Tab stop: only the selection takes focus.
pub fn tree_row(ui: &mut Ui, p: Palette, title: &str, selected: bool) -> Response {
    let sense = if selected {
        Sense::click()
    } else {
        Sense::CLICK
    };
    sensed_row(ui, p, title, selected, ROW_HEIGHT, sense)
}

fn sensed_row(
    ui: &mut Ui,
    p: Palette,
    title: &str,
    selected: bool,
    height: f32,
    sense: Sense,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    // Moving over a tree does not move its selection. Keep the active
    // and inactive highlights separate when the row takes focus.
    if selected {
        let fill = if response.has_focus() {
            p.focused_selection()
        } else {
            p.selected
        };
        ui.painter().rect_filled(rect, 0., fill);
    }
    response
}

pub fn primary(ui: &mut Ui, p: Palette, label: &str, size: Vec2) -> Response {
    ui.add_sized(
        size,
        egui::Button::new(RichText::new(label).color(p.text))
            .fill(p.field.lerp_to_gamma(p.accent, 0.1))
            .corner_radius(2)
            .stroke(egui::Stroke::new(1_f32, p.accent)),
    )
}

#[test]
fn long_names_keep_every_letter_that_fits_the_column() {
    // Nineteen cells of 7.1875 points fit in 137 points.
    let name = "a-very-long-file-name.json";
    assert_eq!(shortened(name, 137.), "a-very-long-file-n…");
    assert_eq!(shortened(name, 136.), "a-very-long-file-…");
    assert_eq!(shortened("script.sh", 137.), "script.sh");
}
