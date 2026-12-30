use super::*;
use crate::ui::correction::{Accept, Correction, Review};
use egui::{Align2, RichText};

// Walk from the caret to the token using terminal cell widths. Check against
// the rendered tiles as well: a prompt redraw, folding or a resize can change
// the coordinates, and an invisible hint must never take Tab.
fn underline(m: Metrics, screen: &Screen, caret: Rect, check: &Correction) -> Option<Vec<Rect>> {
    let issue = check.issue.as_ref()?;
    let input = &check.source;
    let cursor = input.edit_cursor.unwrap_or(input.text.len());
    let start = issue.range.start;
    let width = |text: &str| text.chars().filter_map(|c| c.width()).sum::<usize>();
    let (col, row, _) = m.at(caret.center());
    let offset = row * m.cols + col;
    let index = if cursor >= start {
        offset.checked_sub(width(&input.text[start..cursor]))?
    } else {
        offset + width(&input.text[cursor..start])
    };
    let mut spans: Vec<Rect> = Vec::new();
    for (n, c) in input.text[issue.range.clone()].chars().enumerate() {
        let (row, col) = ((index + n) / m.cols, (index + n) % m.cols);
        if !screen
            .tiles
            .iter()
            .any(|t| t.row == row && t.col == col && t.cell.c == c)
        {
            return None;
        }
        let cell = m.rect(col, row, false);
        if col > 0
            && let Some(span) = spans.last_mut()
        {
            *span = span.union(cell);
        } else {
            spans.push(cell);
        }
    }
    Some(spans)
}

