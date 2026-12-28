//! Search provider marks on a 16-point canvas.
use super::*;

#[derive(Clone, Copy, Hash)]
pub(in crate::ui) enum Engine {
    Google,
    Bing,
    Github,
    Stackoverflow,
    Wikipedia,
    DuckDuckGo,
}

impl Engine {
    // Premultiplied RGBA in enum order, followed by the selected variants.
    // The highlight is applied before reducing the SVG. Tinting the final
    // bitmap instead would also recolor the partially covered edge pixels.
    fn image(self, side: usize, selected: bool) -> egui::ColorImage {
        const COUNT: usize = 6;
        const SMALL: &[u8; COUNT * 2 * 16 * 16 * 4] =
            include_bytes!("../../../assets/icons/engines-16.rgba");
        const LARGE: &[u8; COUNT * 2 * 32 * 32 * 4] =
            include_bytes!("../../../assets/icons/engines-32.rgba");
        let data: &[u8] = if side == 16 { SMALL } else { LARGE };
        let stride = side * side * 4;
        let start = (self as usize + usize::from(selected) * COUNT) * stride;
        egui::ColorImage::from_rgba_premultiplied([side; 2], &data[start..start + stride])
    }

    pub(in crate::ui) fn paint(self, ui: &Ui, at: Pos2, selected: bool) {
        let side = if ui.ctx().pixels_per_point() <= 1. {
            16
        } else {
            32
        };
        let id = egui::Id::new(("engine", self, side, selected));
        bitmap(ui, Rect::from_center_size(at, vec2(16., 16.)), id, || {
            self.image(side, selected)
        });
    }
}

#[test]
fn provider_edges_stay_transparent_in_both_selection_states() {
    for side in [16, 32] {
        for engine in [
            Engine::Google,
            Engine::Bing,
            Engine::Github,
            Engine::Stackoverflow,
            Engine::Wikipedia,
            Engine::DuckDuckGo,
        ] {
            let normal = engine.image(side, false);
            let selected = engine.image(side, true);
            for icon in [&normal, &selected] {
                assert_eq!(icon[(0, 0)], Color32::TRANSPARENT);
                assert!(icon.pixels.iter().any(|p| (1..255).contains(&p.a())));
            }
            assert_ne!(normal.pixels, selected.pixels);
        }
    }
}
