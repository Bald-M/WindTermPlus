use super::{Axis, Command, Context, Settings, shortcuts::Chord};
use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem as Standard, Submenu,
    accelerator::{Key, KeyAccelerator, Modifiers},
};
use std::sync::mpsc::{self, Receiver};

pub(super) struct Native {
    _menu: Menu,
    opacity: Option<f32>,
    pub recording: bool,
    events: Receiver<(Command, bool)>,
}

// AppKit handles menu equivalents before winit. Keep local editing and
// context-dependent actions on the normal input path.
fn accelerator(action: Command, chord: Chord) -> Option<KeyAccelerator> {
    use eframe::egui::Key as K;
    if chord.editor_key()
        || matches!(
            action,
            Command::Copy
                | Command::Paste
                | Command::SelectAll
                | Command::Assistant
                | Command::FocusCommandBar
                | Command::Maximize
        )
    {
        return None;
    }
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::SUPER, chord.mods.mac_cmd);
    mods.set(Modifiers::SHIFT, chord.mods.shift);
    mods.set(Modifiers::CONTROL, chord.mods.ctrl);
    mods.set(Modifiers::ALT, chord.mods.alt);
    let key = match chord.key {
        // Higher function keys are valid egui input but muda cannot install
        // them. Keep the action on the window input path in that case.
        key if (K::F25..=K::F35).contains(&key) => return None,
        K::Space => Key::Character(" ".into()),
        K::Minus => Key::Character("-".into()),
        K::Quote => Key::Character("'".into()),
        k if k.symbol_or_name().len() == 1 => {
            Key::Character(k.symbol_or_name().to_ascii_lowercase())
        }
        k => k.name().parse().ok()?,
    };
    Some(KeyAccelerator::new(Some(mods), key))
}

impl Native {
    pub(super) fn sync_opacity(&mut self, value: f32) {
        if self.opacity != Some(value)
            && let Some(thread) = objc2::MainThreadMarker::new()
            && let Some(window) =
                objc2_app_kit::NSApplication::sharedApplication(thread).mainWindow()
        {
            window.setAlphaValue(f64::from(value.clamp(0.1, 1.)));
            self.opacity = Some(value);
        }
    }

    fn build(cfg: &Settings, recording: bool) -> muda::Result<(Menu, Vec<Command>)> {
        let lang = cfg.language;
        use Command::*;
        let menu = Menu::new();
        let app = Submenu::new("WindTermPlus", true);
        let file = Submenu::new(lang.pick("Session", "会话"), true);
        let edit = Submenu::new(lang.pick("Edit", "编辑"), true);
        let view = Submenu::new(lang.pick("Show", "显示"), true);
        let window = Submenu::new(lang.pick("Window", "窗口"), true);
        let help = Submenu::new(lang.pick("Help", "帮助"), true);
        let mut actions = Vec::new();
        let mut add = |group: &Submenu, text: &str, action: Command| {
            let chord = cfg.binding(action);
            let key = chord.and_then(|chord| accelerator(action, chord));
            let name = if key.is_none() {
                cfg.hint(action, text)
            } else {
                text.into()
            };
            let item = MenuItem::with_id(actions.len(), name, true, None);
            if !recording {
                item.set_key_accelerator(key)?;
            }
            actions.push(action);
            group.append(&item)
        };
        app.append(&Standard::about(
            Some(lang.pick("About WindTermPlus", "关于 WindTermPlus")),
            None,
        ))?;
        app.append(&Standard::separator())?;
        add(&app, lang.pick("Preferences...", "偏好设置…"), Settings)?;
        app.append_items(&[
            &Standard::separator(),
            &Standard::hide(Some(lang.pick("Hide WindTermPlus", "隐藏 WindTermPlus"))),
            &Standard::hide_others(Some(lang.pick("Hide Others", "隐藏其他"))),
            &Standard::show_all(Some(lang.pick("Show All", "全部显示"))),
            &Standard::separator(),
        ])?;
        add(
            &app,
            lang.pick("Quit WindTermPlus", "退出 WindTermPlus"),
            Quit,
        )?;
        add(&file, lang.pick("New Local Shell", "新建本地终端"), New)?;
        add(&file, lang.pick("New Session...", "新建会话…"), Connect)?;
        add(
            &file,
            lang.pick("Open in Folder...", "在文件夹中打开…"),
            Folder,
        )?;
        file.append(&Standard::separator())?;
        add(
            &file,
            lang.pick("Split Horizontally", "左右分屏"),
            Split(Axis::Across),
        )?;
        add(
            &file,
            lang.pick("Split Vertically", "上下分屏"),
            Split(Axis::Down),
        )?;
        file.append(&Standard::separator())?;
        add(&file, lang.pick("Close Pane", "关闭当前窗格"), ClosePane)?;
        add(&file, lang.pick("Close Tab", "关闭标签页"), CloseTab)?;
        // Leave the system copy/paste keystrokes to winit, including inside text fields.
        add(
            &edit,
            lang.pick("Edit Command", "编辑命令"),
            FocusCommandBar,
        )?;
        add(&edit, lang.pick("AI Command...", "AI 命令…"), Assistant)?;
        add(&edit, lang.pick("Copy", "复制"), Command::Copy)?;
        add(&edit, lang.pick("Paste", "粘贴"), Command::Paste)?;
        add(&edit, lang.pick("Select All", "全选"), SelectAll)?;
        edit.append(&Standard::separator())?;
        add(&edit, lang.pick("Find...", "查找…"), Command::Find)?;
        add(&edit, lang.pick("Clear Scrollback", "清除回滚历史"), Clear)?;
        add(
            &view,
            lang.pick("Toggle Left Sidebar", "切换左侧窗格"),
            ToggleSidebar,
        )?;
        add(
            &view,
            lang.pick("Toggle Right Sidebar", "切换右侧窗格"),
            ToggleRight,
        )?;
        add(
            &view,
            lang.pick("Toggle Bottom Panel", "切换底部窗格"),
            ToggleBottom,
        )?;
        add(
            &view,
            lang.pick("Toggle Menu Bar", "切换窗口内菜单栏"),
            ToggleMenu,
        )?;
        add(&view, lang.pick("Focus Mode", "专注模式"), FocusMode)?;
        add(
            &view,
            lang.pick("Focus Mode Settings...", "专注模式设置…"),
            FocusSettings,
        )?;
        add(
            &view,
            lang.pick("Toggle Maximize Pane", "切换窗格最大化"),
            Maximize,
        )?;
        add(&view, lang.pick("Next Pane", "切换到下一个窗格"), NextPane)?;
        view.append(&Standard::separator())?;
        add(&view, lang.pick("Zoom In", "放大"), Zoom(1))?;
        add(&view, lang.pick("Zoom Out", "缩小"), Zoom(-1))?;
        add(&view, lang.pick("Actual Size", "实际大小"), Zoom(0))?;
        window.append(&Standard::minimize(Some(lang.pick("Minimize", "最小化"))))?;
        add(
            &window,
            lang.pick("Toggle Full Screen", "切换全屏"),
            Fullscreen,
        )?;
        add(
            &help,
            lang.pick("Keyboard Shortcuts", "键盘快捷键"),
            Command::Help,
        )?;
        add(
            &help,
            lang.pick("WindTerm Project", "WindTerm 项目"),
            Project,
        )?;
        menu.append_items(&[&app, &file, &edit, &view, &window, &help])?;
        Ok((menu, actions))
    }

