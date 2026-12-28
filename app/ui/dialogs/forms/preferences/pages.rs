use super::*;

mod engines;
pub(in crate::ui::dialogs) use engines::editing_engine;
pub(in crate::ui) use engines::reset_engines;
mod rendering;

impl Sheet<'_> {
    pub(super) fn fixed_number(&mut self, r: Rect, value: &str, hint: &str) {
        self.readout(r, value, false);
        self.arrows(r);
        self.explain(r, hint);
    }
}

fn security(s: &mut Sheet<'_>) {
    let l = s.lang;
    s.group_box(l.pick("Lock Screen", "锁屏"), 9., 98.);
    s.caption(12., 48., l.pick("&Lock screen timeout:", "锁屏超时:(&L)"));
    // Showing the original 30 minutes would promise a protection that is not there.
    s.fixed_number(
        s.pref(12., 62.),
        l.pick("Off", "禁用"),
        l.pick(
            "WindTermPlus has no lock screen. Use the one of the operating system.",
            "WindTermPlus 没有锁屏功能，请使用系统锁屏。",
        ),
    );
    s.group_box(l.pick("Login Wizard", "登录向导"), 104., 192.);
    s.caption(
        12.,
        l.at(142.5, 143.),
        l.pick("&Username echo mode:", "用户名回显模式:(&U)"),
    );
    let r = s.pref(12., 157.);
    s.readout(
        r,
        l.pick("Echo every character entered", "回显输入的每个字符"),
        true,
    );
    s.explain(
        r,
        l.pick(
            "User names are entered in the session settings or in the SSH client.",
            "用户名在会话设置或 SSH 客户端中输入。",
        ),
    );
}

fn terminal(s: &mut Sheet<'_>, opt: &mut crate::Interface) {
    use crate::RightClick;
    let l = s.lang;
    s.group_box(l.pick("Features", "特征"), 9., 76.);
    s.pref_locked(
        40.,
        l.pick("Enable &local mode", "启用本地模式(&L)"),
        false,
        s.note(),
    );
    s.group_box(l.pick("Mouse Actions", "鼠标操作"), 82., 170.);
    s.caption(12., 121., l.pick("&Right click:", "右键单击:(&R)"));
    let r = s.pref(12., 135.);
    s.option(
        r,
        &mut opt.terminal_click,
        &[
            (RightClick::Menu, l.pick("Show menu", "显示菜单")),
            (RightClick::Paste, l.pick("Paste text", "粘贴文本")),
            (
                RightClick::CopyOrPaste,
                l.pick(
                    "Copy text if selected, otherwise paste text",
                    "如果选中则复制文本，否则粘贴文本",
                ),
            ),
        ],
    );
    s.group_box(l.pick("Paste Dialog", "粘贴对话框"), 176., 295.);
    s.caption(
        12.,
        215.,
        l.pick("When pasting multiple lines:", "当粘贴多行时:"),
    );
    s.pref_check(
        229.,
        l.pick(
            "Show paste dialog on the &main screen",
            "在主屏幕上显示粘贴对话框(&M)",
        ),
        &mut opt.confirm_paste,
    );
    s.pref_check(
        259.,
        l.pick(
            "Show paste dialog on the &alternative screen",
            "在备选屏幕上显示粘贴对话框(&A)",
        ),
        &mut opt.confirm_paste_alternate,
    );
}

fn completion(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Completion", "补全"), 9., 330.);
    s.caption(
        12.,
        108.,
        l.pick(
            "Automatically complete commands with:",
            "使用以下内容自动补全命令:",
        ),
    );
    for (y, name) in [
        (
            70.,
            l.pick("Enable &OneKey completion", "启用 OneKey 补全(&O)"),
        ),
        (122., l.pick("Command &Name", "命令名称(&N)")),
        (152., l.pick("Command &Option", "命令选项(&O)")),
        (182., l.pick("Command &Parameter", "命令参数(&P)")),
        (242., l.pick("&Quick Commands", "快捷命令(&Q)")),
    ] {
        s.pref_locked(y, name, false, s.note());
    }
    // Suggestions from the history belong to the assistant, which can be off.
    let off = l.pick(
        "Turn on the assistant on the AI Assistant page first.",
        "请先在“AI 助手”页启用助手。",
    );
    for (y, name, value) in [
        (
            40.,
            l.pick("Enable &auto completion", "启用自动补全(&A)"),
            &mut cfg.ai.history_prediction,
        ),
        (
            212.,
            l.pick("&History Commands", "历史命令(&H)"),
            &mut cfg.ai.shell_history,
        ),
    ] {
        if cfg.ai.enabled {
            s.pref_check(y, name, value);
        } else {
            s.pref_locked(y, name, false, off);
        }
    }
    s.caption(
        12.,
        280.,
        l.pick(
            "&Start completion after entering:",
            "输入后开始自动补全:(&S)",
        ),
    );
    s.spin(
        s.pref(12., 294.),
        &mut cfg.interface.completion_after,
        1..=999,
        l.pick(" characters", " 字符"),
    );
    s.group_box(l.pick("Appearance", "外观"), 336., 432.);
    let inline = l.pick(
        "Suggestions appear inline, not in a list.",
        "补全内容显示在行内，不使用列表。",
    );
    s.caption(
        12.,
        379.,
        l.pick("Completion list &height:", "补全列表高度:(&H)"),
    );
    let left = l.at(198., 128.);
    s.fixed_number(s.pref(left, 367.), l.pick("1 rows", "1 行"), inline);
    s.caption(
        12.,
        408.5,
        l.pick("&Preselect the best match:", "预选最佳匹配项:(&P)"),
    );
    let r = s.pref(left, 397.);
    s.readout(r, l.pick("Nowhere", "无处"), true);
    s.explain(r, inline);
}

