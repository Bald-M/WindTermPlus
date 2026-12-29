use super::*;

fn protocols(
    ui: &mut Ui,
    p: Palette,
    form: &mut ConnectionForm,
    mode: &SessionEdit,
    focus: &mut bool,
) {
    let editing = !matches!(mode, SessionEdit::New);
    let lang = crate::Language::current(ui.ctx());
    let height = if p.dark { 24. } else { 27. };
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let bar = r.expand2(vec2(9., 0.));
    let width = bar.width() / 5.;
    if !p.dark {
        let field = if editing {
            bar.with_min_y(bar.top() + 12.)
        } else {
            bar
        };
        ui.painter().rect_filled(field, 0., p.line);
        if editing {
            ui.painter()
                .rect_filled(bar.shrink2(vec2(12., 0.)), 0., p.line);
        }
    }
    // The title-bar shadow also falls on the one-point gaps between tabs.
    if !editing {
        title_shadow(ui, bar, if p.dark { p.raised.r() } else { p.line.r() });
    }
    for (n, label) in ["Shell", "SSH", "Telnet", "Tcp", "Serial"]
        .into_iter()
        .enumerate()
    {
        let rect = Rect::from_min_size(
            bar.min + vec2(n as f32 * width, 0.),
            vec2(width - 1., bar.height()),
        );
        let tab = [
            ProtocolTab::Shell,
            ProtocolTab::Ssh,
            ProtocolTab::Telnet,
            ProtocolTab::Tcp,
            ProtocolTab::Serial,
        ][n];
        let selected = form.tab == tab;
        let enabled = n == 1 || !matches!(mode, SessionEdit::Saved(_));
        // The last light tab grows sideways instead of downwards.
        let widened = !p.dark && selected && n == 4;
        let rect = if !p.dark {
            if widened {
                rect.with_max_x(bar.right()).with_max_y(rect.bottom() - 1.)
            } else if selected {
                rect
            } else {
                rect.with_max_y(rect.bottom() - 1.)
            }
        } else if n == 0 {
            rect.with_max_x(rect.right() + 1.)
        } else {
            rect.translate(vec2(1., 0.))
        };
        let hot = enabled && ui.rect_contains_pointer(rect);
        let fill = if selected || (hot && !p.dark) {
            p.tab()
        } else if hot {
            p.line
        } else if p.dark {
            p.inactive_tab
        } else {
            theme::hex(0xdcdcdc)
        };
        if editing && (n == 0 || n == 4) {
            let header = if n == 4 {
                rect.with_max_x(bar.right())
            } else {
                rect
            };
            panel::header(
                ui,
                header,
                fill,
                n == 0,
                n == 4,
                panel::Style::session(mode),
            );
        } else {
            ui.painter().rect_filled(rect, 0., fill);
        }
        if widened {
            let below = rect.translate(vec2(0., rect.height()));
            ui.painter()
                .rect_filled(below.with_max_y(bar.bottom()), 0., p.raised);
        } else if editing && !p.dark && n == 4 {
            // Below the rounded corner the shelf shows beside the last tab.
            let edge = rect
                .with_min_x(bar.right() - 1.)
                .with_max_x(bar.right())
                .with_min_y(bar.top() + 12.);
            ui.painter().rect_filled(edge, 0., p.line);
        }
        if !editing {
            title_shadow(ui, rect, fill.r());
        }
        let color = if selected && p.dark {
            egui::Color32::WHITE
        } else {
            p.text
        };
        let mnemonic = ["S&hell", "&SSH", "&Telnet", "T&cp", "S&erial"][n];
        let start = bar.left()
            + (n as f32 + 0.5) * width
            + if p.dark {
                0.5
            } else if widened {
                0.
            } else {
                -0.5
            }
            - label.len() as f32 * theme::UI_ADVANCE / 2.;
        controls::label(
            ui,
            egui::pos2(start, bar.center().y - if p.dark { 0. } else { 0.5 }),
            mnemonic,
            color,
        );
        if !enabled {
            ui.interact(rect, ui.id().with(label), Sense::hover())
                .on_hover_text(lang.pick(
                    "Open a new session to switch protocols.",
                    "请在新建会话中切换协议。",
                ));
        } else {
            let mut response = hit(ui, rect, label);
            if n >= 2 {
                response = response.on_hover_text(lang.pick(
                    "Read-only preview. This protocol is not available in WindTermPlus.",
                    "只读预览。WindTermPlus 暂不支持此协议。",
                ));
            }
            if response.clicked() && form.tab != tab {
                form.tab = tab;
                form.page = Page::General;
                form.fields_active = true;
                *focus = true;
            }
        }
    }
    ui.add_space(9.);
}

