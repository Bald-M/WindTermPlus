//! Drive the real native window and a temporary login shell without using personal profiles.
use eframe::egui::{self, Event, Key, Modifiers, ViewportCommand};
use std::{
    env, fs,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};
use windterm_plus::{Protocol, Server, Settings, Shell, TerminalApp, Theme};

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn click(events: &mut Vec<Event>, x: f32, y: f32) {
    let pos = egui::pos2(x, y);
    events.push(Event::PointerMoved(pos));
    for pressed in [true, false] {
        events.push(Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    events.push(Event::PointerGone);
}

/// Every page of the session dialog, as (protocol tab, navigation row, name).
fn session_pages(mode: &str) -> Vec<(usize, usize, String)> {
    let common = "session terminal bell mode keyboard security logging window selection";
    let tail = "x-y-z-modem";
    let net = "connection proxy";
    let mut list = Vec::new();
    for (tab, (name, own)) in [
        ("shell", "shell process".to_owned()),
        (
            "ssh",
            format!("ssh {net} authentication agent ciphers key-exchange mac-hashes public-keys sftp x11"),
        ),
        ("telnet", format!("telnet {net}")),
        ("tcp", format!("tcp {net}")),
        ("serial", "serial protocol".to_owned()),
    ]
    .into_iter()
    .enumerate()
    {
        // Only SSH sessions can be saved and edited.
        if mode == "edit" && name != "ssh" {
            continue;
        }
        let pages = format!("{common} {own} {tail}");
        list.extend(
            pages
                .split(' ')
                .enumerate()
                .map(|(row, page)| (tab, row, format!("{mode}-{name}-{page}"))),
        );
    }
    list
}

/// Clicks in the new-session window, and the captures taken after some of
/// them. Returning to the tree gives it the focus before a capture.
fn session_states() -> Vec<(f32, f32, &'static str)> {
    let page = |row: usize| 46. + 24. * row as f32;
    let (proxy, auth, agent, modem) = (page(11), page(12), page(13), page(20));
    let mut list = vec![
        // A negative position captures without a click.
        (-1., -1., "open"),
        (64., 12., "click-shell"),
        (320., 12., "click-telnet"),
        (448., 12., "click-tcp"),
        (576., 12., "click-serial"),
        (192., 12., "click-ssh"),
        (111., page(2), ""),
        (240., 76., "blurred"),
        (19., page(1), "collapsed"),
        (19., page(1), ""),
        (111., proxy, ""),
        (400., 75., "popup-proxy"),
        (400., 195., ""),
        (111., proxy, "proxy-jump-servers"),
    ];
    for (row, spots) in [
        (
            0,
            &[
                (470., 203., "hover-combo"),
                (470., 144., "hover-edit"),
                (470., 86., "hover-port"),
                (582., 144., "hover-color"),
                (616., 144., "hover-icon"),
                (111., 94., "hover-tree"),
                (320., 12., "hover-tab"),
                (418., 588., "hover-cancel"),
            ][..],
        ),
        (
            3,
            &[(300., 76., "hover-check"), (300., 178., "hover-radio")],
        ),
        (
            12,
            &[
                (616., 305., "hover-browse"),
                (308., 249., "hover-subtab"),
                (320., 434., "hover-view"),
            ],
        ),
    ] {
        list.push((111., page(row), ""));
        list.extend(spots);
    }
    for (row, y, tabs) in [
        (
            modem,
            241.,
            [
                (330., "x-y-z-modem-y-modem"),
                (398., "x-y-z-modem-z-modem"),
                (262., "x-y-z-modem-x-modem"),
            ],
        ),
        (
            agent,
            137.,
            [
                (308., "agent-linux"),
                (365., "agent-windows"),
                (255., "agent-macos"),
            ],
        ),
        (
            auth,
            249.,
            [
                (308., "authentication-linux"),
                (365., "authentication-windows"),
                (255., "authentication-macos"),
            ],
        ),
    ] {
        list.push((111., row, ""));
        for (x, name) in tabs {
            list.extend([(x, y, ""), (111., row, name)]);
        }
    }
    list.extend([(111., page(0), ""), (470., 201., "popup-term")]);
    list.push((111., page(3), ""));
    // Dragging the corner grows a centered window on every side.
    list.extend([
        (635., 603., "press"),
        (695., 643., "move"),
        (695., 643., "release"),
    ]);
    for (row, name) in [
        (3, "resized-mode"),
        (9, "resized-ssh"),
        (14, "resized-ciphers"),
        (4, "resized-keyboard"),
        (5, "resized-security"),
        (7, "resized-window"),
        (12, "resized-authentication"),
        (15, "resized-exchange"),
        (13, "resized-agent"),
        (20, "resized-modem"),
        (0, "resized-session"),
    ] {
        list.push((51., page(row) - 40., name));
    }
    list
}

struct Smoke {
    app: TerminalApp,
    started: Instant,
    since: Instant,
    step: usize,
    waiting: bool,
    focused: bool,
    output: PathBuf,
    scenario: String,
}

impl Smoke {
    /// The `pages-<mode>[-light]` scenarios visit each page of the session dialog.
    fn page_events(&self, mode: &str, events: &mut Vec<Event>) -> Option<String> {
        let top = if mode == "new" { 92. } else { 64. };
        match (mode, self.step) {
            ("edit", 0) => {
                click(events, 1035., 148.);
                events.pop();
                for event in events {
                    if let Event::PointerButton { button, .. } = event {
                        *button = egui::PointerButton::Secondary;
                    }
                }
            }
            ("edit", 1) => click(events, 1090., 333.),
            (_, 0) => events.push(key(Key::N, Modifiers::MAC_CMD)),
            ("default", 1) => click(events, 347., 667.),
            (_, 1) => {}
            ("states", step) => {
                let (x, y, name) = session_states()[step - 2];
                let at = egui::pos2(260. + x, 80. + y);
                if let "press" | "move" | "release" = name {
                    events.push(Event::PointerMoved(at));
                    if name != "move" {
                        events.push(Event::PointerButton {
                            pos: at,
                            button: egui::PointerButton::Primary,
                            pressed: name == "press",
                            modifiers: Modifiers::NONE,
                        });
                    }
                    return None;
                }
                if name.starts_with("hover") {
                    events.push(Event::PointerMoved(at));
                } else if x >= 0. {
                    click(events, at.x, at.y);
                }
                return (!name.is_empty()).then(|| format!("var-{name}"));
            }
            (_, step) => {
                // Two steps per page: the protocol tab, then the navigation row.
                let (tab, row, name) = session_pages(mode).swap_remove(step / 2 - 1);
                if step % 2 == 1 {
                    click(events, 371., top + 34. + row as f32 * 24.);
                    return Some(name);
                }
                if row == 0 && mode != "edit" {
                    click(events, 324. + 128. * tab as f32, top);
                }
            }
        }
        None
    }

    fn events(&mut self, ctx: &egui::Context, events: &mut Vec<Event>) -> Option<&'static str> {
        let cmd = Modifiers::MAC_CMD;
        let primary = if cfg!(target_os = "macos") {
            cmd
        } else {
            Modifiers::CTRL | Modifiers::SHIFT
        };
        let help = if cfg!(target_os = "macos") {
            primary
        } else {
            primary | Modifiers::ALT
        };
        let plain = Modifiers::NONE;
        let enter = key(Key::Enter, plain);
        let esc = key(Key::Escape, plain);
        let mut line = |s: &str| events.extend([Event::Text(s.into()), enter.clone()]);
        match (self.scenario.as_str(), self.step) {
            ("shortcuts-light" | "shortcuts-compact", 0) => {
                events.push(key(Key::Slash, help));
                Some(if self.scenario == "shortcuts-light" {
                    "keys-light"
                } else {
                    "keys-compact"
                })
            }
            ("shortcuts", step) => {
                match step {
                    0 | 5 => events.push(key(Key::Slash, help)),
                    1 => click(events, 736., 152.),
                    2 => events.push(key(Key::N, primary)),
                    3 => events.push(key(Key::F8, Modifiers::ALT)),
                    4 => click(events, 818., 620.),
                    6 => click(events, 591., 93.),
                    7 => events.push(Event::Text("Alt+F8".into())),
                    8 => events.push(Event::Text("0".into())),
                    _ => return None,
                }
                match step {
                    0 => Some("keys-dark"),
                    1 => Some("keys-record"),
                    2 => Some("keys-conflict"),
                    3 => Some("keys-changed"),
                    5 => Some("keys-applied"),
                    7 => Some("keys-filter"),
                    8 => Some("keys-empty"),
                    _ => None,
                }
            }
            ("terminal-menu" | "terminal-menu-light", 0) => {
                line("echo WindTermPlus");
                None
            }
            ("terminal-menu" | "terminal-menu-light", 1) => {
                click(events, 300., 497.);
                events.pop();
                for event in events {
                    if let Event::PointerButton { button, .. } = event {
                        *button = egui::PointerButton::Secondary;
                    }
                }
                Some(if self.scenario.ends_with("-light") {
                    "terminal-menu-light"
                } else {
                    "terminal-menu"
                })
            }
            ("chrome" | "chrome-light", 0) => {
                events.push(key(Key::N, cmd));
                None
            }
            ("chrome" | "chrome-light", 7) => {
                click(events, 731., 134.);
                events.push(Event::Text("demo".into()));
                None
            }
            ("chrome" | "chrome-light", 12) => {
                events.push(esc);
                Some(if self.scenario == "chrome" {
                    "chrome-workbench"
                } else {
                    "white-chrome-workbench"
                })
            }
            ("chrome" | "chrome-light", 13) => {
                events.push(key(Key::Comma, cmd));
                None
            }
            ("chrome" | "chrome-light", step) => {
                // Hold each button, then release away from it so no action runs.
                let (x, y, name, press) = match step {
                    1 | 15 => (580., 400., "active", None),
                    2 | 16 => (580., 400., "inactive", None),
                    3 => (274., 66., "close-pressed", Some(true)),
                    5 => (314., 66., "zoom-pressed", Some(true)),
                    8 => (580., 400., "connect", None),
                    9 => (851., 667., "connect-hover", None),
                    10 => (851., 667., "connect-pressed", Some(true)),
                    17 => (833., 620., "close-hover", None),
                    18 => (833., 620., "close-button-pressed", Some(true)),
                    14 => (580., 400., "", None),
                    _ => (580., 400., "", Some(false)),
                };
                self.focused = !matches!(step, 2 | 16);
                let pos = egui::pos2(x, y);
                events.push(Event::PointerMoved(pos));
                if let Some(pressed) = press {
                    events.push(Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: plain,
                    });
                }
                Some(match (step, self.scenario.as_str(), name) {
                    (_, _, "") => return None,
                    (15, "chrome", _) => "chrome-preferences",
                    (15, ..) => "white-chrome-preferences",
                    (16, "chrome", _) => "chrome-preferences-inactive",
                    (16, ..) => "white-chrome-preferences-inactive",
                    (_, "chrome", "active") => "chrome-active",
                    (_, "chrome", "inactive") => "chrome-inactive",
                    (_, "chrome", "close-pressed") => "chrome-close-pressed",
                    (_, "chrome", "zoom-pressed") => "chrome-zoom-pressed",
                    (_, "chrome", "connect") => "chrome-connect",
                    (_, "chrome", "connect-hover") => "chrome-connect-hover",
                    (_, "chrome", "connect-pressed") => "chrome-connect-pressed",
                    (_, "chrome", "close-hover") => "chrome-close-hover",
                    (_, "chrome", _) => "chrome-close-button-pressed",
                    (_, _, "active") => "white-chrome-active",
                    (_, _, "inactive") => "white-chrome-inactive",
                    (_, _, "close-pressed") => "white-chrome-close-pressed",
                    (_, _, "zoom-pressed") => "white-chrome-zoom-pressed",
                    (_, _, "connect") => "white-chrome-connect",
                    (_, _, "connect-hover") => "white-chrome-connect-hover",
                    (_, _, "connect-pressed") => "white-chrome-connect-pressed",
                    (_, _, "close-hover") => "white-chrome-close-hover",
                    _ => "white-chrome-close-button-pressed",
                })
            }
            ("buttons" | "buttons-light", 0) => {
                events.push(key(Key::N, cmd));
                None
            }
            ("buttons" | "buttons-light", 1) => {
                click(events, 371., 416.);
                None
            }
            ("buttons" | "buttons-light", step @ 9..=13) => {
                let light = self.scenario == "buttons-light";
                let (x, y, dark_name, light_name) = match step {
                    9 => (502., 156., "auth-option", "white-auth-option"),
                    10 => (562., 331., "auth-tab", "white-auth-tab"),
                    11 => (571., 385., "auth-field", "white-auth-field"),
                    12 => (625., 331., "auth-windows", "white-auth-windows"),
                    _ => (514., 331., "auth-mac", "white-auth-mac"),
                };
                click(events, x, y + if light { 3. } else { 0. });
                Some(if light { light_name } else { dark_name })
            }
            ("buttons" | "buttons-light", 14) => {
                click(events, 371., 126.);
                None
            }
            ("buttons" | "buttons-light", 15) => {
                let light = self.scenario == "buttons-light";
                click(events, 876., if light { 226. } else { 223. });
                Some(if light { "white-picker" } else { "new-picker" })
            }
            ("buttons" | "buttons-light", step) => {
                let light = self.scenario == "buttons-light";
                let (x, y, dark_name, light_name) = match step {
                    2 => (274., 66., "title-hover", "white-title-hover"),
                    3 => (765., 667., "cancel-hover", "white-cancel-hover"),
                    4 => (765., 667., "cancel-pressed", "white-cancel-pressed"),
                    5 => (580., 370., "cancel-focus", "white-cancel-focus"),
                    6 => (330., 667., "defaults-hover", "white-defaults-hover"),
                    7 => (330., 667., "defaults-pressed", "white-defaults-pressed"),
                    _ => (580., 370., "defaults-focus", "white-defaults-focus"),
                };
                let pos = egui::pos2(x, y);
                events.push(Event::PointerMoved(pos));
                // Release outside the button to inspect focus without closing the form.
                if matches!(step, 4 | 5 | 7 | 8) {
                    events.push(Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: matches!(step, 4 | 7),
                        modifiers: plain,
                    });
                }
                Some(if light { light_name } else { dark_name })
            }
            ("white" | "mixed", 0) => Some(if self.scenario == "white" {
                "white-startup"
            } else {
                "mixed-startup"
            }),
            ("white" | "mixed", 1) => {
                events.push(key(Key::Comma, cmd));
                None
            }
            ("white" | "mixed", 2) => {
                click(events, 362., 117.);
                Some(if self.scenario == "white" {
                    "white-appearance"
                } else {
                    "mixed-appearance"
                })
            }
            ("white", step @ (3..=5 | 14..=16)) => {
                let (first, from, to, capture) = if step <= 5 {
                    (3, [876., 635.], [910., 659.], "white-preferences-resized")
                } else {
                    (14, [894., 682.], [929., 695.], "white-resized")
                };
                let pos = egui::Pos2::from(if step == first { from } else { to });
                events.push(Event::PointerMoved(pos));
                if step != first + 1 {
                    events.push(Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: step == first,
                        modifiers: plain,
                    });
                }
                (step == first + 2).then_some(capture)
            }
            ("white", 6) => {
                events.push(esc);
                None
            }
            ("white", 7) => {
                events.push(key(Key::N, cmd));
                Some("white-general")
            }
            ("white", 8) => {
                click(events, 371., 174.);
                Some("white-bell")
            }
            ("white", 9) => {
                click(events, 371., 342.);
                Some("white-ssh")
            }
            ("white", 10) => {
                click(events, 371., 273.);
                Some("white-logging")
            }
            ("white", 11) => {
                click(events, 371., 465.);
                Some("white-ciphers")
            }
            ("white", 12) => {
                click(events, 371., 585.);
                Some("white-x11")
            }
            ("white", 13) => {
                click(events, 371., 416.);
                Some("white-auth")
            }
            ("correction" | "correction-light" | "correction-compact", n) => match n {
                0 => {
                    events.push(Event::Text("ps aux | grap".into()));
                    Some("typo")
                }
                1 => {
                    events.push(key(Key::Tab, plain));
                    Some("accepted")
                }
                2 => {
                    events.push(Event::Text(" -v PID | sort -m -k | head -10".into()));
                    Some("options")
                }
                3 => {
                    let x = if self.scenario.ends_with("-light") {
                        605.
                    } else {
                        561.
                    };
                    click(
                        events,
                        x,
                        if self.scenario == "correction-compact" {
                            351.
                        } else {
                            551.
                        },
                    );
                    Some("review")
                }
                4 => {
                    events.push(esc);
                    None
                }
                5 => {
                    events.push(key(Key::U, Modifiers::CTRL));
                    None
                }
                _ => {
                    events.push(Event::Text("git chekout main".into()));
                    Some("subcommand")
                }
            },
            ("ai" | "ai-light", 0) => {
                events.push(Event::Text("echo 中文 suggestion".into()));
                None
            }
            ("ai" | "ai-light", 1) => {
                events.push(enter);
                None
            }
            ("ai" | "ai-light", 2) => {
                events.push(Event::Text("echo 中".into()));
                Some("ai-ghost")
            }
            ("ai" | "ai-light", 3 | 7) => {
                events.push(key(Key::U, Modifiers::CTRL));
                None
            }
            ("ai" | "ai-light", 4) => {
                events.push(key(Key::I, cmd));
                Some("ai-ask")
            }
            ("ai" | "ai-light", 5) => {
                line("在opt创建目录test1");
                Some("ai-ready")
            }
            ("ai" | "ai-light", 6) => {
                events.push(key(Key::Tab, plain));
                Some("ai-inserted")
            }
            ("ai" | "ai-light", 8) => {
                events.push(key(Key::I, cmd));
                None
            }
            ("ai" | "ai-light", 9) => {
                line("清空 build 目录并重启 nginx");
                None
            }
            ("ai" | "ai-light", 10) => {
                events.push(enter);
                Some("ai-risky")
            }
            ("ai" | "ai-light", 11) => {
                events.push(esc);
                None
            }
            ("ai" | "ai-light", 12) => {
                events.push(key(Key::Comma, cmd));
                None
            }
            ("ai" | "ai-light", 13) => {
                click(events, 368., 549.);
                Some("ai-preferences")
            }
            ("ai" | "ai-light", n) => {
                events.push(Event::PointerMoved(egui::pos2(700., 400.)));
                events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0., -330.),
                    modifiers: plain,
                });
                Some(["ai-preferences-2", "ai-preferences-3", "ai-correction"][n - 14])
            }
            ("defaults", 0) => {
                click(events, 22., 16.);
                Some("session-actions")
            }
            ("defaults", 1) => {
                events.push(Event::PointerMoved(egui::pos2(81., 302.)));
                Some("preferences-menu")
            }
            ("defaults", 2) => {
                events.push(esc);
                events.push(Event::PointerGone);
                None
            }
            ("defaults", 3) => {
                events.push(key(Key::N, cmd));
                None
            }
            ("defaults", step) => {
                let n = step - 3;
                let (x, y, name) = [
                    (347., 667., "default-general"),
                    (367., 386., "default-auth"),
                    (330., 64., "default-shell"),
                    (365., 338., "default-process"),
                    (765., 638., "default-cancel"),
                ][n - 1];
                click(events, x, y);
                Some(name)
            }
            ("protocols" | "protocols-light" | "compact", 0) => {
                events.push(key(Key::N, cmd));
                match self.scenario.as_str() {
                    "compact" => Some("compact-session"),
                    "protocols-light" => None,
                    _ => Some("general"),
                }
            }
            ("protocols" | "protocols-light", n) => {
                // Protocol tabs, followed by their transport-specific pages.
                let (x, y, name) = [
                    (324., 92., "v-shellmain"),
                    (368., 366., "v-process"),
                    (580., 92., "v-tel-main"),
                    (368., 342., "v-tel-opts"),
                    (368., 366., "v-tel-con"),
                    (368., 390., "v-tel-proxy"),
                    (708., 92., "v-tcp-main"),
                    (368., 342., "v-tcp-opts"),
                    (368., 366., "v-tcp-con"),
                    (368., 390., "v-tcp-proxy"),
                    (836., 92., "v-serial-main"),
                    (368., 342., "v-serial-opts"),
                    (368., 366., "v-serial-protocol"),
                ][n - 1];
                click(events, x, y);
                Some(match (self.scenario.as_str(), name) {
                    ("protocols-light", "v-shellmain") => "white-shell",
                    ("protocols-light", "v-process") => "white-process",
                    _ => name,
                })
            }
            ("compact", 1) => {
                click(events, 122., 371.);
                Some("compact-auth")
            }
            ("compact", 2) => {
                events.push(esc);
                None
            }
            ("compact", 3) | ("localized", 0 | 5) => {
                events.push(key(Key::Comma, cmd));
                None
            }
            ("compact", 4) => {
                click(events, 108., 55.);
                Some("compact-appearance")
            }
            ("localized", 1 | 6) => {
                click(events, 360., 117.);
                Some(if self.step == 1 {
                    "language-en"
                } else {
                    "language-zh"
                })
            }
            ("localized", 2) => {
                click(events, 738., 131.);
                Some("language-choices")
            }
            ("localized", 3) => {
                click(events, 702., 151.);
                Some("language-draft")
            }
            ("localized", 4) => {
                click(events, 831., 621.);
                Some("workbench-zh")
            }
            ("localized", 7) => {
                events.push(esc);
                None
            }
            ("localized", 8) => {
                events.push(key(Key::N, cmd));
                None
            }
            ("localized", 9) => {
                click(events, 382., 414.);
                Some("auth-zh")
            }
            ("engines" | "engines-light", 0) => {
                // Leave the lower dock empty behind the transparent corners.
                events.push(key(Key::W, cmd));
                None
            }
            ("engines" | "engines-light", 1) => {
                events.push(key(Key::Comma, cmd));
                None
            }
            ("engines" | "engines-light", step) => {
                let capture = step - 2;
                if capture == 0 {
                    click(events, 368., 165.);
                } else {
                    let index = capture % 6;
                    let at = egui::pos2(598., 141. + 20. * index as f32);
                    click(events, at.x, at.y);
                    events.push(Event::PointerMoved(at));
                }
                let names = if self.scenario == "engines" {
                    [
                        "engines", "engine-1", "engine-2", "engine-3", "engine-4", "engine-5",
                        "engine-0",
                    ]
                } else {
                    [
                        "white-engines",
                        "white-engine-1",
                        "white-engine-2",
                        "white-engine-3",
                        "white-engine-4",
                        "white-engine-5",
                        "white-engine-0",
                    ]
                };
                Some(names[capture])
            }
            // The states of Preferences: a menu, the search engine sheet and other sizes.
            ("states" | "states-light", step) => {
                let grip = |to: egui::Vec2| egui::pos2(877., 636.) + to;
                let button = |pos, pressed| Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                let (small, large) = (egui::vec2(-14., 0.), egui::vec2(98., 65.));
                match step {
                    0 => events.push(key(Key::Comma, cmd)),
                    1 => click(events, 368., 117.),
                    2 => click(events, 728., 160.),
                    3 => click(events, 700., 500.),
                    4 => click(events, 368., 165.),
                    5 => click(events, 504., 345.),
                    6 => events.push(Event::Text("Example".into())),
                    7 => events.push(key(Key::Tab, plain)),
                    8 => events.push(Event::Text("https://example.test/?q={q}".into())),
                    9 => click(events, 825., 408.),
                    10 => click(events, 368., 261.),
                    11 => events.push(Event::PointerMoved(grip(egui::Vec2::ZERO))),
                    12 => events.push(button(grip(egui::Vec2::ZERO), true)),
                    13 => events.push(Event::PointerMoved(grip(small))),
                    14 => events.push(Event::PointerMoved(grip(large))),
                    _ => events.push(button(grip(large), false)),
                }
                match step {
                    2 => Some("combo-open"),
                    5 => Some("sheet"),
                    8 => Some("sheet-filled"),
                    9 => Some("sheet-added"),
                    13 => Some("small"),
                    14 => Some("large"),
                    _ => None,
                }
            }
            ("settings" | "settings-light" | "settings-zh", 0) => {
                events.push(key(Key::Comma, cmd));
                Some("preferences-dark")
            }
            ("settings" | "settings-light" | "settings-zh", n) => {
                let name = [
                    "preferences-dark",
                    "appearance-dark",
                    "p-proxy",
                    "p-search",
                    "p-security",
                    "p-tabs",
                    "p-terminal",
                    "p-auto",
                    "p-history",
                    "p-mouse",
                    "p-text",
                    "p-binary",
                    "p-caret",
                    "p-font",
                    "p-highlight",
                    "p-wrap",
                    "p-widgets",
                    "p-filer",
                    "p-quick",
                    "p-assistant",
                    "p-mcp",
                    "p-shortcuts",
                ][n];
                click(events, 368., 93. + 24. * n as f32);
                Some(name)
            }
            ("advanced", 0) => {
                events.push(key(Key::N, cmd));
                Some("general")
            }
            ("advanced", n) => {
                let name = [
                    "general",
                    "s-terminal",
                    "s-bell",
                    "s-mode",
                    "s-key",
                    "s-security",
                    "s-logging",
                    "s-window",
                    "s-selection",
                    "s-ssh",
                    "s-connection",
                    "s-proxy",
                    "authentication",
                    "s-agent",
                    "s-ciphers",
                    "s-exchange",
                    "s-mac",
                    "s-public",
                    "s-sftp",
                    "s-x11",
                    "s-modem",
                ][n];
                click(events, 371., 126. + n as f32 * 24.);
                Some(name)
            }
            ("edit", 0 | 7) => {
                click(events, 1035., 124.);
                events.pop();
                for event in events {
                    if let Event::PointerButton { button, .. } = event {
                        *button = egui::PointerButton::Secondary;
                    }
                }
                (self.step == 0).then_some("saved-menu")
            }
            ("edit", 1 | 8) => {
                click(events, 1090., 309.);
                (self.step == 1).then_some("edit-general")
            }
            ("edit", 2) => {
                click(events, 875., 195.);
                Some("icon-picker")
            }
            ("edit", 3) => {
                click(events, 884., 363.);
                Some("icon-selected")
            }
            ("edit", 4 | 9) => {
                click(events, 370., 386.);
                Some(if self.step == 4 {
                    "edit-auth"
                } else {
                    "edit-auth-active"
                })
            }
            ("edit", 5) => {
                events.push(esc);
                None
            }
            ("edit", 6) => {
                // The tab strip changes the background under the translucent corners.
                events.push(key(Key::T, cmd));
                None
            }
            // Synthetic text in the fields of the original's authentication page.
            ("fonts" | "fonts-light", 0) => {
                events.push(key(Key::N, cmd));
                None
            }
            ("fonts" | "fonts-light", 1) => {
                click(events, 386., 414.);
                None
            }
            ("fonts" | "fonts-light", 2 | 5) => {
                click(events, 660., 389.);
                None
            }
            ("fonts" | "fonts-light", 3) => {
                events.push(Event::Text(
                    "/home/demo/.ssh/sample//id_demo--key.pem".into(),
                ));
                Some("path-focus")
            }
            ("fonts" | "fonts-light", 4 | 7) => {
                click(events, 660., 461.);
                Some(if self.step == 4 { "path" } else { "path-long" })
            }
            ("fonts" | "fonts-light", 6) => {
                events.push(key(Key::A, Modifiers::COMMAND));
                events.push(Event::Text(
                    "/home/demo/projects/example/src/components/a-very-long-directory-name/\
                     another-long-directory/a-long-file-name.txt"
                        .into(),
                ));
                Some("path-long-focus")
            }
            ("fonts" | "fonts-light", 8) => {
                events.push(esc);
                None
            }
            ("fonts" | "fonts-light", 9) => {
                line(
                    "printf '\\033c中文字体 mixed 你好，ok -- // -> a:b\\n┌─┬─┐ abcdefghijklmnopqrstuvwxyz│\\nABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789\\n'",
                );
                Some("terminal-text")
            }
            ("fonts" | "fonts-light", 10) => {
                line(
                    "printf '\\033c😀🔒 ab \\u0645\\u0631\\u062d Cafe\\u0301α→★✓\\nＡＢあ한€ x\\n'",
                );
                Some("terminal-symbols")
            }
            ("auth", 0) => {
                events.push(key(Key::N, cmd));
                Some("general")
            }
            ("auth", 1) => {
                click(events, 386., 414.);
                Some("authentication")
            }
            ("auth", 2) => {
                events.push(esc);
                None
            }
            ("auth", 3) => {
                events.push(key(Key::Comma, cmd));
                Some("preferences-dark")
            }
            ("auth", 4) => {
                click(events, 364., 117.);
                Some("appearance-dark")
            }
            ("commands", 0) => {
                events.push(key(Key::T, cmd));
                None
            }
            ("commands", 1) => {
                events.push(key(Key::B, cmd | Modifiers::SHIFT));
                None
            }
            ("commands", 2) => {
                click(events, 958., 698.);
                Some("commands-empty")
            }
            ("commands", 3 | 12 | 14) => {
                events.push(esc);
                None
            }
            ("commands", 4) => {
                events.push(key(Key::L, cmd | Modifiers::ALT));
                None
            }
            ("commands", 5) => {
                line("uname -srm");
                None
            }
            ("commands", 6) => {
                line("echo 'WindTermPlus · 本地编辑'");
                None
            }
            ("commands", 7) => {
                line("ls -F");
                None
            }
            ("commands", 8) => {
                line("ls -F ui");
                None
            }
            ("commands", 9) => {
                events.push(Event::Paste("ls -lh ui/command_bar".into()));
                Some("commands-draft")
            }
            ("commands", 10) => {
                click(events, 958., 698.);
                Some("commands-history")
            }
            ("commands", 11) => {
                events.push(Event::Text("ls".into()));
                Some("commands-filtered")
            }
            ("commands", 13) => {
                click(events, 1026., 698.);
                Some("commands-options")
            }
            ("commands", 15) => {
                click(events, 510., 698.);
                None
            }
            ("commands", 16) => {
                events.extend([
                    key(Key::A, Modifiers::COMMAND),
                    Event::Paste("pwd\nls -F ui\nuname -srm".into()),
                ]);
                Some("commands-multiline")
            }
            ("commands", 17) => {
                events.push(enter);
                Some("commands-review")
            }
            ("commands", _) => None,
            ("reference", 0) => Some("startup"),
            ("reference", 1) => {
                click(events, 1040., 100.);
                None
            }
            ("reference", 2 | 3) => {
                click(events, 1034., 220.);
                (self.step == 3).then_some("main")
            }
            ("reference", 4) => {
                line("uname -srm");
                None
            }
            ("reference", 5) => {
                line("ls -F");
                Some("active")
            }
            ("reference", 6) => {
                events.push(key(Key::F, cmd));
                None
            }
            ("reference", 7) => {
                events.push(Event::Text("session".into()));
                Some("search")
            }
            ("reference", 8) => {
                events.push(esc);
                None
            }
            ("reference", 9) => {
                click(events, 45., 479.);
                Some("sender")
            }
            ("reference", 10) => {
                click(events, 22., 16.);
                Some("session-menu")
            }
            ("reference", 11) => {
                events.push(esc);
                None
            }
            ("reference", 12) => {
                click(events, 1100., 16.);
                Some("focus-mode")
            }
            ("reference", 13) => {
                events.push(esc);
                None
            }
            ("reference", 14) => {
                click(events, 120., 479.);
                None
            }
            ("reference", 15) => {
                click(events, 256., 75.);
                Some("disconnect")
            }
            ("reference", 16) => {
                events.push(esc);
                None
            }
            ("reference", 17) => {
                click(events, 318., 103.);
                Some("folded")
            }
            ("reference", 18) => {
                events.push(key(Key::N, cmd));
                None
            }
            ("reference", 19) => {
                click(events, 323., 92.);
                Some("shell-form")
            }
            ("reference", 20) => {
                click(events, 451., 92.);
                Some("ssh-form")
            }
            ("reference", 21) => {
                click(events, 328., 558.);
                None
            }
            ("reference", 22) => {
                click(events, 555., 292.);
                Some("sftp-form")
            }
            ("reference", _) => None,
            ("demo", 0) => {
                line("uname -srm");
                None
            }
            ("demo", 1) => {
                line("ls -F");
                None
            }
            ("demo", 2) => {
                events.push(key(Key::T, cmd));
                None
            }
            ("demo", 3) => {
                events.push(key(Key::D, cmd));
                None
            }
            ("demo", 4) => {
                line(
                    "/usr/bin/vim -Nu NONE -n -i NONE -R -c 'syntax on' -c 'set number' -c 'normal! 27Gzt' settings.rs",
                );
                None
            }
            ("demo", 5) => {
                events.push(key(Key::CloseBracket, cmd));
                None
            }
            ("demo", 6) => {
                line("uname -srm");
                None
            }
            ("demo", 7) => {
                line("echo $TERM");
                None
            }
            ("demo", 8) => {
                line("ls -F");
                None
            }
            ("demo", 9) => {
                line("ls -F ui");
                None
            }
            ("demo", 10) => {
                line("echo '✓ 中文输入'");
                None
            }
            ("demo", 11) => {
                line("stty size");
                Some("workspace")
            }
            ("demo", _) => None,
            ("denied", 0) => {
                events.push(key(Key::T, cmd));
                None
            }
            ("denied", 1 | 2) => {
                click(events, 60., 323.);
                (self.step == 2).then_some("denied")
            }
            ("denied", 3) => {
                click(events, 121., 421.);
                Some("denied-launch")
            }
            ("error", 0) => Some("error"),
            ("error", 1) => {
                events.push(key(Key::W, cmd));
                Some("empty")
            }
            ("error", _) => None,
            ("light", 0) => {
                line("echo '你好，WindTermPlus'");
                Some("light")
            }
            ("light", 1) => {
                events.push(key(Key::Comma, cmd));
                Some("preferences")
            }
            ("light", 2) => {
                click(events, 345., 117.);
                Some("appearance")
            }
            ("light", 3) => {
                events.push(esc);
                None
            }
            ("light", 4) => {
                events.push(key(Key::Slash, help));
                Some("shortcuts")
            }
            ("light", 5) => {
                events.push(esc);
                None
            }
            ("light", 6) => {
                events.push(key(Key::T, cmd));
                None
            }
            ("light", 7) => {
                line("echo '你好，WindTermPlus'");
                Some("light-active")
            }
            ("light", 8) => {
                events.push(key(Key::D, cmd));
                Some("light-split")
            }
            ("light", 9) => {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(650., 440.)));
                events.push(key(Key::L, cmd | Modifiers::ALT));
                None
            }
            ("light", 10) => {
                line("echo '本地编辑'");
                None
            }
            ("light", 11) => {
                events.push(Event::Paste("ls -la\npwd".into()));
                Some("commands-narrow")
            }
            ("light", 12) => {
                click(events, 448., 390.);
                Some("commands-light-history")
            }
            ("light", _) => None,
            (_, 0) => {
                line("printf '\\033[36mWindTermPlus\\033[0m  ·  终端测试\\n'");
                None
            }
            (_, 1) => {
                line("uname -srm");
                None
            }
            (_, 2) => {
                line("ls -F");
                Some("terminal")
            }
            (_, 3) => {
                events.push(key(Key::T, cmd));
                None
            }
            (_, 4) => {
                line("echo $TERM");
                None
            }
            (_, 5) => {
                line("stty size");
                None
            }
            (_, 6) => {
                events.push(key(Key::D, cmd));
                None
            }
            (_, 7) => {
                line("printf '\\033[32m✓\\033[0m  中文输入\\n'");
                None
            }
            (_, 8) => {
                line("ls -F ui");
                Some("split")
            }
            (_, 9) => {
                events.push(key(Key::F, cmd));
                None
            }
            (_, 10) => {
                events.push(Event::Text("中文".into()));
                Some("find")
            }
            (_, 11) => {
                events.push(esc);
                None
            }
            (_, 12) => {
                events.push(key(Key::N, cmd));
                Some("connect")
            }
            (_, 13) => {
                events.push(esc);
                None
            }
            (_, 14) => {
                events.push(Event::Paste("echo first\necho second".into()));
                Some("paste")
            }
            (_, 15) => {
                events.push(esc);
                None
            }
            (_, 16) => {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(690., 455.)));
                Some("narrow")
            }
            (_, 17) => {
                events.push(key(Key::N, cmd));
                Some("narrow-connect")
            }
            (_, 18) => {
                events.push(esc);
                None
            }
            (_, 19) => {
                events.push(key(Key::Enter, cmd));
                Some("narrow-main")
            }
            (_, 20) => {
                click(events, 400., 360.);
                None
            }
            (_, 21 | 22) => {
                events.push(key(Key::D, cmd | Modifiers::SHIFT));
                None
            }
            (_, 23) => {
                line("echo visible");
                Some("compact-dock")
            }
            (_, 24) => {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(1160., 840.)));
                Some("restored-dock")
            }
            _ => None,
        }
    }
}

