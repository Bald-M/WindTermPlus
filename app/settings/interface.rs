use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabAction {
    None,
    Close,
    Rename,
    Duplicate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabNumbers {
    None,
    FirstNine,
    All,
}

/// The tab that becomes active when the active one is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NextTab {
    Left,
    Right,
    #[default]
    Previous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Elide {
    None,
    Left,
    Middle,
    Right,
}

/// What a right click does in the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RightClick {
    Menu,
    Paste,
    CopyOrPaste,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkerStyle {
    Background,
    Line,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerminalFont {
    JetBrainsMono,
    IbmPlexMono,
    SourceCodePro,
    SpaceMono,
    #[default]
    #[serde(other)]
    RobotoMono,
}

/// Options for the workbench, independent of any particular connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub opacity: f32,
    /// Reopen the local shells of the last window. Remote sessions are never restored.
    pub restore_shells: bool,
    pub last_shells: Vec<crate::Shell>,
    pub startup_shell: bool,
    /// Empty first slot uses the default local shell. Other empty slots are skipped.
    pub startup_sessions: [Option<crate::Shell>; 4],
    pub confirm_tab: bool,
    pub confirm_quit: bool,
    pub next_tab: NextTab,
    /// Seconds. Zero never activates a tab by hovering.
    pub hover_tab: f32,
    pub numbers: TabNumbers,
    pub elide: Elide,
    pub double_click: TabAction,
    pub middle_click: TabAction,
    pub right_click: TabAction,
    pub terminal_click: RightClick,
    pub confirm_paste: bool,
    pub confirm_paste_alternate: bool,
    /// Characters typed before a command from the history is suggested.
    pub completion_after: u16,
    /// Days. Zero keeps commands until the history is full.
    pub history_days: u16,
    pub history_size: usize,
    pub hidden_files: bool,
    pub hide_pointer: bool,
    /// Factors of the automatic spacing. Zero is automatic.
    pub line_spacing: f32,
    pub character_spacing: f32,
    pub theme_fonts: bool,
    pub terminal_font: TerminalFont,
    /// The size before zooming, if the theme does not decide.
    pub base_size: f32,
    pub alternate_rows: bool,
    pub caret_line: bool,
    pub caret_word: bool,
    pub highlight_pair: bool,
    pub highlight_prompt: bool,
    pub incremental_search: bool,
    pub show_wrap: bool,
    /// Zero wraps at the edge of the window.
    pub wrap_column: u16,
    pub blink_period: f32,
    pub caret_width: f32,
    pub local_copy: bool,
    pub show_markers: bool,
    pub marker_style: MarkerStyle,
    pub columns: String,
    pub mouse_move: bool,
    pub mouse_wheel: bool,
    pub mouse_double: bool,
    pub mouse_buttons: [bool; 3],
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            opacity: 1.,
            restore_shells: true,
            last_shells: Vec::new(),
            startup_shell: false,
            startup_sessions: [None; 4],
            confirm_tab: true,
            confirm_quit: true,
            next_tab: NextTab::Previous,
            hover_tab: 0.2,
            numbers: TabNumbers::FirstNine,
            elide: Elide::Middle,
            double_click: TabAction::Close,
            middle_click: TabAction::Rename,
            right_click: TabAction::None,
            terminal_click: RightClick::Menu,
            confirm_paste: true,
            confirm_paste_alternate: false,
            completion_after: 1,
            history_days: 30,
            history_size: 10_000,
            hidden_files: false,
            hide_pointer: true,
            line_spacing: 0.,
            character_spacing: 0.,
            theme_fonts: true,
            terminal_font: TerminalFont::default(),
            base_size: 13.,
            alternate_rows: false,
            caret_line: true,
            caret_word: true,
            highlight_pair: true,
            highlight_prompt: true,
            incremental_search: true,
            show_wrap: true,
            wrap_column: 0,
            blink_period: 0.5,
            caret_width: 1.5,
            local_copy: false,
            show_markers: true,
            marker_style: MarkerStyle::Line,
            columns: String::new(),
            mouse_move: true,
            mouse_wheel: true,
            mouse_double: true,
            mouse_buttons: [true, true, false],
        }
    }
}

impl Interface {
    pub const MAX_LAST_SHELLS: usize = 16;

    /// A file written before these options existed keeps the behavior that its
    /// owner already knows. Only a new installation starts with WindTerm's defaults.
    pub(super) fn keep_earlier_behavior(saved: &mut serde_json::Map<String, serde_json::Value>) {
        for (key, value) in [
            ("restore_shells", false.into()),
            ("next_tab", "Left".into()),
            ("hover_tab", 0.into()),
            ("double_click", "Rename".into()),
            ("middle_click", "Close".into()),
            ("confirm_paste_alternate", true.into()),
            ("history_days", 0.into()),
            ("history_size", 1000.into()),
            ("elide", "Right".into()),
            ("hide_pointer", false.into()),
            ("caret_word", false.into()),
            ("highlight_pair", false.into()),
            ("mouse_buttons", vec![true; 3].into()),
        ] {
            saved.entry(key).or_insert(value);
        }
    }

    pub(super) fn normalize(&mut self) {
        self.opacity = self.opacity.clamp(0.1, 1.);
        self.hover_tab = self.hover_tab.clamp(0., 60.);
        self.last_shells.truncate(Self::MAX_LAST_SHELLS);
        self.completion_after = self.completion_after.clamp(1, 999);
        self.history_days = self.history_days.min(99);
        self.history_size = self.history_size.clamp(1000, 99_999);
        self.line_spacing = self.line_spacing.clamp(0., 2.);
        self.character_spacing = self.character_spacing.clamp(0., 2.);
        self.base_size = self.base_size.clamp(6., 72.);
        self.wrap_column = self.wrap_column.min(10_000);
        self.blink_period = self.blink_period.clamp(0., 5.);
        self.caret_width = self.caret_width.clamp(0., 5.);
        self.columns = self.columns.chars().take(128).collect();
    }

    pub fn font_face(&self) -> TerminalFont {
        if self.theme_fonts {
            TerminalFont::default()
        } else {
            self.terminal_font
        }
    }

    /// The font size at zoom level zero.
    pub fn font_base(&self) -> f32 {
        if self.theme_fonts {
            13.
        } else {
            self.base_size
        }
    }
}
