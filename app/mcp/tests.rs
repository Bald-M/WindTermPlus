use super::*;
use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};

async fn receive(io: &mut (impl AsyncBufRead + Unpin)) -> Value {
    let mut line = String::new();
    timeout(Duration::from_secs(4), io.read_line(&mut line))
        .await
        .unwrap()
        .unwrap();
    serde_json::from_str(&line).unwrap()
}

async fn send(io: &mut (impl AsyncWrite + Unpin), body: Value) {
    io.write_all(format!("{body}\n").as_bytes()).await.unwrap();
}

#[test]
fn concurrent_clients_use_private_endpoints_and_a_stale_token_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = eframe::egui::Context::default();
    let server = Server::start(&ctx, dir.path()).unwrap();
    let endpoint = dir.path().join("endpoint");
    let bytes = std::fs::read(&endpoint).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(endpoint.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
    crate::ai::runtime().block_on(async {
        let (first, second) = tokio::join!(
            ipc::connect(dir.path(), Agent::Codex),
            ipc::connect(dir.path(), Agent::Claude),
        );
        let mut first = BufReader::new(first.unwrap());
        let mut second = BufReader::new(second.unwrap());
        initialize(&mut first).await;
        initialize(&mut second).await;
        let clients = (0..2)
            .map(|_| {
                let Event::Connected(link) =
                    server.events.recv_timeout(Duration::from_secs(2)).unwrap()
                else {
                    panic!("expected client registration")
                };
                link
            })
            .collect::<Vec<_>>();
        assert_ne!(clients[0].id, clients[1].id);
        let mut invalid = bytes.clone();
        *invalid.last_mut().unwrap() ^= 1;
        std::fs::write(&endpoint, invalid).unwrap();
        if let Ok(mut rejected) = ipc::connect(dir.path(), Agent::Other).await {
            let mut reply = [0; 1];
            let result = timeout(Duration::from_secs(2), rejected.read(&mut reply))
                .await
                .unwrap();
            assert!(!matches!(result, Ok(1)));
        }
        assert!(server.events.try_recv().is_err());
    });
    drop(server);
    assert!(!endpoint.exists());
    let _next = Server::start(&ctx, dir.path()).unwrap();
    assert_ne!(std::fs::read(endpoint).unwrap(), bytes);
}

async fn initialize(io: &mut (impl AsyncBufRead + AsyncWrite + Unpin)) {
    send(
        io,
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "test", "version": "1"}
            }
        }),
    )
    .await;
    let info = receive(io).await;
    assert_eq!(info["result"]["serverInfo"]["name"], "WindTermPlus");
    send(
        io,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await;
}

#[test]
fn local_bridge_offers_only_the_four_terminal_tools_and_cancels_calls() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = eframe::egui::Context::default();
    let server = Server::start(&ctx, dir.path()).unwrap();
    assert!(Server::start(&ctx, dir.path()).is_err());
    crate::ai::runtime().block_on(async {
        let mut io = BufReader::new(ipc::connect(dir.path(), Agent::Codex).await.unwrap());
        initialize(&mut io).await;
        send(
            &mut io,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        )
        .await;
        let response = receive(&mut io).await;
        let tools = response["result"]["tools"].as_array().unwrap();
        let mut names: Vec<_> = tools.iter().map(|v| v["name"].as_str().unwrap()).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "execute_command",
                "get_working_directory",
                "list_sessions",
                "read_terminal"
            ]
        );
        let Event::Connected(mut link) = server.events.recv_timeout(Duration::from_secs(2)).unwrap()
        else {
            panic!("expected client registration")
        };
        assert_eq!(link.agent, Agent::Codex);
        let request = |id| json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "execute_command", "arguments": {"session_id": 1, "command": "pwd"}}
        });
        send(&mut io, request(3)).await;
        let Event::Call(call) = server.events.recv_timeout(Duration::from_secs(2)).unwrap() else {
            panic!("expected tool request")
        };
        assert_eq!(call.client, link.id);
        assert!(
            matches!(call.op, Operation::Execute { session_id: 1, ref command } if command == "pwd")
        );
        send(
            &mut io,
            json!({
                "jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 3}
            }),
        )
        .await;
        timeout(Duration::from_secs(2), async {
            while !call.cancelled() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        send(&mut io, request(4)).await;
        let Event::Call(pending) = server.events.recv_timeout(Duration::from_secs(2)).unwrap() else {
            panic!("expected a second tool request")
        };
        assert!(!pending.cancelled());
        drop(io);
        timeout(Duration::from_millis(500), link.close.closed())
            .await
            .expect("a disconnected peer must immediately lose its grants during review");
        drop(server);
        assert!(ipc::connect(dir.path(), Agent::Codex).await.is_err());
    });
    assert!(Server::start(&ctx, dir.path()).is_ok());
}

#[cfg(unix)]
#[test]
fn copying_a_non_utf8_executable_path_reports_an_error() {
    use std::os::unix::ffi::OsStrExt;
    let path = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/\xff"));
    assert!(connectors::manual_config(path).is_none());
}

#[test]
fn agent_registration_is_scoped_and_does_not_take_over_a_foreign_entry() {
    use connectors::{Registration, Status};
    let dir = tempfile::tempdir().unwrap();
    for agent in [Agent::Codex, Agent::Claude] {
        let home = dir.path();
        assert!(connectors::config_path(agent, home, Some("relative".into())).is_none());
        let custom = home.join("test profile");
        let config = connectors::config_path(agent, home, Some(custom.clone())).unwrap();
        assert_eq!(config.parent(), Some(custom.as_path()));
        let exe = dir.path().join("Wind Term Plus");
        let config = dir.path().join(agent.name());
        let registration = Registration {
            agent,
            config: config.clone(),
            executable: exe.clone(),
            cli: Some(exe),
        };
        assert_eq!(registration.status(), Status::Available);
        let entry = |path: &str| {
            if agent == Agent::Codex {
                format!(
                    "[mcp_servers.windtermplus]\ncommand={path:?}\nargs=['--mcp-stdio','codex']\n"
                )
            } else {
                json!({"mcpServers":{"windtermplus":{"type":"stdio", "command":path, "args":["--mcp-stdio","claude"]}}}).to_string()
            }
        };
        std::fs::write(&config, entry("/some/other/path")).unwrap();
        assert_eq!(registration.status(), Status::Conflict);
        std::fs::write(&config, entry(registration.executable.to_str().unwrap())).unwrap();
        assert_eq!(registration.status(), Status::Registered);
        std::fs::write(&config, "!invalid").unwrap();
        assert_eq!(registration.status(), Status::Error);
    }
}

#[test]
fn a_client_script_finds_its_interpreter_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let cli = dir.path().join("node bin/codex");
    let path = connectors::client_path("codex", dir.path(), &cli).unwrap();
    let paths: Vec<_> = std::env::split_paths(&path).collect();
    assert_eq!(paths[0], dir.path().join("node bin"));
    assert!(paths.contains(&dir.path().join(".local/bin")));
}
