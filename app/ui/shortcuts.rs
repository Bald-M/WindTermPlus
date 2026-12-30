//! Application shortcuts. Terminal input and ordinary text field editing keep
//! their own key handling. Stable IDs (not translated labels) go on disk.
mod chord;
mod file;
use super::{Axis, Command, Settings, docks::Panel};
use crate::Language;
pub(super) use chord::Chord;
use eframe::egui::{Event, Key, Modifiers};

const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const PRIMARY: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::MAC_CMD
} else {
    CTRL.plus(SHIFT)
};
const EDIT_COMMAND: Modifiers = if cfg!(target_os = "macos") {
    PRIMARY.plus(ALT)
} else {
    PRIMARY
};
const CLEAR_SCREEN: Modifiers = if cfg!(target_os = "macos") {
    PRIMARY
} else {
    EXTRA
};
const FULLSCREEN: Option<Chord> = if cfg!(target_os = "macos") {
    key(PRIMARY.plus(CTRL), Key::F)
} else {
    None
};
// Ctrl+Shift+/ selects the current command on all platforms.
const HELP: Modifiers = if cfg!(target_os = "macos") {
    PRIMARY
} else {
    EXTRA
};
const EXTRA: Modifiers = if cfg!(target_os = "macos") {
    PRIMARY.plus(SHIFT)
} else {
    PRIMARY.plus(ALT)
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Prediction {
    Next,
    Previous,
    Accept,
    Dismiss,
}

#[derive(Clone, Copy)]
pub(super) struct Binding {
    pub id: &'static str,
    pub command: Command,
    pub default: Option<Chord>,
    pub group: (&'static str, &'static str),
    pub en: &'static str,
    pub zh: &'static str,
}

type Group = (&'static str, &'static str);
const SESSION: Group = ("Sessions", "会话");
const TABS: Group = ("Tabs & Panes", "标签与窗格");
const EDIT: Group = ("Editing & Search", "编辑与搜索");
const TERMINAL: Group = ("Terminal", "终端");
const VIEW: Group = ("View", "视图");
const AI: Group = ("AI Assistant", "AI 助手");
const APP: Group = ("Application", "应用");

const fn bind(
    group: Group,
    id: &'static str,
    command: Command,
    default: Option<Chord>,
    en: &'static str,
    zh: &'static str,
) -> Binding {
    Binding {
        group,
        id,
        command,
        default,
        en,
        zh,
    }
}
const fn key(mods: Modifiers, key: Key) -> Option<Chord> {
    Some(Chord::new(key, mods))
}

#[rustfmt::skip]
pub(super) const ALL: &[Binding] = {
    use Command::*;
    use self::Prediction as Suggest;
    &[
        bind(SESSION, "new", New, key(PRIMARY, Key::T), "New Local Shell", "新建本地终端"),
        bind(SESSION, "connect", Connect, key(PRIMARY, Key::N), "New Session", "新建会话"),
        bind(SESSION, "folder", Folder, key(PRIMARY, Key::O), "Open in Folder", "在文件夹中打开"),
        bind(SESSION, "new_window", NewWindow, key(EXTRA, Key::N), "New Window", "新建窗口"),
        bind(SESSION, "reopen", Recent(0), key(EXTRA, Key::T), "Reopen Closed Tab", "重新打开关闭的标签页"),
        bind(SESSION, "session_defaults", EditDefaults, None, "Default Session Settings", "默认会话设置"),
        bind(SESSION, "focus_sessions", FocusSessions, None, "Go to Session Tree", "转到会话树"),
        bind(SESSION, "focus_address", FocusAddress, None, "Go to Address Bar", "转到地址栏"),
        bind(SESSION, "sftp", Sftp, None, "Open SFTP", "打开 SFTP"),
        bind(SESSION, "upload", Upload, None, "Upload File", "上传文件"),
        bind(SESSION, "download", Download, None, "Download File", "下载文件"),
        bind(TABS, "split_across", Split(Axis::Across), key(PRIMARY, Key::D), "Split Horizontally", "左右分屏"),
        bind(TABS, "split_down", Split(Axis::Down), key(EXTRA, Key::D), "Split Vertically", "上下分屏"),
        bind(TABS, "next_pane", NextPane, key(PRIMARY, Key::CloseBracket), "Next Pane", "下一个窗格"),
        bind(TABS, "maximize", Maximize, key(PRIMARY, Key::Enter), "Maximize / Restore Pane", "最大化或还原窗格"),
        bind(TABS, "close_pane", ClosePane, key(PRIMARY, Key::W), "Close Pane", "关闭窗格"),
        bind(TABS, "close_tab", CloseTab, key(EXTRA, Key::W), "Close Tab", "关闭标签页"),
        bind(TABS, "next_tab", Cycle(1), key(CTRL, Key::Tab), "Next Tab", "下一个标签页"),
        bind(TABS, "previous_tab", Cycle(-1), key(CTRL.plus(SHIFT), Key::Tab), "Previous Tab", "上一个标签页"),
        bind(TABS, "tab_1", Select(0), key(PRIMARY, Key::Num1), "Select Tab 1", "切换到标签页 1"),
        bind(TABS, "tab_2", Select(1), key(PRIMARY, Key::Num2), "Select Tab 2", "切换到标签页 2"),
        bind(TABS, "tab_3", Select(2), key(PRIMARY, Key::Num3), "Select Tab 3", "切换到标签页 3"),
        bind(TABS, "tab_4", Select(3), key(PRIMARY, Key::Num4), "Select Tab 4", "切换到标签页 4"),
        bind(TABS, "tab_5", Select(4), key(PRIMARY, Key::Num5), "Select Tab 5", "切换到标签页 5"),
        bind(TABS, "tab_6", Select(5), key(PRIMARY, Key::Num6), "Select Tab 6", "切换到标签页 6"),
        bind(TABS, "tab_7", Select(6), key(PRIMARY, Key::Num7), "Select Tab 7", "切换到标签页 7"),
        bind(TABS, "tab_8", Select(7), key(PRIMARY, Key::Num8), "Select Tab 8", "切换到标签页 8"),
        bind(TABS, "tab_9", Select(8), key(PRIMARY, Key::Num9), "Select Tab 9", "切换到标签页 9"),
        bind(EDIT, "copy", Copy, key(PRIMARY, Key::C), "Copy", "复制"),
        bind(EDIT, "copy_cut", Copy, key(PRIMARY, Key::X), "Copy via Cut", "剪切键复制"),
        #[cfg(windows)]
        bind(EDIT, "copy_insert", Copy, key(CTRL, Key::Insert), "Copy via Insert", "Insert 键复制"),
        bind(EDIT, "copy_alt", Copy, key(SHIFT, Key::Delete), "Copy (alternate)", "复制（备用）"),
        bind(EDIT, "paste", Paste, key(PRIMARY, Key::V), "Paste", "粘贴"),
        #[cfg(not(target_os = "macos"))]
        bind(EDIT, "paste_ctrl", Paste, key(CTRL, Key::V), "Paste (Control)", "粘贴（Control）"),
        bind(EDIT, "paste_alt", Paste, key(SHIFT, Key::Insert), "Paste (alternate)", "粘贴（备用）"),
        bind(EDIT, "paste_selection", PasteSelection, key(EXTRA, Key::X), "Paste Selection", "粘贴选中文本"),
        bind(EDIT, "select_all", SelectAll, key(PRIMARY, Key::A), "Select All", "全选"),
        bind(EDIT, "cancel_selection", CancelSelection, None, "Cancel Selection", "取消选择"),
        bind(EDIT, "highlight_text", HighlightEditor, None, "Highlight Text", "高亮文本"),
        bind(EDIT, "reset_highlights", ResetHighlights, None, "Reset Highlights", "清除高亮"),
        bind(EDIT, "find", Find, key(PRIMARY, Key::F), "Find", "查找"),
        bind(EDIT, "find_next", FindNext(false), key(ALT, Key::F3), "Find Next", "查找下一个"),
        bind(EDIT, "find_previous", FindNext(true), key(ALT.plus(SHIFT), Key::F3), "Find Previous", "查找上一个"),
        bind(EDIT, "find_selection", FindSelection(false), key(PRIMARY, Key::F3), "Find Selection", "查找选中文本"),
        bind(EDIT, "find_selection_back", FindSelection(true), key(EXTRA, Key::F3), "Find Selection Backward", "反向查找选中文本"),
        bind(TERMINAL, "edit_command", FocusCommandBar, key(EDIT_COMMAND, Key::L), "Edit Command", "编辑命令"),
        bind(TERMINAL, "clear_screen", ClearScreen, key(CLEAR_SCREEN, Key::L), "Clear Screen", "清屏"),
        bind(TERMINAL, "select_command", SelectPromptInput(None), key(CTRL.plus(SHIFT), Key::Slash), "Select Command", "选择命令"),
        bind(TERMINAL, "copy_command", CopyPromptInput(None), None, "Copy Command", "复制命令"),
        bind(TERMINAL, "clear_all", ClearAll, None, "Clear Screen and History", "全部清除"),
        bind(TERMINAL, "reset_terminal", ResetTerminal, None, "Reset Terminal", "重置终端"),
        bind(TERMINAL, "clear", Clear, key(PRIMARY, Key::K), "Clear Scrollback", "清除回滚历史"),
        #[cfg(target_os = "macos")]
        bind(TERMINAL, "clear_alt", Clear, key(EXTRA, Key::L), "Clear History (alternate)", "清除回滚历史（备用）"),
        bind(TERMINAL, "previous_prompt", StepPrompt(-1), key(EXTRA, Key::ArrowLeft), "Previous Command", "上一条命令"),
        bind(TERMINAL, "next_prompt", StepPrompt(1), key(EXTRA, Key::ArrowRight), "Next Command", "下一条命令"),
        bind(TERMINAL, "page_up", ScrollPage(1), key(SHIFT, Key::PageUp), "Page Up", "向上翻页"),
        bind(TERMINAL, "page_down", ScrollPage(-1), key(SHIFT, Key::PageDown), "Page Down", "向下翻页"),
        bind(TERMINAL, "scroll_top", ScrollTop, key(SHIFT, Key::Home), "Scroll to Top", "滚动到顶部"),
        bind(TERMINAL, "scroll_bottom", ScrollBottom, key(SHIFT, Key::End), "Scroll to Bottom", "滚动到底部"),
        bind(VIEW, "toggle_sidebar", ToggleSidebar, key(PRIMARY, Key::B), "Left Sidebar", "左侧窗格"),
        bind(VIEW, "toggle_right", ToggleRight, None, "Right Sidebar", "右侧窗格"),
        bind(VIEW, "toggle_bottom", ToggleBottom, key(EXTRA, Key::B), "Bottom Panel", "底部窗格"),
        bind(VIEW, "toggle_menu", ToggleMenu, None, "Menu Bar", "菜单栏"),
        bind(VIEW, "toggle_quick", ToggleQuick, None, "Quick Bar", "快捷栏"),
        bind(VIEW, "toggle_status", ToggleStatus, None, "Status Bar", "状态栏"),
        bind(VIEW, "toggle_files", TogglePanel(Panel::Files), None, "Filer", "文件管理器"),
        bind(VIEW, "toggle_sessions", TogglePanel(Panel::Sessions), None, "Session Tree", "会话树"),
        bind(VIEW, "toggle_explorer", TogglePanel(Panel::Explorer), None, "Explorer", "资源管理器"),
        bind(VIEW, "toggle_history", TogglePanel(Panel::History), None, "Command History", "历史命令"),
        bind(VIEW, "toggle_sender", ToggleTool(true), None, "Sender", "发送"),
        bind(VIEW, "toggle_shell", ToggleTool(false), None, "Shell Panel", "Shell 窗格"),
        bind(VIEW, "toggle_hidden_files", ToggleHiddenFiles, None, "Hidden Files", "隐藏文件"),
        bind(VIEW, "toggle_line_numbers", ToggleNumbers, None, "Line Numbers", "行号边栏"),
        bind(VIEW, "toggle_timestamps", ToggleTime, None, "Timestamps", "时间戳边栏"),
        bind(VIEW, "toggle_caret_line", ToggleCaretLine, None, "Highlight Caret Line", "高亮插入符所在行"),
        bind(VIEW, "toggle_wrap_symbols", ToggleWrapSymbols, None, "Wrap Symbols", "换行符号"),
        bind(VIEW, "toggle_on_top", ToggleOnTop, None, "Always on Top", "窗口置顶"),
        bind(VIEW, "focus_settings", FocusSettings, None, "Focus Mode Settings", "专注模式设置"),
        bind(VIEW, "focus_mode", FocusMode, key(EXTRA, Key::F), "Focus Mode", "专注模式"),
        bind(VIEW, "fullscreen", Fullscreen, FULLSCREEN, "Full Screen", "全屏"),
        bind(VIEW, "zoom_in", Zoom(1), key(PRIMARY, Key::Equals), "Zoom In", "放大"),
        bind(VIEW, "zoom_out", Zoom(-1), key(PRIMARY, Key::Minus), "Zoom Out", "缩小"),
        bind(VIEW, "zoom_reset", Zoom(0), key(PRIMARY, Key::Num0), "Actual Size", "恢复默认字号"),
        bind(AI, "assistant", Assistant, key(PRIMARY, Key::I), "Ask AI", "打开 AI 助手"),
        bind(AI, "next_prediction", Prediction(Suggest::Next), key(ALT, Key::ArrowDown), "Next Prediction", "下一条预测"),
        bind(AI, "previous_prediction", Prediction(Suggest::Previous), key(ALT, Key::ArrowUp), "Previous Prediction", "上一条预测"),
        bind(AI, "accept_prediction", Prediction(Suggest::Accept), key(Modifiers::NONE, Key::Tab), "Accept Prediction", "采纳预测"),
        bind(AI, "accept_prediction_alt", Prediction(Suggest::Accept), key(Modifiers::NONE, Key::ArrowRight), "Accept (alternate)", "采纳预测（备用）"),
        bind(AI, "dismiss_prediction", Prediction(Suggest::Dismiss), key(Modifiers::NONE, Key::Escape), "Dismiss Prediction", "取消预测"),
        bind(APP, "settings", Settings, key(PRIMARY, Key::Comma), "Preferences", "偏好设置"),
        bind(APP, "shortcuts", Help, key(HELP, Key::Slash), "Keyboard Shortcuts", "键盘快捷键"),
        bind(APP, "quit", Quit, key(PRIMARY, Key::Q), "Quit", "退出"),
        #[cfg(target_os = "macos")]
        bind(APP, "quit_alt", Quit, key(ALT, Key::F4), "Quit (alternate)", "退出（备用）"),
    ]
};

impl Binding {
    pub fn title(self, lang: Language) -> &'static str {
        lang.pick(self.en, self.zh)
    }

    // Preserve the assistant's existing on-disk fields, including overrides
    // written before the shortcut editor existed. Empty means unbound.
    fn stored(self, cfg: &Settings) -> Option<&str> {
        match self.command {
            Command::Assistant => Some(&cfg.ai.open_key),
            Command::Prediction(Prediction::Next) => Some(&cfg.ai.next_key),
            Command::Prediction(Prediction::Previous) => Some(&cfg.ai.previous_key),
            _ => cfg.shortcuts.get(self.id).map(String::as_str),
        }
    }

    fn allowed(self, chord: Chord) -> bool {
        self.default == Some(chord) || chord.available()
    }

    pub fn current(self, cfg: &Settings) -> Option<Chord> {
        match self.stored(cfg) {
            Some(text) => Chord::parse(text).filter(|&c| self.allowed(c)),
            None => self.default,
        }
    }

    pub fn modified(self, cfg: &Settings) -> bool {
        self.stored(cfg).is_some_and(|value| {
            if value.is_empty() {
                self.default.is_some()
            } else {
                Chord::parse(value).is_none_or(|c| Some(c) != self.default)
            }
        })
    }

    pub fn set(self, cfg: &mut Settings, chord: Option<Chord>) {
        let value = chord.map(Chord::name).unwrap_or_default();
        match self.command {
            Command::Assistant => cfg.ai.open_key = value,
            Command::Prediction(Prediction::Next) => cfg.ai.next_key = value,
            Command::Prediction(Prediction::Previous) => cfg.ai.previous_key = value,
            _ if self.default == chord => {
                cfg.shortcuts.remove(self.id);
            }
            _ => {
                cfg.shortcuts.insert(self.id.to_owned(), value);
            }
        }
    }

    fn conflict(self, chord: Chord, lang: Language) -> String {
        crate::language::local_format!(
            lang,
            "{} is already assigned to {}.",
            "{} 已分配给「{}」。",
            chord.label(),
            self.title(lang)
        )
    }

    pub fn check(self, cfg: &Settings, chord: Chord, lang: Language) -> Result<(), String> {
        if !self.allowed(chord) {
            return Err(crate::language::local_format!(
                lang,
                "{} is reserved for typing, the terminal or the system.",
                "{} 已保留给文本输入、终端或系统。",
                chord.label()
            ));
        }
        if let Some(other) = ALL
            .iter()
            .find(|b| b.id != self.id && b.current(cfg) == Some(chord))
        {
            return Err(other.conflict(chord, lang));
        }
        Ok(())
    }
}

