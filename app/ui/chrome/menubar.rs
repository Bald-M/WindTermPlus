use super::*;
use crate::ui::popup;
use egui::Sense;

// macOS keeps the main window's two-row shadow when it moves to a 1x
// screen. Zooming inside the app leaves the backing scale unchanged.
fn downsampled_menu_shadow(ctx: &egui::Context) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let native = ctx.native_pixels_per_point();
    let key = egui::Id::new(("menu-shadow", ctx.viewport_id()));
    let retina = ctx.data_mut(|data| {
        let seen = data.get_temp_mut_or_default::<bool>(key);
        *seen |= native == Some(2.);
        *seen
    });
    retina && native == Some(1.) && ctx.pixels_per_point() == 1.
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn menu_shadow_distinguishes_a_cold_start_from_a_display_change() {
    let ctx = egui::Context::default();
    for (scale, expected) in [
        (1., false),
        (2., false),
        (1., true),
        (1., true),
        (2., false),
    ] {
        let mut raw = egui::RawInput::default();
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let _ = ctx.run(raw, |ctx| {
            assert_eq!(downsampled_menu_shadow(ctx), expected);
        });
    }
}

impl TerminalApp {
    pub(super) fn menubar(&self, ui: &mut Ui, p: Palette, r: Rect, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        use Command::*;
        let ui = &mut sub_ui(ui, r, "wind-menu");
        rule(
            ui,
            p,
            Rect::from_min_size(r.left_bottom() - vec2(0., 1.), vec2(r.width(), 1.)),
        );
        if downsampled_menu_shadow(ui.ctx()) {
            let shade = egui::Color32::from_gray(p.panel.r().saturating_sub(26));
            ui.painter()
                .rect_filled(r.with_max_y(r.top() + 1.), 0., shade);
        } else {
            title_shadow(ui, r, p.panel.r());
        }
        let menus = [
            lang.pick("Session", "会话"),
            lang.pick("Edit", "编辑"),
            lang.pick("Search", "搜索"),
            lang.pick("Selection", "选择"),
            lang.pick("Goto", "转到"),
            lang.pick("View", "查看"),
            lang.pick("Mode", "模式"),
            lang.pick("Tool", "工具"),
            lang.pick("Window", "窗口"),
            lang.pick("Help", "帮助"),
        ];
        let y = r.center().y;
        let english = lang == crate::Language::English;
        let mut x = r.left() + 4.;
        let mut buttons = Vec::new();
        for (n, label) in menus.iter().enumerate() {
            let width = if english {
                (label.len() as f32 * theme::UI_ADVANCE).ceil() + 14.
            } else {
                37.
            };
            let center = pos2(x + width * 0.5, y);
            x += width;
            let button = hit(ui, Rect::from_center_size(center, vec2(width, 28.)), label);
            let face = Rect::from_min_max(
                pos2(x - width + 3., r.top() + 7.),
                pos2(x - 3., r.top() + 27.),
            );
            let popup = egui::Popup::menu(&button).anchor(face).gap(0.);
            let hot = button.hovered() || popup.is_open();
            if hot {
                ui.painter().rect_filled(face, 0., p.accent);
            }
            text(
                ui,
                center - vec2(0., 0.5),
                Align2::CENTER_CENTER,
                label,
                12.,
                if hot { popup::hot_ink(p) } else { p.text },
            );
            let opened = popup.is_open();
            if let Some(command) = popup::show_menu_bar(popup, p, |_| (), || self.top_menu(n)) {
                *pending = Some(command);
            }
            buttons.push((egui::Popup::default_response_id(&button), opened));
        }
        // The arrow keys that no submenu used move along the bar.
        if let Some(n) = buttons.iter().position(|(_, open)| *open) {
            let step = ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, Key::ArrowRight) as usize
                    + i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft) as usize
                        * (menus.len() - 1)
            });
            if step > 0 && egui::Popup::is_id_open(ui.ctx(), buttons[n].0) {
                egui::Popup::open_id(ui.ctx(), buttons[(n + step) % menus.len()].0);
            }
        }
        let right = |x| pos2(r.right() - x, y);
        // On a narrow window retain all five tools as icon buttons.
        let compact = r.right() - x < if english { 260. } else { 208. };
        let (focus_x, focus_width, tunnel_x, tunnel_width, find_x) = if compact {
            (44., 24., 71., 24., 98.)
        } else if english {
            (79., 98., 172., 74., 224.)
        } else {
            (68., 78., 132., 49., 170.)
        };
        let layout = tool(
            ui,
            p,
            right(17.),
            ico::BROWSER,
            lang.pick("Window Layout", "窗口布局"),
            13.,
        );
        if let Some(command) = popup::show_menu_bar(
            popup::below(&layout, (0., 1.)),
            p,
            |_| (),
            || self.layout_rows(),
        ) {
            *pending = Some(command);
        }
        let focus = hit(
            ui,
            Rect::from_center_size(right(focus_x), vec2(focus_width, 24.)),
            lang.pick("Focus Mode", "专注模式"),
        );
        if focus.clicked() {
            *pending = Some(FocusMode);
        }
        let ink = if self.focus_mode.active() {
            p.on_accent
        } else {
            p.text
        };
        if self.focus_mode.active() || focus.hovered() {
            ui.painter().rect_filled(
                focus.rect,
                0.,
                if self.focus_mode.active() {
                    p.accent
                } else {
                    p.hover
                },
            );
        }
        icons::draw(
            ui,
            right(if compact {
                focus_x
            } else if english {
                119.
            } else {
                93.
            }) - vec2(0., 0.5),
            icons::Symbol::Focus,
            if self.focus_mode.active() {
                ink
            } else {
                p.tool_ink()
            },
        );
        if compact {
            focus.on_hover_text(lang.pick("Focus Mode", "专注模式"));
        } else {
            text(
                ui,
                right(if english { 109. } else { 60. }),
                if english {
                    Align2::LEFT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                lang.pick("Focus Mode", "专注模式"),
                12.,
                ink,
            );
        }
        let tunnels = hit(
            ui,
            Rect::from_center_size(right(tunnel_x), vec2(tunnel_width, 24.)),
            lang.pick("Tunnels", "隧道"),
        );
        icons::draw(
            ui,
            right(if compact {
                tunnel_x
            } else if english {
                199.
            } else {
                145.
            }) - vec2(0., 0.5),
            icons::Symbol::Tunnels,
            p.tool_ink(),
        );
        if compact {
            tunnels.clone().on_hover_text(lang.pick("Tunnels", "隧道"));
        } else {
            text(
                ui,
                right(if english { 189. } else { 124. }),
                if english {
                    Align2::LEFT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                lang.pick("Tunnels", "隧道"),
                12.,
                p.text,
            );
        }
        let head = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(166., 27.), Sense::hover());
            ui.painter().rect_filled(r, 0., p.canvas);
            let ink = if p.dark { 85 } else { 192 };
            ui.painter().rect_filled(
                r.with_min_y(r.bottom() - 1.),
                0.,
                egui::Color32::from_gray(ink),
            );
            let label = lang.pick("&Tunnels", "隧道");
            mnemonic(ui, r.left_top() + vec2(11., 13.), label, p.text);
        };
        let popup = popup::below(&tunnels, (-1., -1.5));
        if let Some(command) = popup::show_menu_bar(popup, p, head, || self.tunnel_rows()) {
            *pending = Some(command);
        }
        if tool(
            ui,
            p,
            right(find_x),
            ico::MAGNIFYING_GLASS,
            lang.pick("Find", "查找"),
            13.,
        )
        .clicked()
        {
            *pending = Some(Find);
        }
        let label = lang.pick("Always on Top", "窗口置顶");
        let pin = hit(
            ui,
            Rect::from_center_size(right(find_x + 24.), vec2(19., 21.)),
            label,
        );
        let (fill, ink) = if self.on_top {
            (Some(p.accent), p.on_accent)
        } else if pin.hovered() {
            (Some(p.hover), p.text)
        } else {
            (None, p.tool_ink())
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(pin.rect, 0., fill);
        }
        icons::draw(ui, pin.rect.center(), icons::Symbol::Pushpin, ink);
        if pin.clicked() {
            *pending = Some(ToggleOnTop);
        }
        pin.on_hover_text(self.cfg.hint(ToggleOnTop, label));
    }
}
