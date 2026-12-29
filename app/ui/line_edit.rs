//! Single-line fields that scroll, select and draw their caret like Qt's
//! `QLineEdit`. Editing, the clipboard and the IME remain egui's.
use super::*;
use egui::{Color32, Id, Rect, Response, Shape, TextEdit, Ui, pos2, vec2};

/// What `QLineEdit` keeps between paints. Offsets are whole points.
#[derive(Clone, Default)]
struct Scroll {
    offset: f32,
    cursor: usize,
    text: String,
}

impl Scroll {
    /// `QLineEdit::paintEvent`: `caret` is the distance from the text's start.
    fn follow(&mut self, caret: f32, text: f32, view: f32) {
        let (caret, text) = (caret.round(), text.round() + 1.);
        if text <= view {
            self.offset = 0.;
        } else if caret - self.offset >= view {
            self.offset = caret - view + 1.;
        } else if caret < self.offset {
            self.offset = caret;
        } else if text - self.offset < view {
            self.offset = text - view + 1.;
        }
    }
}

/// Selected text in the original is translucent black on the system blue.
pub(super) const SELECTED_INK: Color32 = Color32::from_black_alpha(216);
pub(super) fn selection_colors(ui: &mut Ui) {
    let selection = &mut ui.visuals_mut().selection;
    selection.bg_fill = theme::hex(0xb3d7ff);
    selection.stroke.color = SELECTED_INK;
}

/// The text rectangle of a borderless field whose text starts at `top`.
pub(super) fn row(ui: &Ui, x: impl Into<egui::Rangef>, top: f32) -> Rect {
    let height = ui.fonts_mut(|f| f.row_height(&egui::FontId::monospace(12.)));
    Rect::from_x_y_ranges(x, top..=top + height)
}

/// Forget both egui's undo stack and our copy of the previous field's text.
pub(super) fn reset(ui: &Ui, id: Id) {
    ui.data_mut(|data| {
        data.remove::<egui::text_edit::TextEditState>(id);
        data.remove::<Scroll>(id);
    });
}

/// Show `edit` in `area`, the text's own rectangle inside the border.
/// `paper` is the background behind it and `length` its number of characters.
pub(super) fn show(
    ui: &mut Ui,
    area: Rect,
    paper: Color32,
    id: Id,
    length: usize,
    edit: TextEdit<'_>,
) -> Response {
    let mut scroll: Scroll = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    // egui keeps its own offset private. In a field wider than the text it is
    // always zero, so moving the field scrolls and keeps the pointer mapping.
    let width = area.width() + 16. * length as f32;
    let start = area.left() - scroll.offset;
    let wide = Rect::from_min_size(pos2(start, area.top()), vec2(width, area.height()));
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(wide).id_salt(id));
    ui.shrink_clip_rect(area.expand2(vec2(2., 3.)));
    selection_colors(&mut ui);
    let (layer, first) = (ui.layer_id(), next_shape(&ui));
    let mut out = edit
        .id(id)
        .frame(false)
        .margin(egui::Margin::ZERO)
        .vertical_align(egui::Align::Center)
        .min_size(vec2(0., area.height()))
        .desired_width(width)
        .show(&mut ui);
    let focused = out.response.has_focus();
    let range = out.state.cursor.char_range().filter(|_| focused);
    let text = out.galley.text();
    if let Some(range) = range {
        scroll.cursor = range.primary.index;
    } else if scroll.text != text {
        // `setText` leaves the cursor at the end.
        scroll.cursor = usize::MAX;
    }
    if scroll.text != text {
        scroll.text = text.to_owned();
    }
    let stops = stops(&ui, &out.galley);
    let caret = stops[scroll.cursor.min(stops.len() - 1)];
    let old = scroll.offset;
    scroll.follow(caret, stops[stops.len() - 1], area.width());
    let start = area.left() - scroll.offset;
    let shift = vec2(start - out.galley_pos.x, 0.);
    let point = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * point).round() / point;
    let (x, top) = (start + caret, area.center().y - 8.);
    let bar = Rect::from_min_max(
        pos2(snap(x), snap(top)),
        pos2(snap(x + 1.), snap(top + 16.)),
    );
    let stroke = ui.visuals().text_cursor.stroke;
    let selected = range.is_some_and(|range| !range.is_empty());
    let mut lit = false;
    ui.ctx().graphics_mut(|g| {
        let shapes = g.entry(layer);
        for i in first..shapes.next_idx().0 {
            shapes.mutate_shape(egui::layers::ShapeIdx(i), |item| match &mut item.shape {
                Shape::Text(t) => t.pos += shift,
                Shape::LineSegment { stroke: s, .. } if *s == stroke => {
                    // egui draws this line in the visible half of its blink.
                    lit = !selected;
                    item.shape = if lit {
                        Shape::rect_filled(bar, 0., inverted(paper))
                    } else {
                        Shape::Noop
                    };
                }
                _ => {}
            });
        }
    });
    if lit && !text.is_empty() {
        // Qt inverts the pixels under the caret, the glyph's included.
        let ink = out.galley.job.sections[0].format.color;
        ui.painter()
            .with_clip_rect(bar.intersect(ui.clip_rect()))
            .galley_with_override_text_color(
                pos2(start, out.galley_pos.y),
                out.galley.clone(),
                inverted(ink),
            );
    }
    if focused {
        ui.output_mut(|o| {
            if let Some(ime) = &mut o.ime {
                ime.rect = area;
                ime.cursor_rect = bar;
            }
        });
    }
    if old != scroll.offset {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, scroll));
    out.response.rect = area;
    out.response
}

