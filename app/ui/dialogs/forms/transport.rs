use super::*;
use crate::SessionOptions;
use controls::Sheet;

pub(super) fn connection(s: &mut Sheet<'_>, o: &mut SessionOptions) {
    let l = s.lang;
    s.caption(0., 17., l.pick("TCP connection options:", "TCP 连接选项:"));
    s.fixed_check(
        31.,
        l.pick(
            "&Disable Nagle's algorithm (TCP_NODELAY option)",
            "禁用 Nagle 算法 (TCP_NODELAY 选项)",
        ),
        true,
        l.pick(
            "Managed by the system SSH client.",
            "由系统 SSH 客户端管理。",
        ),
    );
    let inherit = l.pick(
        "Inherited from OpenSSH. The displayed value is a placeholder until you change it.",
        "当前沿用 OpenSSH 配置。修改前，显示的值仅作示例。",
    );
    let reset = l.pick(
        "This session overrides OpenSSH. Right-click to restore the system setting.",
        "此会话使用自定义值。右键单击可恢复继承 OpenSSH 配置。",
    );
    let mut keep = o.tcp_keepalive.unwrap_or(false);
    let check = s.check_at(
        s.row(0., 61., s.width()),
        l.pick(
            "&Enable TCP keepalives (SO_KEEPALIVE option)",
            "启用 TCP 保活 (SO_KEEPALIVE 选项)",
        ),
        &mut keep,
    );
    if check.secondary_clicked() {
        o.tcp_keepalive = None;
    } else if keep != o.tcp_keepalive.unwrap_or(false) {
        o.tcp_keepalive = Some(keep);
    }
    check.on_hover_text(if o.tcp_keepalive.is_some() {
        reset
    } else {
        inherit
    });
    for (y, name, option, fallback, zero) in [
        (
            99.,
            l.pick(
                "&Sends null packet to keep session alive:",
                "发送空数据包以保持会话活动:",
            ),
            &mut o.keepalive,
            60,
            l.pick("off", "关闭"),
        ),
        (
            151.,
            l.pick("&Maximum connection timeout:", "最大连接超时:"),
            &mut o.timeout,
            20,
            l.pick("Automatic", "自动"),
        ),
    ] {
        s.caption(0., y, name);
        let mut val = option.unwrap_or(fallback);
        let field = s.row(0., y + 14., s.width());
        let unit = l.pick(" seconds", " 秒");
        if s.spin_or(field, &mut val, 0..=65535, unit, zero) {
            *option = Some(val);
        }
        if s.ui.rect_contains_pointer(field) && s.ui.input(|i| i.pointer.secondary_clicked()) {
            *option = None;
            s.ui.ctx().request_repaint();
        }
        s.explain(field, if option.is_some() { reset } else { inherit });
    }
}

pub(super) fn proxy(
    s: &mut Sheet<'_>,
    jump_host: &mut Option<String>,
    hosts: &[String],
    global: bool,
) {
    let l = s.lang;
    s.caption(
        0.,
        17.,
        if global {
            l.pick("Proxy Type", "代理类型")
        } else {
            l.pick("Proxy Type:", "代理类型:")
        },
    );
    // Only the choices that OpenSSH handles on its own can be selected.
    let types = [
        l.pick("No proxy", "无代理"),
        l.pick("Global proxy", "全局代理"),
        l.pick("System proxy", "系统代理"),
        l.pick("Http proxy", "HTTP 代理"),
        l.pick("Socks v5 proxy", "SOCKS v5 代理"),
        l.pick("Proxy command", "代理命令"),
        l.pick("Jump servers", "跳板机"),
    ];
    let jump = types.len() - 1;
    if let Some(choice) = s.combo_with(
        s.row(0., 31., s.width()).with_max_y(s.at(0., 54.).y),
        &types,
        if jump_host.is_some() { jump } else { 0 },
        |i| i == 0 || i == jump,
    ) {
        if choice == 0 {
            *jump_host = None;
        } else {
            jump_host.get_or_insert_default();
        }
    }
    let Some(alias) = jump_host else { return };
    for i in 0..4 {
        let y = 60. + 29. * i as f32;
        let name = l.pick("Jump Server &", "跳板机 &");
        s.caption(0., y + 11.5, &format!("{name}{}:", i + 1));
        let r = s.row(107., y, s.width() - 107.);
        let r = r.with_max_y(r.bottom() - 1.);
        if i == 0 {
            general::editable_combo(
                s,
                r,
                alias,
                hosts,
                "",
                [
                    l.pick("Saved hosts", "已保存的主机"),
                    l.pick(
                        "No saved hosts. Enter a hostname or SSH alias in the field.",
                        "暂无已保存的主机，可在输入框中填写主机名或 SSH 别名。",
                    ),
                ],
                false,
            )
            .on_hover_text(l.pick("Hostname or SSH alias", "主机名或 SSH 别名"));
        } else {
            s.readout(r, "", true);
            s.explain(
                r,
                l.pick(
                    "Read-only. A session connects through one jump server.",
                    "只读。每个会话只支持一台跳板机。",
                ),
            );
        }
    }
}

