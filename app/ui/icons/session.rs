//! A session's marker has the same appearance in the properties sheet,
//! explorer, session tree and tab strip. Its saved value is independent of SSH.
use super::{Symbol, draw, presets};
use crate::{
    Language, SessionIcon, Shell,
    ui::{
        theme::{Palette, hex},
        widgets::{hit, raise_side_button, shell_icon},
    },
};
use eframe::egui::{self, Frame, Pos2, Rect, Sense, Ui, vec2};

const COLORS: [(u32, &str, &str); 10] = [
    (0xb22222, "Red", "红色"),
    (0xffd700, "Gold", "金色"),
    (0x228b22, "Green", "绿色"),
    (0x1e90ff, "Blue", "蓝色"),
    (0x00ced1, "Turquoise", "青色"),
    (0x7b68ee, "Violet", "紫蓝色"),
    (0xba55d3, "Orchid", "紫色"),
    (0xbc8f8f, "Rose", "玫瑰色"),
    (0xff7f50, "Coral", "珊瑚色"),
    (0xff1493, "Pink", "粉色"),
];
pub(super) const SHAPES: [(Symbol, &str, &str); 10] = [
    (Symbol::Square, "square", "方形"),
    (Symbol::Circle, "circle", "圆形"),
    (Symbol::Pinwheel, "pinwheel", "风车"),
    (Symbol::Star, "star", "星形"),
    (Symbol::Marker, "pin", "定位"),
    (Symbol::Plane, "paper plane", "纸飞机"),
    (Symbol::Bookmark, "bookmark", "书签"),
    (Symbol::Wifi, "Wi-Fi", "无线网络"),
    (Symbol::Heart, "heart", "心形"),
    (Symbol::Command, "command", "命令"),
];

const PRESET_START: usize = COLORS.len() * SHAPES.len();

// The popover uses a logical-pixel window mask. The transparent first
// row leaves a gap above the two-point tip at both native scales.
fn pointer_rows(anchor: Pos2) -> impl Iterator<Item = Rect> {
    (1..=8).map(move |n| {
        let half = n as f32;
        let corner = anchor + vec2(-half, half - 9.);
        Rect::from_min_size(corner, vec2(2. * half, 1.))
    })
}

fn label(lang: Language, icon: SessionIcon) -> String {
    let n = icon.index();
    if n >= PRESET_START {
        return presets::NAMES[n - PRESET_START].to_owned();
    }
    let (_, color, zh_color) = COLORS[n / SHAPES.len()];
    let (_, shape, zh_shape) = SHAPES[n % SHAPES.len()];
    crate::language::local_format!(lang, "{color} {shape}", "{zh_color}{zh_shape}")
}

pub(in crate::ui) fn paint(ui: &Ui, center: Pos2, icon: SessionIcon) {
    let n = icon.index();
    if n >= PRESET_START {
        presets::paint(ui, center, n - PRESET_START);
    } else {
        draw(
            ui,
            center,
            SHAPES[n % SHAPES.len()].0,
            hex(COLORS[n / SHAPES.len()].0),
        );
    }
}

pub(in crate::ui) fn picker(
    ui: &mut Ui,
    p: Palette,
    at: Pos2,
    icon: &mut Option<SessionIcon>,
    shell: Option<Shell>,
) {
    let lang = Language::current(ui.ctx());
    let hint = lang.pick("Select session icon", "选择会话图标");
    let button = hit(ui, Rect::from_center_size(at, vec2(28., 22.)), hint);
    let popup = egui::Popup::menu(&button);
    if button.hovered() || popup.is_open() {
        raise_side_button(ui, p, button.rect);
    }
    button.on_hover_text(hint);
    if let Some(marker) = *icon {
        paint(ui, at, marker);
    } else if let Some(shell) = shell {
        shell_icon(ui, at, &shell.label());
    } else {
        paint(ui, at, SessionIcon::DEFAULT);
    }
    let size = vec2(318., 371.);
    let bounds = ui.ctx().content_rect();
    let left =
        (at.x - size.x / 2.).clamp(bounds.left(), (bounds.right() - size.x).max(bounds.left()));
    let top = (at.y + 11.).min(bounds.bottom() - size.y).max(bounds.top());
    popup
        .anchor(egui::pos2(left, top))
        .align(egui::RectAlign::BOTTOM_START)
        .align_alternatives(&[])
        .width(size.x)
        .frame(Frame::NONE)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let body = rect.with_min_y(rect.top() + 9.);
            ui.painter().rect_filled(body, 0., p.field);
            let border = body
                .with_max_x(body.right() - 0.5)
                .with_max_y(body.bottom() - 0.5);
            let edge = if p.dark { hex(0x272727) } else { hex(0xc5c5c5) };
            let bottom = border.bottom() - 1.;
            for side in [
                border.with_max_x(body.left() + 1. / ui.ctx().pixels_per_point()),
                border.with_min_x(border.right() - 1.),
                border.with_min_y(bottom),
            ] {
                ui.painter().rect_filled(side, 0., edge);
            }
            let arrow = egui::pos2(at.x.clamp(body.left() + 9., body.right() - 9.), body.top());
            for row in pointer_rows(arrow) {
                ui.painter().rect_filled(row, 0., p.field);
            }
            for index in 0..SessionIcon::COUNT {
                let marker = SessionIcon::try_from(index).unwrap();
                let center = rect.min
                    + vec2(
                        22. + f32::from(index % 10) * 30.,
                        30. + f32::from(index / 10) * 29.,
                    );
                let region = Rect::from_center_size(center, vec2(30., 29.));
                let name = label(lang, marker);
                let item = hit(ui, region, &name).on_hover_text(name);
                if item.hovered() || item.has_focus() {
                    ui.painter().rect_filled(region, 0., p.selected);
                }
                paint(ui, center, marker);
                if item.clicked() {
                    *icon = Some(marker);
                    ui.close();
                }
            }
        });
}

#[test]
fn palette_pointer_offsets_with_its_anchor_without_a_fringe() {
    for anchor in [egui::pos2(159., 9.), egui::pos2(234., 9.)] {
        let mut top = 1.;
        for r in pointer_rows(anchor) {
            assert_eq!(r.top(), top);
            assert_eq!(r.center().x, anchor.x);
            assert_eq!(r.width(), top * 2.);
            top = r.bottom();
        }
        assert_eq!(top, anchor.y);
    }
}

#[test]
fn palette_has_labels_for_every_stored_value() {
    assert_eq!(
        SessionIcon::COUNT as usize,
        PRESET_START + presets::NAMES.len()
    );
    for language in [Language::English, Language::SimplifiedChinese] {
        let names: std::collections::HashSet<_> = (0..SessionIcon::COUNT)
            .map(|i| label(language, SessionIcon::try_from(i).unwrap()))
            .collect();
        assert_eq!(names.len(), SessionIcon::COUNT as usize);
    }
}
