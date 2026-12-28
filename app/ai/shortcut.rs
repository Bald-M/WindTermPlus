use eframe::egui::{Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shortcut {
    key: Key,
    command: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

impl Shortcut {
    pub fn parse(text: &str) -> Option<Self> {
        let mut keys = text.split('+').map(str::trim).rev();
        let key = keys.next()?;
        let key = Key::from_name(key).or_else(|| {
            let mut name = key.to_lowercase();
            name.get_mut(..1)?.make_ascii_uppercase();
            Key::from_name(&name)
        })?;
        let mut s = Self {
            key,
            command: false,
            ctrl: false,
            alt: false,
            shift: false,
        };
        for name in keys {
            match name.to_ascii_lowercase().as_str() {
                "cmd" | "command" | "⌘" if cfg!(target_os = "macos") => s.command = true,
                "ctrl" | "control" | "⌃" => s.ctrl = true,
                "alt" | "option" | "⌥" => s.alt = true,
                "shift" | "⇧" => s.shift = true,
                _ => return None,
            }
        }
        // A plain key or a control sequence must keep reaching the shell.
        let modified = s.command || s.alt || (s.ctrl && s.shift);
        let reserved = matches!(key, Key::Tab | Key::Enter | Key::Escape)
            || crate::ui::reserved_shortcut(key, s.modifiers());
        (modified && !reserved).then_some(s)
    }

    fn modifiers(self) -> Modifiers {
        Modifiers {
            alt: self.alt,
            ctrl: self.ctrl,
            shift: self.shift,
            mac_cmd: self.command,
            command: if cfg!(target_os = "macos") {
                self.command
            } else {
                self.ctrl
            },
        }
    }

    pub fn matches(self, key: Key, mods: Modifiers) -> bool {
        key == self.key
            && (mods.mac_cmd, mods.ctrl, mods.alt, mods.shift)
                == (self.command, self.ctrl, self.alt, self.shift)
    }
}
