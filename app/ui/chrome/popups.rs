//! Popups that are not plain menus: tab list, session list and session details.
use super::*;
use crate::{Language, ui::theme::hex, workspace::Pane};
use egui::{Response, ScrollArea, Sense, Stroke, StrokeKind};

/// Counting a long buffer is slow, so the figures refresh once a second.
#[derive(Clone, Copy)]
struct Counted {
    serial: u64,
    second: u64,
    size: (usize, usize),
}

fn copy_icon(ui: &Ui, at: egui::Pos2, ink: egui::Color32, paper: egui::Color32) {
    for (left, top) in [(-4., -9.), (-7., -6.)] {
        let sheet = Rect::from_min_size(at + vec2(left, top), vec2(11.25, 13.));
        ui.painter().rect(
            sheet,
            1.5,
            paper,
            Stroke::new(1_f32, ink),
            StrokeKind::Inside,
        );
    }
}

/// The short name of the time zone, which chrono does not know.
fn zone() -> &'static str {
    static ZONE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ZONE.get_or_init(|| {
        let name = cfg!(unix)
            .then(|| std::process::Command::new("date").arg("+%Z").output().ok())
            .flatten()
            .map(|date| String::from_utf8_lossy(&date.stdout).trim().to_owned());
        name.filter(|name| !name.is_empty())
            .unwrap_or_else(|| chrono::Local::now().format("%Z").to_string())
    })
}

pub(super) fn session_info(popup: egui::Popup<'_>, p: Palette, lang: Language, pane: &Pane) {
    let frame = popup::frame(p);
    let frame = if p.dark {
        frame.stroke(Stroke::new(1_f32, egui::Color32::from_gray(38)))
    } else {
        frame
    };
    popup.frame(frame).show(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let mut rows = vec![(lang.pick("Url:", "地址："), pane.target.location(), true)];
        if let Ok(session) = &pane.session {
            let elapsed = session.started.elapsed();
            let start = chrono::Local::now() - elapsed;
            let second = elapsed.as_secs();
            let key = egui::Id::new("session-info-size");
            let counted = ui
                .data(|d| d.get_temp::<Counted>(key))
                .filter(|c| (c.serial, c.second) == (session.serial, second))
                .unwrap_or_else(|| Counted {
                    serial: session.serial,
                    second,
                    size: session.buffer_size(),
                });
            ui.data_mut(|d| d.insert_temp(key, counted));
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            rows.extend([
                (
                    lang.pick("Connect Time:", "连接时间："),
                    format!("{} {}", start.format("%B %-d, %Y %H:%M:%S"), zone()),
                    true,
                ),
                (
                    lang.pick("Elapsed Time:", "已用时间："),
                    format!(
                        "{}:{:02}:{:02}",
                        second / 3600,
                        second / 60 % 60,
                        second % 60
                    ),
                    true,
                ),
                (
                    lang.pick("Buffer Lines:", "缓冲区行数："),
                    counted.size.0.to_string(),
                    false,
                ),
                (
                    lang.pick("Buffer Characters:", "缓冲区字符数："),
                    files::bytes(counted.size.1 as u64),
                    false,
                ),
            ]);
        }
        let value = rows
            .iter()
            .map(|(_, value, _)| label_width(ui, value))
            .fold(150., f32::max)
            .ceil();
        let height = if rows.len() > 1 { 180. } else { 62. };
        let (r, _) = ui.allocate_exact_size(vec2(value + 218., height), Sense::hover());
        let mut y = r.top() + 30.;
        for (name, value, copy) in &rows {
            if !copy && y < r.top() + 121. {
                // The buffer figures follow a line across the panel.
                rule(
                    ui,
                    p,
                    Rect::from_min_size(
                        pos2(r.left() + 9., r.top() + 108.),
                        vec2(r.width() - 18., 1.),
                    ),
                );
                y = r.top() + 129.;
            }
            text(
                ui,
                pos2(r.left() + 146., y),
                Align2::RIGHT_CENTER,
                name,
                12.,
                p.muted,
            );
            text(
                ui,
                pos2(r.left() + 167., y),
                Align2::LEFT_CENTER,
                value,
                12.,
                p.text,
            );
            if *copy {
                let center = pos2(r.right() - 25., y);
                let area = Rect::from_center_size(center, vec2(22., 24.));
                let button = hit(ui, area, lang.pick("Copy", "复制"));
                copy_icon(
                    ui,
                    center,
                    if button.hovered() { p.text } else { p.muted },
                    p.field,
                );
                if button.clicked() {
                    ui.ctx().copy_text((*value).clone());
                }
            }
            y += 30.;
        }
    });
}

