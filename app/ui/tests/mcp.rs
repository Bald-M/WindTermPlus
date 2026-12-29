use super::super::mcp::Access;
use super::*;
use crate::mcp::{Agent, Call, Connection, Event as McpEvent, Operation, Reply};
use tokio::sync::oneshot;

fn client(app: &mut TerminalApp, id: u64) -> oneshot::Receiver<()> {
    let (close, live) = oneshot::channel();
    app.mcp_event(McpEvent::Connected(Connection {
        id,
        agent: Agent::Codex,
        close,
    }));
    live
}

fn call(app: &mut TerminalApp, client: u64, op: Operation) -> oneshot::Receiver<Reply> {
    let (reply, receive) = oneshot::channel();
    app.mcp_event(McpEvent::Call(Call {
        client,
        op,
        deadline: Instant::now() + Duration::from_secs(10),
        reply,
    }));
    receive
}

fn sessions(app: &mut TerminalApp, client: u64) -> Vec<serde_json::Value> {
    call(app, client, Operation::List)
        .try_recv()
        .unwrap()
        .unwrap()["sessions"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
#[cfg(target_os = "macos")]
fn mcp_grants_are_bound_to_one_client_and_one_live_session() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = assistant::zsh(home.path(), Default::default());
    let a = client(&mut app, 7);
    let _b = client(&mut app, 8);
    let serial = app.active().unwrap().serial;
    assert!(sessions(&mut app, 7).is_empty());
    let read = || Operation::Read {
        session_id: serial,
        lines: 40,
    };
    assert!(call(&mut app, 7, read()).try_recv().unwrap().is_err());
    app.mcp.grant(7, serial, Access::Read);
    assert_eq!(sessions(&mut app, 7)[0]["session_id"], serial);
    assert!(sessions(&mut app, 8).is_empty());
    assert!(call(&mut app, 8, read()).try_recv().unwrap().is_err());
    let directory = call(&mut app, 7, Operation::Directory { session_id: serial })
        .try_recv()
        .unwrap()
        .unwrap();
    assert!(
        directory["directory"]
            .as_str()
            .unwrap()
            .contains(home.path().file_name().unwrap().to_str().unwrap())
    );
    app.active()
        .unwrap()
        .send_command("echo mcp-output; echo API_KEY=sample-secret");
    assistant::ready(&ctx, &mut app);
    let output = call(&mut app, 7, read())
        .try_recv()
        .unwrap()
        .unwrap()
        .to_string();
    assert!(
        output.contains("mcp-output") && !output.contains("sample-secret"),
        "{output}"
    );
    assert!(
        call(
            &mut app,
            7,
            Operation::Execute {
                session_id: serial,
                command: "pwd".into()
            }
        )
        .try_recv()
        .unwrap()
        .is_err()
    );
    assert!(app.dialog.is_none());
    assistant::replace(&ctx, &mut app, home.path());
    assistant::ready(&ctx, &mut app);
    assert!(sessions(&mut app, 7).is_empty());
    assert!(call(&mut app, 7, read()).try_recv().unwrap().is_err());
    drop(a);
    window_frame(&ctx, &mut app, vec![]);
    assert!(!app.mcp.clients.contains_key(&7));
}

#[test]
#[cfg(target_os = "macos")]
fn mcp_requires_a_fresh_click_and_rechecks_access_before_sending() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = assistant::zsh(home.path(), Default::default());
    let _live = client(&mut app, 4);
    let serial = app.active().unwrap().serial;
    app.mcp.grant(4, serial, Access::Ask);
    let execute = |s: &str| Operation::Execute {
        session_id: serial,
        command: s.into(),
    };
    for invalid in ["pwd\nls", "ls\u{202e}", "pwd\r", ""] {
        assert!(
            call(&mut app, 4, execute(invalid))
                .try_recv()
                .unwrap()
                .is_err()
        );
    }
    let marker = home.path().join("approved");
    let command = || execute("touch approved");
    let mut denied = call(&mut app, 4, command());
    window_frame(&ctx, &mut app, vec![enter()]);
    assert!(!marker.exists() && denied.try_recv().is_err());
    click_label(&ctx, &mut app, "拒绝");
    assert!(denied.try_recv().unwrap().is_err());
    let cancelled = call(&mut app, 4, command());
    drop(cancelled);
    window_frame(&ctx, &mut app, vec![]);
    assert!(app.dialog.is_none());
    let mut stale = call(&mut app, 4, command());
    app.mcp.grant(4, serial, Access::Read);
    window_frame(&ctx, &mut app, vec![]);
    assert!(stale.try_recv().unwrap().is_err() && app.dialog.is_none());
    app.mcp.grant(4, serial, Access::Ask);
    let mut run = call(&mut app, 4, command());
    window_frame(&ctx, &mut app, vec![]);
    std::thread::sleep(Duration::from_millis(650));
    assert!(!marker.exists());
    click_label(&ctx, &mut app, "执行一次");
    assert!(run.try_recv().unwrap().is_ok());
    assistant::ready(&ctx, &mut app);
    assert!(marker.exists());
}

