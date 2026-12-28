use super::*;
use crate::Language;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Open,
    Copy,
    Home,
}

impl Files {
    fn status(&self, lang: Language) -> String {
        if self.loading.is_some() {
            return lang.pick("Loading...", "正在读取…").to_owned();
        }
        let selected = self.selected.and_then(|i| self.entries.get(i));
        let mut status = if selected.is_some() {
            crate::language::local_format!(lang, "1/{} items", "1/{} 项", self.entries.len())
        } else {
            crate::language::local_format!(lang, "{} items", "{} 项", self.entries.len())
        };
        if self.total_size > 0 {
            status.push(' ');
            if let Some(entry) = selected.filter(|entry| entry.size.is_some()) {
                status.push_str(&entry.size_label);
                status.push('/');
            }
            status.push_str(&bytes(self.total_size));
        }
        status
    }

    pub(super) fn footer(&self, ui: &mut Ui, p: Palette, foot: Rect) -> Option<Action> {
        // Changing the tool count on selection must not renumber the file
        // rows between the first and second click of a double-click.
        let ui = &mut sub_ui(ui, foot, "file-footer");
        let lang = Language::current(ui.ctx());
        let mut status = self.status(lang);
        let width = if status.is_ascii() {
            theme::ui_width(&status)
        } else {
            ui.painter()
                .layout_no_wrap(status.clone(), egui::FontId::proportional(12.), p.text)
                .size()
                .x
        };
        let (offset, visible) = toolbar(foot.width(), width);
        let first = foot.left_center() + vec2(offset, -1.);
        let label = foot.with_max_x(first.x - 16.).translate(vec2(0., -0.5));
        if status.is_ascii() && width > label.width() {
            // The fixed-pitch English counter reserves exactly one cell for the ellipsis.
            let cells = (label.width() / theme::UI_ADVANCE) as usize;
            status.truncate(cells.saturating_sub(1));
            status.push('…');
        }
        clipped(ui, label, &status, 12., p.text);

        let tools = [
            (
                Action::Open,
                ico::FOLDER_OPEN,
                lang.pick("Open Local Shell Here", "在此目录打开本地终端"),
            ),
            (
                Action::Copy,
                ico::MAP_PIN,
                lang.pick("Copy Directory Path", "复制目录路径"),
            ),
            (
                Action::Home,
                ico::MAP_PIN_LINE,
                lang.pick("Go to Session Directory", "返回会话起始目录"),
            ),
        ];
        let mut action = None;
        for (i, &(item, icon, label)) in tools[..visible].iter().enumerate() {
            if tool(ui, p, first + vec2(26. * i as f32, 0.), icon, label, 16.).clicked() {
                action = Some(item);
            }
        }
        if visible < tools.len() {
            let center = foot.right_center() - vec2(8., 1.);
            let label = lang.pick("More Tools", "显示更多工具");
            let more =
                hit(ui, Rect::from_center_size(center, vec2(16., 24.)), label).on_hover_text(label);
            let ink = egui::Color32::from_gray(if p.dark { 80 } else { 126 });
            icons::draw(ui, center, icons::Symbol::Overflow, ink);
            egui::Popup::menu(&more).show(|ui| {
                for &(item, _, label) in &tools[visible..] {
                    if ui.button(label).clicked() {
                        action = Some(item);
                        ui.close();
                    }
                }
            });
        }
        action
    }
}

// Return the first tool's center and the number of tools on the bar.
// Keep the folder button visible and move the remaining actions into the menu.
fn toolbar(width: f32, label_width: f32) -> (f32, usize) {
    let first = label_width.ceil() + 16.;
    if width >= first + 68. {
        (width - 68., 3)
    } else if width >= first + 58. {
        (first, 2)
    } else if width >= first + 30. {
        (first, 1)
    } else {
        (width - 32., 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_shows_its_share_of_the_directory_totals() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["sample.txt", "other.txt"] {
            fs::write(dir.path().join(name), "data").unwrap();
        }
        let mut files = Files {
            entries: list(dir.path(), false).unwrap(),
            total_size: 8,
            ..Default::default()
        };
        assert_eq!(files.status(Language::English), "2 items 8 Bytes");
        files.selected = Some(1);
        assert_eq!(files.status(Language::English), "1/2 items 4 Bytes/8 Bytes");
        assert_eq!(
            files.status(Language::SimplifiedChinese),
            "1/2 项 4 Bytes/8 Bytes"
        );
    }

    #[test]
    fn narrow_filer_keeps_both_hidden_actions_in_the_overflow_menu() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("example"), "data").unwrap();
        let files = Files {
            entries: list(dir.path(), false).unwrap(),
            selected: Some(0),
            total_size: 4,
            ..Default::default()
        };
        let foot = Rect::from_min_size(egui::pos2(10., 10.), vec2(193., 30.));
        for (name, expected) in [
            ("Copy Directory Path", Action::Copy),
            ("Go to Session Directory", Action::Home),
        ] {
            let ctx = egui::Context::default();
            let frame = |click: Option<egui::Pos2>| {
                let raw = click
                    .map(|pos| pointer_input(pos, true))
                    .unwrap_or_default();
                let mut action = None;
                let out = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        action = files.footer(ui, Palette::new(true), foot);
                    });
                });
                (out, action)
            };
            frame(None);
            frame(Some(foot.right_center() - vec2(8., 1.)));
            frame(None);
            let (menu, _) = frame(None);
            let at = menu
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == name => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect(name);
            assert!(frame(Some(at)).1 == Some(expected), "{name}");
            assert!(!egui::Popup::is_any_open(&ctx));
        }
    }

    #[test]
    fn the_overflow_menu_reserves_space_for_the_first_tool_and_the_file_count() {
        let width = theme::ui_width("1/16 items 4 Bytes/64 Bytes");
        assert_eq!(toolbar(193., theme::ui_width("0 items")), (125., 3));
        assert_eq!(
            toolbar(193., theme::ui_width("16 items 64 Bytes")),
            (139., 1)
        );
        assert_eq!(toolbar(193., width), (161., 1));
        assert_eq!(toolbar(241., width), (211., 1));
        assert_eq!(toolbar(271., width), (211., 2));
        assert_eq!(toolbar(322., width), (254., 3));
    }
}
