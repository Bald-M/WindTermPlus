//! Local MCP transport and protocol. The UI thread alone can grant access,
//! inspect the live terminal or submit a command.
pub(crate) mod connectors;
mod ipc;
#[cfg(test)]
mod tests;
mod tools;

use eframe::egui::Context;
use rmcp::{ServiceExt, transport::async_rw::AsyncRwTransport};
use std::{
    io,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite},
    sync::oneshot,
    task::JoinSet,
    time::timeout,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum Agent {
    Codex,
    Claude,
    Other,
}

impl Agent {
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Other => "MCP",
        }
    }

    fn arg(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Other => "manual",
        }
    }
}

/// Run the headless mode registered with local MCP clients.
pub fn mcp_stdio(label: Option<&std::ffi::OsStr>) -> io::Result<()> {
    let agent = match label.and_then(|s| s.to_str()) {
        Some("codex") => Agent::Codex,
        Some("claude") => Agent::Claude,
        _ => Agent::Other,
    };
    ipc::relay(agent)
}

pub(crate) enum Operation {
    List,
    Read { session_id: u64, lines: u16 },
    Directory { session_id: u64 },
    Execute { session_id: u64, command: String },
}

pub(crate) type Reply = Result<serde_json::Value, &'static str>;

pub(crate) struct Call {
    pub client: u64,
    pub op: Operation,
    pub deadline: Instant,
    pub reply: oneshot::Sender<Reply>,
}

impl Call {
    pub fn cancelled(&self) -> bool {
        self.reply.is_closed() || Instant::now() >= self.deadline
    }
}

pub(crate) struct Connection {
    pub id: u64,
    // A label for display, not an identity. Each socket starts with zero grants.
    pub agent: Agent,
    pub close: oneshot::Sender<()>,
}

pub(crate) enum Event {
    Connected(Connection),
    Call(Call),
}

#[derive(Clone)]
struct Inbox {
    events: SyncSender<Event>,
    ctx: Context,
}

impl Inbox {
    fn send(&self, event: Event) -> Result<(), &'static str> {
        self.events
            .try_send(event)
            .map_err(|_| "WindTermPlus is unavailable or busy")?;
        self.ctx.request_repaint();
        Ok(())
    }
}

pub(crate) struct Server {
    pub events: Receiver<Event>,
    task: tokio::task::JoinHandle<()>,
    _endpoint: ipc::Endpoint,
}

impl Server {
    pub fn start(ctx: &Context, dir: &Path) -> io::Result<Self> {
        let runtime = crate::ai::runtime();
        let _guard = runtime.enter();
        let (endpoint, mut listener) = ipc::Listener::bind(dir)?;
        let (tx, events) = mpsc::sync_channel(32);
        let inbox = Inbox {
            events: tx,
            ctx: ctx.clone(),
        };
        let task = runtime.spawn(async move {
            let mut clients = JoinSet::new();
            let mut failures = 0;
            loop {
                tokio::select! {
                    Some(_) = clients.join_next(), if !clients.is_empty() => {
                        inbox.ctx.request_repaint();
                    }
                    incoming = listener.accept() => {
                        let Ok(stream) = incoming else {
                            // A client that left early or a brief lack of file
                            // handles must not revoke every other grant. Give up
                            // after about five seconds of failures in a row.
                            failures += 1;
                            if failures < 50 {
                                tokio::time::sleep(Duration::from_millis(100)).await;
                                continue;
                            }
                            inbox.ctx.request_repaint();
                            break;
                        };
                        failures = 0;
                        if clients.len() < 16 {
                            clients.spawn(serve(stream, listener.token, inbox.clone()));
                        }
                    }
                }
            }
        });
        Ok(Self {
            events,
            task,
            _endpoint: endpoint,
        })
    }

    pub fn local_dir() -> io::Result<std::path::PathBuf> {
        ipc::directory()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(
    mut stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
    token: [u8; ipc::TOKEN_LEN],
    inbox: Inbox,
) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut header = [0u8; ipc::TOKEN_LEN + 1];
    let Ok(Ok(_)) = timeout(Duration::from_secs(3), stream.read_exact(&mut header)).await else {
        return;
    };
    if header[..ipc::TOKEN_LEN] != token {
        return;
    }
    let agent = match header[ipc::TOKEN_LEN] {
        0 => Agent::Codex,
        1 => Agent::Claude,
        _ => Agent::Other,
    };
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (reader, tx) = tokio::io::split(stream);
    let (live, eof) = oneshot::channel();
    let rx = ipc::PeerReader {
        reader,
        live: Some(live),
    };
    let transport = AsyncRwTransport::new_server(rx, tx).with_max_line_length(65536);
    let handler = tools::Tools::new(id, inbox.clone());
    let Ok(Ok(server)) = timeout(Duration::from_secs(10), handler.serve(transport)).await else {
        return;
    };
    let (close, disconnected) = oneshot::channel();
    if inbox
        .send(Event::Connected(Connection { id, agent, close }))
        .is_err()
    {
        return;
    }
    tokio::select! {
        _ = server.waiting() => {}
        _ = disconnected => {}
        _ = eof => {}
    }
}