#[test]
#[cfg(target_os = "macos")]
fn mcp_long_commands_cannot_be_approved_with_the_end_hidden() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = assistant::zsh(home.path(), Default::default());
    let _live = client(&mut app, 6);
    let serial = app.active().unwrap().serial;
    app.mcp.grant(6, serial, Access::Ask);
    let mut result = call(
        &mut app,
        6,
        Operation::Execute {
            session_id: serial,
            command: format!("echo {} && touch hidden", "word ".repeat(395)),
        },
    );
    let Some(Dialog::Mcp(pending)) = &mut app.dialog else {
        panic!("expected a command review");
    };
    pending.since -= Duration::from_secs(1);
    click_label(&ctx, &mut app, "执行一次");
    assert!(matches!(app.dialog, Some(Dialog::Mcp(_))));
    assert!(result.try_recv().is_err());
    app.active().unwrap().input(b"draft".to_vec());
    window_frame(&ctx, &mut app, vec![]);
    assert!(result.try_recv().unwrap().is_err() && app.dialog.is_none());
    assert!(!home.path().join("hidden").exists());
}

#[test]
fn mcp_output_excludes_unsubmitted_input_and_limits_rows() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "printf 'public\nark-exampleexampleexample\n-----BEGIN PRIVATE KEY-----\nDUMMY_CONTENT\n-----END PRIVATE KEY-----\ndraft-only'; sleep 15",
        ],
        temp.path().into(),
    );
    let _live = client(&mut app, 1);
    let serial = app.active().unwrap().serial;
    app.mcp.grant(1, serial, Access::Read);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        window_frame(&ctx, &mut app, vec![]);
        if app.active().unwrap().text().contains("draft-only") {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(6));
    }
    for lines in [0, 1, 2, 40, 101] {
        let result = call(
            &mut app,
            1,
            Operation::Read {
                session_id: serial,
                lines,
            },
        )
        .try_recv()
        .unwrap();
        if !(1..=100).contains(&lines) {
            assert!(result.is_err());
            continue;
        }
        let output = result.unwrap();
        let text = output["output"].as_str().unwrap();
        assert!(!text.contains("draft-only"), "unsubmitted input");
        assert!(!text.contains("ark-example"), "token exposed");
        assert!(!text.contains("DUMMY_CONTENT"), "cropped key exposed");
        if lines == 40 {
            assert!(text.contains("public"));
        }
    }
}

#[test]
fn mcp_redacts_a_key_when_both_markers_are_outside_the_requested_rows() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "printf 'OUTSIDE\n-----BEGIN PRIVATE KEY-----\nDUMMY_BODY\n-----END PRIVATE KEY-----'; sleep 15",
        ],
        temp.path().into(),
    );
    let _live = client(&mut app, 1);
    let session_id = app.active().unwrap().serial;
    app.mcp.grant(1, session_id, Access::Read);
    wait_for_text(&app, "END PRIVATE KEY");
    window_frame(&ctx, &mut app, vec![]);
    let result = call(
        &mut app,
        1,
        Operation::Read {
            session_id,
            lines: 1,
        },
    )
    .try_recv()
    .unwrap()
    .unwrap();
    assert_eq!(result["output"], "[redacted]");
}

