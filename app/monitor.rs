//! One private OpenSSH control socket per terminal. A probe can only use
//! that master, never a second login or the interactive terminal input.
use crate::connection::Launch;
use std::{
    collections::{BTreeMap, VecDeque},
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(2);
const LIMIT: u64 = 32768;
const SCRIPT: &str = include_str!("monitor/linux.sh");

#[derive(Default)]
pub struct Snapshot {
    pub ip: String,
    pub uptime: f64,
    pub load: String,
    ticks: (u64, u64),
    pub memory: (u64, u64),
    pub swap: (u64, u64),
    pub processes: Vec<(u64, String, String)>,
    pub network: BTreeMap<String, [u64; 2]>,
}

fn parse(output: &str) -> Option<Snapshot> {
    let mut s = Snapshot::default();
    let mut memory = None;
    let mut free = None;
    let mut swap = None;
    let mut unused = None;
    let mut lines = output.lines().skip_while(|l| *l != "WTP1");
    lines.next()?;
    for line in lines {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let number = |v: &str| v.parse::<u64>().ok();
        match fields.as_slice() {
            ["ip", ip] if ip.parse::<std::net::IpAddr>().is_ok() => s.ip = ip.to_string(),
            ["time", v] => s.uptime = v.parse().ok()?,
            ["load", a, b, c] => s.load = format!("{a}  {b}  {c}"),
            ["cpu", v @ ..] if v.len() >= 4 => {
                // guest and guest_nice are already counted in user and nice.
                let total = v
                    .iter()
                    .take(8)
                    .try_fold(0u64, |n, x| n.checked_add(number(x)?))?;
                let idle = number(v[3])?.checked_add(number(v.get(4).unwrap_or(&"0"))?)?;
                s.ticks = (total, total.checked_sub(idle)?);
            }
            ["MemTotal:", v] => memory = number(v),
            ["MemAvailable:", v] => free = number(v),
            ["SwapTotal:", v] => swap = number(v),
            ["SwapFree:", v] => unused = number(v),
            ["net", name, rx, tx] => {
                s.network
                    .insert(name.to_string(), [number(tx)?, number(rx)?]);
            }
            ["proc", rss, cpu, name @ ..] if !name.is_empty() && s.processes.len() < 4 => {
                s.processes.push((
                    number(rss)?,
                    cpu.to_string(),
                    name.join(" ")
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(24)
                        .collect(),
                ));
            }
            ["END"] => {
                s.memory = (memory?.checked_sub(free?)?, memory?);
                s.swap = (swap?.checked_sub(unused?)?, swap?);
                return (s.uptime.is_finite()
                    && s.uptime > 0.
                    && s.ticks.0 > 0
                    && memory? > 0
                    && !s.load.is_empty())
                .then_some(s);
            }
            _ => {}
        }
    }
    None
}

fn probe(socket: &Path) -> Option<Snapshot> {
    parse(&run(socket, SCRIPT)?)
}

/// What a command generator needs to know about a remote host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Host {
    pub system: String,
    pub shell: String,
    pub name: String,
}

const IDENTIFY: &str = "uname -s; echo \"${SHELL##*/}\"; uname -n; \
[ -r /etc/os-release ] && . /etc/os-release && echo \"$PRETTY_NAME\"";

/// Ask over the existing connection. Never types into the interactive shell.
pub(crate) fn identify(socket: &Path) -> Option<Host> {
    describe(&run(socket, &format!("{IDENTIFY}; true"))?)
}

fn describe(output: &str) -> Option<Host> {
    let mut lines = output.lines().map(|line| -> String {
        line.chars()
            .filter(|c| c.is_ascii_alphanumeric() || " ._-+()/".contains(*c))
            .take(60)
            .collect()
    });
    let kernel = lines.next().filter(|s| !s.is_empty())?;
    let shell = lines.next()?;
    let name = lines.next().unwrap_or_default();
    let system = match (kernel.as_str(), lines.next()) {
        ("Darwin", _) => "macOS".into(),
        (_, Some(distribution)) if !distribution.is_empty() => {
            format!("{kernel} ({distribution})")
        }
        _ => kernel,
    };
    Some(Host {
        system,
        shell,
        name,
    })
}

