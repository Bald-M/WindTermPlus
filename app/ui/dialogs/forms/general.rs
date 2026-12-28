use super::*;
use controls::Sheet;

fn field_row(s: &Sheet<'_>, y: f32, name: &str, combo: bool) -> Rect {
    aligned_row(s, y, name, combo, 93.)
}

fn aligned_row(s: &Sheet<'_>, y: f32, name: &str, combo: bool, start: f32) -> Rect {
    let label = name.replace('&', "");
    let ink = if name == "OneKey:" {
        theme::ONE_KEY_INK
    } else {
        s.p.text
    };
    if label.is_ascii() {
        controls::label(
            s.ui,
            s.at(
                start - 6. - (label.len() as f32 * theme::UI_ADVANCE).ceil(),
                y + if name == "OneKey:" {
                    11.
                } else if combo {
                    11.5
                } else {
                    12.
                },
            ),
            name,
            ink,
        );
    } else {
        text(
            s.ui,
            s.at(start - 6., y + 12.),
            Align2::RIGHT_CENTER,
            &label,
            12.,
            ink,
        );
    }
    let r = s.row(start, y, s.width() - start);
    if combo {
        r.with_max_y(r.bottom() - 1.)
    } else {
        r
    }
}

fn destination(s: &mut Sheet<'_>, draft: &mut Server, focus: &mut bool) {
    let l = s.lang;
    let r = field_row(s, 9., l.pick("&Host:", "主机:(H)"), false);
    let mut address = if draft.user.is_empty() {
        draft.host.clone()
    } else {
        format!("{}@{}", draft.user, draft.host)
    };
    if s.edit(
        r,
        &mut address,
        l.pick("[user@]hostname", "[用户@]主机地址或 SSH 别名"),
        std::mem::take(focus),
    )
    .changed()
    {
        if let Some((user, host)) = address.split_once('@').filter(|(user, _)| !user.is_empty()) {
            draft.user = user.into();
            draft.host = host.into();
        } else {
            draft.user.clear();
            draft.host = address;
        }
    }
    let r = field_row(s, 39., l.pick("&Port:", "端口:(P)"), false);
    s.field_background(r);
    let input = r.with_max_x(r.right() - 17.);
    let id = s.ui.next_auto_id();
    s.ui.skip_ahead_auto_ids(1);
    let edit = field(&mut draft.port, "22")
        .font(egui::TextStyle::Body)
        .char_limit(5);
    let area = input.shrink2(vec2(5., 0.));
    let response = line_edit::show(s.ui, area, s.p.canvas, id, 5, edit);
    response.clone().on_hover_text(l.pick(
        "Leave blank to use the SSH configuration.",
        "留空时使用 SSH 配置中的端口。",
    ));
    controls::outline(
        s.ui,
        r,
        if response.has_focus() {
            s.p.focus()
        } else {
            s.p.line
        },
    );
    s.arrows(r);
    for (i, d) in [1i32, -1].into_iter().enumerate() {
        let rect = Rect::from_min_size(r.right_top() + vec2(-17., i as f32 * 12.), vec2(16., 12.));
        if hit(s.ui, rect, if d == 1 { "+" } else { "−" }).clicked() {
            draft.port = (draft.port.parse::<i32>().unwrap_or(22) + d)
                .clamp(1, 65535)
                .to_string();
        }
    }
}

fn groups(
    s: &mut Sheet<'_>,
    r: Rect,
    group: &mut String,
    existing: &[String],
    hint: &str,
    focus: bool,
) {
    s.field_background(r);
    let input = r
        .with_max_x(r.right() - 18.)
        .shrink2(vec2(if s.p.dark { 7. } else { 5. }, 0.))
        .translate(vec2(0., 0.5));
    let id = s.ui.next_auto_id();
    s.ui.skip_ahead_auto_ids(1);
    let length = group.chars().count();
    let edit = field(group, "")
        .font(egui::TextStyle::Body)
        .hint_text(RichText::new(hint).color(s.p.line));
    let response = line_edit::show(s.ui, input, s.p.canvas, id, length, edit);
    if focus {
        response.request_focus();
    }
    controls::outline(
        s.ui,
        r,
        if response.has_focus() {
            s.p.focus()
        } else {
            s.p.line
        },
    );
    s.arrow(r);
    let open = hit(
        s.ui,
        r.with_min_x(r.right() - 18.),
        s.lang.pick("Existing groups", "已有分组"),
    );
    egui::Popup::menu(&open)
        .anchor(r)
        .width(r.width())
        .show(|ui| {
            ui.set_width((r.width() - 14.).max(30.));
            if existing.is_empty() {
                ui.label(s.lang.pick(
                    "No saved groups. Enter a group name in the field.",
                    "暂无分组，可在输入框中填写分组名称。",
                ));
            }
            ScrollArea::vertical().max_height(180.).show(ui, |ui| {
                for name in existing {
                    if ui.selectable_label(name == group, name.as_str()).clicked() {
                        group.clone_from(name);
                        ui.close();
                    }
                }
            });
        });
}