#[test]
fn mcp_permissions_picker_changes_only_the_selected_client() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::English,
    );
    let _one = client(&mut app, 31);
    let _two = client(&mut app, 32);
    app.desk.active_tab_mut().unwrap().custom_title = "staging".into();
    let serial = app.active().unwrap().serial;
    app.run(&ctx, Command::Settings);
    click_label(&ctx, &mut app, "MCP Connectors");
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&output, &format!("#{serial} · staging")).is_some());
    for label in ["No access", "Read only"] {
        click_label(&ctx, &mut app, label);
    }
    assert_eq!(sessions(&mut app, 31)[0]["access"], "read_only");
    assert!(sessions(&mut app, 32).is_empty());
    for label in ["Codex #31", "Codex #32", "No access", "Confirm each run"] {
        click_label(&ctx, &mut app, label);
    }
    assert_eq!(sessions(&mut app, 32)[0]["access"], "confirm_each_command");
    click_label(&ctx, &mut app, "Revoke All");
    assert!(sessions(&mut app, 32).is_empty());
    assert_eq!(sessions(&mut app, 31)[0]["access"], "read_only");

    // Raising the preferences modal can otherwise hide a previously opened
    // popup behind the panel, even though its controls are still registered.
    click_label(&ctx, &mut app, "No access");
    let panel = ctx.memory(|m| m.top_modal_layer().unwrap());
    ctx.move_to_top(panel);
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    let item = label_rect(&out, "Read only").unwrap().center();
    assert_ne!(ctx.layer_id_at(item), Some(panel));
    window_click(&ctx, &mut app, item);
    assert_eq!(sessions(&mut app, 32)[0]["access"], "read_only");
    click_label(&ctx, &mut app, "Read only");
    click_label(&ctx, &mut app, "Confirm each run");
    assert_eq!(sessions(&mut app, 32)[0]["access"], "confirm_each_command");
    assert_eq!(sessions(&mut app, 31)[0]["access"], "read_only");
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn mcp_remote_command_uses_only_the_authorized_ssh_pty() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let (ctx, mut app) = desk("/bin/cat", &[], root.into());
    let folder = root.display();
    std::fs::write(root.join(".zshrc"), "PROMPT='%% '\nunsetopt beep\n").unwrap();
    let cmd = format!("cd '{folder}'; HOME='{folder}' ZDOTDIR='{folder}' exec /bin/zsh -i");
    let (session, mut sshd, server) =
        crate::session::openssh_tests::connect(root, Protocol::Ssh, true, &cmd, &ctx);
    let serial = session.serial;
    let id = app.desk.active_id().unwrap();
    let pane = app.desk.panes.get_mut(&id).unwrap();
    pane.target = Target::Remote(Protocol::Ssh, server);
    pane.session = Ok(session);
    assistant::ready(&ctx, &mut app);
    let _live = client(&mut app, 16);
    app.mcp.grant(16, serial, Access::Ask);
    assert_eq!(sessions(&mut app, 16)[0]["type"], "ssh");
    let mut run = call(
        &mut app,
        16,
        Operation::Execute {
            session_id: serial,
            command: "echo mcp-remote-ok".into(),
        },
    );
    window_frame(&ctx, &mut app, vec![]);
    std::thread::sleep(Duration::from_millis(650));
    click_label(&ctx, &mut app, "执行一次");
    assert!(run.try_recv().unwrap().is_ok());
    assistant::ready(&ctx, &mut app);
    let result = call(
        &mut app,
        16,
        Operation::Read {
            session_id: serial,
            lines: 10,
        },
    )
    .try_recv()
    .unwrap()
    .unwrap();
    assert!(
        result["output"]
            .as_str()
            .unwrap()
            .lines()
            .any(|s| s == "mcp-remote-ok")
    );
    app.desk
        .panes
        .get_mut(&id)
        .unwrap()
        .session
        .as_mut()
        .unwrap()
        .disconnect();
    assert!(sessions(&mut app, 16).is_empty());
    let _ = sshd.kill();
    let _ = sshd.wait();
}