pub(crate) fn channel(socket: &Path) -> Command {
    let mut command = Command::new(crate::connection::Protocol::Ssh.program());
    command
        .args(["-F", "/dev/null", "-T", "-S"])
        .arg(socket)
        .args(["-oBatchMode=yes", "-oProxyCommand=/usr/bin/false"]);
    command
}

fn run(socket: &Path, script: &str) -> Option<String> {
    // Quote the fixed script for the login shell. No host or UI data enters it.
    let script = format!("sh -c '{}'", script.replace('\'', "'\"'\"'"));
    let mut child = channel(socket)
        .arg("localhost")
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if stdout.take(LIMIT + 1).read_to_end(&mut bytes).is_ok() && bytes.len() as u64 <= LIMIT {
            let _ = tx.send(bytes);
        }
    });
    // EOF alone does not imply the process has exited. Bound both waits.
    let deadline = Instant::now() + Duration::from_secs(6);
    let result = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    while result.is_ok() && Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return Some(String::from_utf8_lossy(&result.ok()?).into_owned());
            }
            Ok(Some(_)) => return None,
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

#[derive(Default)]
pub struct Monitor {
    directory: Option<tempfile::TempDir>,
    pub open: bool,
    pub hidden: bool,
    waiting_since: Option<Instant>,
    pub failed: bool,
    pub sample: Option<Snapshot>,
    pub cpu: Option<f32>,
    pub interface: String,
    pub rates: VecDeque<[f32; 2]>,
    pub latency: VecDeque<f32>,
    pending: Option<Receiver<Option<(Snapshot, Duration)>>>,
    next: Option<Instant>,
}

impl Monitor {
    // Win32-OpenSSH has no connection multiplexing, so there is no channel to sample.
    #[cfg(windows)]
    pub fn prepare(_: &mut Launch) -> Option<Box<Self>> {
        None
    }

    #[cfg(not(windows))]
    pub fn prepare(cmd: &mut Launch) -> Option<Box<Self>> {
        if cmd.program != crate::connection::Protocol::Ssh.program() {
            return None;
        }
        // Short path for sockaddr_un, private even with a permissive umask.
        let directory = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir_in("/tmp")
            .ok();
        if let Some(dir) = &directory {
            cmd.args.splice(
                0..0,
                [
                    "-oControlMaster=yes".into(),
                    "-oControlPersist=no".into(),
                    "-S".into(),
                    dir.path().join("mux").display().to_string(),
                ],
            );
        }
        Some(Box::new(Self {
            directory,
            ..Default::default()
        }))
    }

    /// The control socket, once the user has signed in.
    pub(crate) fn socket(&self) -> Option<std::path::PathBuf> {
        let socket = self.directory.as_ref()?.path().join("mux");
        socket.exists().then_some(socket)
    }