fn shell(s: &mut Sheet<'_>, form: &mut ConnectionForm) {
    let list: Vec<_> = std::iter::once(Shell::Login)
        .chain(Shell::installed())
        .collect();
    let names: Vec<_> = list
        .iter()
        .map(|v| {
            if *v == Shell::Login {
                s.lang.pick("System Default", "系统默认").into()
            } else {
                v.label()
            }
        })
        .collect();
    let labels: Vec<_> = names.iter().map(String::as_str).collect();
    let current = list.iter().position(|v| *v == form.shell).unwrap_or(0);
    let r = field_row(s, 9., s.lang.pick("&Shell:", "Shell:(S)"), true);
    if let Some(i) = s.combo(r, &labels, current) {
        form.shell = list[i];
    }
}

fn reset_mark(s: &Sheet<'_>, reset: egui::Pos2) {
    icons::draw(s.ui, reset, icons::Symbol::ResetLabel, s.p.tool_ink());
}

fn group_hint(s: &Sheet<'_>, r: Rect, hint: &str) {
    s.readout(r, "", true);
    clipped(
        s.ui,
        r.shrink2(vec2(if s.p.dark { 7. } else { 5. }, 0.))
            .translate(vec2(0., 0.5)),
        hint,
        12.,
        s.p.line,
    );
}

fn one_key(s: &mut Sheet<'_>, y: f32) {
    let key = field_row(s, y, "OneKey:", true);
    s.fixed(key, s.lang.pick("None", "无"), true);
    icons::draw(
        s.ui,
        key.right_center() + vec2(if s.p.dark { -31. } else { -27. }, 0.5),
        icons::Symbol::Settings,
        s.p.tool_ink(),
    );
}

pub(super) fn session(
    s: &mut Sheet<'_>,
    form: &mut ConnectionForm,
    draft: &mut Server,
    focus: &mut bool,
) {
    let l = s.lang;
    let local = form.local();
    if local {
        shell(s, form);
    } else {
        destination(s, draft, focus);
    }
    let y = if local { 38. } else { 69. };
    one_key(s, y);
    let r = field_row(s, y + 29., l.pick("&Label:", "标签:(L)"), false);
    let name = if local {
        &mut form.title
    } else {
        &mut draft.name
    };
    s.field_background(r);
    let edit = r.with_max_x(r.right() - 65.);
    let shell_label = form.shell.label();
    s.edit(edit, name, if local { &shell_label } else { "" }, false);
    s.ui.painter().rect_filled(
        edit.with_min_x(edit.right() - 1.).shrink2(vec2(0., 1.)),
        0.,
        s.p.canvas,
    );
    controls::outline(s.ui, r, s.p.line);
    let icon = r.right_center() - vec2(15., 0.);
    for offset in [32., 66.] {
        s.divider(r, r.right() - offset);
    }
    let reset = r.right_center() - vec2(49., 0.);
    let clear = hit(
        s.ui,
        Rect::from_center_size(reset, vec2(27., 22.)),
        l.pick("Clear label", "清空标签"),
    );
    if clear
        .on_hover_text(l.pick("Clear label", "清空标签"))
        .clicked()
    {
        name.clear();
    }
    reset_mark(s, reset);
    let marker = if local {
        &mut form.local_options.icon
    } else {
        &mut draft.options.terminal.icon
    };
    icons::session::picker(s.ui, s.p, icon, marker, local.then_some(form.shell));
    let group = field_row(s, y + 59., l.pick("&Group:", "分组:(G)"), true);
    let hint = l.pick("[nesting groups] a>b>c", "会话分组");
    if local {
        group_hint(s, group, hint);
        s.explain(
            group,
            l.pick(
                "Groups are available for saved connections.",
                "分组仅适用于保存的连接。",
            ),
        );
    } else {
        groups(
            s,
            group,
            &mut draft.group,
            &form.groups,
            hint,
            std::mem::take(&mut form.focus_group),
        );
    }
    for (dy, name, value) in [
        (88., l.pick("&Term:", "终端:(T)"), "xterm-256color"),
        (
            117.,
            l.pick("&System:", "系统:(S)"),
            if local { std::env::consts::OS } else { "linux" },
        ),
        (146., l.pick("&Charset:", "字符集:(C)"), "UTF-8"),
    ] {
        let r = field_row(s, y + dy, name, true);
        s.fixed(r, value, true);
    }
    description(s, draft, y + 175., local);
    if !local {
        let r = field_row(s, y + 273., "S&ftp:", false);
        s.switch(
            r,
            l.pick(
                "Allow SFTP transfers for this session",
                "允许此会话使用 SFTP 传输",
            ),
            &mut draft.options.sftp,
        );
        if !draft.options.sftp {
            draft.protocol = Protocol::Ssh;
        }
    }
    sysmon(s, y + if local { 273. } else { 295. }, form, draft);
}

