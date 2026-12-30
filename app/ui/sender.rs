use super::{widgets::*, *};
use egui::{Align2, Rect, ScrollArea, TextEdit, Ui, vec2};
use egui_phosphor::regular as ico;

#[derive(Default)]
pub(super) struct Sender {
    text: String,
    hex: bool,
    options: Options,
    job: Option<Job>,
    pub focus: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Options {
    chars: bool,
    repeat: u16,
    interval: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            chars: false,
            repeat: 1,
            interval: 1.,
        }
    }
}

impl Options {
    pub fn summary(self, lang: crate::Language) -> String {
        crate::language::local_format!(
            lang,
            "{} × {} at {:.2}s intervals. Switching sessions or closing the sender stops delivery.",
            "{}发送 {} 次，间隔 {:.2} 秒。切换会话或关闭发送栏将停止。",
            if self.chars {
                lang.pick("Character", "逐字符")
            } else {
                lang.pick("Line", "逐行")
            },
            self.repeat,
            self.interval
        )
    }
}

// Keep only a single copy of the reviewed text and pin it to the original pane.
struct Job {
    id: u64,
    message: String,
    start: usize,
    next: Instant,
    options: Options,
}

impl Job {
    fn new(id: u64, text: String, options: Options) -> Self {
        Self {
            id,
            message: text.replace("\r\n", "\n").replace('\r', "\n"),
            start: 0,
            next: Instant::now(),
            options,
        }
    }

    fn chunk(&mut self) -> Option<&str> {
        if self.options.repeat == 0 || self.message.is_empty() {
            return None;
        }
        let rest = &self.message[self.start..];
        let length = if self.options.chars {
            rest.chars().next()?.len_utf8()
        } else {
            rest.find('\n').map_or(rest.len(), |n| n + 1)
        };
        self.start += length;
        if self.start == self.message.len() {
            self.options.repeat -= 1;
            self.start = 0;
        }
        Some(&rest[..length])
    }
}

impl Sender {
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    pub fn start(&mut self, id: u64, text: String, options: Options) {
        self.job = Some(Job::new(id, text, options));
    }

    fn message(&self, lang: crate::Language) -> Result<String, &'static str> {
        if !self.hex {
            return Ok(self.text.clone());
        }
        let digits: Vec<_> = self
            .text
            .bytes()
            .filter(|b| !b.is_ascii_whitespace())
            .collect();
        if !digits.len().is_multiple_of(2) || !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err(lang.pick(
                "Enter hexadecimal digits in pairs.",
                "请填写成对的十六进制数字",
            ));
        }
        let bytes = digits
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                let digit = |b: u8| (b as char).to_digit(16).unwrap() as u8;
                digit(pair[0]) * 16 + digit(pair[1])
            })
            .collect();
        String::from_utf8(bytes).map_err(|_| {
            lang.pick(
                "Hex input must decode to UTF-8 text.",
                "仅支持 UTF-8 文本的十六进制编码",
            )
        })
    }
}

impl TerminalApp {
    pub(super) fn send_next(&mut self, ctx: &Context) {
        let Some(job) = &mut self.sender.job else {
            return;
        };
        let active = self.desk.active();
        if !self.docks.layout.bottom
            || !self.docks.layout.sending
            || self.desk.focused != Group::Main
            || self.desk.active_id() != Some(job.id)
            || !active.is_some_and(Pane::live)
            || self.dialog.is_some()
        {
            self.sender.job = None;
            return;
        }
        let Some(session) = active.and_then(|pane| pane.session.as_ref().ok()) else {
            return;
        };
        let now = Instant::now();
        if job.next <= now {
            if let Some(chunk) = job.chunk() {
                session.paste(chunk);
            }
            if job.options.repeat == 0 || job.message.is_empty() {
                self.sender.job = None;
                ctx.request_repaint();
                return;
            }
            job.next = now + Duration::from_secs_f64(job.options.interval);
        }
        ctx.request_repaint_after(job.next - now);
    }