pub(super) fn agent(
    s: &mut Sheet<'_>,
    form: &mut ConnectionForm,
    o: &mut SessionOptions,
    bottom: f32,
) {
    let l = s.lang;
    s.caption(
        0.,
        17.,
        l.pick("Identity agent for authentication:", "用于认证的身份代理:"),
    );
    s.check(
        31.,
        l.pick("Allow agent &authentication", "允许代理认证"),
        &mut o.agent,
    );
    let tip = l.pick(
        "Configured by the system SSH client.",
        "由系统 SSH 客户端配置。",
    );
    s.fixed_check(
        61.,
        l.pick("Allow agent &forwarding", "允许代理转发"),
        false,
        tip,
    );
    let extra = if s.p.dark { 0. } else { 3. };
    authentication::platforms(s, &mut form.platform, 92., bottom);
    s.caption(10., 134. + extra, l.pick("Identity agent:", "身份代理:"));
    if form.platform == crate::connection::Platform::Windows {
        for (i, name) in ["&pageant", "&ssh-agent"].into_iter().enumerate() {
            let r = s.row(10., 148. + extra + 30. * i as f32, s.width() - 20.);
            s.locked_radio(r, name, i == 0, tip);
        }
        return;
    }
    for (i, name) in [
        "$SSH_AUTH_SOC&K",
        l.pick("Environment &variable", "环境变量"),
        l.pick("&Unix domain socket", "Unix 域套接字"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = s.row(10., 148. + extra + 30. * i as f32, 180.);
        s.locked_radio(r, name, i == 0, tip);
    }
    for (y, hint) in [(178., "$"), (208., "/tmp/ssh-XXXX/agent.YYYY")] {
        let r = s.row(191., y + extra, s.width() - 201.);
        s.disabled_hint(r, hint, tip);
    }
}

// These names describe the reference UI only. Never pass a legacy algorithm
// list to OpenSSH or override its system policy during negotiation.
pub(super) fn order(
    s: &mut Sheet<'_>,
    page: Page,
    selected: &mut usize,
    saved: &mut Vec<String>,
    height: f32,
) {
    let l = s.lang;
    let (name, names): (&str, &[&str]) = match page {
        Page::Ciphers => (
            l.pick("&Ciphers order:", "加密算法顺序:"),
            &[
                "aes256-gcm@openssh.com",
                "aes128-gcm@openssh.com",
                "chacha20-poly1305@openssh.com",
                "aes256-ctr",
                "aes192-ctr",
                "aes128-ctr",
                "aes256-cbc",
                "aes192-cbc",
                "aes128-cbc",
                "blowfish-cbc",
                "3des-cbc",
            ],
        ),
        Page::Exchange => (
            l.pick("&Key exchange order:", "密钥交换顺序:"),
            &[
                "curve25519-sha256",
                "curve25519-sha256@libssh.org",
                "ecdh-sha2-nistp256",
                "ecdh-sha2-nistp384",
                "ecdh-sha2-nistp521",
                "diffie-hellman-group18-sha512",
                "diffie-hellman-group16-sha512",
                "diffie-hellman-group-exchange-sha1",
                "diffie-hellman-group-exchange-sha256",
                "diffie-hellman-group1-sha1",
                "diffie-hellman-group14-sha1",
                "diffie-hellman-group14-sha256",
            ],
        ),
        Page::Hashes => (
            l.pick("&MAC hashes order:", "MAC 哈希顺序:"),
            &[
                "hmac-sha2-256-etm@openssh.com",
                "hmac-sha2-512-etm@openssh.com",
                "hmac-sha1-etm@openssh.com",
                "hmac-sha1-96-etm@openssh.com",
                "hmac-md5-etm@openssh.com",
                "hmac-md5-96-etm@openssh.com",
                "hmac-sha2-256",
                "hmac-sha2-512",
                "hmac-sha1",
                "hmac-sha1-96",
                "hmac-md5",
                "hmac-md5-96",
                "aead-poly1305",
                "aead-gcm",
            ],
        ),
        _ => (
            l.pick("&Public keys order:", "公钥顺序:"),
            &[
                "ssh-ed25519-cert-v01@openssh.com",
                "ecdsa-sha2-nistp521-cert-v01@openssh.com",
                "ecdsa-sha2-nistp384-cert-v01@openssh.com",
                "ecdsa-sha2-nistp256-cert-v01@openssh.com",
                "rsa-sha2-512-cert-v01@openssh.com",
                "rsa-sha2-256-cert-v01@openssh.com",
                "ssh-rsa-cert-v01@openssh.com",
                "ssh-dss-cert-v01@openssh.com",
                "ssh-ed25519",
                "ecdsa-sha2-nistp521",
                "ecdsa-sha2-nistp384",
                "ecdsa-sha2-nistp256",
                "rsa-sha2-512",
                "rsa-sha2-256",
                "ssh-rsa",
                "ssh-dss",
            ],
        ),
    };
    s.caption(0., 17., name);
    let hint = l.pick(
        "The arrows change the display order. Right-click an arrow to reset. OpenSSH controls negotiation.",
        "箭头调整此列表的显示顺序，右键点击箭头恢复默认顺序。实际协商由 OpenSSH 决定。",
    );
    // Rows are identified by name so a saved order survives additions to
    // the list. Never display duplicates or arbitrary text from a profile.
    let mut rows = names.to_vec();
    if !saved.is_empty() {
        rows.sort_by_key(|name| {
            saved
                .iter()
                .position(|entry| entry == name)
                .unwrap_or(usize::MAX)
        });
    }
    let end = (height - 9. - if page == Page::Exchange { 82. } else { 0. }).max(130.);
    let list = Rect::from_min_max(s.at(0., 31.), s.at(s.width(), end));
    s.field_background(list);
    controls::outline(s.ui, list, s.p.line);
    let body = list.with_max_y(list.bottom() - 20.).shrink(1.);
    let tree = &mut sub_ui(s.ui, body, "order-list");
    tree.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical().show(tree, |ui| {
        for (i, name) in rows.iter().enumerate() {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::click());
            if response.clicked() {
                *selected = i;
                response.request_focus();
            }
            let chosen = *selected == i;
            let focused = chosen && response.has_focus();
            if chosen || response.hovered() {
                let fill = if focused {
                    s.p.focused_selection()
                } else {
                    s.p.selected
                };
                ui.painter().rect_filled(row, 0., fill);
            }
            let cell = row.shrink2(vec2(5., 0.));
            let ink = if chosen { s.p.tree_ink() } else { s.p.text };
            if !s.p.dark && (focused || (!chosen && response.hovered())) {
                highlighted_label(ui, cell, name, ink);
            } else {
                clipped(ui, cell, name, 12., ink);
            }
            response.on_hover_text(hint);
        }
    });
    let footer = list.with_min_y(list.bottom() - 21.);
    controls::outline(s.ui, footer, s.p.line);
    for (offset, down) in [(10.5, false), (29.5, true)] {
        let center = footer.left_center() + vec2(offset, 0.);
        icons::order_arrow(s.ui, center, down);
        let label = if down {
            l.pick("Move down", "下移")
        } else {
            l.pick("Move up", "上移")
        };
        let button = hit(s.ui, Rect::from_center_size(center, vec2(19., 20.)), label);
        if button.secondary_clicked() {
            saved.clear();
            *selected = 0;
        } else if button.clicked() {
            let next = if down {
                (*selected + 1).min(rows.len() - 1)
            } else {
                selected.saturating_sub(1)
            };
            rows.swap(*selected, next);
            *selected = next;
            saved.clear();
            if rows != names {
                saved.extend(rows.iter().map(|name| (*name).to_owned()));
            }
        }
        button.on_hover_text(hint);
    }
    if page == Page::Exchange {
        s.caption(0., end + 14., l.pick("Key re-exchange:", "重新交换密钥:"));
        for (i, (name, val)) in [
            (
                l.pick(
                    "Max &time before rekey (Minutes):",
                    "重新交换密钥的最长间隔（分钟）:",
                ),
                "60",
            ),
            (
                l.pick(
                    "Max &data before rekey (MBytes):",
                    "重新交换密钥的最大数据量（MB）:",
                ),
                "1000",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = end + 28. + i as f32 * 30.;
            s.caption(0., y + 12., name);
            let r = s.row(237., y, s.width() - 237.);
            s.readout(r, val, false);
            s.arrows(r);
            s.explain(
                r,
                l.pick(
                    "Rekey limits are managed by OpenSSH.",
                    "密钥更新限制由 OpenSSH 管理。",
                ),
            );
        }
    }
}

pub(super) fn sftp(s: &mut Sheet<'_>, draft: &mut Server) {
    let l = s.lang;
    s.fixed_check(
        9.,
        l.pick(
            "Automatically fix invalid path &characters",
            "自动修正无效路径字符",
        ),
        false,
        s.note(),
    );
    s.check_at(
        s.row(0., 39., s.width()),
        l.pick(
            "Preserve original &file modification time",
            "保留文件原始修改时间",
        ),
        &mut draft.options.preserve_times,
    )
    .on_hover_text(l.pick(
        "OpenSSH sftp -p preserves modification time, access time and file permissions.",
        "OpenSSH 的 sftp -p 会同时保留修改时间、访问时间和文件权限。",
    ));
    s.fixed_check(
        69.,
        l.pick(
            "Preserve original &folder modification time",
            "保留文件夹原始修改时间",
        ),
        false,
        s.note(),
    );
    for (y, name, value) in [
        (
            99.,
            l.pick("Default &file creation permissions:", "默认文件创建权限:"),
            "644",
        ),
        (
            129.,
            l.pick(
                "Default &folder creation permissions:",
                "默认文件夹创建权限:",
            ),
            "755",
        ),
    ] {
        s.caption(0., y + 12., name);
        s.fixed(s.row(265., y, s.width() - 265.), value, false);
    }
    let mut only = draft.protocol == Protocol::Sftp;
    s.check(
        166.,
        l.pick("Open SFTP only", "仅打开 SFTP 会话"),
        &mut only,
    );
    draft.protocol = if only {
        draft.options.sftp = true;
        Protocol::Sftp
    } else {
        Protocol::Ssh
    };
}

pub(super) fn x11(s: &mut Sheet<'_>, options: &mut SessionOptions) {
    let l = s.lang;
    s.caption(0., 17., l.pick("X11 display:", "X11 显示:"));
    let hint = l.pick(
        "Configured by the system SSH client.",
        "由系统 SSH 客户端配置。",
    );
    let off = s.row(0., 31., s.width());
    if s.radio(
        off,
        l.pick("&No X display", "不启用 X 显示"),
        options.forward_x11 != Some(true),
        true,
    ) {
        options.forward_x11 = Some(false);
    }
    s.radio(
        s.row(0., 61., s.width()),
        l.pick("&Internal X display", "内置 X 显示"),
        false,
        false,
    );
    let external = s.row(0., 91., 160.);
    if s.radio(
        external,
        l.pick("&External X display", "外部 X 显示"),
        options.forward_x11 == Some(true),
        true,
    ) {
        options.forward_x11 = Some(true);
    }
    if (s.ui.rect_contains_pointer(off) || s.ui.rect_contains_pointer(external))
        && s.ui.input(|i| i.pointer.secondary_clicked())
    {
        options.forward_x11 = None;
    }
    let state = match options.forward_x11 {
        None => l.pick(
            "Inherited from the system SSH configuration. Click No X display to disable forwarding for this session.",
            "当前继承系统 SSH 设置。点击“不启用 X 显示”可为此会话明确关闭转发。",
        ),
        Some(false) => l.pick(
            "X11 forwarding is off for this session. Right-click to restore the system SSH configuration.",
            "此会话已关闭 X11 转发。右键恢复继承系统 SSH 设置。",
        ),
        Some(true) => l.pick(
            "This session requests untrusted X11 forwarding. Right-click to restore the system SSH configuration.",
            "此会话请求非受信任的 X11 转发。右键恢复继承系统 SSH 设置。",
        ),
    };
    if options.forward_x11 == Some(false) {
        s.caption(180., 43., l.pick("Session override", "此会话已明确关闭"));
    }
    for row in [off, external] {
        s.explain(row, state);
    }
    let field = s.row(167., 91., s.width() - 167.);
    if options.forward_x11 == Some(true) {
        s.edit(field, &mut options.x11_display, "localhost:0.0", false)
            .on_hover_text(l.pick(
                "Leave empty to inherit DISPLAY from the local system.",
                "留空时继承本机 DISPLAY 环境变量。",
            ));
    } else {
        s.disabled_hint(field, "localhost:0.0", state);
    }
    s.caption(
        0.,
        129.,
        l.pick("X11 authentication protocol:", "X11 认证协议:"),
    );
    s.locked_radio(
        s.row(0., 143., s.width()),
        "&MIT-MAGIC-COOKIE-1",
        true,
        hint,
    );
    s.locked_radio(
        s.row(0., 173., s.width()),
        "&XDM-AUTHORIZATION-1",
        false,
        hint,
    );
}

pub(super) fn modem(
    s: &mut Sheet<'_>,
    tab: &mut usize,
    bottom: f32,
    options: &mut crate::ModemOptions,
    editable: bool,
) {
    use crate::ModemProtocol;
    let l = s.lang;
    s.caption(
        0.,
        17.,
        l.pick(
            "Specify the protocol when dragging and dropping files:",
            "拖放文件时指定协议:",
        ),
    );
    let note = l.pick(
        "These are saved transfer presets. File transfers in this version use SFTP.",
        "可保存这些传输预设。当前版本的文件传输使用 SFTP。",
    );
    let protocols = [ModemProtocol::X, ModemProtocol::Y, ModemProtocol::Z];
    let labels = ["X Modem", "Y Modem", "Z Modem"];
    let dropdown = s.row(0., 31., s.width());
    if editable {
        if let Some(i) = s.combo(dropdown, &labels, options.protocol as usize) {
            options.protocol = protocols[i];
            *tab = i;
        }
        s.explain(dropdown, note);
    } else {
        s.fixed_combo(dropdown, &labels, 2);
    }
    let downloads = crate::connection::home().join("Downloads");
    let hint = downloads.to_string_lossy();
    for (y, name, dir) in [
        (
            68.,
            l.pick("&Upload directory:", "上传目录:"),
            &mut options.upload_directory,
        ),
        (
            120.,
            l.pick("&Download directory:", "下载目录:"),
            &mut options.download_directory,
        ),
    ] {
        s.caption(0., y, name);
        let r = s.row(0., y + 14., s.width());
        if editable {
            s.path_with_hint(r, dir, true, &hint, None)
                .on_hover_text(note);
        } else {
            s.display_path(r, &hint, false, note);
        }
    }
    let remember = l.pick(
        "&Use this as the default and do not ask again",
        "设为默认值，不再询问",
    );
    if editable {
        s.check_at(s.row(0., 164., s.width()), remember, &mut options.remember)
            .on_hover_text(note);
    } else {
        s.fixed_check(164., remember, false, note);
    }
    let extra = if s.p.dark { 0. } else { 3. };
    let tabs = [
        ("&X Modem", 0., 9.35),
        ("&Y Modem", 69., 8.35),
        ("&Z Modem", 137., 8.35),
    ];
    authentication::tab_panel(s, tabs, 205., tab, 195., bottom);
    s.caption(10., 237. + extra, l.pick("&Upload command:", "上传命令:"));
    let command = s.row(10., 251. + extra, s.width() - 20.);
    if editable {
        let id = s.ui.make_persistent_id(("modem-command", *tab));
        s.edit_with_id(command, &mut options.commands[*tab], "", false, Some(id))
            .on_hover_text(note);
    } else {
        s.fixed(command, &options.commands[*tab], false);
    }
    let sizes = match *tab {
        0 => ["128 (&XModem)", "1024 (&XModem-1K)"],
        1 => ["128 (&YModem)", "1024 (&YModem-1K)"],
        _ => return,
    };
    s.caption(10., 293. + extra, l.pick("Packet size:", "数据包大小:"));
    // Both share the row evenly once the longer one fits.
    let second = ((s.width() - 119.) / 2.).max(147.);
    let x = s.width() - 10. - second;
    for (i, (x, width)) in [(103., x - 109.), (x, second)].into_iter().enumerate() {
        let r = s.row(x, 281. + extra, width);
        if editable {
            if s.radio(r, sizes[i], options.use_1k[*tab] == (i == 1), true) {
                options.use_1k[*tab] = i == 1;
            }
            s.explain(r, note);
        } else {
            s.locked_radio(r, sizes[i], i == *tab, note);
        }
    }
}
