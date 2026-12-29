//! Immediate, window-local controls. Grants never enter the preferences draft.
use super::*;
use crate::{
    mcp::{
        Agent,
        connectors::{AGENTS, Status, manual_config},
    },
    ui::mcp::{Access, State, session_title, shareable},
};

fn agent_logo(ui: &Ui, rect: Rect, agent: Agent) {
    // LobeHub icons, MIT. See assets/icons/agents/LobeHub-LICENSE.txt.
    let bytes: &[u8] = match agent {
        Agent::Codex => include_bytes!("../../../../../assets/icons/agents/codex-color.png"),
        Agent::Claude => include_bytes!("../../../../../assets/icons/agents/claude-color.png"),
        Agent::Other => return,
    };
    let key = egui::Id::new(("mcp-logo", agent.name()));
    let texture = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let image = eframe::icon_data::from_png_bytes(bytes).expect("bundled MCP icon");
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [image.width as usize, image.height as usize],
                &image.rgba,
            );
            let texture = ui.ctx().load_texture(
                agent.name(),
                image,
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
            );
            ui.data_mut(|d| d.insert_temp(key, texture.clone()));
            texture
        });
    ui.painter().image(
        texture.id(),
        rect,
        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        egui::Color32::WHITE,
    );
}

fn button(s: &mut Sheet<'_>, r: Rect, label: &str, enabled: bool) -> bool {
    controls::button(s.ui, s.p, r, label, false, enabled).clicked() && enabled
}

fn note(s: &Sheet<'_>, y: f32, end: f32, message: &str) {
    assistant::wrapped(
        s,
        Rect::from_min_max(s.at(12., y), s.at(s.width() - 12., end)),
        message,
        s.p.muted,
    );
}