impl eframe::App for Smoke {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Drive a focused test window even when the OS gives another app the foreground.
        raw.focused = self.focused;
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        raw.dropped_files.clear();
        for e in &raw.events {
            if let Event::Screenshot {
                image, user_data, ..
            } = e
            {
                let name = user_data
                    .data
                    .as_ref()
                    .unwrap()
                    .downcast_ref::<String>()
                    .unwrap();
                let path = if self.scenario.starts_with("correction") {
                    self.output.join(format!("{}-{name}.png", self.scenario))
                } else {
                    self.output.join(format!("{name}.png"))
                };
                let [w, h] = image.size;
                let pixels: Vec<_> = image
                    .pixels
                    .iter()
                    .flat_map(egui::Color32::to_array)
                    .collect();
                image::save_buffer(&path, &pixels, w as u32, h as u32, image::ColorType::Rgba8)
                    .unwrap();
                println!("{} {w}x{h}", path.display());
                self.waiting = false;
                self.since = Instant::now();
            }
        }
        let delay = match (self.scenario.as_str(), self.step) {
            (_, 0) => 500,
            // Enter is ignored right after a command appears.
            ("ai" | "ai-light", 10) => 1000,
            ("reference", 3) | ("denied", 2) => 70,
            (name, 2..) if name.starts_with("pages-") => 40,
            _ => 215,
        };
        if !self.waiting && self.since.elapsed() >= Duration::from_millis(delay) {
            let end = match self.scenario.as_str() {
                name if name.starts_with("pages-") => {
                    let mode = name["pages-".len()..].trim_end_matches("-light");
                    2 + if mode == "states" {
                        session_states().len()
                    } else {
                        2 * session_pages(mode).len()
                    }
                }
                "ai" | "ai-light" => 17,
                "correction" | "correction-light" | "correction-compact" => 7,
                "chrome" | "chrome-light" => 20,
                "buttons" | "buttons-light" => 16,
                "protocols" => 14,
                "protocols-light" => 3,
                "localized" => 10,
                "compact" => 5,
                "defaults" => 9,
                "white" => 17,
                "mixed" => 3,
                "settings" | "settings-light" | "settings-zh" => 22,
                "shortcuts" => 9,
                "shortcuts-light" | "shortcuts-compact" => 1,
                "states" | "states-light" => 16,
                "engines" | "engines-light" => 9,
                "advanced" => 21,
                "edit" => 10,
                "auth" => 5,
                "fonts" | "fonts-light" => 11,
                "reference" => 23,
                "terminal-menu" | "terminal-menu-light" => 2,
                "commands" => 18,
                "light" => 13,
                "demo" => 12,
                "error" => 2,
                "denied" => 4,
                _ => 25,
            };
            if self.step >= end {
                self.step = usize::MAX;
                return;
            }
            let name = match self.scenario.strip_prefix("pages-") {
                Some(mode) => self.page_events(mode.trim_end_matches("-light"), &mut raw.events),
                None => self.events(ctx, &mut raw.events).map(str::to_owned),
            };
            if let Some(name) = name {
                self.waiting = true;
                ctx.data_mut(|d| d.insert_temp("capture".into(), name));
            }
            self.since = Instant::now();
            self.step += 1;
        }
        self.app.raw_input_hook(ctx, raw);
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.step == usize::MAX {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        assert!(
            self.started.elapsed() < Duration::from_secs(90),
            "window test timed out"
        );
        if self.scenario.starts_with("pages-") {
            ctx.style_mut(|style| style.visuals.text_cursor.blink = false);
        }
        self.app.update(ctx, frame);
        if self.waiting
            && self.since.elapsed()
                > Duration::from_millis(if self.scenario.starts_with("pages-") {
                    90
                } else if self.scenario.starts_with("correction") {
                    850
                } else {
                    220
                })
            && let Some(name) = ctx.data_mut(|d| d.remove_temp::<String>("capture".into()))
        {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::new(name)));
        }
        ctx.request_repaint_after(Duration::from_millis(30));
    }
}