impl TerminalApp {
    pub(super) fn tab_list(
        &self,
        button: &Response,
        p: Palette,
        group: Group,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let popup = popup::below(button, (0.5, 1.5))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let opened = !popup.is_open();
        popup::panel(popup, p, |ui| {
            let mut rows = Vec::new();
            for tab in self.desk.tabs.iter().filter(|t| t.group == group) {
                let ids = tab.root.ids();
                for (i, &id) in ids.iter().enumerate() {
                    let mut name = tab.title(&self.desk.panes[&id]);
                    if ids.len() > 1 {
                        name.push_str(&crate::language::local_format!(
                            lang,
                            " · Pane {}",
                            " · 窗格 {}",
                            i + 1
                        ));
                    }
                    rows.push((id, name));
                }
            }
            let width = rows
                .iter()
                .map(|(_, name)| (label_width(ui, name) + 40.).ceil())
                .fold(129., f32::max);
            let key = ui.id().with("filter");
            let mut filter: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            if opened {
                filter.clear();
            }
            let (field, _) = ui.allocate_exact_size(vec2(width, 24.), Sense::hover());
            ui.painter().rect_filled(field, 0., p.canvas);
            ui.painter()
                .rect_stroke(field, 0., Stroke::new(1_f32, p.accent), StrokeKind::Inside);
            let edit = ui.place(
                field.with_max_x(field.right() - 24.),
                egui::TextEdit::singleline(&mut filter)
                    .id(key)
                    .frame(false)
                    .desired_width(width - 32.)
                    .margin(egui::Margin {
                        left: 6,
                        right: 2,
                        top: 5,
                        bottom: 1,
                    })
                    .char_limit(256)
                    .hint_text(RichText::new(lang.pick("Filter", "筛选")).color(p.line)),
            );
            edit.request_focus();
            let query = filter.to_lowercase();
            rows.retain(|(_, name)| name.to_lowercase().contains(&query));
            let end = field.right_center();
            ui.painter().rect_filled(
                Rect::from_center_size(end - vec2(21., 0.5), vec2(1., 10.)),
                0.,
                p.line,
            );
            text(
                ui,
                end - vec2(11., 0.5),
                Align2::CENTER_CENTER,
                &rows.len().to_string(),
                12.,
                p.text,
            );
            ui.data_mut(|d| d.insert_temp(key, filter));
            if ui.input(|i| i.key_pressed(Key::Enter))
                && let Some((id, _)) = rows.first()
            {
                *pending = Some(Command::Focus(*id));
                ui.close();
            }
            let current = self.desk.current(group).map(|tab| tab.active);
            ScrollArea::vertical().max_height(480.).show(ui, |ui| {
                for (id, name) in &rows {
                    let (r, _) = ui.allocate_exact_size(vec2(width, 24.), Sense::hover());
                    let row = hit(ui, r, name);
                    if row.hovered() {
                        ui.painter().rect_filled(r, 0., p.accent);
                    }
                    let left = r.left_center();
                    target_icon(ui, left + vec2(12., 0.), &self.desk.panes[id].target);
                    let ink = if row.hovered() {
                        popup::hot_ink(p)
                    } else if current == Some(*id) && p.dark {
                        egui::Color32::WHITE
                    } else {
                        p.text
                    };
                    text(
                        ui,
                        left + vec2(26., 0.),
                        Align2::LEFT_CENTER,
                        name,
                        12.,
                        ink,
                    );
                    if row.clicked() {
                        *pending = Some(Command::Focus(*id));
                        ui.close();
                    }
                }
            });
        });
    }

