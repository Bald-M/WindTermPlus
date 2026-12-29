use eframe::egui::{Key, Modifiers};

/// Only physical modifiers distinguish bindings. egui's "command" is an
/// additional, platform-dependent alias for Command or Control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::ui) struct Chord {
    pub key: Key,
    pub mods: Modifiers,
}

impl Chord {
    pub const fn new(key: Key, mut mods: Modifiers) -> Self {
        // Normalize the shifted logical keys that winit reports on some layouts.
        let key = match key {
            Key::Questionmark => Key::Slash,
            Key::Plus => Key::Equals,
            Key::OpenCurlyBracket => Key::OpenBracket,
            Key::CloseCurlyBracket => Key::CloseBracket,
            Key::Exclamationmark => Key::Num1,
            Key::Colon => Key::Semicolon,
            Key::Pipe => Key::Backslash,
            _ => key,
        };
        mods.command = false;
        Self { key, mods }
    }

    pub fn event(key: Key, mut mods: Modifiers) -> Self {
        if !cfg!(target_os = "macos") && mods.mac_cmd {
            mods = if mods.shift {
                super::EXTRA
            } else {
                super::PRIMARY
            };
        }
        Self::new(key, mods)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('+').rev().map(str::trim);
        let name = parts.next()?;
        let key = Key::from_name(name).or_else(|| {
            Key::ALL
                .iter()
                .copied()
                .find(|k| k.name().eq_ignore_ascii_case(name))
        })?;
        let mut mods = Modifiers::NONE;
        for name in parts {
            let flag = match name.to_ascii_lowercase().as_str() {
                "cmd" | "command" | "⌘" if cfg!(target_os = "macos") => Modifiers::MAC_CMD,
                "ctrl" | "control" | "⌃" => Modifiers::CTRL,
                "alt" | "option" | "⌥" => Modifiers::ALT,
                "shift" | "⇧" => Modifiers::SHIFT,
                _ => return None,
            };
            if mods | flag == mods {
                return None;
            }
            mods |= flag;
        }
        Some(Self::new(key, mods))
    }

    // winit emits a Text event immediately after printable Option/Alt keys.
    pub fn produces_text(self) -> bool {
        self.mods.alt
            && !self.mods.ctrl
            && !self.mods.mac_cmd
            && (self.key.symbol_or_name().chars().count() == 1
                && !matches!(
                    self.key,
                    Key::ArrowLeft | Key::ArrowRight | Key::ArrowDown | Key::ArrowUp
                )
                || matches!(self.key, Key::Space | Key::Quote))
    }

    pub fn name(self) -> String {
        let mut name = String::new();
        for (active, part) in [
            (self.mods.ctrl, "Ctrl+"),
            (self.mods.alt, "Alt+"),
            (self.mods.shift, "Shift+"),
            (self.mods.mac_cmd, "Cmd+"),
        ] {
            if active {
                name.push_str(part);
            }
        }
        name.push_str(self.key.name());
        name
    }

    pub fn label(self) -> String {
        let mut label = String::new();
        let mac = cfg!(target_os = "macos");
        for (active, symbol, word) in [
            (self.mods.ctrl, "⌃", "Ctrl+"),
            (self.mods.shift, "⇧", "Shift+"),
            (self.mods.alt, "⌥", "Alt+"),
            (self.mods.mac_cmd, "⌘", "Cmd+"),
        ] {
            if active {
                label.push_str(if mac { symbol } else { word });
            }
        }
        label.push_str(match self.key {
            Key::ArrowDown => "↓",
            Key::ArrowUp => "↑",
            Key::ArrowLeft => "←",
            Key::ArrowRight => "→",
            Key::Escape => "Esc",
            Key::Quote => "'",
            Key::Minus => "-",
            _ => self.key.symbol_or_name(),
        });
        label
    }

    fn system_command(self) -> bool {
        if cfg!(target_os = "macos") {
            self.mods.mac_cmd
        } else {
            self.mods.ctrl
        }
    }

    /// These keys can be bound in the terminal. Text fields keep navigation,
    /// deletion, selection and undo/redo even with legacy assistant bindings.
    pub fn editor_key(self) -> bool {
        use Key::*;
        matches!(
            self.key,
            ArrowLeft
                | ArrowRight
                | ArrowDown
                | ArrowUp
                | Home
                | End
                | Backspace
                | Delete
                | PageUp
                | PageDown
        ) || (self.system_command() && !self.mods.alt && matches!(self.key, A | Y | Z))
    }

    /// Keep ordinary typing, control sequences and system shortcuts available.
    pub fn available(self) -> bool {
        use Key::*;
        let m = self.mods;
        if matches!(self.key, Escape | Copy | Paste | Cut | BrowserBack)
            || (!cfg!(target_os = "macos") && m.alt && self.key == F4)
            || (self.key == Tab && (m.mac_cmd || m.alt))
            || (m.mac_cmd && matches!(self.key, H | M | Space))
            || (m.mac_cmd && m.ctrl && matches!(self.key, F | Q))
        {
            return false;
        }
        // egui-winit replaces these keys with clipboard events before we get
        // them. They can be restored on their own rows, never reassigned.
        if self.system_command() && matches!(self.key, C | V | X)
            || cfg!(windows)
                && ((m.shift && matches!(self.key, Insert | Delete))
                    || (m.ctrl && self.key == Insert))
        {
            return false;
        }
        m.mac_cmd
            || m.alt
            || (m.ctrl && (m.shift || self.key == Tab))
            || (F1..=F35).contains(&self.key)
            || (m.shift && matches!(self.key, PageUp | PageDown | Home | End | Insert | Delete))
    }
}