/// A loopback stand-in for an OpenAI-compatible service. No real one is contacted.
fn model_service() -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut length = 0;
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let body = String::from_utf8_lossy(&body);
            let steps = if body.contains("sort -m -k") {
                if body.contains("Simplified Chinese") {
                    r#"{"command":"ps aux | grep -v PID | sort -nr -k 4 | head -10","explanation":"补上排序字段，按内存占用从高到低显示前十个进程。"}"#
                } else {
                    r#"{"command":"ps aux | grep -v PID | sort -nr -k 4 | head -10","explanation":"Sort by memory usage in descending order and show the top ten processes."}"#
                }
            } else if body.contains("nginx") {
                r#"{"steps":[{"command":"rm -rf build/*","explanation":"删除 build 目录中的所有内容。"},{"command":"nginx -s reload","explanation":"重新加载 nginx。"}]}"#
            } else {
                r#"{"steps":[{"command":"mkdir -p /opt/test1","explanation":"创建目录 /opt/test1，上级目录不存在时一并创建。"}]}"#
            };
            let reply = format!(
                r#"{{"choices":[{{"message":{{"content":"{}"}}}}]}}"#,
                steps.replace('"', "\\\"")
            );
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    url
}

fn main() -> eframe::Result {
    let scenario = env::args().nth(1).unwrap_or_else(|| "dark".into());
    let output = env::current_dir().unwrap().join("target/desktop-check");
    fs::create_dir_all(&output).unwrap();
    if env::var_os("WINDTERM_PLUS_TEST_CHILD").is_none() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join(".profile"),
            "PS1='\\[\\033[36m\\]app\\[\\033[0m\\] $ '\n",
        )
        .unwrap();
        fs::write(
            temp.path().join(".zshrc"),
            if scenario.starts_with("correction") {
                "PROMPT='test %F{#ff008f}%%%f '\nPATH=/usr/bin:/bin\n"
            } else {
                "PROMPT='test %F{#ff008f}%%%f '\n"
            },
        )
        .unwrap();
        #[cfg(unix)]
        if scenario == "denied" {
            use std::os::unix::fs::PermissionsExt;
            let path = temp.path().join("denied");
            fs::create_dir(&path).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
        }
        let status = Command::new(env::current_exe().unwrap())
            .arg(scenario)
            .env("WINDTERM_PLUS_TEST_CHILD", "1")
            .env("HOME", temp.path())
            .env("SHELL", "/bin/sh")
            .env("ZDOTDIR", temp.path())
            .env("HISTFILE", "/dev/null")
            .env("INPUTRC", "/dev/null")
            .env_remove("VIMINIT")
            .env_remove("SSH_AUTH_SOCK")
            .env_remove("EXINIT")
            .env_remove("ENV")
            .env_remove("BASH_ENV")
            .status()
            .unwrap();
        assert!(status.success());
        return Ok(());
    }
    let mut cfg = Settings {
        shell: Shell::Sh,
        start_dir: env::current_dir()
            .unwrap()
            .join("app")
            .to_string_lossy()
            .into_owned(),
        ..Settings::default()
    };
    if matches!(scenario.as_str(), "shortcuts" | "shortcuts-compact") {
        cfg.language = windterm_plus::Language::SimplifiedChinese;
    }
    if scenario == "shortcuts-light" {
        cfg.theme = Theme::Light;
    }
    if scenario == "terminal-menu-light" {
        cfg.theme = Theme::Light;
        cfg.language = windterm_plus::Language::SimplifiedChinese;
    }
    if scenario.starts_with("ai") || scenario.starts_with("correction") {
        cfg.ai.semantic_check = scenario.starts_with("correction");
        cfg.ai.check_options = cfg.ai.semantic_check;
        cfg.shell = Shell::Zsh;
        cfg.ai.service = windterm_plus::Service::Custom;
        cfg.ai.base_url = model_service();
        cfg.ai.model = "scripted".into();
        if !scenario.ends_with("-light") {
            cfg.language = windterm_plus::Language::SimplifiedChinese;
        } else {
            cfg.theme = Theme::Light;
        }
    }
    if scenario.starts_with("pages-") {
        cfg.shell = Shell::Bash;
        cfg.start_dir.clear();
        // Set DESKTOP_LANG=zh to capture the same pages in Chinese.
        if env::var("DESKTOP_LANG").is_ok_and(|v| v == "zh") {
            cfg.language = windterm_plus::Language::SimplifiedChinese;
        }
        if scenario.ends_with("-light") {
            cfg.theme = Theme::Light;
        }
        cfg.servers.push(Server {
            name: "sample-ssh".into(),
            host: "ssh.example.test".into(),
            user: "demo".into(),
            port: "22".into(),
            group: "Samples".into(),
            ..Default::default()
        });
    }
    if scenario == "edit" {
        if env::var("DESKTOP_LANG").is_ok_and(|v| v == "zh") {
            cfg.language = windterm_plus::Language::SimplifiedChinese;
        }
        if env::var("DESKTOP_THEME").is_ok_and(|v| v == "light") {
            cfg.theme = Theme::Light;
        }
        cfg.servers.push(Server {
            name: "Example".into(),
            host: "node.example.test".into(),
            user: "demo".into(),
            identity: "/Users/example/.ssh/id_example".into(),
            ..Default::default()
        });
    }
    if matches!(
        scenario.as_str(),
        "settings"
            | "settings-light"
            | "settings-zh"
            | "states"
            | "states-light"
            | "engines"
            | "engines-light"
            | "chrome"
            | "chrome-light"
            | "buttons"
            | "buttons-light"
            | "advanced"
            | "reference"
            | "auth"
            | "fonts"
            | "fonts-light"
            | "edit"
            | "protocols"
            | "protocols-light"
            | "localized"
            | "defaults"
            | "white"
            | "mixed"
            | "compact"
    ) {
        cfg.shell = Shell::Zsh;
        if matches!(scenario.as_str(), "engines" | "engines-light") {
            cfg.interface.confirm_tab = false;
        }
        if matches!(
            scenario.as_str(),
            "white"
                | "chrome-light"
                | "buttons-light"
                | "engines-light"
                | "protocols-light"
                | "fonts-light"
                | "settings-light"
                | "states-light"
        ) {
            cfg.theme = Theme::Light;
        } else if scenario == "mixed" {
            cfg.theme = Theme::BlackAndWhite;
        }
        if scenario == "settings-zh" {
            cfg.language = windterm_plus::Language::SimplifiedChinese;
        }
        if scenario != "reference" {
            cfg.start_dir.clear();
        }
    } else if scenario == "demo" {
        cfg.servers = vec![
            Server {
                name: "Development".into(),
                host: "dev.example.test".into(),
                ..Default::default()
            },
            Server {
                name: "File archive".into(),
                host: "files.example.test".into(),
                protocol: Protocol::Sftp,
                ..Default::default()
            },
        ];
    } else if scenario == "light" {
        cfg.start_dir = String::new();
        cfg.theme = Theme::Light;
        cfg.servers.push(Server {
            name: "Example".into(),
            host: "example.test".into(),
            ..Default::default()
        });
    } else if scenario == "denied" {
        cfg.start_dir = env::var("HOME").unwrap();
    } else if scenario == "error" {
        cfg.start_dir = "invalid-directory".into();
    }
    let size = if matches!(
        scenario.as_str(),
        "compact" | "correction-compact" | "shortcuts-compact"
    ) {
        [650., 440.]
    } else if scenario.starts_with("pages-")
        || scenario.starts_with("shortcuts")
        || matches!(
            scenario.as_str(),
            "settings"
                | "settings-light"
                | "settings-zh"
                | "states"
                | "states-light"
                | "engines"
                | "engines-light"
                | "chrome"
                | "chrome-light"
                | "buttons"
                | "buttons-light"
                | "advanced"
                | "reference"
                | "auth"
                | "fonts"
                | "fonts-light"
                | "light"
                | "edit"
                | "protocols"
                | "protocols-light"
                | "localized"
                | "defaults"
                | "white"
                | "mixed"
                | "commands"
                | "ai"
                | "ai-light"
                | "correction"
                | "correction-light"
        )
    {
        [1160., 740.]
    } else if scenario == "demo" {
        [1280., 725.]
    } else {
        [1120., 695.]
    };
    // "x,y" starts the window on another display, such as one at 1x.
    let position = env::var("WINDTERM_PLUS_TEST_POSITION").map_or([90., 90.], |at| {
        let (x, y) = at.split_once(',').expect("x,y");
        [x, y].map(|v| v.trim().parse().expect("a number"))
    });
    let options = eframe::NativeOptions {
        dithering: false,
        // Keep pixel comparisons on the primary display when another monitor
        // with a different backing scale has keyboard focus.
        viewport: egui::ViewportBuilder::default()
            .with_position(position)
            .with_inner_size(size),
        ..Default::default()
    };
    // Exercise the on-disk apply path without consulting a user's profile.
    let profile = tempfile::tempdir().unwrap();
    let settings = profile.path().join("settings.json");
    eframe::run_native(
        "WindTermPlus · UI check",
        options,
        Box::new(|cc| {
            let app = TerminalApp::start(&cc.egui_ctx, cfg, Some(settings));
            Ok(Box::new(Smoke {
                app,
                started: Instant::now(),
                since: Instant::now(),
                step: 0,
                waiting: false,
                focused: true,
                output,
                scenario,
            }))
        }),
    )
}
