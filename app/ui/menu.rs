use super::{Axis, Command, Context};
use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem as Standard, Submenu,
    accelerator::{Accelerator, CMD_OR_CTRL, Code, Modifiers},
};
use std::sync::mpsc::{self, Receiver};

pub(super) struct Native {
    _menu: Menu,
    events: Receiver<Command>,
}

impl Native {
    pub fn new(ctx: &Context) -> muda::Result<Self> {
        use Code::*;
        use Command::*;
        let menu = Menu::new();
        let app = Submenu::new("WindTermPlus", true);
        let file = Submenu::new("会话", true);
        let edit = Submenu::new("编辑", true);
        let view = Submenu::new("显示", true);
        let window = Submenu::new("窗口", true);
        let help = Submenu::new("帮助", true);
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
        app.append(&Standard::about(Some("关于 WindTermPlus"), None))?;
        app.append(&Standard::separator())?;
        add(&app, "偏好设置…", Settings, Some(Comma), false)?;
        app.append_items(&[
            &Standard::separator(),
            &Standard::hide(Some("隐藏 WindTermPlus")),
            &Standard::hide_others(Some("隐藏其他")),
            &Standard::show_all(Some("全部显示")),
            &Standard::separator(),
        ])?;
        add(&app, "退出 WindTermPlus", Quit, Some(KeyQ), false)?;
        add(&file, "新建本地终端", New, Some(KeyT), false)?;
        add(&file, "新建会话…", Connect, Some(KeyN), false)?;
        add(&file, "在文件夹中打开…", Folder, Some(KeyO), false)?;
        file.append(&Standard::separator())?;
        add(&file, "左右分屏", Split(Axis::Across), Some(KeyD), false)?;
        add(&file, "上下分屏", Split(Axis::Down), Some(KeyD), true)?;
        file.append(&Standard::separator())?;
        add(&file, "关闭当前窗格", ClosePane, Some(KeyW), false)?;
        add(&file, "关闭标签页", CloseTab, Some(KeyW), true)?;
        // Leave the system copy/paste keystrokes to winit, including inside text fields.
        add(&edit, "编辑命令", EditCommand, Some(KeyL), false)?;
        add(&edit, "复制", Command::Copy, None, false)?;
        add(&edit, "粘贴", Command::Paste, None, false)?;
        add(&edit, "全选", SelectAll, None, false)?;
        edit.append(&Standard::separator())?;
        add(&edit, "查找…", Command::Find, Some(KeyF), false)?;
        add(&edit, "清除回滚历史", Clear, Some(KeyK), false)?;
        add(&view, "切换左侧窗格", ToggleSidebar, Some(KeyB), false)?;
        add(&view, "切换右侧窗格", ToggleRight, None, false)?;
        add(&view, "切换底部窗格", ToggleBottom, Some(KeyB), true)?;
        add(&view, "专注模式", FocusMode, Some(KeyF), true)?;
        add(&view, "专注模式设置…", FocusSettings, None, false)?;
        add(&view, "切换窗格最大化", Maximize, None, false)?;
        add(
            &view,
            "切换到下一个窗格",
            NextPane,
            Some(BracketRight),
            false,
        )?;
        view.append(&Standard::separator())?;
        add(&view, "放大", Zoom(1), Some(Equal), false)?;
        add(&view, "缩小", Zoom(-1), Some(Minus), false)?;
        add(&view, "实际大小", Zoom(0), Some(Digit0), false)?;
        window.append_items(&[
            &Standard::minimize(Some("最小化")),
            &Standard::fullscreen(Some("切换全屏")),
        ])?;
        add(&help, "键盘快捷键", Command::Help, Some(Slash), false)?;
        menu.append_items(&[&app, &file, &edit, &view, &window, &help])?;
        let (tx, events) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if let Ok(i) = event.id.0.parse::<usize>()
                && let Some(action) = actions.get(i)
            {
                let _ = tx.send(*action);
                ctx.request_repaint();
            }
        }));
        menu.init_for_nsapp();
        Ok(Self {
            _menu: menu,
            events,
        })
    }

    pub fn next(&self) -> Option<Command> {
        self.events.try_recv().ok()
    }
}