impl Settings {
    pub(crate) fn validate_shortcuts(&self, lang: Language) -> Result<(), String> {
        let mut assigned = std::collections::HashMap::new();
        for b in ALL {
            if let Some(c) = b.current(self) {
                if let Some(previous) = assigned.insert(c, b) {
                    return Err(previous.conflict(c, lang));
                }
            } else if b.stored(self).is_some_and(|s| !s.is_empty()) {
                return Err(crate::language::local_format!(
                    lang,
                    "Invalid shortcut for {}",
                    "「{}」的快捷键无效",
                    b.title(lang)
                ));
            }
        }
        Ok(())
    }

    pub(super) fn binding(&self, command: Command) -> Option<Chord> {
        let command = match command {
            Command::Close(_, true) => Command::CloseTab,
            Command::Close(_, false) => Command::ClosePane,
            _ => command,
        };
        ALL.iter().find(|b| b.command == command)?.current(self)
    }

    pub(super) fn hint(&self, command: Command, text: &str) -> String {
        match self.binding(command) {
            Some(c) => format!("{text}    {}", c.label()),
            None => text.to_owned(),
        }
    }

    pub(super) fn editor_shortcut(&self, key: Key, mods: Modifiers) -> Option<Command> {
        let chord = Chord::event(key, mods);
        if chord.editor_key() {
            return None;
        }
        self.lookup(chord)
    }

