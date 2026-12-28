use popups::session_info;

use super::{docks::Panel, popup, widgets::*, *};
use egui::{Align2, CentralPanel, Frame, Rect, RichText, Ui, pos2, vec2};
use egui_phosphor::regular as ico;

mod menubar;
mod menus;
mod popups;
mod search;
mod status;
mod tabs;

pub(super) use menus::ENGINES;

/// The address field of a split. Each one edits on its own.
pub(super) fn address_id(active: Option<u64>) -> egui::Id {
    egui::Id::new(("address-bar", active))
}

impl TerminalApp {
    pub(super) fn chrome(&mut self, ctx: &Context, p: Palette, pending: &mut Option<Command>) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(p.panel))
            .show(ctx, |ui| {
                let mut area = ui.max_rect();
                if self.docks.layout.menu {
                    let menu = top(&mut area, 33.);
                    self.menubar(ui, p, menu, pending);
                }
                let status = self.docks.layout.status.then(|| bottom(&mut area, 28.));
                if self.docks.layout.quick {
                    let quick = bottom(&mut area, self.command_bar.height(self.desk.active_id()));
                    self.quickbar(ui, p, quick, pending);
                }
                if self.find.is_some() {
                    let find = bottom(&mut area, 43.);
                    self.searchbar(ui, p, find);
                }
                self.work_area(ui, p, area, pending);
                if let Some(status) = status {
                    self.status(ui, p, status, pending);
                }
                self.reveal_tab = false;
            });
    }

    fn quickbar(&mut self, ui: &mut Ui, p: Palette, rect: Rect, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        let ui = &mut sub_ui(ui, rect, "quick");
        rule(ui, p, Rect::from_min_size(rect.min, vec2(rect.width(), 1.)));
        let pivot = rect.left_center() + vec2(25., 0.);
        let quick = rect
            .with_min_y(rect.top() + 1.)
            .with_max_x(rect.left() + 51.);
        let button = hit(ui, quick, lang.pick("Quick", "快速"));
        if button.hovered() && !p.dark {
            ui.painter().rect_filled(button.rect, 0., p.canvas);
        }
        let ink = if p.dark {
            p.muted
        } else {
            theme::hex(0xe62129)
        };
        icons::draw(ui, pivot, icons::Symbol::Tray, ink);
        if let Some(command) = popup::show(egui::Popup::menu(&button), p, || self.add_rows(false)) {
            *pending = Some(command);
        }
        let command = Rect::from_min_max(rect.min + vec2(51., 0.), rect.max - vec2(46., 0.));
        self.command_bar(ui, p, command);
        let config = tool(
            ui,
            p,
            rect.right_center() - vec2(29., 0.),
            ico::GEAR_SIX,
            lang.pick("Configure Quick Bar", "快捷栏配置"),
            12.,
        );
        if let Some(command) = popup::show(egui::Popup::menu(&config), p, || self.layout_rows()) {
            *pending = Some(command);
        }
        if tool(
            ui,
            p,
            rect.right_center() - vec2(10., 0.),
            ico::X,
            lang.pick(
                "Close Quick Bar and Command Input",
                "关闭快捷栏与命令输入框",
            ),
            10.,
        )
        .clicked()
        {
            *pending = Some(Command::ToggleQuick);
        }
    }

    pub(super) fn notice(&mut self, ctx: &Context, p: Palette) {
        if let Some((message, at)) = &self.notice {
            if at.elapsed() >= Duration::from_secs(3) {
                self.notice = None;
                return;
            }
            ctx.request_repaint_after(Duration::from_secs(3).saturating_sub(at.elapsed()));
            egui::Area::new("notice".into())
                .order(egui::Order::Tooltip)
                .anchor(Align2::CENTER_BOTTOM, vec2(0., -49.))
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::popup(ui.style())
                        .fill(p.raised)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_max_width(460.);
                            ui.label(RichText::new(message).color(p.text));
                        });
                });
        }
    }
}
