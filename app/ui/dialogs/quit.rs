//! The original asks before closing a window with open sessions, with "No" as
//! the default button. The choice to stop asking is only kept after "Yes".
use super::{controls::Sheet, *};
use egui::{Key, Modifiers, Rect};

pub(super) const SIZE: egui::Vec2 = vec2(398., 174.);

impl TerminalApp {
    pub(super) fn quit_dialog(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        p: Palette,
        silence: &mut bool,
    ) {
        let lang = self.cfg.language;
        // Positions are relative to the area below the title bar, inside the margin.
        let mut sheet = Sheet::new(ui, p, SIZE.y - 28. - 9.);
        icons::caution(sheet.ui, sheet.at(17., 19.));
        let message = lang.pick(
            "One or more sessions are opening,\nDo you want to close the current window?",
            "有一个或多个会话处于打开状态，\n是否关闭当前窗口？",
        );
        for (line, y) in message.lines().zip([24., 40.]) {
            sheet.caption(77., y, line);
        }
        let again = sheet.row(77., 56., 270.);
        sheet.check_at(
            again,
            lang.pick("Don't show this message again", "不再显示此消息"),
            silence,
        );
        let mut button = |x, name, default| {
            let r = Rect::from_min_size(sheet.at(x, 102.), vec2(80., 24.));
            controls::button(sheet.ui, p, r, name, default, true)
        };
        let yes = button(285., lang.pick("&Yes", "是(&Y)"), false);
        let no = button(199., lang.pick("&No", "否(&N)"), !yes.has_focus());
        if ctx.memory(|m| m.focused()).is_none() {
            no.request_focus();
        }
        let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if no.clicked() || pressed(Key::N) {
            ui.close();
        } else if yes.clicked() || pressed(Key::Y) {
            ui.close();
            if *silence {
                let mut cfg = self.cfg.clone();
                cfg.interface.confirm_quit = false;
                if let Err(e) = self.save(ctx, cfg) {
                    self.dialog = Some(Dialog::Error(e));
                    return;
                }
            }
            self.quit(ctx);
        }
    }
}