fn agents(s: &mut Sheet<'_>, mcp: &mut State) {
    let l = s.lang;
    let ctx = s.ui.ctx().clone();
    let busy = mcp.change.is_some() || mcp.scan.is_some();
    let mut enabled = mcp.server.is_some();
    s.group_box(l.pick("Local MCP Server", "本机 MCP 服务"), 9., 99.);
    let row = s.pref(12., 37.);
    if s.check_at(
        row.with_max_x(row.right() - 88.),
        l.pick("Enable MCP for this window", "为此窗口启用 MCP"),
        &mut enabled,
    )
    .clicked()
    {
        mcp.enable(&ctx, enabled);
    }
    if button(
        s,
        row.with_min_x(row.right() - 82.),
        l.pick("Refresh", "刷新"),
        !busy,
    ) || mcp.statuses.is_none()
    {
        mcp.refresh(&ctx);
    }
    note(
        s,
        65.,
        97.,
        l.pick(
            "Changes take effect immediately. Closing the window stops the server.",
            "此页操作立即生效。关闭窗口后，本机 MCP 服务会停止。",
        ),
    );
    s.group_box(l.pick("Clients", "客户端"), 104., 265.);
    let statuses = mcp.statuses.unwrap();
    for (i, agent) in AGENTS.into_iter().enumerate() {
        let row = s.pref(12., 136. + i as f32 * 34.);
        let icon = Rect::from_center_size(row.left_center() + vec2(11., 0.), vec2(22., 22.));
        agent_logo(s.ui, icon, agent);
        s.caption(42., 148. + i as f32 * 34., agent.name());
        let state = statuses[i];
        let online = mcp
            .clients
            .values()
            .any(|link| link.connection.agent == agent);
        let (status, color) = if online {
            (l.pick("Connected", "已连接"), s.p.accent)
        } else {
            match state {
                Status::Checking => (l.pick("Checking…", "检查中…"), s.p.muted),
                Status::Available => (l.pick("Not set up", "未配置"), s.p.muted),
                Status::Registered => (l.pick("Configured", "已配置"), s.p.text),
                Status::Missing => (l.pick("CLI missing", "未找到命令"), s.p.muted),
                Status::Conflict => (l.pick("Name in use", "配置名已占用"), s.p.amber),
                Status::Error => (l.pick("Config error", "配置错误"), s.p.danger),
            }
        };
        let action = row.with_min_x(row.right() - 91.);
        let status_area = row
            .with_min_x(row.left() + 126.)
            .with_max_x(action.left() - 4.);
        clipped(s.ui, status_area, status, 12., color);
        let hint = match state {
            Status::Missing => l.pick(
                "Install this client's CLI or copy the JSON for manual setup.",
                "请安装对应命令行工具，或复制 JSON 手动配置。",
            ),
            Status::Conflict => l.pick(
                "The windtermplus entry is managed elsewhere. It will not be overwritten.",
                "已有其他 windtermplus 配置，不会覆盖。",
            ),
            _ => status,
        };
        s.explain(status_area, hint);
        let add = state != Status::Registered;
        let label = if add {
            l.pick("Connect", "连接")
        } else {
            l.pick("Disconnect", "断开")
        };
        if button(
            s,
            action,
            label,
            !busy && (!add || (state == Status::Available && mcp.server.is_some())),
        ) {
            mcp.change_registration(&ctx, agent, add);
        }
    }
    let row = s.pref(12., 204.);
    let copy = row.with_min_x(row.right() - 91.);
    let label = if mcp
        .copied
        .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
    {
        l.pick("Copied", "已复制")
    } else {
        l.pick("Copy JSON", "复制 JSON")
    };
    if button(s, copy, label, true) {
        if let Some(config) = std::env::current_exe()
            .ok()
            .and_then(|exe| manual_config(&exe))
        {
            ctx.copy_text(config);
            mcp.error = None;
            mcp.copied = Some(Instant::now());
            ctx.request_repaint_after(Duration::from_secs(2));
        } else {
            mcp.error = Some(crate::language::UiError::new(
                "The application path cannot be used in JSON.",
                "应用路径无法用于 JSON 配置。",
            ));
        }
    }
    let info = Rect::from_min_max(row.min, s.at(s.width() - 112., 262.));
    let (msg, color) = if let Some(error) = &mcp.error {
        (error.text(l), s.p.danger)
    } else if mcp.change.is_some() {
        (
            l.pick("Updating client configuration…", "正在更新客户端配置…")
                .into(),
            s.p.muted,
        )
    } else {
        (
            l.pick(
                "Connect updates user settings. Restart the client to load changes.",
                "连接或断开会更新客户端的用户配置。重启客户端后加载新配置。",
            )
            .into(),
            s.p.muted,
        )
    };
    assistant::wrapped(s, info, &msg, color);
}

fn extra(commands: &Commands<'_>) -> f32 {
    if commands.mcp.clients.is_empty() {
        return 0.;
    }
    let count = commands
        .workspace
        .panes
        .values()
        .filter_map(shareable)
        .count();
    count.saturating_sub(1) as f32 * 30.
}

pub(super) fn height(commands: &Commands<'_>) -> f32 {
    517. + extra(commands)
}

