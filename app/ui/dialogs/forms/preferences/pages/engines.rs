//! The list of search engines and the sheet that adds or changes one.
use super::*;
use crate::SearchEngine;
use crate::ui::{dialogs::panel, icons::Engine};
use egui::pos2;

const VISIBLE: usize = 10;

#[derive(Clone, Default)]
struct State {
    selected: usize,
    first: usize,
    wheel: f32,
    editor: Option<Editor>,
}

#[derive(Clone)]
struct Editor {
    /// The row being changed, or none for a new one.
    row: Option<usize>,
    engine: SearchEngine,
    focus: bool,
}

fn state_id() -> egui::Id {
    egui::Id::new("search-engines")
}

/// Forget the selection and an unfinished sheet when Preferences opens.
pub(in crate::ui) fn reset_engines(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<State>(state_id()));
}

fn provider(s: &Sheet<'_>, engine: &SearchEngine, at: egui::Pos2, selected: bool) {
    if let Some(mark) = Engine::of(&engine.url) {
        mark.paint(s.ui, at, selected);
    } else {
        let ink = theme::hex(0x6495ed);
        s.ui.painter().circle_filled(at, 3., ink);
    }
}

pub(super) fn show(s: &mut Sheet<'_>, engines: &mut Vec<SearchEngine>) {
    let l = s.lang;
    s.caption(0., 17., l.pick("Search &Engines", "搜索引擎(&E)"));
    let id = state_id();
    let mut state = s.ui.data(|d| d.get_temp::<State>(id)).unwrap_or_default();
    let table = Rect::from_min_size(s.at(0., 31.), vec2(s.width(), 244.));
    list(s, table, engines, &mut state);
    if let Some(mut editor) = state.editor.take() {
        match edit(s, &mut editor) {
            Some(true) => {
                state.selected = editor.row.unwrap_or(engines.len());
                if let Some(row) = editor.row.and_then(|row| engines.get_mut(row)) {
                    *row = editor.engine;
                } else {
                    engines.push(editor.engine);
                }
                state.reveal();
            }
            Some(false) => (),
            None => state.editor = Some(editor),
        }
    }
    s.ui.data_mut(|d| d.insert_temp(id, state));
}

impl State {
    fn reveal(&mut self) {
        self.first = self
            .first
            .clamp((self.selected + 1).saturating_sub(VISIBLE), self.selected);
    }
}

fn list(s: &mut Sheet<'_>, table: Rect, engines: &mut Vec<SearchEngine>, state: &mut State) {
    let l = s.lang;
    let p = s.ui.painter().clone();
    let hairline = (1. / s.ui.ctx().pixels_per_point()).clamp(0.5, 1.);
    let (foot, edge) = controls::property_table(
        s,
        table,
        [l.pick("Engine", "引擎"), l.pick("Query URL", "查询网址")],
        !engines.is_empty(),
    );
    state.selected = state.selected.min(engines.len().saturating_sub(1));
    let scroll = engines.len().saturating_sub(VISIBLE);
    if scroll > 0 && s.ui.rect_contains_pointer(table) {
        state.wheel -= s.ui.input(|i| i.smooth_scroll_delta.y) / 20.;
        let rows = state.wheel.trunc();
        state.wheel -= rows;
        state.first = state.first.saturating_add_signed(rows as isize);
    }
    state.first = state.first.min(scroll);
    let rule = egui::Color32::from_gray(if s.p.dark { 23 } else { 197 });
    let mut open = false;
    let rows = engines.iter().enumerate().skip(state.first).take(VISIBLE);
    let count = rows.len() as f32;
    for (n, (i, engine)) in rows.enumerate() {
        let y = 51. + n as f32 * 20.;
        let row = Rect::from_min_size(s.at(1., y), vec2(s.width() - 2., 20.));
        let response = hit(s.ui, row, &engine.name);
        // Egui also reports a double click for quick clicks on two different rows.
        open |= response.double_clicked() && i == state.selected;
        if response.clicked() {
            state.selected = i;
            response.request_focus();
        }
        let selected = i == state.selected;
        let bg = if selected && response.has_focus() {
            s.p.focused_selection()
        } else if selected {
            egui::Color32::from_gray(if s.p.dark { 46 } else { 207 })
        } else {
            s.p.canvas
        };
        response.on_hover_text(&engine.url);
        let cells = row.with_min_y(row.top() + 1.);
        for (start, end) in [(1., edge), (edge + 1., s.width() - 2.)] {
            let cell = cells
                .with_min_x(table.left() + start)
                .with_max_x(table.left() + end);
            p.rect_filled(cell, 0., bg);
        }
        p.rect_filled(
            Rect::from_min_size(row.left_bottom(), vec2(row.width() - 1., hairline)),
            0.,
            rule,
        );
        provider(s, engine, row.left_center() + vec2(13., 0.), selected);
        let cell_label = |cell, value: &str| {
            if !s.p.dark && selected {
                highlighted_label(s.ui, cell, value, s.p.tree_ink());
            } else {
                clipped(s.ui, cell, value, 12., s.p.text);
            }
        };
        cell_label(
            row.with_min_x(row.left() + 27.)
                .with_max_x(table.left() + edge),
            &engine.name,
        );
        let query = row
            .with_min_x(table.left() + edge + 6.)
            .with_max_x(row.right() - 1.);
        // Elide in logical columns. Egui rounds advances differently on the
        // 1x and 2x grids.
        let columns = ((query.width() - 5.) / theme::UI_ADVANCE) as usize;
        cell_label(query, &elide(&engine.url, columns, crate::Elide::Right));
    }
    if count > 0. {
        for x in [edge, s.width() - 2.] {
            let size = vec2(hairline, 20. * count - 1. + hairline);
            p.rect_filled(Rect::from_min_size(s.at(x, 52.), size), 0., rule);
        }
    }

    let last = engines.len().saturating_sub(1);
    let at = state.selected;
    let any = !engines.is_empty();
    let button = |s: &mut Sheet<'_>, x: f32, width: f32, name, enabled| {
        let r = Rect::from_min_size(pos2(x, foot.top()), vec2(width, foot.height()));
        hit(s.ui, r, name).on_hover_text(name).clicked() && enabled
    };
    let left = foot.left();
    if button(
        s,
        left + 1.,
        19.,
        l.pick("Add", "添加"),
        engines.len() < SearchEngine::MAX,
    ) {
        state.editor = Some(Editor {
            row: None,
            engine: SearchEngine {
                name: String::new(),
                url: String::new(),
                other: Default::default(),
            },
            focus: true,
        });
    }
    if button(s, left + 20., 19., l.pick("Remove", "删除"), any) {
        engines.remove(at);
        state.selected = at.min(engines.len().saturating_sub(1));
    }
    if button(s, left + 39., 19., l.pick("Move Up", "上移"), any && at > 0) {
        engines.swap(at, at - 1);
        state.selected = at - 1;
    }
    if button(
        s,
        left + 58.,
        19.,
        l.pick("Move Down", "下移"),
        any && at < last,
    ) {
        engines.swap(at, at + 1);
        state.selected = at + 1;
    }
    let modify = button(s, foot.right() - 62., 61., l.pick("Modify", "修改"), any);
    if modify || open {
        state.editor = Some(Editor {
            row: Some(at),
            engine: engines[at].clone(),
            focus: true,
        });
    }
    if state.selected != at {
        state.reveal();
    }
}

