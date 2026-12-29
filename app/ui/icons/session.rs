//! The properties sheet, explorer, session tree and tab strip share a session's
//! marker. At 1x the lists draw it with their own strike. Its saved value is
//! independent of SSH.
use super::{Symbol, devicon, draw, presets, toolbar::Origin};
use crate::{
    Language, SessionIcon, Shell,
    ui::{
        theme::{Palette, hex},
        widgets::{hit, raise_side_button},
    },
};
use eframe::egui::{self, ColorImage, Frame, Pos2, Rect, Sense, Ui, vec2};
use std::sync::LazyLock;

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

// Both 1x sheets hold 16-pixel tiles in palette order. The lists use ROWS. The
// palette and the properties sheet use REDUCED for icons already drawn at 2x.
static ROWS: LazyLock<ColorImage> =
    LazyLock::new(|| sheet(include_bytes!("../../../assets/icons/tree-16.png")));
static REDUCED: LazyLock<ColorImage> =
    LazyLock::new(|| sheet(include_bytes!("../../../assets/icons/picker-16.png")));
const COLUMNS: usize = 10;

fn sheet(bytes: &[u8]) -> ColorImage {
    let rows = DEVICON_START.div_ceil(COLUMNS);
    super::sheet(bytes, [16 * COLUMNS, 16 * rows]).unwrap()
}

const PRESET_START: usize = COLORS.len() * SHAPES.len();
const DEVICON_START: usize = PRESET_START + presets::NAMES.len();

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
    if n >= DEVICON_START {
        let index = n - DEVICON_START;
        if let Some(name) = devicon::NAMES.get(index) {
            return (*name).to_owned();
        }
        let (en, zh) = devicon::BRANDS[index - devicon::NAMES.len()];
        return lang.pick(en, zh).to_owned();
    }
    if n >= PRESET_START {
        return presets::NAMES[n - PRESET_START].to_owned();
    }
    let (_, color, zh_color) = COLORS[n / SHAPES.len()];
    let (_, shape, zh_shape) = SHAPES[n % SHAPES.len()];
    crate::language::local_format!(lang, "{color} {shape}", "{zh_color}{zh_shape}")
}

pub(in crate::ui) fn paint(ui: &Ui, center: Pos2, icon: SessionIcon) {
    let scale = ui.ctx().pixels_per_point();
    let origin = Origin::of(ui, ("session", icon.index()), (24. * scale) as usize);
    if scale == 1. && origin == Origin::Retina {
        strike(ui, center, icon, "session-reduced", &REDUCED);
    } else {
        marker(ui, center, icon);
    }
}

