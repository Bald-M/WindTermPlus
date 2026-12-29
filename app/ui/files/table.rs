//! Header and rows share column widths and horizontal scroll position.
use super::*;
use crate::ui::popup::{self, Row, item};

/// A command of the context menu of a file.
#[derive(Clone, Copy)]
pub(super) enum Action {
    Refresh,
    Open,
    Edit,
    CopyDirectory,
    InsertDirectory,
    CopyName,
    CopyPath,
    InsertName,
    InsertPath,
}

/// Empty space has no entry of its own. Entries say whether they are directories.
fn file_rows(l: crate::Language, directory: Option<bool>, local: bool) -> Vec<Row<Action>> {
    use Action::*;
    let off = |en, zh, keys| item(l.pick(en, zh), keys, None);
    let entry = |action| directory.map(|_| action);
    let editable = local && cfg!(target_os = "macos") && directory == Some(false);
    vec![
        item(l.pick("Re&fresh", "刷新"), "", Refresh).icon().into(),
        Row::Rule,
        item(
            l.pick("&Open", "打开"),
            "",
            (directory == Some(true)).then_some(Open),
        )
        .into(),
        item(
            l.pick("Open With Default &Editor", "使用默认编辑器打开"),
            "",
            editable.then_some(Edit),
        )
        .into(),
        Row::Rule,
        off("&Remove", "移除", "Del").into(),
        off("Re&name...", "重命名…", "F2").into(),
        off("&Move To...", "移动到…", "F6").into(),
        Row::Rule,
        off("&Copy To...", "复制到…", "F3").into(),
        off("Copy &From...", "从…复制", "F4").into(),
        Row::Rule,
        item(
            l.pick("Copy &Directory Path", "复制目录路径"),
            "",
            CopyDirectory,
        )
        .into(),
        item(
            l.pick("Copy &Directory Path To Terminal", "复制目录路径到终端"),
            "",
            InsertDirectory,
        )
        .room("F7")
        .into(),
        Row::Rule,
        item(l.pick("&Copy Names", "复制名称"), "", entry(CopyName)).into(),
        item(l.pick("&Copy Paths", "复制路径"), "", entry(CopyPath))
            .room("Meta+Shift+C")
            .into(),
        item(
            l.pick("&Copy Names To Terminal", "复制名称到终端"),
            "",
            entry(InsertName),
        )
        .into(),
        item(
            l.pick("&Copy Paths To Terminal", "复制路径到终端"),
            "",
            entry(InsertPath),
        )
        .room("Meta+Shift+P")
        .into(),
        Row::Rule,
        off("&Property...", "属性…", "Alt+Return").into(),
    ]
}

// Empty views use uniform sections. With entries, allow 19 monospaced
// characters for the timestamp and stretch the last column. The original
// derives the name column from the width of a list that is not laid out yet.
// It hides the owner and group of local files.
fn column_widths(viewport: f32, size_chars: Option<usize>) -> [f32; 5] {
    let mut widths = if let Some(chars) = size_chars {
        let size = (chars as f32 * theme::UI_ADVANCE).ceil() + 10.;
        [167., 147., 147., size.max(52.), 100.]
    } else {
        [100.; 5]
    };
    widths[4] += (viewport - widths.iter().sum::<f32>()).max(0.);
    widths
}