    pub(super) fn shortcut(&self, key: Key, mods: Modifiers) -> Option<Command> {
        self.lookup(Chord::event(key, mods))
    }

    fn lookup(&self, chord: Chord) -> Option<Command> {
        // Ordinary text is overwhelmingly the hottest path in a terminal.
        if chord.mods.is_none()
            && !matches!(chord.key, Key::Tab | Key::Escape | Key::ArrowRight)
            && !chord.available()
        {
            return None;
        }
        // A default alias must never hide an explicit binding or survive a rebind.
        let mut alias = None;
        for b in ALL {
            let Some(current) = b.current(self) else {
                continue;
            };
            if current == chord {
                return Some(b.command);
            }
            if Some(current) == b.default
                && cfg!(target_os = "macos")
                && matches!(
                    (b.command, chord.key),
                    (Command::Zoom(1), Key::Equals)
                        | (Command::Help, Key::Slash)
                        | (Command::NextPane, Key::CloseBracket)
                        | (Command::Select(0), Key::Num1)
                )
                && chord.mods == EXTRA
            {
                alias = Some(b.command);
            }
        }
        alias
    }

    pub(super) fn assistant_changed(&self, old: &Self) -> bool {
        // Updating a key must not attempt to validate or store an unrelated
        // service configuration, including one from an older version.
        if self.ai == old.ai {
            return false;
        }
        let mut previous = old.ai.clone();
        previous.open_key.clone_from(&self.ai.open_key);
        previous.next_key.clone_from(&self.ai.next_key);
        previous.previous_key.clone_from(&self.ai.previous_key);
        self.ai != previous
    }