/// Whether the sheet is on screen in this frame.
pub(in crate::ui::dialogs) fn editing_engine(ctx: &egui::Context) -> bool {
    let shown = ctx.data(|d| d.get_temp::<u64>(egui::Id::new("search-engine")));
    shown == Some(ctx.cumulative_frame_nr())
}

/// Returns whether to accept the sheet once it closes.
fn edit(s: &mut Sheet<'_>, editor: &mut Editor) -> Option<bool> {
    let (l, p) = (s.lang, s.p);
    let ctx = s.ui.ctx().clone();
    let id = egui::Id::new("search-engine");
    let screen = ctx.content_rect();
    // Centered over Preferences, which allows for the title bar of the window.
    let offset = (screen.height() - 570.).clamp(0., 28.) / 2.;
    let area = egui::Modal::default_area(id).anchor(Align2::CENTER_CENTER, vec2(0., -offset));
    let size = vec2(592_f32.min(screen.width() - 24.), 150.);
    let mut accepted = None;
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(id, frame));
    let response = egui::Modal::new(id)
        .area(area)
        .frame(Frame::NONE)
        .backdrop_color(egui::Color32::TRANSPARENT)
        .show(&ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
            let style = panel::Style::Nested;
            ui.painter()
                .with_clip_rect(screen)
                .add(panel::shadow(ui, r, style));
            ui.painter().add(panel::background(ui, r, p.raised, style));
            panel::rim(ui, r);
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(11., 0.))));
            let s = &mut Sheet::new(ui, p, 150.);
            s.caption(0., 19., l.pick("&Search engine:", "搜索引擎:(&S)"));
            let field = s.row(0., 33., s.width());
            let name = s.edit(
                field.with_max_x(field.right() - 32.),
                &mut editor.engine.name,
                "",
                false,
            );
            if std::mem::take(&mut editor.focus) {
                name.request_focus();
            }
            let divider = field.right() - 32.;
            // The name and its mark share one frame.
            s.ui.painter().rect_filled(
                Rect::from_x_y_ranges(divider - 1. ..=divider, field.shrink(1.).y_range()),
                0.,
                p.canvas,
            );
            if !p.dark {
                let inside = field.shrink(1.);
                let mark = inside.with_min_x(divider);
                s.ui.painter().rect_filled(mark, 0., p.canvas);
            }
            let ink = if name.has_focus() { p.accent } else { p.line };
            controls::outline(s.ui, field, ink);
            s.divider(field, divider);
            provider(
                s,
                &editor.engine,
                pos2(field.right() - 15., field.center().y),
                false,
            );
            s.explain(
                field.with_min_x(divider + 2.),
                l.pick("The icon follows from the address.", "图标由网址自动决定。"),
            );
            s.caption(
                0.,
                71.,
                l.pick(
                    "&URL with {q} in place of query:",
                    "网址，用 {q} 代替查询内容:(&U)",
                ),
            );
            let url = s.edit(s.row(0., 85., s.width()), &mut editor.engine.url, "", false);
            let valid = editor.engine.is_valid();
            let ok = Rect::from_min_size(s.at(s.width() - 80., 115.), vec2(80., 24.));
            let cancel = ok.translate(vec2(-86., 0.));
            let name = l.pick("Cancel", "取消");
            if controls::button(s.ui, p, cancel, name, false, true).clicked() {
                accepted = Some(false);
            }
            let button = controls::button(s.ui, p, ok, l.pick("OK", "确定"), valid, valid);
            let enter = url.lost_focus() && s.ui.input(|i| i.key_pressed(egui::Key::Enter));
            if valid && (button.clicked() || enter) {
                accepted = Some(true);
            }
            if !valid {
                button.on_hover_text(l.pick(
                    "Enter a name and a web address that contains {q}.",
                    "请输入名称和包含 {q} 的网址。",
                ));
            }
        });
    // A click outside must not discard what was typed.
    if accepted.is_none()
        && response.is_top_modal
        && !response.any_popup_open
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        accepted = Some(false);
    }
    accepted
}
