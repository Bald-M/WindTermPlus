//! Volatile MCP permissions. Nothing here is serialized with the saved sessions.
use super::*;
use crate::{
    ai::{Job, context::Shared, safety},
    language::UiError,
    mcp::{
        Agent, Call, Connection, Event as McpEvent, Operation, Reply, Server,
        connectors::{AGENTS, Registration, Status},
    },
    session::Console,
};
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Access {
    #[default]
    None,
    Read,
    Ask,
}

pub(super) struct Client {
    pub connection: Connection,
    grants: BTreeMap<u64, Access>,
}

impl Client {
    pub fn access(&self, serial: u64) -> Access {
        self.grants.get(&serial).copied().unwrap_or_default()
    }
}

pub(super) struct Pending {
    pub call: Call,
    pub inputs: u64,
    pub since: Instant,
    pub approved: bool,
}

#[derive(Default)]
pub(super) struct State {
    pub directory: Option<PathBuf>,
    pub server: Option<Server>,
    pub clients: BTreeMap<u64, Client>,
    pub selected: Option<u64>,
    pub statuses: Option<[Status; 2]>,
    pub scan: Option<Job<[Status; 2]>>,
    pub copied: Option<Instant>,
    pub error: Option<UiError>,
    pub change: Option<Job<()>>,
    pub history: VecDeque<String>,
}

impl State {
    pub fn refresh(&mut self, ctx: &Context) {
        self.error = None;
        if self.directory.is_none() {
            self.statuses = Some([Status::Missing; 2]);
            return;
        }
        self.statuses = Some([Status::Checking; 2]);
        self.scan = Some(Job::start(
            ctx,
            crate::ai::blocking(|| {
                Ok(AGENTS.map(|agent| {
                    Registration::detect(agent)
                        .map_or(Status::Error, |registration| registration.status())
                }))
            }),
        ));
    }

    pub fn change_registration(&mut self, ctx: &Context, agent: Agent, add: bool) {
        if self.directory.is_none() || self.change.is_some() || self.scan.is_some() {
            return;
        }
        let Some(registration) = Registration::detect(agent) else {
            return;
        };
        self.error = None;
        if !add {
            self.clients
                .retain(|_, client| client.connection.agent != agent);
        }
        self.change = Some(Job::start(
            ctx,
            async move { registration.change(add).await },
        ));
    }

    pub fn enable(&mut self, ctx: &Context, enabled: bool) {
        self.error = None;
        if !enabled {
            self.server = None;
            self.clients.clear();
            self.selected = None;
            return;
        }
        match self
            .directory
            .as_ref()
            .and_then(|dir| Server::start(ctx, dir).ok())
        {
            Some(server) => self.server = Some(server),
            None => {
                self.error = Some(UiError::new(
                    "Cannot start MCP. Check other windows and local permissions.",
                    "无法启动 MCP，请检查其他窗口和本机目录权限。",
                ))
            }
        }
    }

    pub fn grant(&mut self, client: u64, serial: u64, access: Access) {
        if let Some(link) = self.clients.get_mut(&client) {
            if access == Access::None {
                link.grants.remove(&serial);
            } else {
                link.grants.insert(serial, access);
            }
        }
    }

    fn finish(&mut self, call: Call, result: Reply, lang: crate::Language) {
        let (tool, serial) = match call.op {
            Operation::List => ("list_sessions", None),
            Operation::Directory { session_id } => ("get_working_directory", Some(session_id)),
            Operation::Read { session_id, .. } => ("read_terminal", Some(session_id)),
            Operation::Execute { session_id, .. } => ("execute_command", Some(session_id)),
        };
        let status = if result.is_ok() {
            lang.pick("OK", "完成")
        } else {
            lang.pick("Denied", "拒绝")
        };
        let time = chrono::Local::now().format("%H:%M:%S").to_string();
        let target = serial.map(|id| format!(" · #{id}")).unwrap_or_default();
        self.history.push_front(format!(
            "{time}  #{}  {tool}{target}  {status}",
            call.client
        ));
        self.history.truncate(32);
        let _ = call.reply.send(result);
    }
}

pub(super) fn shareable(pane: &Pane) -> Option<&Session> {
    pane.session
        .as_ref()
        .ok()
        .filter(|s| !s.exited() && !matches!(pane.target, Target::Remote(Protocol::Sftp, _)))
}

/// Keep the same session number visible in the permission picker and review.
/// Shell-supplied titles may contain the current command, so prefer local names.
pub(super) fn session_title(desk: &Workspace, id: u64, serial: u64) -> String {
    let pane = &desk.panes[&id];
    let name = match desk.tab_of(id) {
        Some(tab) if !tab.custom_title.is_empty() => tab.custom_title.clone(),
        _ if pane.copy > 1 => format!("{}:{}", pane.target.name(), pane.copy),
        _ => pane.target.name(),
    };
    let visible: String = name
        .chars()
        .filter(|&c| !safety::is_hidden(c))
        .take(80)
        .collect();
    format!("#{serial} · {visible}")
}