    pub(crate) fn shortcuts_changed(&self, old: &Self) -> bool {
        self.shortcuts != old.shortcuts
            || self.ai.open_key != old.ai.open_key
            || self.ai.next_key != old.ai.next_key
            || self.ai.previous_key != old.ai.previous_key
    }

    pub(super) fn reset_shortcuts(&mut self) {
        for b in ALL {
            b.set(self, b.default);
        }
    }
}

pub(super) struct ClipboardInput {
    pub chord: Chord,
    source: ClipboardSource,
}

enum ClipboardSource {
    Frame,
    KeyRelease,
    ModifiersReleasedFirst,
}

impl ClipboardInput {
    pub(super) fn allows_paste(&self, cfg: &Settings, requested: bool) -> bool {
        let Chord { key, mods } = self.chord;
        match self.source {
            // A menu or RequestPaste response has no corresponding key-up.
            ClipboardSource::Frame
                if requested || !(mods.mac_cmd || mods.ctrl || key == Key::Insert) =>
            {
                return true;
            }
            // With no modifiers left, Ctrl+V and Ctrl+Shift+V are indistinguishable.
            // Only accept this gesture when both still paste.
            ClipboardSource::ModifiersReleasedFirst
                if !cfg!(target_os = "macos")
                    && key == Key::V
                    && cfg.shortcut(key, CTRL) != Some(Command::Paste) =>
            {
                return false;
            }
            _ => (),
        }
        cfg.shortcut(key, mods) == Some(Command::Paste)
    }
}

