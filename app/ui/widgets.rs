use super::{Palette, egui};
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Ui, Vec2, pos2, vec2};

pub fn hit(ui: &mut Ui, rect: Rect, label: &str) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
}

pub fn text(ui: &Ui, at: Pos2, align: Align2, label: &str, size: f32, color: Color32) -> Rect {
    ui.painter()
        .text(at, align, label, FontId::proportional(size), color)
}

pub fn clipped(ui: &Ui, rect: Rect, label: &str, size: f32, color: Color32) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(label.into(), FontId::proportional(size), color);
    job.wrap.max_width = rect.width().max(0.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter_at(rect).galley(
        pos2(rect.left(), rect.center().y - galley.size().y / 2.),
        galley,
        color,
    );
}

pub fn icon(ui: &mut Ui, p: Palette, center: Pos2, glyph: &str, hint: &str) -> Response {
    let rect = Rect::from_center_size(center, vec2(29., 29.));
    let response = hit(ui, rect, hint);
    let hover = response.hovered() || response.has_focus();
    if hover {
        ui.painter().rect_filled(rect, 6., p.hover);
    }
    text(
        ui,
        center,
        Align2::CENTER_CENTER,
        glyph,
        18.,
        if hover { p.text } else { p.muted },
    );
    response.on_hover_text(hint)
}

pub fn primary(ui: &mut Ui, p: Palette, label: &str, size: Vec2) -> Response {
    ui.add_sized(
        size,
        egui::Button::new(RichText::new(label).strong().color(p.on_accent))
            .fill(p.accent)
            .corner_radius(7)
            .stroke(egui::Stroke::NONE),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn mark(ui: &Ui, p: Palette, rect: Rect) {
    let v = |x: f32, y: f32| rect.min + vec2(x * rect.width(), y * rect.height());
    for (x, y, w, tint) in [
        (0.17, 0.12, 0.82, 0.),
        (0.0, 0.41, 0.79, 0.13),
        (0.17, 0.7, 0.43, 0.26),
    ] {
        let vertices = vec![
            v(x + 0.13, y),
            v(x + w, y),
            v(x + w - 0.13, y + 0.18),
            v(x, y + 0.18),
        ];
        ui.painter().add(egui::Shape::convex_polygon(
            vertices,
            p.accent.lerp_to_gamma(p.panel, tint),
            egui::Stroke::NONE,
        ));
    }
}

pub fn divider(ui: &Ui, p: Palette, rect: Rect) {
    ui.painter().rect_filled(rect, 0., p.line);
}

pub fn row(ui: &mut Ui, p: Palette, glyph: &str, title: &str, extra: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    let hover = resp.hovered() || resp.has_focus();
    if hover {
        ui.painter().rect_filled(rect, 7., p.hover);
    }
    text(
        ui,
        rect.left_center() + vec2(18., 0.),
        Align2::CENTER_CENTER,
        glyph,
        18.,
        if hover { p.accent } else { p.muted },
    );
    let suffix = text(
        ui,
        rect.right_center() - vec2(10., 0.),
        Align2::RIGHT_CENTER,
        extra,
        12.5,
        p.muted,
    );
    clipped(
        ui,
        Rect::from_min_max(
            rect.min + vec2(36., 0.),
            pos2(suffix.left() - 4., rect.bottom()),
        ),
        title,
        14.,
        p.text,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