impl TerminalApp {
    pub(super) fn poll_mcp(&mut self, ctx: &Context) {
        if let Some(result) = self.mcp.scan.as_ref().and_then(Job::poll) {
            self.mcp.scan = None;
            self.mcp.statuses = Some(result.unwrap_or([Status::Error; 2]));
        }
        if let Some(result) = self.mcp.change.as_ref().and_then(Job::poll) {
            self.mcp.change = None;
            self.mcp.refresh(ctx);
            self.mcp.error = result.err();
        }
        self.mcp.clients.retain(|_, client| {
            client.grants.retain(|serial, _| {
                self.desk
                    .panes
                    .values()
                    .filter_map(shareable)
                    .any(|s| s.serial == *serial)
            });
            !client.connection.close.is_closed()
        });
        if self
            .mcp
            .selected
            .is_some_and(|id| !self.mcp.clients.contains_key(&id))
        {
            self.mcp.selected = None;
        }
        // Bound work per frame even when an agent polls continuously.
        for _ in 0..8 {
            let Some(server) = &self.mcp.server else {
                break;
            };
            match server.events.try_recv() {
                Ok(event) => self.mcp_event(event),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.mcp.enable(ctx, false);
                    self.mcp.error = Some(UiError::new(
                        "MCP stopped. Enable it again.",
                        "MCP 已停止，请重新启用。",
                    ));
                    break;
                }
            }
            ctx.request_repaint();
        }
        if let Some(Dialog::Mcp(pending)) = &self.dialog {
            ctx.request_repaint_after(Duration::from_millis(100));
            if self.review_target(pending).is_err()
                && let Some(Dialog::Mcp(pending)) = self.dialog.take()
            {
                self.mcp.finish(
                    pending.call,
                    Err("Request expired or access changed"),
                    self.cfg.language,
                );
            }
        }
    }

    pub(super) fn mcp_event(&mut self, event: McpEvent) {
        match event {
            McpEvent::Connected(connection) => {
                if connection.close.is_closed() {
                    return;
                }
                self.mcp.selected.get_or_insert(connection.id);
                self.mcp.clients.insert(
                    connection.id,
                    Client {
                        connection,
                        grants: BTreeMap::new(),
                    },
                );
            }
            McpEvent::Call(call) => {
                if call.cancelled() {
                    return;
                }
                let result = if let Operation::Execute { ref command, .. } = call.op {
                    match self.execution_target(&call) {
                        Err(e) => Err(e),
                        Ok(_)
                            if self.dialog.is_some()
                                || self.assistant.is_open()
                                || self.quitting =>
                        {
                            Err("WindTermPlus is busy")
                        }
                        Ok(_) if safety::clean(command).as_ref().ok() != Some(command) => {
                            Err("Expected one visible command without surrounding whitespace")
                        }
                        Ok((_, session)) => {
                            self.dialog = Some(Dialog::Mcp(Pending {
                                call,
                                inputs: session.inputs.get(),
                                since: Instant::now(),
                                approved: false,
                            }));
                            return;
                        }
                    }
                } else {
                    self.mcp_read(call.client, &call.op)
                };
                self.mcp.finish(call, result, self.cfg.language);
            }
        }
    }

    fn mcp_target(
        &self,
        client: u64,
        serial: u64,
    ) -> Result<(u64, &Session, Access), &'static str> {
        let denied = "Session not shared with this client";
        let link = self
            .mcp
            .clients
            .get(&client)
            .filter(|c| !c.connection.close.is_closed())
            .ok_or(denied)?;
        let access = link.access(serial);
        if access == Access::None {
            return Err(denied);
        }
        self.desk
            .panes
            .iter()
            .find_map(|(&id, pane)| {
                shareable(pane)
                    .filter(|s| s.serial == serial)
                    .map(|s| (id, s, access))
            })
            .ok_or(denied)
    }

    fn mcp_read(&self, client: u64, op: &Operation) -> Reply {
        let Some(link) = self
            .mcp
            .clients
            .get(&client)
            .filter(|c| !c.connection.close.is_closed())
        else {
            return Err("Disconnected");
        };
        let serial =
            match *op {
                Operation::List => {
                    let sessions: Vec<_> = self.desk.panes.values().filter_map(|pane| {
                    let session = shareable(pane)?;
                    let access = match link.access(session.serial) {
                        Access::None => return None,
                        Access::Read => "read_only",
                        Access::Ask => "confirm_each_command",
                    };
                    let kind = if matches!(pane.target, Target::Local(..)) {
                        "local"
                    } else {
                        "ssh"
                    };
                    Some(json!({"session_id": session.serial, "type": kind, "access": access}))
                }).collect();
                    return Ok(json!({"connection_id": client, "sessions": sessions}));
                }
                Operation::Read { session_id, .. } | Operation::Directory { session_id } => {
                    session_id
                }
                Operation::Execute { .. } => unreachable!(),
            };
        let (id, s, _) = self.mcp_target(client, serial)?;
        let private = self.facts(id).private;
        if let Operation::Read { lines, .. } = *op {
            if !(1..=100).contains(&lines) {
                return Err("lines must be between 1 and 100");
            }
            if s.mode().contains(TermMode::ALT_SCREEN) {
                return Err("Cannot read a full-screen program");
            }
            let output = s.completed_output(lines, |terminal_output| {
                Shared {
                    terminal_output,
                    ..Default::default()
                }
                .redact(private)
                .terminal_output
            });
            return Ok(json!({"output": output}));
        }
        let directory = s
            .directory()
            .ok_or("Working directory unavailable without shell integration")?;
        let shared = Shared {
            directory: Some(directory),
            ..Default::default()
        }
        .redact(private);
        Ok(json!({"directory": shared.directory}))
    }

    fn execution_target(&self, call: &Call) -> Result<(u64, &Session), &'static str> {
        let Operation::Execute { session_id, .. } = call.op else {
            unreachable!()
        };
        let (id, s, access) = self.mcp_target(call.client, session_id)?;
        if access != Access::Ask {
            return Err("Read-only session");
        }
        if call.cancelled() {
            return Err("Request cancelled");
        }
        if !matches!(s.console(), Console::Line(line) if line.at_end && line.text.is_empty()) {
            return Err("Wait for an empty shell prompt");
        }
        Ok((id, s))
    }

    pub(super) fn review_target(&self, pending: &Pending) -> Result<(u64, &Session), &'static str> {
        let (id, s) = self.execution_target(&pending.call)?;
        if pending.inputs != s.inputs.get() {
            return Err("Terminal input changed");
        }
        Ok((id, s))
    }

    pub(super) fn resolve_mcp(&mut self, pending: Pending, run: bool) {
        let result = if run {
            self.review_target(&pending).and_then(|(_, s)| {
                let Operation::Execute { ref command, .. } = pending.call.op else {
                    unreachable!()
                };
                s.send_command(command)
                    .then(|| json!({"submitted":true}))
                    .ok_or("Session disconnected")
            })
        } else {
            Err("User declined the command")
        };
        self.mcp.finish(pending.call, result, self.cfg.language);
    }
}