    fn request_send(&mut self) {
        let lang = self.cfg.language;
        let value = match self.sender.message(lang) {
            Err(e) => return self.notify(e),
            Ok(s) if s.is_empty() => return,
            Ok(s) => s,
        };
        let Some(id) = self
            .desk
            .active_id()
            .filter(|id| self.desk.panes[id].live())
        else {
            return self
                .notify(lang.pick("Open a session in the main area first.", "请先打开主区会话"));
        };
        let options = self.sender.options;
        if command::review_paste(&value) || options.repeat > 1 || options.chars {
            self.dialog = Some(Dialog::Paste {
                id,
                text: value,
                delivery: Some(options),
            });
        } else {
            self.paste(value);
        }
    }

    fn sender_controls(&mut self, ui: &mut Ui) {
        let lang = self.cfg.language;
        ui.spacing_mut().item_spacing.x = 10.;
        ui.spacing_mut().interact_size.y = 23.;
        ui.radio_value(&mut self.sender.hex, false, lang.pick("Text", "文本(T)"));
        ui.radio_value(&mut self.sender.hex, true, "Hex(H)");
        let options = &mut self.sender.options;
        ui.label(lang.pick("By:", "按:"));
        ui.radio_value(&mut options.chars, false, lang.pick("Line", "逐行(L)"))
            .on_hover_text(lang.pick("Send by line", "逐行发送"));
        ui.radio_value(&mut options.chars, true, lang.pick("Char", "字符(C)"));
        ui.label(lang.pick("Count:", "计数:(C)"));
        ui.add_sized(
            [70., 23.],
            egui::DragValue::new(&mut options.repeat).range(1..=999),
        );
        ui.label(lang.pick("Interval:", "间隔:(I)"));
        ui.add_sized(
            [91., 23.],
            egui::DragValue::new(&mut options.interval)
                .speed(0.05)
                .range(0.01..=600.)
                .fixed_decimals(2)
                .suffix("s"),
        );
        ui.label(lang.pick("Target:", "目标:(T)"));
        let mut target = None;
        egui::ComboBox::from_id_salt("target")
            .width(114.)
            .selected_text(lang.pick("Current Session", "当前会话"))
            .show_ui(ui, |ui| {
                for tab in self.desk.tabs.iter().filter(|t| t.group == Group::Main) {
                    for id in tab.root.ids() {
                        let name = self.desk.panes[&id].target.name();
                        if ui
                            .selectable_label(
                                self.desk.active_id() == Some(id),
                                format!("{id}. {name}"),
                            )
                            .clicked()
                        {
                            target = Some(id);
                        }
                    }
                }
            });
        if let Some(id) = target {
            self.run(ui.ctx(), Command::Focus(id));
        }
        if self.desk.active_id().is_none()
            && ui
                .link(lang.pick("Open Local Shell", "打开本地终端"))
                .clicked()
        {
            self.run(ui.ctx(), Command::New);
        }
    }