fn history(s: &mut Sheet<'_>, cfg: &mut Settings, commands: &mut Commands) {
    let l = s.lang;
    s.group_box(l.pick("Capacity", "容量"), 9., 106.);
    s.caption(
        12.,
        52.,
        l.pick("&Days to keep history:", "保留历史天数:(&D)"),
    );
    let left = l.at(169., 116.);
    let mut days = f32::from(cfg.interface.history_days);
    s.number_or(
        s.pref(left, 40.),
        &mut days,
        0.0..=99.,
        1.,
        "",
        l.pick("Unlimited", "不限"),
    );
    cfg.interface.history_days = days as u16;
    s.caption(12., 82., l.pick("&History size:", "历史大小:(&H)"));
    let mut size = cfg.interface.history_size as f32;
    s.number(s.pref(left, 70.), &mut size, 1000.0..=99_999., 1., "");
    cfg.interface.history_size = size as usize;
    s.group_box(l.pick("Storage", "存储"), 112., 209.);
    let r = s.pref(12., 143.);
    s.check_at(
        r,
        l.pick("&Save command history to disk", "将命令历史保存到磁盘(&S)"),
        &mut cfg.save_command_history,
    )
    .on_hover_text(l.pick(
        "Commands sent from the command input are saved as plain text on this computer.",
        "从命令输入框发送的命令会以明文保存在本机。",
    ));
    s.caption(
        12.,
        185.,
        l.pick("Saved command history:", "已保存的命令历史:"),
    );
    // Clearing cannot be undone and does not wait for Apply, so it takes two clicks.
    let id = s.ui.id().with("clear-history");
    let armed = commands.saved && s.ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let name = if armed {
        l.pick("Click again to clear", "再次点击以清除")
    } else {
        l.pick("&Clear", "清除(&C)")
    };
    let r = s.pref(l.at(177., 118.), 173.);
    let button = controls::button(s.ui, s.p, r, name, false, true);
    if button.clicked() && commands.saved {
        commands.clear = armed;
        s.ui.data_mut(|d| d.insert_temp(id, !armed));
    } else if armed && button.clicked_elsewhere() {
        s.ui.data_mut(|d| d.insert_temp(id, false));
    }
    if !commands.saved {
        button.on_hover_text(l.pick(
            "No command is saved on this computer.",
            "本机没有已保存的命令。",
        ));
    }
}

fn tracking(s: &mut Sheet<'_>, opt: &mut crate::Interface) {
    let l = s.lang;
    s.group_box(l.pick("Tracking Events", "追踪事件"), 9., 226.);
    s.pref_check(
        40.,
        l.pick("&Move event", "移动事件(&M)"),
        &mut opt.mouse_move,
    );
    s.pref_check(
        70.,
        l.pick("&Wheel event", "滚轮事件(&W)"),
        &mut opt.mouse_wheel,
    );
    s.pref_check(
        100.,
        l.pick("&Click event", "单击事件(&C)"),
        &mut opt.mouse_buttons[0],
    );
    s.pref_check(
        130.,
        l.pick("&Double click event", "双击事件(&D)"),
        &mut opt.mouse_double,
    );
    s.pref_check(
        160.,
        l.pick("&Middle click event", "中键单击事件(&M)"),
        &mut opt.mouse_buttons[1],
    );
    s.pref_check(
        190.,
        l.pick("&Right click event", "右键单击事件(&R)"),
        &mut opt.mouse_buttons[2],
    );
}

pub(super) fn show(s: &mut Sheet<'_>, cfg: &mut Settings, commands: &mut Commands, page: Page) {
    let l = s.lang;
    use Page::*;
    match page {
        AppProxy => {
            let hosts = jump_hosts(cfg);
            transport::proxy(s, &mut cfg.session_defaults.ssh.jump_host, &hosts, true)
        }
        SearchEngines => engines::show(s, &mut cfg.search_engines),
        Safety => security(s),
        Terminal => terminal(s, &mut cfg.interface),
        Completion => completion(s, cfg),
        History => history(s, cfg, commands),
        Tracking => tracking(s, &mut cfg.interface),
        Text | Binary | Cursor | Font | Highlight | Wrap => rendering::show(s, cfg, page),
        Files => {
            s.group_box(l.pick("Features", "特征"), 9., 76.);
            s.check_at(
                s.pref(18., 40.),
                l.pick("&Show hidden items", "显示隐藏项目(&S)"),
                &mut cfg.interface.hidden_files,
            );
        }
        QuickBar => {
            s.group_box(l.pick("Features", "特征"), 9., 136.);
            for (i, name) in [
                l.pick("Show group commands in &order", "按顺序显示分组命令(&O)"),
                l.pick("Show group &title", "显示分组标题(&T)"),
                l.pick("Show &multiple groups", "显示多个分组(&M)"),
            ]
            .into_iter()
            .enumerate()
            {
                let r = s.pref(18., 40. + i as f32 * 30.);
                s.paint_check(r, name, false, false);
                s.explain(r, s.note());
            }
        }
        // The Widgets root in the original is just a group heading.
        Widgets => {}
        _ => unreachable!(),
    }
}
