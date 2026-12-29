use super::{Axis, Command, Context};
use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem as Standard, Submenu,
    accelerator::{Accelerator, CMD_OR_CTRL, Code, Modifiers},
};
use std::sync::mpsc::{self, Receiver};

pub(super) struct Native {
    _menu: Menu,
    opacity: Option<f32>,
    events: Receiver<(Command, bool)>,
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

    fn build(lang: crate::Language) -> muda::Result<(Menu, Vec<Command>)> {
        use Code::*;
        use Command::*;
        let menu = Menu::new();
        let app = Submenu::new("WindTermPlus", true);
        let file = Submenu::new(lang.pick("Session", "会话"), true);
        let edit = Submenu::new(lang.pick("Edit", "编辑"), true);
        let view = Submenu::new(lang.pick("Show", "显示"), true);
        let window = Submenu::new(lang.pick("Window", "窗口"), true);
        let help = Submenu::new(lang.pick("Help", "帮助"), true);
        let mut actions = Vec::new();
        let mut add =
            |group: &Submenu, text: &str, action: Command, code: Option<Code>, shift: bool| {
                let modifiers = if shift {
                    CMD_OR_CTRL | Modifiers::SHIFT
                } else {
                    CMD_OR_CTRL
                };
                let key = code.map(|k| Accelerator::new(Some(modifiers), k));
                let id = actions.len();
                actions.push(action);
                group.append(&MenuItem::with_id(id, text, true, key))
            };
        app.append(&Standard::about(
            Some(lang.pick("About WindTermPlus", "关于 WindTermPlus")),
            None,
        ))?;
        app.append(&Standard::separator())?;
        add(
            &app,
            lang.pick("Preferences...", "偏好设置…"),
            Settings,
            Some(Comma),
            false,
        )?;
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
            Some(KeyQ),
            false,
        )?;
        add(
            &file,
            lang.pick("New Local Shell", "新建本地终端"),
            New,
            Some(KeyT),
            false,
        )?;
        add(
            &file,
            lang.pick("New Session...", "新建会话…"),
            Connect,
            Some(KeyN),
            false,
        )?;
        add(
            &file,
            lang.pick("Open in Folder...", "在文件夹中打开…"),
            Folder,
            Some(KeyO),
            false,
        )?;
        file.append(&Standard::separator())?;
        add(
            &file,
            lang.pick("Split Horizontally", "左右分屏"),
            Split(Axis::Across),
            Some(KeyD),
            false,
        )?;
        add(
            &file,
            lang.pick("Split Vertically", "上下分屏"),
            Split(Axis::Down),
            Some(KeyD),
            true,
        )?;
        file.append(&Standard::separator())?;
        add(
            &file,
            lang.pick("Close Pane", "关闭当前窗格"),
            ClosePane,
            Some(KeyW),
            false,
        )?;
        add(
            &file,
            lang.pick("Close Tab", "关闭标签页"),
            CloseTab,
            Some(KeyW),
            true,
        )?;
        // Leave the system copy/paste keystrokes to winit, including inside text fields.
        add(
            &edit,
            lang.pick("Edit Command", "编辑命令"),
            FocusCommandBar,
            None,
            false,
        )?;
        add(
            &edit,
            lang.pick("AI Command...", "AI 命令…"),
            Assistant,
            None,
            false,
        )?;
        add(&edit, lang.pick("Copy", "复制"), Command::Copy, None, false)?;
        add(
            &edit,
            lang.pick("Paste", "粘贴"),
            Command::Paste,
            None,
            false,
        )?;
        add(
            &edit,
            lang.pick("Select All", "全选"),
            SelectAll,
            None,
            false,
        )?;
        edit.append(&Standard::separator())?;
        add(
            &edit,
            lang.pick("Find...", "查找…"),
            Command::Find,
            Some(KeyF),
            false,
        )?;
        add(
            &edit,
            lang.pick("Clear Scrollback", "清除回滚历史"),
            Clear,
            Some(KeyK),
            false,
        )?;
        add(
            &view,
            lang.pick("Toggle Left Sidebar", "切换左侧窗格"),
            ToggleSidebar,
            Some(KeyB),
            false,
        )?;
        add(
            &view,
            lang.pick("Toggle Right Sidebar", "切换右侧窗格"),
            ToggleRight,
            None,
            false,
        )?;
        add(
            &view,
            lang.pick("Toggle Bottom Panel", "切换底部窗格"),
            ToggleBottom,
            Some(KeyB),
            true,
        )?;
        add(
            &view,
            lang.pick("Toggle Menu Bar", "切换窗口内菜单栏"),
            ToggleMenu,
            None,
            false,
        )?;
        add(
            &view,
            lang.pick("Focus Mode", "专注模式"),
            FocusMode,
            Some(KeyF),
            true,
        )?;
        add(
            &view,
            lang.pick("Focus Mode Settings...", "专注模式设置…"),
            FocusSettings,
            None,
            false,
        )?;
        add(
            &view,
            lang.pick("Toggle Maximize Pane", "切换窗格最大化"),
            Maximize,
            None,
            false,
        )?;
        add(
            &view,
            lang.pick("Next Pane", "切换到下一个窗格"),
            NextPane,
            Some(BracketRight),
            false,
        )?;
        view.append(&Standard::separator())?;
        add(
            &view,
            lang.pick("Zoom In", "放大"),
            Zoom(1),
            Some(Equal),
            false,
        )?;
        add(
            &view,
            lang.pick("Zoom Out", "缩小"),
            Zoom(-1),
            Some(Minus),
            false,
        )?;
        add(
            &view,
            lang.pick("Actual Size", "实际大小"),
            Zoom(0),
            Some(Digit0),
            false,
        )?;
        window.append_items(&[
            &Standard::minimize(Some(lang.pick("Minimize", "最小化"))),
            &Standard::fullscreen(Some(lang.pick("Toggle Full Screen", "切换全屏"))),
        ])?;
        add(
            &help,
            lang.pick("Keyboard Shortcuts", "键盘快捷键"),
            Command::Help,
            Some(Slash),
            false,
        )?;
        add(
            &help,
            lang.pick("WindTerm Project", "WindTerm 项目"),
            Project,
            None,
            false,
        )?;
        menu.append_items(&[&app, &file, &edit, &view, &window, &help])?;
        Ok((menu, actions))
    }

    pub fn translate(&mut self, lang: crate::Language) -> muda::Result<()> {
        // The event handler can only be installed once. Rebuild the menu with
        // the same action order and retain the original channel and shortcuts.
        let (menu, _) = Self::build(lang)?;
        menu.init_for_nsapp();
        self._menu = menu;
        Ok(())
    }

    pub fn new(ctx: &Context, lang: crate::Language) -> muda::Result<Self> {
        let (menu, actions) = Self::build(lang)?;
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
                            event.r#type() == objc2_app_kit::NSEventType::KeyDown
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
            events,
        })
    }

    pub fn next(&self) -> Option<(Command, bool)> {
        self.events.try_recv().ok()
    }
}