fn sysmon(s: &mut Sheet<'_>, y: f32, form: &mut ConnectionForm, draft: &mut Server) {
    let local = form.local();
    let setting = if local {
        &mut form.local_options.sysmon
    } else {
        &mut draft.options.terminal.sysmon
    };
    let mut visible = setting.unwrap_or(local);
    let row = field_row(s, y, s.lang.pick("Sys&mon:", "会话信息:"), false);
    s.switch(
        row,
        s.lang.pick(
            "Show session information in the footer",
            "在底栏显示会话信息",
        ),
        &mut visible,
    );
    *setting = (visible != local).then_some(visible);
}

fn description(s: &mut Sheet<'_>, draft: &mut Server, y: f32, local: bool) {
    let l = s.lang;
    let desc = field_row(s, y + 2., l.pick("&Description:", "描述:(D)"), false);
    let desc = desc.translate(vec2(0., -2.));
    let desc = desc.with_max_y(desc.top() + 96.);
    s.field_background(desc);
    let mut border = s.p.line;
    if !local {
        let inner = desc.shrink(4.);
        let mut editor = crate::ui::widgets::sub_ui(s.ui, inner, "description");
        line_edit::selection_colors(&mut editor);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut editor, |ui| {
                let edit = ui.add(
                    TextEdit::multiline(&mut draft.description)
                        .desired_width(ui.available_width())
                        .min_size(egui::vec2(0., inner.height()))
                        .frame(false)
                        .char_limit(1024),
                );
                if edit.has_focus() {
                    border = s.p.focus();
                }
            });
    } else {
        s.explain(desc, s.note());
    }
    controls::outline(s.ui, desc, border);
}

pub(super) fn defaults(
    s: &mut Sheet<'_>,
    form: &mut ConnectionForm,
    draft: &mut Server,
    focus: &mut bool,
) {
    let l = s.lang;
    let r = field_row(s, 9., l.pick("&Term:", "终端:(T)"), true);
    // Keep the fixed terminal type selectable for copying. A read-only
    // TextBuffer also lets keyboard focus follow a switch to Shell.
    s.field_background(r);
    let inset = if s.p.dark { 5. } else { 3. };
    let input = r.shrink2(vec2(inset, 0.)).with_max_x(r.right() - 17.);
    let mut term = crate::session::TERM;
    let id = s.ui.next_auto_id();
    s.ui.skip_ahead_auto_ids(1);
    let length = term.len();
    let edit = TextEdit::singleline(&mut term).text_color(s.p.text);
    let response = line_edit::show(s.ui, input, s.p.canvas, id, length, edit);
    if std::mem::take(focus) && form.local() {
        response.request_focus();
    }
    controls::outline(
        s.ui,
        r,
        if response.has_focus() {
            s.p.focus()
        } else {
            s.p.line
        },
    );
    response.on_hover_text(l.pick(
        "WindTermPlus sets TERM to xterm-256color.",
        "WindTermPlus 使用 xterm-256color。",
    ));
    s.arrow(r);
    let r = field_row(s, 38., l.pick("&Charset:", "字符集:(C)"), true);
    s.fixed(r, "UTF-8", true);
    description(s, draft, 67., form.local());
    sysmon(s, 165., form, draft);
}

