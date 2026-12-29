//! egui owns the scroll interaction. The tree moves by rows and the file
//! header by points, so their scrollable distances use different units.
use super::*;

pub(in crate::ui) const ROW_HEIGHT: f32 = 24.;

pub(in crate::ui) struct DockScroll {
    pub extent: f32,
    track: f32,
    steps: f32,
    unit: f32,
}

/// The shortest scroll bar thumb.
const THUMB: f32 = 20.;

impl DockScroll {
    pub fn rows(track: f32, count: usize) -> Self {
        Self::table(track, count, 0.)
    }

    pub fn table(track: f32, count: usize, header: f32) -> Self {
        if track < ROW_HEIGHT {
            return Self::pixels(track, count as f32 * ROW_HEIGHT);
        }
        Self::new(
            track,
            track + header,
            (track / ROW_HEIGHT).floor(),
            count as f32,
            ROW_HEIGHT,
        )
    }

    pub fn pixels(track: f32, width: f32) -> Self {
        Self::new(track, track, track, width, 1.)
    }

    fn new(track: f32, bar: f32, page: f32, total: f32, unit: f32) -> Self {
        // egui makes the thumb proportional to track / extent. Use the
        // native whole-point length so hit testing and drawing agree.
        // Keep a proportional range for long lists at the minimum size.
        let extent = if total <= page || track <= 0. {
            total * unit
        } else {
            let thumb = bar * page / total;
            if thumb < THUMB {
                track * total / page
            } else {
                track * bar / thumb.floor()
            }
        };
        Self {
            extent,
            track,
            steps: (total - page).max(0.),
            unit,
        }
    }

    pub fn offset(&self, position: f32) -> f32 {
        if self.extent <= self.track || self.track <= 0. {
            return 0.;
        }
        let ratio = (position / (self.extent - self.track)).clamp(0., 1.);
        (ratio * self.steps).round() * self.unit
    }
}

pub(in crate::ui) fn dock_scrollbars(ui: &mut Ui, p: Palette) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        bar_width: 8.,
        handle_min_length: THUMB,
        bar_inner_margin: 0.,
        bar_outer_margin: 0.,
        ..egui::style::ScrollStyle::solid()
    };
    let visuals = ui.visuals_mut();
    // The dark track is transparent. The handle crosses half a point of
    // the file-list frame, which must still show beneath the thumb.
    visuals.extreme_bg_color = if p.dark {
        Color32::TRANSPARENT
    } else {
        p.canvas
    };
    let gray = |v, light| {
        if p.dark {
            Color32::from_rgba_premultiplied(v, v, v, 45)
        } else {
            Color32::from_gray(light)
        }
    };
    visuals.widgets.inactive.bg_fill = gray(46, 175);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
    for style in [&mut visuals.widgets.hovered, &mut visuals.widgets.active] {
        style.bg_fill = gray(40, 135);
        style.corner_radius = egui::CornerRadius::ZERO;
    }
}

#[test]
fn scroll_ranges_count_complete_rows_but_allow_partial_rows_to_show() {
    for (track, length) in [(161., 120.), (153., 114.)] {
        let rows = DockScroll::rows(track, 8);
        assert!((track * track / rows.extent - length).abs() < 0.01);
        assert_eq!(rows.offset(0.), 0.);
        assert_eq!(rows.offset((rows.extent - track) / 2.), 24.);
        assert_eq!(rows.offset(rows.extent - track), 48.);
    }
    assert_eq!(DockScroll::rows(161., 6).offset(200.), 0.);
    assert_eq!(DockScroll::rows(14., 1).offset(50.), 10.);
    assert_eq!(DockScroll::rows(0., 0).offset(1.), 0.);
    let with_header = DockScroll::table(286., 16, 20.);
    assert!((306. * 286. / with_header.extent - 210.).abs() < 0.01);
    assert_eq!(with_header.offset(with_header.extent - 286.), 120.);
}

#[test]
fn file_scroll_range_preserves_the_last_column_and_handles_long_lists() {
    for (content, length) in [(500., 72.), (611., 59.)] {
        let x = DockScroll::pixels(191., content);
        assert!((191. * 191. / x.extent - length).abs() < 0.01);
        assert_eq!(x.offset(x.extent - 191.), content - 191.);
    }
    let rows = DockScroll::rows(161., 10_000);
    assert_eq!(rows.offset(rows.extent - 161.), 9_994. * 24.);
}
