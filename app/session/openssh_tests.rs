//! Opt-in localhost integration. Each test accepts one socket and hands it to
//! sshd in inetd mode. No system configuration, login keys or agents are changed.
use super::*;
use crate::connection::{Protocol, Server, Target};
use std::{
    fs,
    net::TcpListener,
    os::fd::OwnedFd,
    process::{Child, Command, Stdio},
    time::Duration,
};

/// Connect a session to a one-shot sshd that only runs `operation`.
pub(crate) fn connect(
    root: &std::path::Path,
    protocol: Protocol,
    trust_server: bool,
    operation: &str,
    ctx: &egui::Context,
) -> (Session, Child, Server) {
    connect_with_options(
        root,
        protocol,
        trust_server,
        operation,
        ctx,
        Default::default(),
    )
}

fn connect_with_options(
    root: &std::path::Path,
    protocol: Protocol,
    trust_server: bool,
    operation: &str,
    ctx: &egui::Context,
    options: crate::SessionOptions,
) -> (Session, Child, Server) {
    for key in ["host", "client"] {
        let status = Command::new("/usr/bin/ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-f"])
            .arg(root.join(key))
            .status()
            .unwrap();
        assert!(status.success());
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let public = if trust_server {
        "host.pub"
    } else {
        "client.pub"
    };
    let pin = fs::read_to_string(root.join(public)).unwrap();
    fs::write(root.join("pins"), format!("[127.0.0.1]:{port} {pin}")).unwrap();
    let folder = root.display();
    let user = Command::new("/usr/bin/id").arg("-un").output().unwrap();
    let username = String::from_utf8(user.stdout).unwrap();
    let user = username.trim();
    let daemon = root.join("server.conf");
    fs::write(
        &daemon,
        format!(
            r#"HostKey "{folder}/host"
AuthorizedKeysFile "{folder}/client.pub"
ListenAddress 127.0.0.1
PermitRootLogin no
UsePAM no
AllowUsers {user}
PasswordAuthentication no
KbdInteractiveAuthentication no
AuthenticationMethods publickey
PermitUserRC no
DisableForwarding yes
Subsystem sftp internal-sftp
ForceCommand {operation}
"#
        ),
    )
    .unwrap();
    let config = root.join("client.conf");
    fs::write(
        &config,
        format!(
            r#"Host *
    StrictHostKeyChecking yes
    UserKnownHostsFile "{folder}/pins"
    BatchMode yes
    IdentitiesOnly yes
    IdentityAgent none
    ConnectTimeout 6
"#
        ),
    )
    .unwrap();
    let server = Server {
        options: Box::new(options),
        host: "127.0.0.1".into(),
        port: port.to_string(),
        user: user.into(),
        identity: root.join("client").to_string_lossy().into_owned(),
        ..Server::default()
    };
    let mut launch = Target::Remote(protocol, server.clone()).launch().unwrap();
    launch.cwd = root.into();
    launch
        .args
        .splice(0..0, ["-F".into(), config.to_string_lossy().into_owned()]);
    let client = Session::spawn(launch, size(83, 29), &Settings::default(), ctx).unwrap();
    let start = Instant::now();
    let socket = loop {
        if let Ok((socket, _)) = listener.accept() {
            break socket;
        }
        assert!(
            !client.exited() && start.elapsed() < Duration::from_secs(7),
            "OpenSSH did not connect"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    drop(listener);
    let sshd = Command::new("/usr/sbin/sshd")
        .args(["-i", "-e", "-f"])
        .arg(daemon)
        .stdin(Stdio::from(OwnedFd::from(socket.try_clone().unwrap())))
        .stdout(Stdio::from(OwnedFd::from(socket)))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    (client, sshd, server)
}

#[test]
#[ignore = "requires local OpenSSH server"]
fn startup_command_runs_after_verified_ssh_login_only() {
    for trusted in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let options = crate::SessionOptions {
            startup_command: "printf 'WTP-STARTED'; exit 0".into(),
            ..Default::default()
        };
        // The one-shot server accepts only the literal test command.
        let expected = options.remote_command().unwrap();
        fs::write(root.join("expected"), expected).unwrap();
        let operation = format!(
            r#"test -t 0 && test "$SSH_ORIGINAL_COMMAND" = "$(/bin/cat '{}/expected')" && exec /bin/sh -c "$SSH_ORIGINAL_COMMAND""#,
            root.display()
        );
        let start = Instant::now();
        let (mut session, mut child, _) = connect_with_options(
            root,
            Protocol::Ssh,
            trusted,
            &operation,
            &egui::Context::default(),
            options,
        );
        while !session.exited() && start.elapsed() < Duration::from_secs(10) {
            session.update_test();
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        let _ = child.wait();
        session.update_test();
        assert!(session.exited());
        assert_eq!(
            session.text().matches("WTP-STARTED").count(),
            usize::from(trusted)
        );
        if trusted {
            assert!(start.elapsed() >= Duration::from_secs(1));
        } else {
            assert!(session.text().contains("Host key verification failed"));
        }
    }
}

fn run(protocol: Protocol, trust_server: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let folder = root.display();
    let operation = match protocol {
        Protocol::Ssh => {
            fs::write(root.join("sample"), include_str!("../monitor/sample.txt")).unwrap();
            format!(
                r#"if test -t 0; then /usr/bin/printf 'WTP-OK '; /bin/stty size; read -r line; /usr/bin/printf 'GOT:%s' "$line"; else /bin/cat '{folder}/sample'; fi"#
            )
        }
        Protocol::Sftp => format!("internal-sftp -d {folder}"),
    };
    let start = Instant::now();
    let (mut client, mut sshd, _) = connect(
        root,
        protocol,
        trust_server,
        &operation,
        &egui::Context::default(),
    );
    let data = b"terminal test\xff\x00\n";
    if protocol == Protocol::Sftp {
        fs::write(root.join("upload.txt"), data).unwrap();
        client.input(b"put upload.txt remote.bin\rget remote.bin result.bin\rbye\r".to_vec());
    }
    if trust_server && protocol == Protocol::Ssh {
        let ctx = egui::Context::default();
        while !client.exited() && start.elapsed() < Duration::from_secs(9) {
            client.update_test();
            // Wait until the PTY has printed its size before echoing any input.
            if !client.text().contains("WTP-OK 29 83") {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            let monitor = client.monitor.as_mut().unwrap();
            monitor.poll(&ctx);
            if monitor.sample.is_some() || monitor.failed {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let mut submitted = false;
    while !client.exited() && start.elapsed() < Duration::from_secs(12) {
        client.update_test();
        if protocol == Protocol::Ssh
            && trust_server
            && !submitted
            && client.text().contains("WTP-OK")
        {
            submitted = client.send_command("edited locally");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = sshd.kill();
    let _ = sshd.wait();
    client.update_test();
    assert!(client.exited(), "client timed out");
    if !trust_server {
        assert!(!client.text().contains("WTP-OK"));
        assert!(client.text().contains("Host key verification failed"));
    } else if protocol == Protocol::Ssh {
        let sample = client
            .monitor
            .as_ref()
            .unwrap()
            .sample
            .as_ref()
            .expect("no multiplexed sample");
        assert_eq!(sample.ip, "192.0.2.21");
        assert!(!client.text().contains("WTP1"));
        assert!(submitted && client.text().contains("GOT:edited locally"));
        assert!(
            client.text().contains("WTP-OK 29 83"),
            "no authenticated remote PTY or size mismatch"
        );
    } else {
        assert_eq!(fs::read(root.join("result.bin")).unwrap(), data);
    }
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn real_ssh_session_has_a_remote_pty() {
    run(Protocol::Ssh, true);
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn changed_host_key_is_rejected() {
    run(Protocol::Ssh, false);
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn authenticated_sftp_round_trip() {
    run(Protocol::Sftp, true);
}
