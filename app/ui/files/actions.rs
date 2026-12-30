//! The remote menu and its keyboard equivalents share selection rules.
use super::*;
use egui::Modifiers;
use table::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Remove,
    Rename,
    Move,
    Download,
    Upload,
    NewDirectory,
    NewFile,
    NewLink,
    Property,
}

fn shortcut(key: Key, mods: Modifiers) -> Option<Action> {
    use Kind::*;
    let kind = if mods.is_none() {
        match key {
            Key::F5 => return Some(Action::Refresh),
            Key::Delete => Remove,
            Key::F2 => Rename,
            Key::F6 => Move,
            Key::F3 => Download,
            Key::F4 => Upload,
            Key::F7 => return Some(Action::InsertDirectory),
            _ => return None,
        }
    } else if mods == Modifiers::ALT && key == Key::Enter {
        Property
    } else {
        let extra = if mods.mac_cmd && !mods.alt && !mods.ctrl {
            mods.shift
        } else if !cfg!(target_os = "macos") && mods.ctrl && mods.shift && !mods.mac_cmd {
            mods.alt
        } else {
            return None;
        };
        match key {
            Key::N if extra => NewDirectory,
            Key::N => NewFile,
            Key::L if !extra => NewLink,
            _ => return None,
        }
    };
    Some(Action::Remote(kind))
}

impl Files {
    pub(super) fn available(&self, kind: Kind, entry: Option<&Entry>) -> bool {
        use Kind::*;
        if self.loading.is_some()
            || self.error.is_some()
            || !self.directory.is_absolute()
            || (self.busy.is_some() && kind != Property)
        {
            return false;
        }
        match kind {
            Remove | Rename | Move => entry.is_some(),
            Download => entry.is_some_and(|e| {
                e.directory || e.mode.is_some_and(|mode| mode & 0o170000 == 0o100000)
            }),
            Upload | NewDirectory | NewFile | NewLink | Property => true,
        }
    }

    pub(super) fn focused(&self, ctx: &Context) -> bool {
        self.socket.is_some()
            && self.focus.is_some_and(|id| {
                if egui::Popup::is_any_open(ctx) {
                    egui::Popup::is_id_open(ctx, id.with("popup"))
                } else {
                    ctx.memory(|m| m.has_focus(id))
                }
            })
    }

    fn queue(&mut self, ctx: &Context, action: Action) {
        let entry = self.selected.and_then(|i| self.entries.get(i));
        if let Action::Remote(kind) = action
            && !self.available(kind, entry)
        {
            return;
        }
        let path = entry.map_or(&self.directory, |e| &e.path);
        self.shortcut = Some((action, path.clone()));
        egui::Popup::close_all(ctx);
    }

    pub(in crate::ui) fn discard_shortcut(&mut self) {
        self.shortcut = None;
    }

    pub(in crate::ui) fn keyboard(&mut self, ctx: &Context, raw: &mut egui::RawInput) -> bool {
        if !self.focused(ctx) {
            return self.shortcut.is_some();
        }
        if egui::Popup::is_any_open(ctx)
            && raw.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            })
        {
            self.restore_focus = true;
        }
        let previews = !egui::Popup::is_any_open(ctx)
            && self
                .selected
                .and_then(|i| self.entries.get(i))
                .is_some_and(|e| !e.directory);
        let mut clicked = false;
        raw.events.retain(|event| {
            if matches!(
                event,
                Event::PointerButton { pressed: true, .. } | Event::Touch { .. }
            ) {
                clicked = true;
            }
            if !clicked && previews {
                match event {
                    Event::Key {
                        key: Key::Space,
                        modifiers: Modifiers::NONE,
                        pressed,
                        repeat,
                        ..
                    } => {
                        if *pressed && !*repeat && self.shortcut.is_none() {
                            self.queue(ctx, Action::View { edit: false });
                        }
                        return false;
                    }
                    // The same key also arrives as text for the terminal.
                    Event::Text(text) if text == " " => return false,
                    _ => {}
                }
            }
            if !clicked
                && let Event::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat,
                    ..
                } = event
                && let Some(action) = shortcut(*key, *modifiers)
            {
                if *pressed && !*repeat && self.shortcut.is_none() {
                    self.queue(ctx, action);
                }
                return false;
            }
            true
        });
        // The command runs when the panel is drawn. Any text or paste in
        // this batch must not be forwarded to the terminal in the meantime.
        self.shortcut.is_some()
    }

    #[cfg(target_os = "macos")]
    pub(in crate::ui) fn native_new_file(&mut self, ctx: &Context) -> bool {
        if !self.focused(ctx) {
            return false;
        }
        self.queue(ctx, Action::Remote(Kind::NewFile));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filer_shortcuts_leave_modified_terminal_keys_and_text_editors_alone() {
        let ctx = Context::default();
        let row = egui::Id::new("entry");
        let mut files = Files {
            socket: Some("test-mux".into()),
            directory: std::env::temp_dir(),
            focus: Some(row),
            ..Default::default()
        };
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let cmd = Modifiers::MAC_CMD | Modifiers::COMMAND;
        let mut raw = egui::RawInput {
            events: vec![key(Key::L, cmd), key(Key::Delete, Modifiers::NONE)],
            ..Default::default()
        };
        ctx.memory_mut(|m| m.request_focus(egui::Id::new("path")));
        files.keyboard(&ctx, &mut raw);
        assert_eq!(raw.events.len(), 2);
        ctx.memory_mut(|m| m.request_focus(row));
        files.keyboard(&ctx, &mut raw);
        assert!(raw.events.is_empty());
        assert!(matches!(
            files.shortcut.take(),
            Some((Action::Remote(Kind::NewLink), _))
        ));
        raw.events = vec![
            key(Key::F3, Modifiers::ALT),
            key(Key::N, cmd | Modifiers::ALT),
            key(Key::Delete, Modifiers::SHIFT),
        ];
        files.keyboard(&ctx, &mut raw);
        assert_eq!(raw.events.len(), 3);
        assert!(files.shortcut.is_none());
    }

    #[test]
    fn entry_shortcuts_must_not_leak_a_batched_paste_to_the_remote_shell() {
        use eframe::App;
        let ctx = Context::default();
        let mut app = TerminalApp::start(
            &ctx,
            Settings {
                start_dir: "invalid".into(),
                ..Default::default()
            },
            None,
        );
        let row = egui::Id::new("file");
        app.files.socket = Some("test-mux".into());
        app.files.directory = std::env::temp_dir();
        app.files.focus = Some(row);
        ctx.memory_mut(|m| m.request_focus(row));
        let mut raw = egui::RawInput {
            events: vec![
                Event::Key {
                    key: Key::N,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::MAC_CMD,
                },
                Event::Paste("a file".into()),
            ],
            ..Default::default()
        };
        app.raw_input_hook(&ctx, &mut raw);
        assert!(matches!(raw.events.as_slice(), [Event::Paste(text)] if text=="a file"));
        // A native toggle can hide the dock after keyboard processing.
        app.run(&ctx, Command::ToggleSidebar);
        let _ = ctx.run(raw, |ctx| {
            app.update(ctx, &mut eframe::Frame::_new_kittest())
        });
        assert!(app.files.shortcut.is_none());
    }
}