pub(super) fn draw(
    ui: &mut Ui,
    m: Metrics,
    screen: &Screen,
    s: &Session,
    check: &mut Correction,
    p: Palette,
) {
    let lang = crate::Language::current(ui.ctx());
    let paint = ui.painter_at(m.area);
    let clip = paint.clip_rect();
    let mut anchor = s.caret;
    let mut items = Vec::new();
    let mut tab = false;
    let mut clickable = false;
    let mut tooltip = "";
    if let Some(issue) = &check.issue
        && let Some(spans) = underline(m, screen, s.caret, check)
    {
        let color = if issue.option { p.amber } else { p.danger };
        anchor = spans[0];
        if check.underline {
            for span in spans {
                let points = (0..=(span.width() / 2.) as usize)
                    .map(|i| {
                        pos2(
                            span.left() + i as f32 * 2.,
                            span.bottom() - 1. - (i % 2) as f32 * 1.6,
                        )
                    })
                    .collect();
                paint.add(egui::Shape::line(points, Stroke::new(1.3_f32, color)));
            }
        }
        let label = match &issue.replacement {
            Some(fix) => {
                clickable = check.source.edit_cursor.is_some();
                tab = clickable
                    && check.source.tab.allows(issue.subcommand)
                    && issue.tab
                    && !check.preview;
                tooltip = if !clickable {
                    lang.pick(
                        "Update shell integration to apply edits",
                        "更新 Shell 集成后可替换",
                    )
                } else if issue.option {
                    lang.pick(
                        "Suggested option · Click to replace",
                        "疑似选项拼写错误，点击替换",
                    )
                } else {
                    lang.pick(
                        "Possible typo · Click to replace · Esc to dismiss",
                        "疑似拼写错误，点击替换，Esc 忽略",
                    )
                };
                format!("{} → {fix}", &check.source.text[issue.range.clone()])
            }
            None => lang.pick("Missing sort key", "缺少排序字段").to_string(),
        };
        items.push((label, color, false));
        if tab {
            items.push((
                lang.pick("Tab to fix", "Tab 修复").to_string(),
                p.text,
                false,
            ));
        }
    }
    match &check.review {
        Review::Ready(_) => items.push((
            lang.pick("AI suggestion", "AI 修改建议").into(),
            p.accent,
            true,
        )),
        Review::Loading(_) => items.push((
            lang.pick("AI checking…", "AI 检查中…").into(),
            p.muted,
            true,
        )),
        Review::Failed(_) => items.push((
            lang.pick("AI unavailable", "AI 检查失败").into(),
            p.muted,
            true,
        )),
        _ => (),
    }
    if items.is_empty() {
        return;
    }
    let items: Vec<_> = items
        .into_iter()
        .map(|(label, color, ai)| {
            (
                paint.layout_no_wrap(label, FontId::proportional(12.), color),
                color,
                ai,
            )
        })
        .collect();
    let width = items.iter().map(|(g, _, _)| g.size().x + 16.).sum::<f32>();
    let height = 24.;
    if width + 2. > clip.width() {
        return;
    }
    let x = anchor
        .left()
        .clamp(clip.left() + 1., clip.right() - width - 1.);
    let input = anchor.union(s.caret);
    let y = if input.bottom() + height + 4. <= clip.bottom() {
        input.bottom() + 3.
    } else {
        input.top() - height - 3.
    };
    let rect = Rect::from_min_size(pos2(x, y), vec2(width, height));
    if !clip.contains_rect(rect) {
        return;
    }
    check.visible = true;
    check.tab_visible = tab;
    paint.rect(
        rect,
        5.,
        p.raised,
        Stroke::new(1_f32, p.line),
        StrokeKind::Inside,
    );
    let mut x = rect.left();
    let mut accept = false;
    for (i, (g, color, ai)) in items.into_iter().enumerate() {
        let part = rect.with_min_x(x).with_max_x(x + g.size().x + 16.);
        let button = if ai {
            matches!(check.review, Review::Ready(_))
        } else {
            clickable
        };
        let sense = if button {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(part, ui.id().with(("correction", s.serial, i)), sense);
        if button && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            paint.rect_filled(part.shrink(1.), 4., p.hover);
        }
        if ai {
            if response.clicked() && button {
                check.preview = !check.preview;
            }
            if let Review::Failed(error) = &check.review {
                response.on_hover_text(error);
            }
        } else {
            accept |= clickable && response.clicked();
            if !tooltip.is_empty() {
                response.on_hover_text(tooltip);
            }
        }
        if i > 0 {
            paint.vline(x, part.shrink(5.).y_range(), Stroke::new(1_f32, p.line));
        }
        paint.galley(part.center() - g.size() * 0.5, g, color);
        x = part.right();
    }
    if accept {
        check.apply(s, Accept::Click);
    } else if check.preview
        && let Review::Ready(step) = &check.review
    {
        let bounds = ui.ctx().content_rect().shrink(6.);
        let avoid = rect.union(s.caret).union(anchor).expand(5.);
        let below = bounds.bottom() - avoid.bottom() > avoid.top() - bounds.top();
        let mut replace = false;
        egui::Area::new(egui::Id::new(("review", s.serial)))
            .order(egui::Order::Foreground)
            .pivot(if below {
                Align2::LEFT_TOP
            } else {
                Align2::LEFT_BOTTOM
            })
            .fixed_pos(if below {
                pos2(rect.left(), avoid.bottom())
            } else {
                pos2(rect.left(), avoid.top())
            })
            .constrain_to(bounds)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(p.raised)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.set_width(bounds.width().min(490.) - 24.);
                        egui::ScrollArea::vertical()
                            .max_height(bounds.height().min(320.) - 60.)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(lang.pick("Original", "原命令"))
                                        .small()
                                        .color(p.muted),
                                );
                                comparison(ui, &check.source.text, &step.command, p.danger);
                                ui.separator();
                                ui.label(
                                    RichText::new(lang.pick("Suggested command", "建议命令"))
                                        .small()
                                        .color(p.accent),
                                );
                                comparison(ui, &step.command, &check.source.text, p.accent);
                                ui.label(&step.explanation);
                            });
                        ui.horizontal(|ui| {
                            replace = ui.button(lang.pick("Replace only", "仅替换")).clicked();
                            if ui.button(lang.pick("Cancel", "取消")).clicked() {
                                check.preview = false;
                            }
                        });
                    });
            });
        if replace {
            check.apply(s, Accept::Preview);
        }
    }
}

// Highlight just the changed span. Trim common text at character boundaries,
// even when the replacement begins or ends inside a multi-byte word.
fn comparison(ui: &mut Ui, text: &str, other: &str, ink: Color32) {
    let prefix: usize = text
        .chars()
        .zip(other.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let suffix: usize = text[prefix..]
        .chars()
        .rev()
        .zip(other[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let end = text.len() - suffix;
    let mut job = egui::text::LayoutJob::default();
    for (part, background) in [
        (&text[..prefix], Color32::TRANSPARENT),
        (&text[prefix..end], ink.gamma_multiply(0.25)),
        (&text[end..], Color32::TRANSPARENT),
    ] {
        job.append(
            part,
            0.,
            egui::TextFormat {
                font_id: FontId::monospace(13.),
                color: ui.visuals().strong_text_color(),
                background,
                ..Default::default()
            },
        );
    }
    ui.add(egui::Label::new(job).wrap());
}
