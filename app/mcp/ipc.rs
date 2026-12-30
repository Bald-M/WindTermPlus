//! The stdio process only relays bytes. The desktop owns the MCP service, and
//! therefore the lifetime of every grant. No network listener or shell process.
use super::Agent;
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    pin::Pin,
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf};
#[cfg(windows)]
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use tokio::sync::oneshot;

pub(super) const TOKEN_LEN: usize = 16;

#[cfg(unix)]
fn same_user(stream: &tokio::net::UnixStream) -> bool {
    stream
        .peer_cred()
        .is_ok_and(|peer| peer.uid() == rustix::process::geteuid().as_raw())
}

/// rmcp allows in-flight requests to finish after EOF. A terminal permission
/// must instead expire as soon as the peer stops sending, even during review.
pub(super) struct PeerReader<R> {
    pub reader: R,
    pub live: Option<oneshot::Sender<()>>,
}

impl<R: AsyncRead + Unpin> AsyncRead for PeerReader<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        ctx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let remaining = buf.remaining();
        let result = Pin::new(&mut self.reader).poll_read(ctx, buf);
        if let Poll::Ready(ref read) = result
            && (read.is_err() || (remaining > 0 && buf.remaining() == remaining))
        {
            self.live.take();
        }
        result
    }
}

pub(super) struct Endpoint {
    file: PathBuf,
    #[cfg(unix)]
    socket: String,
    _lock: File,
}

pub(super) struct Listener {
    #[cfg(unix)]
    socket: tokio::net::UnixListener,
    #[cfg(windows)]
    pipe: NamedPipeServer,
    #[cfg(windows)]
    name: String,
    pub token: [u8; TOKEN_LEN],
}

// Separate the public socket name from the private bytes sent at connection
// time. Both change on each start. The locator never contains terminal data.
fn name(bytes: &[u8]) -> String {
    let suffix = u128::from_le_bytes(bytes[..16].try_into().unwrap());
    #[cfg(unix)]
    return format!("/tmp/windtermplus-{suffix:032x}.sock");
    #[cfg(windows)]
    return format!(r"\\.\pipe\WindTermPlus-{suffix:032x}");
}

pub(super) fn directory() -> io::Result<PathBuf> {
    // Even portable installations use the local user's directory for IPC.
    Ok(dirs::config_local_dir()
        .ok_or(io::ErrorKind::NotFound)?
        .join("WindTermPlus/mcp"))
}

fn lock(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let mut options = File::options();
    options.create(true).write(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let file = options.open(dir.join("server.lock"))?;
    #[cfg(unix)]
    rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
    Ok(file)
}

impl Listener {
    pub fn bind(dir: &Path) -> io::Result<(Endpoint, Self)> {
        let lock = lock(dir)?;
        let mut nonce = [0u8; 16 + TOKEN_LEN];
        getrandom::fill(&mut nonce).map_err(|_| io::Error::other("MCP: no randomness"))?;
        let address = name(&nonce);
        let token = nonce[16..].try_into().unwrap();
        #[cfg(unix)]
        let listener = Self {
            socket: tokio::net::UnixListener::bind(&address)?,
            token,
        };
        #[cfg(windows)]
        let listener = Self {
            pipe: ServerOptions::new()
                .reject_remote_clients(true)
                .first_pipe_instance(true)
                .create(&address)?,
            name: address,
            token,
        };
        let endpoint = Endpoint {
            file: dir.join("endpoint"),
            #[cfg(unix)]
            socket: address,
            _lock: lock,
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&endpoint.socket, fs::Permissions::from_mode(0o600))?;
        }
        crate::settings::save_private(&endpoint.file, &nonce)?;
        Ok((endpoint, listener))
    }

    pub async fn accept(
        &mut self,
    ) -> io::Result<impl AsyncRead + AsyncWrite + Unpin + Send + use<>> {
        #[cfg(unix)]
        loop {
            let (stream, _) = self.socket.accept().await?;
            if same_user(&stream) {
                return Ok(stream);
            }
        }
        #[cfg(windows)]
        {
            if let Err(e) = self.pipe.connect().await {
                // A client that already left blocks this instance until it is reset.
                let _ = self.pipe.disconnect();
                return Err(e);
            }
            let next = ServerOptions::new()
                .reject_remote_clients(true)
                .create(&self.name)?;
            Ok(std::mem::replace(&mut self.pipe, next))
        }
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
        #[cfg(unix)]
        {
            let _ = fs::remove_file(&self.socket);
            // A concurrently opening PTY can briefly inherit the descriptor.
            let _ = rustix::fs::flock(&self._lock, rustix::fs::FlockOperation::Unlock);
        }
    }
}

#[cfg(all(test, unix))]
#[test]
fn restarting_does_not_wait_for_a_forked_pty_to_exec() {
    let dir = tempfile::tempdir().unwrap();
    let _runtime = crate::ai::runtime().enter();
    let (endpoint, listener) = Listener::bind(dir.path()).unwrap();
    // Model the duplicated file description retained between fork and exec.
    let _inherited = endpoint._lock.try_clone().unwrap();
    drop((endpoint, listener));
    let _restarted = Listener::bind(dir.path()).unwrap();
}

pub(super) async fn connect(
    dir: &Path,
    agent: Agent,
) -> io::Result<impl AsyncRead + AsyncWrite + Unpin + use<>> {
    let nonce = fs::read(dir.join("endpoint"))?;
    if nonce.len() != 16 + TOKEN_LEN {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let address = name(&nonce);
    #[cfg(unix)]
    let mut stream = tokio::net::UnixStream::connect(address).await?;
    #[cfg(unix)]
    if !same_user(&stream) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    #[cfg(windows)]
    let mut stream = open_pipe(&address).await?;
    stream.write_all(&nonce[16..]).await?;
    stream.write_u8(agent as u8).await?;
    Ok(stream)
}

#[cfg(windows)]
async fn open_pipe(address: &str) -> io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use tokio::time::{Duration, Instant, sleep};
    // Concurrent clients can arrive while the next pipe instance is being created.
    const ERROR_PIPE_BUSY: i32 = 231;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match ClientOptions::new().open(address) {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && Instant::now() < deadline => {
                sleep(Duration::from_millis(25)).await;
            }
            result => return result,
        }
    }
}

pub(super) fn relay(agent: Agent) -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(async {
        let mut server = connect(&directory()?, agent).await?;
        let (mut from, mut to) = tokio::io::split(&mut server);
        let mut input = tokio::io::stdin();
        let mut output = tokio::io::stdout();
        tokio::select! {
            result = tokio::io::copy(&mut input, &mut to) => { result?; }
            result = tokio::io::copy(&mut from, &mut output) => { result?; }
        }
        output.flush().await
    });
    // An outstanding read on the parent's stdin may otherwise block shutdown.
    runtime.shutdown_background();
    result
}
