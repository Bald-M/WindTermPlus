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
    /// The provider that an address belongs to, if its mark is known.
    pub(in crate::ui) fn of(url: &str) -> Option<Self> {
        let host = url.split_once("://")?.1.split(['/', '?', ':']).next()?;
        [
            ("google.com", Self::Google),
            ("bing.com", Self::Bing),
            ("github.com", Self::Github),
            ("stackoverflow.com", Self::Stackoverflow),
            ("wikipedia.org", Self::Wikipedia),
            ("duckduckgo.com", Self::DuckDuckGo),
        ]
        .into_iter()
        .find_map(|(domain, engine)| {
            let rest = host.strip_suffix(domain)?;
            (rest.is_empty() || rest.ends_with('.')).then_some(engine)
        })
    }

    // Premultiplied RGBA in enum order, followed by the selected variants.
    // The highlight is applied before reducing the SVG. Tinting the final
    // bitmap instead would also recolor the partially covered edge pixels.
    fn image(self, side: usize, selected: bool, native: bool) -> egui::ColorImage {
        const COUNT: usize = 6;
        const SMALL: &[u8; COUNT * 2 * 16 * 16 * 4] =
            include_bytes!("../../../assets/icons/engines-16.rgba");
        const LARGE: &[u8; COUNT * 2 * 32 * 32 * 4] =
            include_bytes!("../../../assets/icons/engines-32.rgba");
        const NATIVE: &[u8; COUNT * 2 * 16 * 16 * 4] =
            include_bytes!("../../../assets/icons/engines-native-16.rgba");
        let data: &[u8] = match (side, native) {
            (16, true) => NATIVE,
            (16, false) => SMALL,
            _ => LARGE,
        };
        let stride = side * side * 4;
        let start = (self as usize + usize::from(selected) * COUNT) * stride;
        egui::ColorImage::from_rgba_premultiplied([side; 2], &data[start..start + stride])
    }

    pub(in crate::ui) fn paint(self, ui: &Ui, at: Pos2, selected: bool) {
        let scale = ui.ctx().pixels_per_point();
        let side = if scale <= 1. { 16 } else { 32 };
        // Normal and selected marks have independent high-density caches.
        // After a move to 1×, a new state uses the native strike until it
        // too has been drawn at 2×. A cold 1× list keeps its original atlas.
        let history = egui::Id::new(("engine-scales", self, ui.visuals().dark_mode));
        let native = ui.data_mut(|data| {
            let seen = data.get_temp_mut_or_default::<[bool; 2]>(history);
            let state = usize::from(selected);
            seen[state] |= scale == 2.;
            side == 16 && !seen[state] && seen[1 - state]
        });
        let id = egui::Id::new(("engine", self, side, selected, native));
        bitmap(ui, Rect::from_center_size(at, vec2(16., 16.)), id, || {
            self.image(side, selected, native)
        });
    }
}

#[test]
fn switching_screens_preserves_cached_edges_but_rasterizes_new_selection_states() {
    let ctx = egui::Context::default();
    let sample = |scale: f32, selected| {
        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                Engine::Stackoverflow.paint(ui, pos2(24., 24.), selected);
            });
        });
        out.textures_delta.set.into_iter().find_map(|(_, delta)| {
            let egui::ImageData::Color(image) = delta.image;
            (image.size == [16, 16]).then(|| image[(9, 13)].to_array())
        })
    };
    sample(2., false);
    assert_eq!(sample(1., true), Some([224, 155, 104, 255]));
    sample(2., true);
    assert_eq!(sample(1., true), Some([106, 73, 49, 119]));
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
            let normal = engine.image(side, false, false);
            let selected = engine.image(side, true, false);
            for icon in [&normal, &selected] {
                assert_eq!(icon[(0, 0)], Color32::TRANSPARENT);
                assert!(icon.pixels.iter().any(|p| (1..255).contains(&p.a())));
            }
            assert_ne!(normal.pixels, selected.pixels);
        }
    }
}
