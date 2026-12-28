use super::*;
use controls::Sheet;

const TERMS: [&str; 9] = [
    "vt100",
    "vt102",
    "vt220",
    "vt340",
    "vt420",
    "vt52",
    "vt520",
    crate::session::TERM,
    "xterm",
];
const TERM: usize = 7;
const SYSTEMS: [&str; 7] = [
    "cmd",
    "dumb",
    "linux",
    "macos",
    "none",
    "powershell",
    "routeros",
];
const LINUX: usize = 2;
const CHARSETS: [&str; 45] = [
    "Big5",
    "EUC-JP",
    "EUC-KR",
    "GB18030",
    "GB2312",
    "GBK",
    "hp-roman8",
    "IBM850",
    "IBM866",
    "IBM874",
    "ISO-8859-1",
    "ISO-8859-10",
    "ISO-8859-13",
    "ISO-8859-14",
    "ISO-8859-15",
    "ISO-8859-16",
    "ISO-8859-2",
    "ISO-8859-3",
    "ISO-8859-4",
    "ISO-8859-5",
    "ISO-8859-6",
    "ISO-8859-7",
    "ISO-8859-8",
    "ISO-8859-9",
    "KOI8-R",
    "KOI8-U",
    "macintosh",
    "Shift_JIS",
    "TIS-620",
    "TSCII",
    "UTF-16BE",
    "UTF-16LE",
    "UTF-32BE",
    "UTF-32LE",
    "UTF-8",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "windows-1258",
    "WINSAMI2",
];
const UTF_8: usize = 34;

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

/// `help` names the list button and explains an empty list.
pub(super) fn editable_combo(
    s: &mut Sheet<'_>,
    r: Rect,
    value: &mut String,
    existing: &[String],
    hint: &str,
    help: [&str; 2],
    focus: bool,
) -> egui::Response {
    s.field_background(r);
    let input = r
        .with_max_x(r.right() - 18.)
        .shrink2(vec2(if s.p.dark { 7. } else { 5. }, 0.))
        .translate(vec2(0., 0.5));
    let id = s.ui.next_auto_id();
    s.ui.skip_ahead_auto_ids(1);
    let length = value.chars().count();
    let edit = field(value, "")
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
    let open = hit(s.ui, r.with_min_x(r.right() - 18.), help[0]);
    egui::Popup::menu(&open)
        .anchor(r)
        .width(r.width())
        .show(|ui| {
            ui.set_width((r.width() - 14.).max(30.));
            if existing.is_empty() {
                ui.label(help[1]);
            }
            ScrollArea::vertical().max_height(180.).show(ui, |ui| {
                for name in existing {
                    if ui.selectable_label(name == value, name.as_str()).clicked() {
                        value.clone_from(name);
                        ui.close();
                    }
                }
            });
        });
    response
}

fn shell(s: &mut Sheet<'_>, form: &mut ConnectionForm, focus: &mut bool) {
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
    s.focus_combo = std::mem::take(focus);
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
    s.fixed_combo(key, &[s.lang.pick("None", "无")], 0);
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
        shell(s, form, focus);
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
    // An unnamed local session takes the name of its shell. Show that name
    // like a value; typing a label replaces it.
    let shell_label = form.shell.label();
    s.edit_or(edit, name, if local { &shell_label } else { "" });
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
        Rect::from_center_size(reset, vec2(28., 22.)),
        l.pick("Clear label", "清空标签"),
    );
    if clear.hovered() {
        crate::ui::widgets::raise_side_button(s.ui, s.p, clear.rect);
    }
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
        editable_combo(
            s,
            group,
            &mut draft.group,
            &form.groups,
            hint,
            [
                l.pick("Existing groups", "已有分组"),
                l.pick(
                    "No saved groups. Enter a group name in the field.",
                    "暂无分组，可在输入框中填写分组名称。",
                ),
            ],
            std::mem::take(&mut form.focus_group),
        );
    }
    let system = match std::env::consts::OS {
        "macos" if local => 3,
        "windows" if local => 0,
        _ => LINUX,
    };
    for (dy, name, values, value) in [
        (88., l.pick("&Term:", "终端:(T)"), &TERMS[..], TERM),
        (117., l.pick("&System:", "系统:(S)"), &SYSTEMS, system),
        (146., l.pick("&Charset:", "字符集:(C)"), &CHARSETS, UTF_8),
    ] {
        let r = field_row(s, y + dy, name, true);
        s.fixed_combo(r, values, value);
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
    s.focus_combo = std::mem::take(focus);
    s.fixed_combo(r, &TERMS, TERM);
    let r = field_row(s, 38., l.pick("&Charset:", "字符集:(C)"), true);
    s.fixed_combo(r, &CHARSETS, UTF_8);
    let ours = form.local() || form.remote();
    description(s, draft, 67., !form.remote());
    if ours {
        sysmon(s, 165., form, draft);
    }
}