impl Entry {
    fn paint(
        &self,
        ui: &Ui,
        p: Palette,
        response: &egui::Response,
        selected: bool,
        name: &str,
        widths: [f32; 5],
    ) {
        let lang = crate::Language::current(ui.ctx());
        let row = response.rect;
        let highlight = !p.dark && selected && response.has_focus();
        let ink = if selected { p.tree_ink() } else { p.text };
        let label = |rect, value: &str, ink| {
            if highlight {
                highlighted_label(ui, rect, value, ink);
            } else {
                clipped(ui, rect, value, 12., ink);
            }
        };
        let mut x = row.left();
        let cells = widths.map(|width| {
            let cell = row.with_min_x(x).with_max_x(x + width);
            x += width;
            cell
        });
        if ui.is_rect_visible(cells[0]) {
            let center = row.left_center() + vec2(14., 0.);
            let (symbol, fallback, tint) = if self.directory {
                (
                    icons::ColorSymbol::Folder,
                    ico::FOLDER,
                    theme::hex(0x54d2ff),
                )
            } else {
                // A link shows no type of its own.
                let extension = if self.symlink { "" } else { &self.extension };
                (
                    icons::ColorSymbol::File(extension, self.executable()),
                    ico::FILE,
                    p.muted,
                )
            };
            let inactive = !p.dark && selected && !response.has_focus();
            icons::color_symbol_on(
                ui,
                center,
                symbol,
                fallback,
                tint,
                inactive.then_some(p.selected),
            );
            let area = cells[0]
                .with_min_x(row.left() + 25.)
                .with_max_x(cells[0].right() - 5.);
            label(area, &shortened(name, area.width()), p.tree_ink());
        }
        let cell = |n: usize, value: &str| {
            label(cells[n].shrink2(vec2(5., 0.)), value, ink);
        };
        if ui.is_rect_visible(cells[1])
            && let Some(time) = self.modified
        {
            let date = chrono::DateTime::<chrono::Local>::from(time).format("%Y/%m/%d %H:%M:%S");
            cell(1, &date.to_string());
        }
        if ui.is_rect_visible(cells[2]) {
            cell(2, self.kind(lang));
        }
        if ui.is_rect_visible(cells[3]) && self.size.is_some() {
            let left = cells[3].right() - 5. - theme::ui_width(&self.size_label);
            label(cells[3].with_min_x(left), &self.size_label, ink);
        }
        if ui.is_rect_visible(cells[4]) {
            cell(4, &self.permissions(lang));
        }
    }
}