    pub(super) fn sender_pane(&mut self, ui: &mut Ui, p: Palette, mut rect: Rect) {
        let lang = self.cfg.language;
        let bar = top(&mut rect, 33.);
        let ui = &mut sub_ui(ui, bar.union(rect), "sender");
        let button = |offset| bar.left_center() + vec2(offset, 0.);
        let mut send = false;
        for (x, glyph, color, label) in [
            (
                16.,
                "▶",
                0x209728,
                lang.pick("Send to Current Session", "发送到当前会话"),
            ),
            (42., "■", 0xce1126, lang.pick("Stop Sending", "停止发送")),
        ] {
            let response = hit(ui, Rect::from_center_size(button(x), vec2(25., 23.)), label);
            if response.hovered() {
                ui.painter().rect_filled(response.rect, 0., p.hover);
            }
            text(
                ui,
                button(x),
                Align2::CENTER_CENTER,
                glyph,
                12.,
                theme::hex(color),
            );
            if response.on_hover_text(label).clicked() {
                if x == 16. {
                    send = !self.sender.running();
                } else {
                    self.sender.job = None;
                }
            }
        }
        if tool(
            ui,
            p,
            button(68.),
            ico::PLUS,
            lang.pick("Add Line", "添加一行"),
            12.,
        )
        .clicked()
        {
            self.sender.text.push('\n');
        }
        if tool(
            ui,
            p,
            button(94.),
            ico::MINUS,
            lang.pick("Remove Last Line", "删除末行"),
            12.,
        )
        .clicked()
        {
            let start = self.sender.text.rfind('\n').unwrap_or(0);
            self.sender.text.truncate(start);
        }
        if tool(ui, p, button(120.), ico::X, lang.pick("Clear", "清空"), 12.).clicked() {
            self.sender.text.clear();
        }
        rule(ui, p, Rect::from_center_size(button(134.), vec2(1., 21.)));
        let options = Rect::from_min_max(bar.min + vec2(147., 4.), bar.max);
        let controls = &mut sub_ui(ui, options, "sender-controls");
        ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(controls, |ui| {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!self.sender.running(), |ui| self.sender_controls(ui));
                });
            });
        ui.painter().rect_filled(rect, 0., p.canvas);
        let editor = &mut sub_ui(ui, rect, "sender-area");
        ScrollArea::both()
            .auto_shrink([false, false])
            .show(editor, |ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                ui.horizontal_top(|ui| {
                    let font = egui::FontId::new(13., self.cfg.interface.font_face().family());
                    let height = ui.fonts_mut(|fonts| fonts.row_height(&font));
                    let lines = 1 + self.sender.text.matches('\n').count();
                    let (r, _) = ui.allocate_exact_size(
                        vec2(41., height * lines as f32),
                        egui::Sense::hover(),
                    );
                    for line in 0..lines {
                        text(
                            ui,
                            r.min + vec2(22., (line as f32 + 0.5) * height),
                            Align2::RIGHT_CENTER,
                            &(line + 1).to_string(),
                            13.,
                            theme::hex(0xff008f),
                        );
                    }
                    let id = ui.make_persistent_id("sender-text");
                    if std::mem::take(&mut self.sender.focus) {
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                    ui.add(
                        TextEdit::multiline(&mut self.sender.text)
                            .id(id)
                            .font(font)
                            .frame(false)
                            .margin(0)
                            .desired_width((rect.width() - 42.).max(100.))
                            .desired_rows(4),
                    );
                });
            });
        if send {
            self.request_send();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_mode_keeps_newlines_without_inventing_a_final_enter() {
        let options = Options {
            repeat: 2,
            ..Default::default()
        };
        let mut job = Job::new(42, "one\r\n你好".into(), options);
        assert_eq!(job.chunk(), Some("one\n"));
        assert_eq!(job.chunk(), Some("你好"));
        assert_eq!(job.chunk(), Some("one\n"));
        assert_eq!(job.chunk(), Some("你好"));
        assert_eq!(job.chunk(), None);
    }

    #[test]
    fn character_mode_sends_full_utf8_characters_and_rejects_invalid_hex() {
        let mut sender = Sender {
            hex: true,
            text: "E4 BD A0 21".into(),
            ..Default::default()
        };
        let options = Options {
            chars: true,
            ..Default::default()
        };
        let mut job = Job::new(
            1,
            sender.message(crate::Language::default()).unwrap(),
            options,
        );
        assert_eq!(job.chunk(), Some("你"));
        assert_eq!(job.chunk(), Some("!"));
        assert_eq!(job.chunk(), None);
        for value in ["e", "xx", "ff"] {
            sender.text = value.into();
            assert!(sender.message(crate::Language::default()).is_err());
        }
    }
}