    pub fn poll(&mut self, ctx: &eframe::egui::Context) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Some((sample, elapsed))) => self.update(sample, elapsed),
                _ => self.failed = true,
            }
            self.pending = None;
        }
        if self.failed {
            return;
        }
        if let Some(next) = self.next
            && next > Instant::now()
        {
            ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
            return;
        }
        let Some(dir) = &self.directory else {
            self.failed = true;
            return;
        };
        let socket = dir.path().join("mux");
        if !socket.exists() {
            let start = self.waiting_since.get_or_insert_with(Instant::now);
            if self.sample.is_some() || start.elapsed() >= Duration::from_secs(30) {
                self.failed = true;
                return;
            }
            ctx.request_repaint_after(Duration::from_secs(1));
            return;
        }
        self.waiting_since = None;
        self.next = Some(Instant::now() + INTERVAL);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let start = Instant::now();
            let _ = tx.send(probe(&socket).map(|s| (s, start.elapsed())));
            ctx.request_repaint();
        });
    }

    fn update(&mut self, s: Snapshot, elapsed: Duration) {
        self.latency.push_back(elapsed.as_secs_f32() * 1000.);
        if self.latency.len() > 60 {
            self.latency.pop_front();
        }
        if !s.network.contains_key(&self.interface) {
            self.interface = s
                .network
                .iter()
                .max_by_key(|(_, v)| v[0].saturating_add(v[1]))
                .map(|(name, _)| name.clone())
                .unwrap_or_default();
            self.rates.clear();
        }
        self.cpu = None;
        if let Some(prev) = self.sample.replace(s) {
            let now = self.sample.as_ref().unwrap();
            let dt = (now.uptime - prev.uptime) as f32;
            if dt <= 0. || dt > 10. {
                self.rates.clear();
                return;
            }
            let total = now.ticks.0.saturating_sub(prev.ticks.0);
            if total > 0
                && let Some(busy) = now.ticks.1.checked_sub(prev.ticks.1)
                && busy <= total
            {
                self.cpu = Some(busy as f32 / total as f32);
            }
            if let (Some(a), Some(b)) = (
                prev.network.get(&self.interface),
                now.network.get(&self.interface),
            ) {
                self.rates.push_back(std::array::from_fn(|i| {
                    b[i].saturating_sub(a[i]) as f32 / dt
                }));
                if self.rates.len() > 60 {
                    self.rates.pop_front();
                }
            }
        }
    }

    pub fn retry(&mut self) {
        self.waiting_since = None;
        self.failed = false;
        self.sample = None;
        self.rates.clear();
        self.latency.clear();
        self.next = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DATA: &str = include_str!("monitor/sample.txt");

    #[test]
    fn linux_counters_and_reset() {
        let mut m = Monitor::default();
        let mut s = parse(DATA).unwrap();
        assert_eq!(s.memory, (184320, 492544));
        assert_eq!(s.swap, (0, 0));
        assert_eq!(s.processes[0], (10240, "4.5".into(), "server".into()));
        assert_eq!(s.ticks, (100, 20));
        m.update(s, INTERVAL);
        assert!(m.cpu.is_none() && m.rates.is_empty());
        assert_eq!(m.interface, "eth0");
        s = parse(DATA).unwrap();
        s.uptime += 2.;
        s.ticks = (200, 76);
        s.network.insert("eth0".into(), [14000, 16000]);
        m.update(s, INTERVAL);
        assert_eq!(m.cpu, Some(0.56));
        assert_eq!(m.rates[0], [1000., 3000.]);
        m.update(parse(DATA).unwrap(), INTERVAL);
        assert!(m.cpu.is_none() && m.rates.is_empty());
        for i in 1..70 {
            let mut s = parse(DATA).unwrap();
            s.uptime += i as f64;
            s.network.remove("eth0");
            m.update(s, INTERVAL);
        }
        assert_eq!(m.interface, "eth1");
        assert_eq!(m.rates.len(), 60);
        assert_eq!(m.latency.len(), 60);
    }

    #[test]
    fn host_details_are_reduced_to_plain_names() {
        let host = describe("Linux\nbash\nweb-01\nUbuntu 22.04.4 LTS\u{1b}[2J`x`\n").unwrap();
        assert_eq!(host.system, "Linux (Ubuntu 22.04.4 LTS2Jx)");
        assert_eq!(
            (host.shell.as_str(), host.name.as_str()),
            ("bash", "web-01")
        );
        assert_eq!(describe("Darwin\nzsh\nmac\n").unwrap().system, "macOS");
        assert_eq!(describe(""), None);
    }

    #[test]
    fn missing_socket_expires_and_retry_discards_old_metrics() {
        let mut m = Monitor {
            directory: Some(tempfile::tempdir().unwrap()),
            ..Default::default()
        };
        let ctx = eframe::egui::Context::default();
        m.poll(&ctx);
        assert!(!m.failed);
        m.waiting_since = Some(Instant::now() - Duration::from_secs(31));
        m.poll(&ctx);
        assert!(m.failed);
        m.retry();
        let sample = parse(&DATA.replace("4.5 server", "4.5 web server")).unwrap();
        assert_eq!(sample.processes[0].2, "web server");
        m.update(sample, INTERVAL);
        m.poll(&ctx);
        assert!(m.failed);
        m.retry();
        assert!(!m.failed && m.sample.is_none() && m.latency.is_empty());
    }

    #[test]
    fn rejects_partial_or_invalid_data() {
        for bad in [
            DATA.replace("END", ""),
            DATA.replace("308224", "999999"),
            DATA.replace("1123210", "NaN"),
            DATA.replace("10 0", "18446744073709551615 1"),
        ] {
            assert!(parse(&bad).is_none());
        }
    }
}