impl Files {
    pub(super) fn table(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut rect: Rect,
        mut under: egui::Response,
    ) -> (Option<PathBuf>, Option<PathBuf>, Option<(Action, PathBuf)>) {
        let lang = crate::Language::current(ui.ctx());
        if self.sort.column == Column::Kind && self.sort.language != lang {
            self.resort(lang);
        }
        let mut insert = None;
        let mut enter = None;
        let mut chosen = None;
        // Leave one point between the list frame and the footer.
        rect.max.y -= 1.;
        let frame = rect;
        let header = top(&mut rect, 21.);
        if rect.height() <= 1. || rect.width() <= 2. {
            return (None, None, None);
        }
        rect.min.x += 1.;
        rect.max -= vec2(1., 1.);
        let ui = &mut sub_ui(ui, frame, "file-table");
        let (border, stroke) = if ui.ctx().pixels_per_point() > 1. {
            (
                Rect::from_min_max(frame.min, frame.max - vec2(1., 1.)),
                egui::StrokeKind::Middle,
            )
        } else {
            (frame, egui::StrokeKind::Inside)
        };
        ui.painter().rect_stroke(
            border,
            0.,
            egui::Stroke::new(
                1_f32,
                egui::Color32::from_gray(if p.dark { 22 } else { 182 }),
            ),
            stroke,
        );
        if p.canvas != p.panel {
            ui.painter().rect_filled(rect, 0., p.canvas);
        }
        let list = &mut sub_ui(ui, rect, "entries");
        list.spacing_mut().item_spacing = egui::Vec2::ZERO;
        dock_scrollbars(list, p);
        if let Some(error) = &self.error {
            list.colored_label(p.danger, error.text(lang));
            return (None, None, None);
        }
        // The file-list scrollbar spans the header. Keep the horizontal
        // track clear of it when both axes need to scroll.
        let thickness = list.spacing().scroll.bar_width;
        let minimum: f32 = column_widths(0., self.size_chars).iter().sum();
        let height = self.entries.len() as f32 * ROW_HEIGHT;
        let vertical = height > rect.height()
            || (minimum > rect.width() && height > rect.height() - thickness);
        let width = rect.width() - if vertical { thickness } else { 0. };
        let horizontal = minimum > width;
        let mut bars = frame.shrink(1.);
        bars.max.x -= if vertical { thickness } else { 0. };
        bars.max.y -= if horizontal { thickness } else { 0. };
        let bars = Rect::from_min_max(bars.min, bars.max.max(bars.min));
        list.set_clip_rect(frame.shrink(1.).intersect(ui.clip_rect()));
        let (offset, widths) = ScrollArea::both()
            .scroll_source(widgets::NO_DRAG)
            .id_salt(&self.directory)
            .scroll_bar_rect(bars)
            .auto_shrink([false, false])
            .min_scrolled_height(0.)
            .min_scrolled_width(0.)
            .show_viewport(list, |ui, view| {
                let widths = column_widths(view.width(), self.size_chars);
                let table_width: f32 = widths.iter().sum();
                let horizontal = DockScroll::pixels(view.width(), table_width);
                let vertical =
                    DockScroll::table(view.height(), self.entries.len(), header.height() - 1.);
                if horizontal.extent > view.width() {
                    ui.set_width(horizontal.extent);
                }
                ui.set_height(vertical.extent);
                let x = horizontal.offset(view.left());
                let y = vertical.offset(view.top());
                let first = (y / ROW_HEIGHT).floor() as usize;
                let end = ((y + view.height()) / ROW_HEIGHT).ceil() as usize;
                let origin = rect.min - vec2(x, y % ROW_HEIGHT);
                let area =
                    Rect::from_min_size(origin, vec2(table_width, view.height() + ROW_HEIGHT));
                let ui = &mut sub_ui(ui, area, "rows");
                ui.shrink_clip_rect(Rect::from_min_size(rect.min, view.size()));
                ui.skip_ahead_auto_ids(first);
                for index in first..end.min(self.entries.len()) {
                    let entry = &self.entries[index];
                    let label = entry.path.file_name().unwrap_or_default().to_string_lossy();
                    let r = list_row(ui, p, &label, self.selected == Some(index));
                    if r.clicked() {
                        self.selected = Some(index);
                        r.request_focus();
                    }
                    if double_click(&r, &entry.path) {
                        if entry.directory {
                            enter = Some(entry.path.clone())
                        } else {
                            insert = Some(entry.path.clone())
                        }
                    }
                    entry.paint(ui, p, &r, self.selected == Some(index), &label, widths);
                    let menu = egui::Popup::context_menu(&r);
                    if let Some(action) = popup::show(menu, p, || {
                        file_rows(lang, Some(entry.directory), self.socket.is_none())
                    }) {
                        chosen = Some((action, entry.path.clone()));
                    }
                    if r.secondary_clicked() {
                        self.selected = Some(index);
                        r.request_focus();
                    }
                    r.on_hover_text(entry.path.to_string_lossy());
                }
                (x, widths)
            })
            .inner;
        if vertical && horizontal {
            let corner = Rect::from_min_max(bars.max, frame.max - vec2(1., 1.));
            ui.painter().rect_filled(corner, 0., p.panel);
            // The upper and left lines are a point wide in the dark theme and a
            // pixel in the light one. The frame continues below on a dense screen.
            let pixel = 1. / ui.ctx().pixels_per_point();
            let (gray, width) = if p.dark { (22, 1.) } else { (188, pixel) };
            let start = corner.min + egui::Vec2::splat(pixel - width);
            let fill = |area: Rect, gray: u8| {
                let ink = egui::Color32::from_gray(gray);
                ui.painter().rect_filled(area, 0., ink);
            };
            fill(
                Rect::from_min_max(start, egui::pos2(corner.right(), start.y + width)),
                gray,
            );
            fill(
                Rect::from_min_max(start, egui::pos2(start.x + width, corner.bottom())),
                gray,
            );
            if pixel < 1. {
                let frame = if p.dark { 22 } else { 182 };
                fill(corner.with_min_y(corner.bottom() - pixel), frame);
                fill(corner.with_min_x(corner.right() - pixel), frame);
            }
        }
        let table_width: f32 = widths.iter().sum();
        let mut x = header.left() - offset;
        let mut split = x;
        let dividers: [f32; 4] = std::array::from_fn(|i| {
            split += widths[i];
            split
        });
        // A scrolled column can lie outside the table viewport. Clip the
        // gradient, caption, click target and divider to the same interior.
        let columns = header.shrink2(vec2(1., 0.)).with_max_x(bars.right());
        let ui = &mut sub_ui(ui, columns, "columns");
        // Widths describe the interior. The gradient spans the frame,
        // with one point on each side clipped by the header viewport.
        let band = header.with_min_x(x).with_max_x(x + table_width + 2.);
        table_header(ui, p, band, &dividers);
        let headings = [
            (Column::Name, lang.pick("Name", "名称")),
            (Column::Modified, lang.pick("Date Modified", "修改时间")),
            (Column::Kind, lang.pick("Type", "类型")),
            (Column::Size, lang.pick("Size", "大小")),
            (Column::Permissions, lang.pick("Permissions", "权限")),
        ];
        for ((column, label), width) in headings.into_iter().zip(widths) {
            let area =
                Rect::from_min_size(egui::pos2(x, header.top()), vec2(width, header.height()));
            let button = hit(ui, area, label);
            if button.clicked() {
                self.sort.descending = self.sort.column == column && !self.sort.descending;
                self.sort.column = column;
                self.resort(lang);
                ui.ctx().request_repaint();
            }
            if button.hovered() {
                ui.painter().rect_filled(area.shrink(1.), 0., p.hover);
            }
            let sorted = self.sort.column == column;
            let title = area
                .with_min_x(area.left() + 3.)
                .with_max_x(area.right() - if sorted { 15. } else { 2. })
                .translate(vec2(0., 0.5));
            clipped(ui, title, label, 12., p.text);
            if sorted {
                icons::sort_arrow(
                    ui,
                    area.right_center() - vec2(8., 1.),
                    self.sort.descending,
                    p.text,
                );
            }
            x += width;
            under = under.union(button);
        }
        // The heading, the footer and the empty space share one menu.
        let menu = egui::Popup::context_menu(&under);
        if let Some(action) = popup::show(menu, p, || file_rows(lang, None, self.socket.is_none()))
        {
            chosen = Some((action, self.directory.clone()));
        }
        (enter, insert, chosen)
    }
}