fn marker(ui: &Ui, center: Pos2, icon: SessionIcon) {
    let n = icon.index();
    if n >= DEVICON_START {
        devicon::paint(ui, center, n - DEVICON_START);
    } else if n >= PRESET_START {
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

/// The marker assigned to a local shell without a saved icon.
pub(in crate::ui) fn for_shell(label: &str) -> SessionIcon {
    let knot = |color| color * SHAPES.len() + 9;
    let index = match label {
        "sh" => PRESET_START + presets::POWERSHELL,
        "bash" => PRESET_START + presets::GIT_BASH,
        "tcsh" => knot(0),
        "csh" => knot(2),
        "zsh" => knot(4),
        "dash" => knot(7),
        "ksh" => knot(8),
        _ => knot(9),
    };
    SessionIcon::try_from(index as u8).unwrap()
}

/// Paint a marker in the session tree, explorer or tab strip. At 1x these
/// lists use a sharper strike than the picker and the properties sheet.
pub(in crate::ui) fn paint_row(ui: &Ui, center: Pos2, icon: SessionIcon) {
    if ui.ctx().pixels_per_point() != 1. {
        return paint(ui, center, icon);
    }
    strike(ui, center, icon, "session-row", &ROWS);
}

fn strike(ui: &Ui, center: Pos2, icon: SessionIcon, name: &str, sheet: &ColorImage) {
    // The original 1x sheets predate the Plus logo and the technology icons.
    if icon.index() == PRESET_START + presets::LOGO || icon.index() >= DEVICON_START {
        return marker(ui, center, icon);
    }
    let id = egui::Id::new((name, icon.index()));
    let rect = Rect::from_center_size(center, vec2(16., 16.));
    super::bitmap(ui, rect, id, || tile(sheet, icon));
}

fn tile(sheet: &ColorImage, icon: SessionIcon) -> ColorImage {
    let n = icon.index();
    sheet.region_by_pixels([16 * (n % COLUMNS), 16 * (n / COLUMNS)], [16; 2])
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
        paint(ui, at, for_shell(&shell.label()));
    } else {
        paint(ui, at, SessionIcon::DEFAULT);
    }
    let bounds = ui.ctx().content_rect();
    let rows = usize::from(SessionIcon::COUNT).div_ceil(COLUMNS);
    let grid_height = rows as f32 * 29.;
    // Keep the first rows anchored below the button as the library grows.
    // On compact screens allow the original twelve-row picker to move up.
    let anchor_y = at.y + 11.;
    let available = (bounds.bottom() - anchor_y)
        .max(12. * 29. + 23.)
        .min(bounds.height());
    let size = vec2(318., (grid_height + 23.).min(available));
    let left =
        (at.x - size.x / 2.).clamp(bounds.left(), (bounds.right() - size.x).max(bounds.left()));
    let top = anchor_y.min(bounds.bottom() - size.y).max(bounds.top());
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
            let viewport = body.shrink2(vec2(1., 7.));
            let mut grid = ui.new_child(egui::UiBuilder::new().max_rect(viewport));
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut grid, |ui| {
                    let (area, _) = ui.allocate_exact_size(vec2(306., grid_height), Sense::hover());
                    for index in 0..SessionIcon::COUNT {
                        let marker = SessionIcon::try_from(index).unwrap();
                        let center = area.min
                            + vec2(
                                21. + (usize::from(index) % COLUMNS) as f32 * 30.,
                                14. + (usize::from(index) / COLUMNS) as f32 * 29.,
                            );
                        let region = Rect::from_center_size(center, vec2(30., 29.));
                        let name = label(lang, marker);
                        let item = hit(ui, region, &name).on_hover_text(name);
                        if item.hovered() || item.has_focus() {
                            ui.painter().rect_filled(region, 0., p.selected);
                        }
                        if ui.is_rect_visible(region) {
                            paint(ui, center, marker);
                        }
                        if item.clicked() {
                            *icon = Some(marker);
                            ui.close();
                        }
                    }
                });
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
fn saved_brand_ids_keep_their_localized_labels() {
    for (id, en, zh) in [
        (159, "Vim", "Vim"),
        (160, "Tencent", "腾讯"),
        (161, "Alibaba", "阿里巴巴"),
        (162, "Meituan", "美团"),
        (163, "JD.com", "京东"),
        (164, "Baidu", "百度"),
        (179, "Zhipu AI", "智谱"),
        (180, "Facebook", "Facebook（脸书）"),
        (181, "Instagram", "Instagram（Ins）"),
        (182, "TikTok", "TikTok"),
        (183, "Meta", "Meta"),
    ] {
        let icon = SessionIcon::try_from(id).unwrap();
        assert_eq!(label(Language::English, icon), en);
        assert_eq!(label(Language::SimplifiedChinese, icon), zh);
    }
}

#[test]
fn palette_has_labels_for_every_stored_value() {
    assert_eq!(
        SessionIcon::COUNT as usize,
        DEVICON_START + devicon::NAMES.len() + devicon::BRANDS.len()
    );
    for language in [Language::English, Language::SimplifiedChinese] {
        let names: std::collections::HashSet<_> = (0..SessionIcon::COUNT)
            .map(|i| label(language, SessionIcon::try_from(i).unwrap()))
            .collect();
        assert_eq!(names.len(), SessionIcon::COUNT as usize);
    }
}

#[test]
fn one_x_sheets_cover_the_original_markers_in_palette_order() {
    for sheet in [&*ROWS, &*REDUCED] {
        for index in 0..DEVICON_START as u8 {
            let icon = tile(sheet, SessionIcon::try_from(index).unwrap());
            assert_eq!(icon.size, [16, 16]);
            assert!(icon.pixels.iter().any(|p| p.a() > 130), "marker {index}");
            // Every channel stays within its premultiplied alpha.
            let fits = |p: &egui::Color32| p.r().max(p.g()).max(p.b()) <= p.a();
            assert!(icon.pixels.iter().all(fits), "marker {index}");
        }
    }
    let gold = SessionIcon::try_from(10).unwrap();
    assert_eq!(tile(&ROWS, gold)[(8, 8)], hex(COLORS[1].0));
    assert_eq!(tile(&REDUCED, gold)[(8, 8)], hex(COLORS[1].0));
    assert_eq!(for_shell("zsh").index(), 49);
}
