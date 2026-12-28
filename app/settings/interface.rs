use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabAction {
    Rename,
    Close,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabNumbers {
    FirstNine,
    All,
    None,
}

/// Options for the workbench, independent of any particular connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub opacity: f32,
    pub startup_shell: bool,
    /// Empty first slot uses the default local shell. Other empty slots are skipped.
    pub startup_sessions: [Option<crate::Shell>; 4],
    pub confirm_tab: bool,
    pub confirm_quit: bool,
    pub numbers: TabNumbers,
    /// Seconds before the tab under the pointer opens. Zero turns this off.
    pub hover_tab: f32,
    pub double_click: TabAction,
    pub middle_click: TabAction,
    pub hidden_files: bool,
    pub alternate_rows: bool,
    pub caret_line: bool,
    pub highlight_prompt: bool,
    pub show_wrap: bool,
    pub blink_period: f32,
    pub caret_width: f32,
    pub local_copy: bool,
    pub show_markers: bool,
    pub columns: String,
    pub mouse_move: bool,
    pub mouse_wheel: bool,
    pub mouse_buttons: [bool; 3],
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            opacity: 1.,
            startup_shell: false,
            startup_sessions: [None; 4],
            confirm_tab: true,
            confirm_quit: true,
            numbers: TabNumbers::FirstNine,
            hover_tab: 0.2,
            double_click: TabAction::Rename,
            middle_click: TabAction::Close,
            hidden_files: false,
            alternate_rows: false,
            caret_line: true,
            highlight_prompt: true,
            show_wrap: true,
            blink_period: 0.5,
            caret_width: 1.5,
            local_copy: false,
            show_markers: true,
            columns: String::new(),
            mouse_move: true,
            mouse_wheel: true,
            mouse_buttons: [true; 3],
        }
    }
}

impl Interface {
    pub(super) fn normalize(&mut self) {
        self.opacity = self.opacity.clamp(0.2, 1.);
        self.hover_tab = self.hover_tab.clamp(0., 5.);
        self.blink_period = self.blink_period.clamp(0.1, 5.);
        self.caret_width = self.caret_width.clamp(0.5, 5.);
        self.columns = self.columns.chars().take(128).collect();
    }
}
