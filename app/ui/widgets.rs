use super::{
    Protocol, Target, egui,
    theme::{Palette, hex},
};
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Ui, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;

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

pub fn tool(ui: &mut Ui, p: Palette, center: Pos2, glyph: &str, hint: &str, size: f32) -> Response {
    let rect = Rect::from_center_size(center, vec2(if size > 14. { 24. } else { 19. }, 21.));
    let response = hit(ui, rect, hint);
    let hover = response.hovered() || response.has_focus();
    if hover {
        ui.painter().rect_filled(rect, 0., p.hover);
    }
    text(
        ui,
        center,
        Align2::CENTER_CENTER,
        glyph,
        size,
        if hover { p.text } else { p.muted },
    );
    response.on_hover_text(hint)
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

pub fn marker(ui: &Ui, at: Pos2, color: u32) {
    ui.painter()
        .rect_filled(Rect::from_center_size(at, vec2(5., 5.)), 0., hex(color));
}

pub fn target_icon(ui: &Ui, center: Pos2, target: &Target) {
    match target {
        Target::Local(shell, _) => shell_icon(ui, center, &shell.label()),
        Target::Remote(Protocol::Ssh, _) => {
            ui.painter().circle_filled(center, 4.5, hex(0xff1493));
        }
        Target::Remote(Protocol::Sftp, _) => {
            ui.painter().rect_filled(
                Rect::from_center_size(center, vec2(9., 9.)),
                0.,
                hex(0x1e90ff),
            );
        }
    }
}

pub fn shell_icon(ui: &Ui, center: Pos2, label: &str) {
    let paint = ui.painter();
    let color = match label {
        "sh" => {
            let points =
                [(-5., -5.), (8., -5.), (5., 5.), (-8., 5.)].map(|(x, y)| center + vec2(x, y));
            paint.add(egui::Shape::convex_polygon(
                points.to_vec(),
                hex(0x0078c7),
                egui::Stroke::NONE,
            ));
            text(
                ui,
                center,
                Align2::CENTER_CENTER,
                ico::TERMINAL,
                12.,
                Color32::WHITE,
            );
            return;
        }
        "bash" => {
            for (x, y, c) in [
                (0., -3., 0xf14e32),
                (3., 0., 0x90c749),
                (0., 3., 0xfac242),
                (-3., 0., 0x48aae5),
            ] {
                let at = center + vec2(x, y);
                let points =
                    [(-3., 0.), (0., -3.), (3., 0.), (0., 3.)].map(|(x, y)| at + vec2(x, y));
                paint.add(egui::Shape::convex_polygon(
                    points.to_vec(),
                    hex(c),
                    egui::Stroke::NONE,
                ));
            }
            return;
        }
        "csh" => hex(0xee60f1),
        "dash" => hex(0x11adf0),
        "ksh" => hex(0xda8181),
        "tcsh" => hex(0xffce2a),
        "zsh" => hex(0x00c9d4),
        _ => hex(0xff1493),
    };
    text(ui, center, Align2::CENTER_CENTER, ico::COMMAND, 14., color);
}

pub fn folder_icon(ui: &Ui, center: Pos2) {
    let p = ui.painter();
    p.rect_filled(
        Rect::from_min_size(center - vec2(7., 6.), vec2(6., 6.)),
        1.,
        hex(0x119fdd),
    );
    p.rect_filled(
        Rect::from_min_size(center - vec2(7., 4.), vec2(14., 10.)),
        1.,
        hex(0x158ed5),
    );
    p.rect_filled(
        Rect::from_min_size(center - vec2(7., 2.), vec2(14., 7.)),
        1.,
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
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    if response.hovered() || selected {
        ui.painter().rect_filled(
            rect,
            0.,
            if response.hovered() {
                p.hover
            } else {
                p.selected
            },
        );
    }
    response
}

pub fn menu_items(
    ui: &mut Ui,
    pending: &mut Option<super::Command>,
    items: &[(&str, super::Command)],
) {
    ui.set_min_width(195.);
    for &(label, cmd) in items {
        let button = if let Some((title, shortcut)) = label.split_once("    ") {
            egui::Button::new(title).shortcut_text(shortcut)
        } else {
            egui::Button::new(label)
        };
        if ui.add(button).clicked() {
            *pending = Some(cmd);
            ui.close();
        }
    }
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