    /// Open, recent and saved sessions and local shells below the address bar.
    pub(super) fn address_list(
        &self,
        popup: egui::Popup<'_>,
        p: Palette,
        width: f32,
        pending: &mut Option<Command>,
    ) {
        let lang = self.cfg.language;
        let frame = Frame::NONE.fill(p.canvas);
        popup.frame(frame).show(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let opened = self
                .desk
                .tabs
                .iter()
                .filter(|tab| tab.group == Group::Main)
                .flat_map(|tab| tab.root.ids())
                .map(|id| {
                    let target = &self.desk.panes[&id].target;
                    (Command::Focus(id), target.clone(), target.url())
                });
            let describe = |target: &Target| match target {
                Target::Local(..) => target.location(),
                Target::Remote(_, server) => format!("{} - {}", target.url(), server.label()),
            };
            let recent = self
                .recent
                .iter()
                .enumerate()
                .map(|(i, target)| (Command::Recent(i), target.clone(), describe(target)));
            let saved = self.cfg.servers.iter().enumerate().map(|(i, server)| {
                let target = Target::Remote(server.protocol, server.clone());
                (Command::Saved(i, server.protocol), target)
            });
            let shells = self.docks.shells.iter().map(|&shell| {
                let target = Target::Local(shell, PathBuf::new(), Default::default());
                (Command::NewShell(shell), target)
            });
            let sessions = saved
                .chain(shells)
                .filter(|(_, target)| {
                    !self.recent.iter().any(|other| match target {
                        // The directory of a recent shell is not part of the list.
                        Target::Local(shell, ..) => {
                            matches!(other, Target::Local(recent, ..) if recent == shell)
                        }
                        // Connections to one address can differ in their other settings.
                        Target::Remote(..) => other == target,
                    })
                })
                .map(|(command, target)| {
                    let url = describe(&target);
                    (command, target, url)
                });
            let rows: Vec<_> = opened.chain(recent).chain(sessions).collect();
            ScrollArea::vertical().max_height(336.).show(ui, |ui| {
                for (n, (command, target, url)) in rows.iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(vec2(width, 28.), Sense::hover());
                    let row = hit(ui, r, url);
                    let hot = row.hovered();
                    if hot || n == 0 {
                        ui.painter()
                            .rect_filled(r, 0., if hot { p.accent } else { p.selected });
                    }
                    let ink = if hot { popup::hot_ink(p) } else { p.text };
                    let left = r.left_center();
                    let put = |x: f32, align, label: &str, ink| {
                        text(ui, left + vec2(x, 0.), align, label, 12., ink)
                    };
                    let live = matches!(command, Command::Focus(_));
                    let (label, color) = match command {
                        Command::Focus(_) => (lang.pick("Opened", "已打开"), hex(0x3cb371)),
                        Command::Recent(_) => (lang.pick("Recent", "最近"), hex(0xff8c00)),
                        _ => (lang.pick("Session", "会话"), ink),
                    };
                    put(
                        13.,
                        Align2::LEFT_CENTER,
                        label,
                        if hot { ink } else { color },
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            r.left_top() + vec2(116., 2.),
                            r.left_bottom() + vec2(117., -2.),
                        ),
                        0.,
                        p.line,
                    );
                    target_icon(ui, left + vec2(131., 0.), target);
                    clipped(
                        ui,
                        r.with_min_x(r.left() + 152.).with_max_x(r.right() - 170.),
                        url,
                        12.,
                        ink,
                    );
                    let digit = Key::from_name(&(n + 1).to_string());
                    let mut key = false;
                    if let Some(digit) = digit {
                        let label = format!("Alt+{}", n + 1);
                        put(
                            width - 50.,
                            Align2::LEFT_CENTER,
                            &command::keys(&label),
                            ink,
                        );
                        key = ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, digit));
                    }
                    if live {
                        let ink = if hot { ink } else { p.accent };
                        let label = lang.pick("switch to tab", "切换到标签页");
                        put(width - 70., Align2::RIGHT_CENTER, label, ink);
                    }
                    if row.clicked() || key {
                        *pending = Some(*command);
                        ui.close();
                    }
                }
            });
            ui.allocate_exact_size(vec2(width, 1.), Sense::hover());
            let (line, _) = ui.allocate_exact_size(vec2(width, 1.), Sense::hover());
            rule(ui, p, line);
        });
    }
}