fn access(s: &mut Sheet<'_>, commands: &mut Commands<'_>, extra: f32) {
    let l = s.lang;
    let mcp = &mut commands.mcp;
    s.group_box(l.pick("Session Access", "会话权限"), 270., 414. + extra);
    if mcp.clients.is_empty() {
        s.caption(
            12.,
            316.,
            if mcp.server.is_some() {
                l.pick("Waiting for a client…", "等待客户端连接…")
            } else {
                l.pick("MCP is off", "MCP 未启用")
            },
        );
        note(
            s,
            339.,
            405.,
            l.pick(
                "Enable MCP and start your client. Choose a connection here to share individual sessions. New connections have no access.",
                "启用 MCP 并启动客户端，然后在此选择连接，逐个授权会话。新连接默认没有权限。",
            ),
        );
        return;
    }
    let links: Vec<_> = mcp
        .clients
        .values()
        .map(|c| {
            (
                c.connection.id,
                format!("{} #{}", c.connection.agent.name(), c.connection.id),
            )
        })
        .collect();
    let labels: Vec<_> = links.iter().map(|(_, name)| name.as_str()).collect();
    let current = links
        .iter()
        .position(|(id, _)| Some(*id) == mcp.selected)
        .unwrap_or(0);
    let row = s.pref(12., 302.);
    let revoke = row.with_min_x(row.right() - 91.);
    let choice = s
        .combo(row.with_max_x(revoke.left() - 6.), &labels, current)
        .unwrap_or(current);
    let client = links[choice].0;
    mcp.selected = Some(client);
    let sessions: Vec<_> = commands
        .workspace
        .panes
        .iter()
        .filter_map(|(&id, pane)| shareable(pane).map(|session| (session.serial, id)))
        .collect();
    let granted = sessions
        .iter()
        .any(|(id, _)| mcp.clients[&client].access(*id) != Access::None);
    if button(s, revoke, l.pick("Revoke All", "全部撤销"), granted) {
        for &(serial, _) in &sessions {
            mcp.grant(client, serial, Access::None)
        }
    }
    if sessions.is_empty() {
        s.caption(
            12.,
            347.,
            l.pick("No live terminal sessions", "暂无运行中的终端会话"),
        );
    }
    for (i, (serial, id)) in sessions.into_iter().enumerate() {
        let row = s.pref(12., 334. + 30. * i as f32);
        let area = row.with_min_x(row.right() - l.at(148., 119.));
        let label = row.with_max_x(area.left() - 5.);
        let title = session_title(commands.workspace, id, serial);
        clipped(
            s.ui,
            label,
            &shortened(&title, label.width()),
            12.,
            s.p.text,
        );
        let target = command_bar::destination(id, &commands.workspace.panes[&id].target, l);
        s.explain(label, &format!("{title}\n{target}"));
        let mut value = mcp.clients[&client].access(serial);
        // Scope the popup to this exact link and session, even if a row disappears.
        let mut ui = sub_ui(s.ui, area, ("mcp-access", client, serial));
        let mut picker = Sheet::new(&mut ui, s.p, area.height());
        picker.option(
            area,
            &mut value,
            &[
                (Access::None, l.pick("No access", "无权限")),
                (Access::Read, l.pick("Read only", "只读")),
                (Access::Ask, l.pick("Confirm each run", "逐次确认执行")),
            ],
        );
        mcp.grant(client, serial, value);
    }
    note(
        s,
        363. + extra,
        412. + extra,
        l.pick(
            "Match the ID from list_sessions. Access shares output and the working directory until disconnection.",
            "请核对 list_sessions 返回的连接编号。授权后可读取输出和目录，断开连接后权限失效。",
        ),
    );
}

pub(super) fn show(s: &mut Sheet<'_>, commands: &mut Commands<'_>) {
    let l = s.lang;
    agents(s, commands.mcp);
    let extra = extra(commands);
    access(s, commands, extra);
    s.group_box(
        l.pick("Recent Activity", "最近操作"),
        419. + extra,
        514. + extra,
    );
    let rect = Rect::from_min_max(s.at(12., 446. + extra), s.at(s.width() - 12., 507. + extra));
    if commands.mcp.history.is_empty() {
        note(
            s,
            448. + extra,
            506. + extra,
            l.pick(
                "No requests yet. Commands and output are not logged here.",
                "暂无请求。此处不记录命令内容和终端输出。",
            ),
        );
    } else {
        let mut ui = sub_ui(s.ui, rect, "mcp-history");
        ScrollArea::vertical().show(&mut ui, |ui| {
            for line in &commands.mcp.history {
                ui.label(egui::RichText::new(line).monospace().size(12.));
            }
        });
    }
}