pub(in crate::ui::dialogs) fn connection(
    ui: &mut Ui,
    mut p: Palette,
    draft: &mut Server,
    form: &mut ConnectionForm,
    mode: &SessionEdit,
    focus: &mut bool,
    error: &str,
) {
    let lang = crate::Language::current(ui.ctx());
    if !p.dark {
        p.accent = theme::hex(0x1e90ff);
        p.muted = theme::hex(0x444444);
    }
    use Page::*;
    ui.visuals_mut().weak_text_color = Some(if p.dark {
        theme::hex(0x787878)
    } else {
        theme::hex(0x828282)
    });
    let editing = !matches!(mode, SessionEdit::New);
    let defaults = matches!(mode, SessionEdit::Defaults { .. });
    protocols(ui, p, form, mode, focus);
    let mut pages = vec![
        (General, lang.pick("Session", "会话")),
        (Terminal, lang.pick("Terminal", "终端")),
        (Bell, lang.pick("Bell", "响铃")),
        (Mode, lang.pick("Mode", "模式")),
        (Keyboard, lang.pick("Keyboard", "键盘")),
        (Security, lang.pick("Security", "安全")),
        (Logging, lang.pick("Logging", "日志")),
        (Window, lang.pick("Window", "窗口")),
        (Selection, lang.pick("Selection", "选择")),
    ];
    let protocol = match form.tab {
        ProtocolTab::Shell => "Shell",
        ProtocolTab::Ssh => "SSH",
        ProtocolTab::Telnet => "Telnet",
        ProtocolTab::Tcp => "Tcp",
        ProtocolTab::Serial => "Serial",
    };
    pages.push((Transport, protocol));
    match form.tab {
        ProtocolTab::Shell => pages.push((Connection, lang.pick("Process", "进程"))),
        ProtocolTab::Serial => pages.push((Serial, lang.pick("Protocol", "协议"))),
        _ => pages.extend([
            (Connection, lang.pick("Connection", "连接")),
            (Proxy, lang.pick("Proxy", "代理")),
        ]),
    }
    if form.remote() {
        pages.extend([
            (Authentication, lang.pick("Authentication", "验证")),
            (Agent, lang.pick("Agent", "身份代理")),
            (Ciphers, lang.pick("Ciphers", "加密算法")),
            (Exchange, lang.pick("Key Exchange", "密钥交换")),
            (Hashes, lang.pick("MAC Hashes", "MAC 哈希")),
            (Identity, lang.pick("Public Keys", "公钥")),
            (Sftp, "SFTP"),
            (X11, "X11"),
        ]);
    }
    pages.push((Modem, "X/Y/Z Modem"));
    let available = (ui.ctx().content_rect().height() - if editing { 98. } else { 126. }).max(180.);
    let tab_extra = if p.dark { 0. } else { 3. };
    let height = (if form.window.expanded {
        available
    } else {
        // The header, tabs, margins and footer occupy 103 pt in the
        // regular window. A titleless sheet keeps the same field area.
        available.min(form.window.requested.y - 103.)
    }) - tab_extra
        - if error.is_empty() { 0. } else { 44. };
    // Framed areas end on the lower edge of the tree.
    let bottom = height - 9.;
    let mut page = form.page;
    // The tree takes a third of the window inside its left margin.
    let tree = vec2(((ui.available_width() + 9.) / 3.).round(), height);
    let mut fields_active = form.fields_active;
    columns(
        ui,
        p,
        tree,
        &mut page,
        Some(&mut fields_active),
        &pages,
        |ui, page| {
            if page == Authentication {
                return authentication::authentication(ui, p, draft, form, bottom);
            }
            let body = &mut controls::Sheet::new(
                ui,
                p,
                match page {
                    Ciphers | Exchange | Hashes | Identity => bottom.max(212.),
                    Agent => bottom.max(250.),
                    Modem | Connection if page == Modem || form.local() => bottom.max(330.),
                    General => 404.,
                    Window => 362.,
                    Logging => 309.,
                    Keyboard => 261.,
                    _ => 246.,
                },
            );
            // These tabs have no transport. Show their common property sheets
            // against a throwaway default, so navigation cannot edit the SSH draft.
            let mut sample;
            let draft = if !form.remote() && !form.local() {
                if page == Serial || (page == General && !defaults) {
                    return general::preview(body, form.tab, page, focus);
                }
                if page != Modem {
                    body.ui.visuals_mut().disabled_alpha = 1.;
                    body.ui.disable();
                }
                sample = Server::default();
                &mut sample
            } else {
                draft
            };
            let local = form.local();
            let editable = local || form.remote();
            let opts = if local {
                &mut form.local_options
            } else {
                &mut draft.options.terminal
            };
            match page {
                General if defaults => general::defaults(body, form, draft, focus),
                General => general::session(body, form, draft, focus),
                Terminal => terminal::terminal(body),
                Bell => terminal::bell(body, opts),
                Mode => terminal::mode(body, opts),
                Keyboard => terminal::keyboard(body, opts),
                Security => terminal::security(body),
                Logging => {
                    body.session_fields(&mut form.visited_fields, local);
                    terminal::logging(body, opts)
                }
                Window => terminal::window(body, opts, form.scrollback, form.cursor),
                Selection => terminal::selection(body, opts),
                Connection if local => general::process(body, form, defaults, bottom.max(330.)),
                Connection => transport::connection(body, &mut draft.options),
                Proxy => {
                    let mut hosts = form.hosts.clone();
                    hosts.retain(|host| *host != draft.host);
                    transport::proxy(body, &mut draft.options.jump_host, &hosts, false);
                }
                Agent => transport::agent(body, form, &mut draft.options, bottom.max(250.)),
                Ciphers | Exchange | Hashes | Identity => {
                    let slot = match page {
                        Ciphers => 0,
                        Exchange => 1,
                        Hashes => 2,
                        _ => 3,
                    };
                    transport::order(
                        body,
                        page,
                        &mut form.selected_algorithm[slot],
                        &mut draft.options.display_order[slot],
                        height,
                    )
                }
                Sftp => transport::sftp(body, draft),
                X11 => {
                    body.session_fields(&mut form.visited_fields, local);
                    transport::x11(body, &mut draft.options)
                }
                Modem => {
                    body.session_fields(&mut form.visited_fields, local);
                    if form.page != Modem && editable && opts.modem.remember {
                        form.modem = opts.modem.protocol as usize;
                    }
                    transport::modem(
                        body,
                        &mut form.modem,
                        bottom.max(330.),
                        &mut opts.modem,
                        editable,
                    )
                }
                Transport => (),
                _ => unreachable!(),
            }
        },
    );
    form.page = page;
    form.fields_active = fields_active;
    ui.add_space(9.);
}