    pub fn rebuild(&mut self, cfg: &Settings, recording: bool) -> muda::Result<()> {
        // The event handler can only be installed once. Rebuild the menu with
        // the same action order and retain the original channel.
        let (menu, _) = Self::build(cfg, recording)?;
        self.recording = recording;
        menu.init_for_nsapp();
        self._menu = menu;
        Ok(())
    }

    pub fn new(ctx: &Context, cfg: &Settings) -> muda::Result<Self> {
        let (menu, actions) = Self::build(cfg, false)?;
        let (tx, events) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if let Ok(i) = event.id.0.parse::<usize>()
                && let Some(action) = actions.get(i)
            {
                // AppKit handles Command+N before winit. Keep an explicit
                // Session → New Session click distinct from the accelerator.
                let new_session_key = *action == Command::Connect
                    && objc2::MainThreadMarker::new()
                        .and_then(|mtm| {
                            objc2_app_kit::NSApplication::sharedApplication(mtm).currentEvent()
                        })
                        .is_some_and(|event| {
                            use objc2_app_kit::NSEventModifierFlags as Flags;
                            // New Session may be bound to another chord with N.
                            let held = event.modifierFlags()
                                & (Flags::Command | Flags::Shift | Flags::Control | Flags::Option);
                            event.r#type() == objc2_app_kit::NSEventType::KeyDown
                                && held == Flags::Command
                                && event
                                    .charactersIgnoringModifiers()
                                    .is_some_and(|s| s.to_string().eq_ignore_ascii_case("n"))
                        });
                let _ = tx.send((*action, new_session_key));
                ctx.request_repaint();
            }
        }));
        menu.init_for_nsapp();
        Ok(Self {
            _menu: menu,
            opacity: None,
            recording: false,
            events,
        })
    }

    pub fn next(&self) -> Option<(Command, bool)> {
        self.events.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_accelerators_follow_custom_modifiers_and_skip_contextual_actions() {
        let chord = Chord::parse("Ctrl+Alt+Shift+F8").unwrap();
        let a = accelerator(Command::New, chord).unwrap();
        assert!(a.matches(
            Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT,
            Key::F8
        ));
        let menu_key = Chord::parse("Cmd+Slash").unwrap();
        let help = accelerator(Command::Help, menu_key).unwrap();
        assert!(help.matches(Modifiers::SUPER, Key::Character("/".into())));
        assert!(accelerator(Command::Copy, chord).is_none());
        assert!(accelerator(Command::Assistant, chord).is_none());
        assert!(accelerator(Command::New, Chord::parse("Cmd+Z").unwrap()).is_none());
        // AppKit through muda only supports F1 through F24.
        assert!(accelerator(Command::New, Chord::parse("Alt+F25").unwrap()).is_none());
    }
}