pub(super) fn process(s: &mut Sheet<'_>, form: &mut ConnectionForm, defaults: bool, bottom: f32) {
    let l = s.lang;
    s.caption(0., 17., l.pick("&Arguments:", "参数:"));
    s.fixed(
        s.row(0., 31., s.width()),
        &if defaults {
            String::new()
        } else {
            form.shell.args().join(" ")
        },
        false,
    );
    s.caption(0., 69., l.pick("&Working directory:", "工作目录:"));
    let hint = if defaults { "" } else { "${HomeDir}" };
    let field = s
        .edit_or(s.row(0., 83., s.width()), &mut form.directory, hint)
        .on_hover_text(l.pick(
            "Leave blank to start in the home directory. Right-click to choose a folder.",
            "留空时从主目录启动。右键点击可选择文件夹。",
        ));
    let browse = || vec![popup::item(l.pick("Browse...", "浏览…"), "", ()).into()];
    if popup::show(egui::Popup::context_menu(&field), s.p, browse).is_some()
        && let Some(path) = rfd::FileDialog::new().pick_folder()
    {
        form.directory = path.to_string_lossy().into_owned();
    }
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
    let automatic = format!(
        "{} ({})",
        l.pick("Automatic", "自动"),
        crate::session::locale()
    );
    s.fixed_combo(
        s.row(0., 187., s.width()),
        &[&automatic, l.pick("Ignore", "忽略")],
        0,
    );
    s.caption(0., 224., l.pick("&Environment variables:", "环境变量:"));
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

pub(super) fn preview(s: &mut Sheet<'_>, tab: ProtocolTab, page: Page, focus: &mut bool) {
    let l = s.lang;
    let note = l.pick(
        "Preview only. This protocol is unavailable.",
        "仅供预览，当前协议不可用。",
    );
    if page == Page::General {
        let y = if tab == ProtocolTab::Serial {
            let serial = field_row(s, 9., l.pick("&Serial:", "串口:"), true);
            s.focus_combo = std::mem::take(focus);
            s.fixed_combo(serial, &["cu.debug-console"], 0);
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
            s.fixed_combo(data, &["text", "binary"], 1);
            y += 29.;
        }
        for (name, values, value) in [
            (l.pick("&Term:", "终端:(T)"), &TERMS[..], TERM),
            (l.pick("&System:", "系统:(S)"), &SYSTEMS, LINUX),
            (l.pick("&Charset:", "字符集:(C)"), &CHARSETS, UTF_8),
        ] {
            let r = field_row(s, y, name, true);
            if binary {
                s.disabled_combo(r, values[value], note);
            } else {
                s.fixed_combo(r, values, value);
            }
            y += 29.;
        }
        let r = field_row(s, y + 2., l.pick("&Description:", "描述:(D)"), false)
            .translate(vec2(0., -2.));
        s.fixed(r.with_max_y(r.top() + 96.), "", false);
    } else if page == Page::Serial {
        let none = l.pick("None", "无");
        let rates = [
            "1200",
            "2400",
            "4800",
            "9600",
            "19200",
            "38400",
            "57600",
            "115200",
            l.pick("Custom", "自定义"),
        ];
        let parity = [
            none,
            l.pick("Even", "偶校验"),
            l.pick("Odd", "奇校验"),
            l.pick("Mark", "标记"),
            l.pick("Space", "空格"),
        ];
        for (i, (name, values, value)) in [
            (l.pick("&Baud Rate:", "波特率:"), &rates[..], 3),
            (l.pick("&Data Bits:", "数据位:"), &["5", "6", "7", "8"], 3),
            (l.pick("&Parity:", "校验位:"), &parity, 0),
            (l.pick("&Stop Bits:", "停止位:"), &["1", "2"], 0),
            (
                l.pick("&Flow Control:", "流量控制:"),
                &[none, "RTS/CTS", "XON/XOFF"],
                0,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let r = aligned_row(s, 9. + i as f32 * 29., name, true, 100.);
            s.fixed_combo(r, values, value);
        }
    } else {
        s.caption(0., 17., note);
    }
}