pub(super) fn process(s: &mut Sheet<'_>, form: &mut ConnectionForm, defaults: bool) {
    let l = s.lang;
    s.caption(0., 17., l.pick("&Arguments:", "参数:"));
    s.fixed(
        s.row(0., 31., s.width()),
        if defaults { "" } else { "-l" },
        false,
    );
    s.caption(0., 69., l.pick("&Working directory:", "工作目录:"));
    s.path_with_hint(
        s.row(0., 83., s.width()),
        &mut form.directory,
        true,
        if defaults { "" } else { "${HomeDir}" },
        None,
    );
    s.caption(
        0.,
        121.,
        l.pick("&Execute command after start:", "启动后执行命令:"),
    );
    s.fixed(s.row(0., 135., s.width() - 112.), "", false);
    s.fixed(
        s.row(s.width() - 106., 135., 106.),
        l.pick("Delay: 1s", "延迟: 1秒"),
        false,
    );
    s.arrows(s.row(s.width() - 106., 135., 106.));
    s.caption(
        0.,
        173.,
        l.pick("&Locale environment variables:", "区域环境变量:"),
    );
    s.fixed(
        s.row(0., 187., s.width()),
        l.pick("Automatic", "自动"),
        true,
    );
    s.caption(0., 224., l.pick("&Environment variables:", "环境变量:"));
    // The light form starts three points lower. Keep the table footer
    // aligned with the bottom of the navigation tree in either theme.
    let bottom = if s.p.dark { 524. } else { 521. };
    let env = Rect::from_min_max(s.at(0., 238.), s.at(s.width(), bottom));
    controls::property_table(
        s,
        env,
        [l.pick("Variable", "变量"), l.pick("Value", "值")],
        false,
    );
    s.explain(
        env,
        l.pick("Inherited from the local shell.", "继承本地 Shell 环境。"),
    );
}

pub(super) fn preview(s: &mut Sheet<'_>, tab: ProtocolTab, page: Page) {
    let l = s.lang;
    let note = l.pick(
        "Preview only. This protocol is unavailable.",
        "仅供预览，当前协议不可用。",
    );
    if page == Page::General {
        let y = if tab == ProtocolTab::Serial {
            let serial = field_row(s, 9., l.pick("&Serial:", "串口:"), true);
            s.fixed(serial, "cu.debug-console", true);
            38.
        } else {
            let host = field_row(s, 9., l.pick("&Host:", "主机:(H)"), false);
            s.fixed(host, "", false);
            let port = field_row(s, 39., l.pick("&Port:", "端口:(P)"), false);
            s.fixed(
                port,
                if tab == ProtocolTab::Telnet {
                    "23"
                } else {
                    "42"
                },
                false,
            );
            s.arrows(port);
            69.
        };
        one_key(s, y);
        let label = field_row(s, y + 29., l.pick("&Label:", "标签:(L)"), false);
        s.fixed(label, "", false);
        for offset in [32., 66.] {
            s.divider(label, label.right() - offset);
        }
        reset_mark(s, label.right_center() - vec2(49., 0.));
        icons::session::paint(
            s.ui,
            label.right_center() - vec2(15., 0.),
            crate::SessionIcon::DEFAULT,
        );
        let group = field_row(s, y + 59., l.pick("&Group:", "分组:(G)"), true);
        group_hint(s, group, l.pick("[nesting groups] a>b>c", "会话分组"));
        s.explain(group, note);
        let mut y = y + 88.;
        let binary = tab != ProtocolTab::Telnet;
        if binary {
            let data = field_row(s, y, l.pick("&Data:", "数据:"), true);
            s.fixed(data, "binary", true);
            y += 29.;
        }
        for (name, value) in [
            (l.pick("&Term:", "终端:(T)"), "xterm-256color"),
            (l.pick("&System:", "系统:(S)"), "linux"),
            (l.pick("&Charset:", "字符集:(C)"), "UTF-8"),
        ] {
            let r = field_row(s, y, name, true);
            if binary {
                s.inactive_field(r, value, true, note);
            } else {
                s.fixed(r, value, true);
            }
            y += 29.;
        }
        let r = field_row(s, y + 2., l.pick("&Description:", "描述:(D)"), false)
            .translate(vec2(0., -2.));
        s.fixed(r.with_max_y(r.top() + 96.), "", false);
    } else if page == Page::Serial {
        for (i, (name, value)) in [
            (l.pick("&Baud Rate:", "波特率:"), "9600"),
            (l.pick("&Data Bits:", "数据位:"), "8"),
            (l.pick("&Parity:", "校验位:"), l.pick("None", "无")),
            (l.pick("&Stop Bits:", "停止位:"), "1"),
            (l.pick("&Flow Control:", "流量控制:"), l.pick("None", "无")),
        ]
        .into_iter()
        .enumerate()
        {
            let r = aligned_row(s, 9. + i as f32 * 29., name, true, 100.);
            s.fixed(r, value, true);
        }
    } else {
        s.caption(0., 17., note);
    }
}