/// egui-winit replaces a clipboard key-down with a clipboard event. A quick
/// press and release can leave the frame with no modifiers. The matching
/// key-up still identifies the original chord. Never copy the clipboard data.
pub(super) fn clipboard_chords(
    raw: &eframe::egui::RawInput,
    previous: Modifiers,
) -> std::vec::IntoIter<ClipboardInput> {
    let held = if raw.modifiers.is_none() {
        previous
    } else {
        raw.modifiers
    };
    let mut chords = Vec::new();
    for (i, event) in raw.events.iter().enumerate() {
        let key = match event {
            Event::Copy if super::insert_pressed() => Key::Insert,
            Event::Copy => Key::C,
            Event::Cut if cfg!(windows) && held.shift && !held.ctrl => Key::Delete,
            Event::Cut => Key::X,
            Event::Paste(_) if cfg!(windows) && held.shift && !held.ctrl => Key::Insert,
            Event::Paste(_) => Key::V,
            _ => continue,
        };
        let mut input = ClipboardInput {
            chord: Chord::event(key, held),
            source: ClipboardSource::Frame,
        };
        for next in &raw.events[i + 1..] {
            match next {
                Event::Key {
                    key,
                    pressed: false,
                    modifiers,
                    ..
                } if matches!(
                    (event, key),
                    (Event::Copy, Key::C) | (Event::Cut, Key::X) | (Event::Paste(_), Key::V)
                ) || cfg!(windows)
                    && matches!(
                        (event, key),
                        (Event::Copy | Event::Paste(_), Key::Insert) | (Event::Cut, Key::Delete)
                    ) =>
                {
                    input.source = ClipboardSource::KeyRelease;
                    let mods = if !modifiers.is_none() {
                        *modifiers
                    } else if !held.is_none() {
                        held
                    } else {
                        input.source = ClipboardSource::ModifiersReleasedFirst;
                        match (event, key) {
                            (Event::Copy, Key::Insert) => CTRL,
                            (_, Key::Insert | Key::Delete) => SHIFT,
                            _ => PRIMARY,
                        }
                    };
                    input.chord = Chord::event(*key, mods);
                    break;
                }
                Event::Key { pressed: true, .. } | Event::Copy | Event::Cut | Event::Paste(_) => {
                    break;
                }
                _ => (),
            }
        }
        chords.push(input);
    }
    chords.into_iter()
}

pub(super) fn companion_text(event: &Event) -> bool {
    matches!(event, Event::Key {key, modifiers, pressed: true, ..}
        if Chord::event(*key, *modifiers).produces_text())
}

/// An editor that takes an Option/Alt shortcut must also take its companion
/// text event. Preserve subsequent input in the same frame.
pub(super) fn filter_editor(events: &mut Vec<Event>, mut keep: impl FnMut(&Event) -> bool) {
    let mut skip_text = false;
    events.retain(|event| {
        if std::mem::take(&mut skip_text) && matches!(event, Event::Text(_)) {
            return false;
        }
        let retained = keep(event);
        skip_text = !retained && companion_text(event);
        retained
    });
}
