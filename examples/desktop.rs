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

struct Smoke {
    app: TerminalApp,
    started: Instant,
    since: Instant,
    step: usize,
    waiting: bool,
    output: PathBuf,
    scenario: String,
}

impl Smoke {
    fn events(&mut self, ctx: &egui::Context, events: &mut Vec<Event>) -> Option<&'static str> {
        let cmd = Modifiers::MAC_CMD;
        let plain = Modifiers::NONE;
        let enter = key(Key::Enter, plain);
        let esc = key(Key::Escape, plain);
        let mut line = |s: &str| events.extend([Event::Text(s.into()), enter.clone()]);
        match (self.scenario.as_str(), self.step) {
            ("demo", 0) => {
                events.push(key(Key::D, cmd));
                None
            }
            ("demo", 1) => {
                line(
                    "/usr/bin/vim -Nu NONE -n -i NONE -R -c 'syntax on' -c 'set number' connection.rs",
                );
                None
            }
            ("demo", 2) => {
                events.push(key(Key::CloseBracket, cmd));
                None
            }
            ("demo", 3) => {
                line("uname -srm");
                None
            }
            ("demo", 4) => {
                line("echo $TERM");
                None
            }
            ("demo", 5) => {
                line("ls -F");
                None
            }
            ("demo", 6) => {
                line("ls -F ui");
                None
            }
            ("demo", 7) => {
                line("printf '\\033[32m✓\\033[0m 中文输入\\n'");
                None
            }
            ("demo", 8) => {
                line("stty size");
                Some("workspace")
            }
            ("demo", _) => None,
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
                events.push(esc);
                None
            }
            ("light", 3) => {
                events.push(key(Key::Slash, cmd));
                Some("shortcuts")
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
            _ => None,
        }
    }
}

impl eframe::App for Smoke {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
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
                let path = self.output.join(format!("{name}.png"));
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
        let delay = if self.step == 0 { 500 } else { 215 };
        if !self.waiting && self.since.elapsed() >= Duration::from_millis(delay) {
            let end = match self.scenario.as_str() {
                "light" => 4,
                "demo" => 9,
                "error" => 2,
                _ => 18,
            };
            if self.step >= end {
                self.step = usize::MAX;
                return;
            }
            if let Some(name) = self.events(ctx, &mut raw.events) {
                self.waiting = true;
                ctx.data_mut(|d| d.insert_temp("capture".into(), name.to_string()));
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
            self.started.elapsed() < Duration::from_secs(35),
            "window test timed out"
        );
        self.app.update(ctx, frame);
        if self.waiting
            && self.since.elapsed() > Duration::from_millis(220)
            && let Some(name) = ctx.data_mut(|d| d.remove_temp::<String>("capture".into()))
        {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::new(name)));
        }
        ctx.request_repaint_after(Duration::from_millis(30));
    }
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
        let status = Command::new(env::current_exe().unwrap())
            .arg(scenario)
            .env("WINDTERM_PLUS_TEST_CHILD", "1")
            .env("HOME", temp.path())
            .env("SHELL", "/bin/sh")
            .env("ZDOTDIR", temp.path())
            .env("HISTFILE", "/dev/null")
            .env("INPUTRC", "/dev/null")
            .env_remove("VIMINIT")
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
    if scenario == "demo" {
        cfg.servers = vec![
            Server {
                name: "开发环境".into(),
                host: "dev.example.test".into(),
                ..Default::default()
            },
            Server {
                name: "文件归档".into(),
                host: "files.example.test".into(),
                protocol: Protocol::Sftp,
                ..Default::default()
            },
        ];
    } else if scenario == "light" {
        cfg.start_dir = String::new();
        cfg.theme = Theme::Light;
        cfg.servers.push(Server {
            name: "示例主机".into(),
            host: "example.test".into(),
            ..Default::default()
        });
    } else if scenario == "error" {
        cfg.start_dir = "invalid-directory".into();
    }
    let size = if scenario == "demo" {
        [1280., 725.]
    } else {
        [1120., 695.]
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size),
        ..Default::default()
    };
    eframe::run_native(
        "WindTermPlus · UI check",
        options,
        Box::new(|cc| {
            let app = TerminalApp::start(&cc.egui_ctx, cfg, None);
            Ok(Box::new(Smoke {
                app,
                started: Instant::now(),
                since: Instant::now(),
                step: 0,
                waiting: false,
                output,
                scenario,
            }))
        }),
    )
}