fn next_shape(ui: &Ui) -> usize {
    ui.ctx()
        .graphics(|g| g.get(ui.layer_id()).map_or(0, |list| list.next_idx().0))
}

fn inverted(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_array();
    Color32::from_rgb(255 - r, 255 - g, 255 - b)
}

/// Caret positions, with the total width last.
fn stops(ui: &Ui, galley: &egui::Galley) -> Vec<f32> {
    #[cfg(target_os = "macos")]
    if let Some(stops) = ui
        .ctx()
        .with_plugin::<core_text::NativeText, _>(|font| font.stops(galley))
        .flatten()
    {
        return stops;
    }
    let _ = ui;
    let row = &galley.rows[0];
    let glyphs = row.glyphs.iter().map(|g| g.pos.x);
    glyphs.chain([row.size.x]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_scrolls_like_the_original() {
        let mut scroll = Scroll::default();
        // The end of a long text keeps one point for the caret.
        scroll.follow(700., 700., 340.);
        assert_eq!(scroll.offset, 361.);
        // Moving inside the view does not scroll. Leaving it does.
        scroll.follow(400., 700., 340.);
        assert_eq!(scroll.offset, 361.);
        scroll.follow(100., 700., 340.);
        assert_eq!(scroll.offset, 100.);
        // Shorter text returns to the start.
        scroll.follow(50., 200., 340.);
        assert_eq!(scroll.offset, 0.);
    }

    #[test]
    fn a_field_keeps_typing_selection_and_the_clipboard_while_scrolled() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        theme::setup(&ctx, crate::settings::Theme::Light);
        let mut text = "/home/demo/a-long-path/that/does/not/fit.txt".to_owned();
        let id = Id::new("field");
        let area = Rect::from_min_size(pos2(20., 20.), vec2(120., 16.));
        let frame = |text: &mut String, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let length = text.chars().count();
                        let edit = TextEdit::singleline(text).font(egui::FontId::monospace(12.));
                        show(ui, area, Color32::WHITE, id, length, edit).request_focus();
                    });
                },
            )
        };
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        frame(&mut text, vec![]);
        frame(&mut text, vec![key(Key::End, Modifiers::NONE)]);
        frame(&mut text, vec![Event::Text("中".into())]);
        assert!(text.ends_with("fit.txt中"));
        let offset = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<Scroll>(id)).unwrap().offset;
        frame(&mut text, vec![key(Key::A, Modifiers::COMMAND)]);
        let out = frame(&mut text, vec![Event::Copy]);
        assert!(
            out.platform_output.commands.iter().any(
                |c| matches!(c, egui::OutputCommand::CopyText(t) if t.starts_with("/home/demo"))
            )
        );
        frame(&mut text, vec![Event::Paste("short".into())]);
        frame(&mut text, vec![]);
        assert_eq!(text, "short");
        assert_eq!(offset(&ctx), 0.);
    }
}