#[test]
fn file_selection_follows_clicks_and_focus_instead_of_pointer_motion() {
    use egui::pos2;
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("sample.txt"), "test").unwrap();
    for dark in [true, false] {
        let ctx = egui::Context::default();
        let p = Palette::new(dark);
        let mut files = Files {
            entries: list(dir.path(), false).unwrap(),
            ..Default::default()
        };
        let table = Rect::from_min_size(pos2(16., 16.), vec2(712., 160.));
        let at = pos2(124., 49.);
        let mut frame = |pos, click| {
            let output = ctx.run(pointer_input(pos, click), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let under = ui.interact(table, ui.id(), egui::Sense::click());
                    files.table(ui, p, table, under);
                });
            });
            output
                .shapes
                .iter()
                .rev()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(r)
                        if r.rect.contains(at) && r.rect.height() == ROW_HEIGHT =>
                    {
                        Some(r.fill)
                    }
                    _ => None,
                })
        };
        let away = pos2(134., 285.);
        frame(away, false);
        assert_eq!(frame(at, false), None);
        frame(at, true);
        let focused = if dark { p.inactive_tab } else { p.line };
        assert_eq!(frame(away, false), Some(focused));
        frame(away, true);
        assert_eq!(frame(away, false), Some(p.selected));
        assert_eq!(files.selected, Some(0));
    }
}

#[test]
fn narrow_modified_header_keeps_the_sort_arrow_clear_of_the_label() {
    let ctx = egui::Context::default();
    let mut files = Files::default();
    files.sort.column = Column::Modified;
    let frame = Rect::from_min_size(egui::pos2(16., 16.), vec2(520., 160.));
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let under = ui.interact(frame, ui.id(), egui::Sense::click());
            files.table(ui, Palette::new(true), frame, under);
        });
    });
    let clip = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == "Date Modified" => Some(shape.clip_rect),
            _ => None,
        })
        .expect("visible date header");
    let right = frame.left() + 200.;
    assert!(clip.right() <= right - 12.);
    assert!(clip.width() > 75.);
}

#[test]
fn file_columns_stretch_the_last_section_only_after_the_minimum_width() {
    assert_eq!(column_widths(191., None), [100.; 5]);
    let fixed = [167., 147., 147., 68., 100.];
    assert_eq!(column_widths(191., Some(8)), fixed);
    assert_eq!(column_widths(700., Some(8))[4], 171.);
    assert_eq!(column_widths(700., Some(7))[3..], [61., 178.]);
}
