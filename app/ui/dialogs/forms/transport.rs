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
    for (y, name, option, fallback) in [
        (
            99.,
            l.pick(
                "&Sends null packet to keep session alive:",
                "发送空数据包以保持会话活动:",
            ),
            &mut o.keepalive,
            60,
        ),
        (
            151.,
            l.pick("&Maximum connection timeout:", "最大连接超时:"),
            &mut o.timeout,
            20,
        ),
    ] {
        s.caption(0., y, name);
        let mut val = option.unwrap_or(fallback);
        let field = s.row(0., y + 14., s.width());
        if s.spin(field, &mut val, 0..=65535, l.pick(" seconds", " 秒")) {
            *option = Some(val);
        }
        if s.ui.rect_contains_pointer(field) && s.ui.input(|i| i.pointer.secondary_clicked()) {
            *option = None;
            s.ui.ctx().request_repaint();
        }
        s.explain(field, if option.is_some() { reset } else { inherit });
    }
}

pub(super) fn proxy(s: &mut Sheet<'_>, jump_host: &mut Option<String>, global: bool) {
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
    if let Some(choice) = s.combo(
        s.row(0., 31., s.width()).with_max_y(s.at(0., 54.).y),
        &[
            l.pick("No proxy", "无代理"),
            l.pick("SSH jump host", "SSH 跳板机"),
        ],
        usize::from(jump_host.is_some()),
    ) {
        if choice == 0 {
            *jump_host = None;
        } else {
            jump_host.get_or_insert_default();
        }
    }
    if let Some(alias) = jump_host {
        s.caption(0., 69., l.pick("&Host:", "主机:(H)"));
        s.edit(
            s.row(0., 83., s.width()),
            alias,
            l.pick("Hostname or SSH alias", "主机名或 SSH 别名"),
            false,
        );
    }
}

pub(super) fn agent(s: &mut Sheet<'_>, form: &mut ConnectionForm, o: &mut SessionOptions) {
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
    authentication::platforms(s, &mut form.platform, 92., 524.);
    s.caption(10., 134., l.pick("Identity agent:", "身份代理:"));
    for (i, name) in [
        "$SSH_AUTH_SOC&K",
        l.pick("Environment &variable", "环境变量"),
        l.pick("&Unix domain socket", "Unix 域套接字"),
    ]
    .into_iter()
    .enumerate()
    {
        s.locked_radio(s.row(10., 148. + 30. * i as f32, 180.), name, i == 0, tip);
    }
    for (y, hint) in [(178., "$"), (208., "/tmp/ssh-XXXX/agent.YYYY")] {
        let r = s.row(191., y, s.width() - 201.);
        s.disabled_hint(r, hint, tip);
    }
}

// These names describe the reference UI only. Never pass a legacy algorithm
// list to OpenSSH or override its system policy during negotiation.
pub(super) fn order(s: &mut Sheet<'_>, page: Page, selected: &mut usize, height: f32) {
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
        "WindTerm reference order. OpenSSH uses its own policy.",
        "此处展示 WindTerm 的原始顺序。实际协商由 OpenSSH 策略决定。",
    );
    let end = (height - 9. - if page == Page::Exchange { 82. } else { 0. }).max(130.);
    let list = Rect::from_min_max(s.at(0., 31.), s.at(s.width(), end));
    s.field_background(list);
    controls::outline(s.ui, list, s.p.line);
    let body = list.with_max_y(list.bottom() - 20.).shrink(1.);
    let tree = &mut sub_ui(s.ui, body, "order-list");
    tree.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical().show(tree, |ui| {
        for (i, name) in names.iter().enumerate() {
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
        icons::order_arrow(s.ui, footer.left_center() + vec2(offset, 0.), down);
    }
    s.explain(footer, hint);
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
            s.explain(r, hint);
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

pub(super) fn x11(s: &mut Sheet<'_>) {
    let l = s.lang;
    s.caption(0., 17., l.pick("X11 display:", "X11 显示:"));
    let hint = l.pick(
        "Configured by the system SSH client.",
        "由系统 SSH 客户端配置。",
    );
    s.locked_radio(
        s.row(0., 31., s.width()),
        l.pick("&No X display", "不启用 X 显示"),
        true,
        hint,
    );
    s.radio(
        s.row(0., 61., s.width()),
        l.pick("&Internal X display", "内置 X 显示"),
        false,
        false,
    );
    s.locked_radio(
        s.row(0., 91., 160.),
        l.pick("&External X display", "外部 X 显示"),
        false,
        hint,
    );
    let field = s.row(167., 91., s.width() - 167.);
    s.disabled_hint(field, "localhost:0.0", hint);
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

pub(super) fn modem(s: &mut Sheet<'_>, tab: &mut usize) {
    let l = s.lang;
    s.caption(
        0.,
        17.,
        l.pick(
            "Specify the protocol when dragging and dropping files:",
            "拖放文件时指定协议:",
        ),
    );
    s.fixed(s.row(0., 31., s.width()), "Z Modem", true);
    for (y, name) in [
        (68., l.pick("&Upload directory:", "上传目录:")),
        (120., l.pick("&Download directory:", "下载目录:")),
    ] {
        s.caption(0., y, name);
        s.display_path(
            s.row(0., y + 14., s.width()),
            "~/Downloads",
            false,
            s.note(),
        );
    }
    s.fixed_check(
        164.,
        l.pick(
            "&Use this as the default and do not ask again",
            "设为默认值，不再询问",
        ),
        false,
        s.note(),
    );
    s.frame(219., 305.);
    if s.p.dark {
        s.ui.painter().rect_filled(
            Rect::from_min_size(s.at(1., 219.), vec2(204., 1.)),
            0.,
            s.p.raised,
        );
    }
    for (i, name) in ["X Modem", "Y Modem", "Z Modem"].into_iter().enumerate() {
        let r = s.row(
            if i == 0 { 0. } else { 1. + i as f32 * 68. },
            195.,
            if i == 1 { 67. } else { 68. },
        );
        if hit(s.ui, r, name).clicked() {
            *tab = i;
        }
        s.ui.painter().rect_filled(r, 0., s.p.inactive_tab);
        if i == *tab {
            s.ui.painter().rect_filled(
                Rect::from_min_max(r.min + vec2(1., 1.), r.max + vec2(0., 1.)),
                0.,
                s.p.raised,
            );
        }
        let at = s.at(
            i as f32 * 68. + 9.3125,
            207. + if i == *tab { 1. } else { 0. },
        );
        controls::label(
            s.ui,
            at,
            &format!("&{name}"),
            if i == *tab && s.p.dark {
                egui::Color32::WHITE
            } else {
                s.p.text
            },
        );
    }
    s.caption(10., 237., l.pick("&Upload command:", "上传命令:"));
    s.fixed(
        s.row(10., 251., s.width() - 20.),
        ["rx", "ry", "rz"][*tab],
        false,
    );
    if *tab == 0 {
        s.caption(10., 293., l.pick("Packet size:", "数据包大小:"));
        s.locked_radio(s.row(103., 281., 130.), "128 (&XModem)", true, s.note());
        s.locked_radio(
            s.row(246., 281., s.width() - 246.),
            "1024 (&XModem-1K)",
            false,
            s.note(),
        );
    }
}
