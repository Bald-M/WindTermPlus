//! The environment and search tables use the same two-column header.
use super::*;

pub(in crate::ui::dialogs) fn property_table(
    s: &Sheet<'_>,
    table: Rect,
    titles: [&str; 2],
    populated: bool,
) -> (Rect, f32) {
    let p = s.ui.painter();
    // Leave one point for each outer border and the recessed divider.
    let edge = ((table.width() - 3.) * 0.5).round();
    let head = table.with_max_y(table.top() + 21.);
    let foot = table.with_min_y(table.bottom() - 20.);
    p.rect_filled(table, 0., s.p.canvas);
    table_header(s.ui, s.p, head, &[head.left() + edge]);
    outline(s.ui, table, s.p.line);
    p.hline(
        table.x_range(),
        foot.top() - 0.5,
        Stroke::new(1_f32, s.p.line),
    );
    label(s.ui, head.left_top() + vec2(3., 11.), titles[0], s.p.text);
    label(
        s.ui,
        head.left_top() + vec2(edge + 3., 11.),
        titles[1],
        s.p.text,
    );
    for (offset, add) in [(10., true), (29., false)] {
        icons::table_sign(
            s.ui,
            foot.left_center() + vec2(offset, -0.5),
            add,
            populated,
        );
    }
    if populated {
        for (offset, down) in [(48.5, false), (67.5, true)] {
            icons::order_arrow(s.ui, foot.left_center() + vec2(offset, -0.5), down);
        }
    }
    let ink = if populated {
        s.p.text
    } else {
        disabled_text(s.p)
    };
    label(
        s.ui,
        foot.right_center() - vec2(53.125, 0.5),
        s.lang.pick("&Modify", "修改(&M)"),
        ink,
    );
    (foot, edge)
}
