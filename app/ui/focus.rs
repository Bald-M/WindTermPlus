use super::{
    docks::{DockLayout, Panel},
    widgets::*,
    *,
};
use egui::{Align, Frame, Layout, ScrollArea, Ui, ViewportCommand, WindowLevel, vec2};

#[derive(Clone, Copy, Default, PartialEq)]
enum Choice {
    Show,
    Hide,
    #[default]
    Keep,
}

impl Choice {
    fn apply(self, current: bool) -> bool {
        match self {
            Self::Show => true,
            Self::Hide => false,
            Self::Keep => current,
        }
    }

    fn row(&mut self, ui: &mut Ui, p: Palette, label: &str, panel: Option<Panel>, mode: bool) {
        let lang = crate::Language::current(ui.ctx());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(20., 22.), egui::Sense::hover());
            if let Some(panel) = panel {
                marker(ui, rect.center(), panel.color());
            }
            ui.label(label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (value, name) in [
                    (Self::Keep, lang.pick("Keep", "保留")),
                    (
                        Self::Hide,
                        if mode {
                            lang.pick("No", "否")
                        } else {
                            lang.pick("Hide", "隐藏")
                        },
                    ),
                    (
                        Self::Show,
                        if mode {
                            lang.pick("Yes", "是")
                        } else {
                            lang.pick("Show", "显示")
                        },
                    ),
                ] {
                    let selected = *self == value;
                    let text = egui::RichText::new(name).color(if selected {
                        p.on_accent
                    } else {
                        p.text
                    });
                    let button = egui::Button::new(text).frame(selected).fill(if selected {
                        p.accent
                    } else {
                        egui::Color32::TRANSPARENT
                    });
                    if ui.add_sized([42., 22.], button).clicked() {
                        *self = value;
                    }
                }
            });
        });
    }
}

#[derive(Clone, Copy)]
pub(super) struct Profile {
    full: Choice,
    top: Choice,
    menu: Choice,
    toolbar: Choice,
    status: Choice,
    quick: Choice,
    panels: [Choice; 4],
    sender: Choice,
    shell: Choice,
    ask: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            full: Choice::Show,
            top: Choice::Keep,
            menu: Choice::Keep,
            toolbar: Choice::Keep,
            status: Choice::Keep,
            quick: Choice::Keep,
            panels: [Choice::Keep; 4],
            sender: Choice::Keep,
            shell: Choice::Keep,
            ask: true,
        }
    }
}

impl Profile {
    pub fn editor(&mut self, ui: &mut Ui, p: Palette, cfg: &Settings) -> bool {
        let lang = crate::Language::current(ui.ctx());
        let height = (ui.ctx().content_rect().height() - 128.).max(150.);
        ScrollArea::vertical().max_height(height).show(ui, |ui| {
            ui.label(lang.pick("Mode", "模式"));
            Frame::group(ui.style()).show(ui, |ui| {
                self.full
                    .row(ui, p, lang.pick("Full Screen", "全屏"), None, true);
                self.top
                    .row(ui, p, lang.pick("Always On Top", "总是置顶"), None, true);
            });
            ui.label(lang.pick("Bars", "栏"));
            Frame::group(ui.style()).show(ui, |ui| {
                self.menu
                    .row(ui, p, lang.pick("Menu Bar", "菜单栏"), None, false);
                self.toolbar
                    .row(ui, p, lang.pick("Tool Bar", "工具栏"), None, false);
                self.status
                    .row(ui, p, lang.pick("Status Bar", "状态栏"), None, false);
                self.quick
                    .row(ui, p, lang.pick("Quick Bar", "快捷栏"), None, false);
            });
            ui.label(lang.pick("Panels", "窗格"));
            Frame::group(ui.style()).show(ui, |ui| {
                for panel in Panel::ALL {
                    self.panels[panel as usize].row(ui, p, panel.label(lang), Some(panel), false);
                }
                self.sender
                    .row(ui, p, lang.pick("Sender", "发送"), None, false);
                self.shell.row(ui, p, "Shell", None, false);
            });
        });
        if let Some(chord) = cfg.binding(Command::FocusMode) {
            ui.label(crate::language::local_format!(
                lang,
                "Press {} to exit Focus Mode and restore your layout.",
                "按 {} 退出专注模式并恢复布局。",
                chord.label()
            ));
        } else {
            ui.label(lang.pick(
                "Choose Focus Mode again to restore your layout.",
                "再次选择专注模式可恢复布局。",
            ));
        }
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.ask,
                lang.pick(
                    "Show this dialog when starting Focus Mode",
                    "专注模式启动时显示此对话框(S)",
                ),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let apply = primary(ui, p, "OK", vec2(78., 23.)).clicked();
                if ui
                    .add_sized([78., 23.], egui::Button::new(lang.pick("Cancel", "取消")))
                    .clicked()
                {
                    ui.close();
                }
                apply
            })
            .inner
        })
        .inner
    }

    fn layout(self, mut layout: DockLayout) -> DockLayout {
        layout.menu = self.menu.apply(layout.menu);
        layout.toolbar = self.toolbar.apply(layout.toolbar);
        layout.status = self.status.apply(layout.status);
        layout.quick = self.quick.apply(layout.quick);
        for (setting, visible) in self.panels.into_iter().zip(&mut layout.visible) {
            *visible = setting.apply(*visible);
        }
        // Sender and Shell share one tab strip, so only one can be in front.
        let shell = self.shell.apply(layout.bottom && !layout.sending);
        let sender = self.sender.apply(layout.bottom && layout.sending);
        layout.bottom = shell || sender;
        layout.sending = sender && (!shell || self.sender == Choice::Show);
        layout.expanded &= layout.bottom;
        layout
    }
}

#[derive(Default)]
pub(super) struct Mode {
    pub profile: Profile,
    saved: Option<(DockLayout, bool)>,
}

impl Mode {
    pub fn active(&self) -> bool {
        self.saved.is_some()
    }
}

impl TerminalApp {
    pub(super) fn toggle_focus(&mut self, ctx: &Context) {
        if let Some((layout, fullscreen)) = self.focus_mode.saved.take() {
            self.apply_layout(ctx, layout, fullscreen, self.on_top);
        } else if self.focus_mode.profile.ask {
            self.dialog = Some(Dialog::Focus(self.focus_mode.profile));
        } else {
            self.enter_focus(ctx, self.focus_mode.profile);
        }
    }

    pub(super) fn enter_focus(&mut self, ctx: &Context, profile: Profile) {
        let (layout, fullscreen) = *self.focus_mode.saved.get_or_insert_with(|| {
            (
                self.docks.layout,
                ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
            )
        });
        self.focus_mode.profile = profile;
        self.apply_layout(
            ctx,
            profile.layout(layout),
            profile.full.apply(fullscreen),
            profile.top.apply(self.on_top),
        );
    }

    fn apply_layout(&mut self, ctx: &Context, layout: DockLayout, fullscreen: bool, top: bool) {
        self.docks.layout = layout;
        if !layout.bottom || layout.sending {
            self.desk.focused = Group::Main;
        } else if layout.expanded || self.desk.current(Group::Main).is_none() {
            self.desk.focused = Group::Shell;
        }
        if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) != fullscreen {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(fullscreen));
        }
        self.apply_window_level(ctx, top);
        self.find = None;
        ctx.request_repaint();
    }

    pub(super) fn apply_window_level(&self, ctx: &Context, top: bool) {
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
    }
}