impl TerminalApp {
    pub(super) fn mcp_confirmation(&self, ui: &mut egui::Ui, p: Palette, pending: &mut Pending) {
        let lang = self.cfg.language;
        let Ok((id, session)) = self.review_target(pending) else {
            ui.close();
            return;
        };
        let client = pending.call.client;
        let name = self.mcp.clients[&client].connection.agent.name();
        let title = session_title(&self.desk, id, session.serial);
        let target = command_bar::destination(id, &self.desk.panes[&id].target, lang);
        let Operation::Execute { ref command, .. } = pending.call.op else {
            unreachable!()
        };
        ui.label(format!("{name} #{client} → {title}"));
        ui.colored_label(p.muted, target);
        ui.label(lang.pick(
            "Check the command before sending it to this terminal.",
            "请核对目标终端与完整命令，确认后将发送并回车。",
        ));
        let scroll = egui::Frame::NONE
            .fill(p.canvas)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt(pending.since)
                    .max_height(132.)
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(command).monospace()).wrap());
                    })
            })
            .inner;
        let at_end =
            scroll.state.offset.y + scroll.inner_rect.height() + 1. >= scroll.content_size.y;
        let risks = safety::risks(command)
            .into_iter()
            .map(|risk| risk.label(lang))
            .collect::<Vec<_>>();
        if !risks.is_empty() {
            ui.colored_label(p.danger, risks.join(" · "));
        }
        if matches!(session.console(), Console::Line(line) if !line.confirmed) {
            ui.colored_label(
                p.danger,
                lang.pick(
                    "Unverified prompt. Check that the shell is ready.",
                    "提示符未经 Shell 确认，请先检查终端状态。",
                ),
            );
        }
        ui.horizontal(|ui| {
            let seconds = pending
                .call
                .deadline
                .saturating_duration_since(Instant::now())
                .as_secs()
                + 1;
            if at_end {
                ui.colored_label(
                    p.muted,
                    crate::language::local_format!(
                        lang,
                        "Expires in {seconds}s",
                        "{seconds} 秒后失效"
                    ),
                );
            } else {
                ui.colored_label(
                    p.amber,
                    lang.pick("Scroll to the end to approve", "请先滚动到命令末尾"),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ready = at_end && pending.since.elapsed() >= Duration::from_millis(600);
                let clicked = ui
                    .add_enabled_ui(ready, |ui| {
                        widgets::primary(
                            ui,
                            p,
                            lang.pick("Run Once", "执行一次"),
                            egui::vec2(92., 24.),
                        )
                        .clicked_by(egui::PointerButton::Primary)
                    })
                    .inner;
                if clicked && ready {
                    pending.approved = true;
                    ui.close();
                }
                if ui.button(lang.pick("Deny", "拒绝")).clicked() {
                    ui.close();
                }
            });
        });
    }
}
