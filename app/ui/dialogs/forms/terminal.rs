use super::*;
use crate::{KeyAction, TerminalOptions};
use controls::Sheet;

pub(super) fn terminal(s: &mut Sheet<'_>) {
    let l = s.lang;
    s.caption(0., 21., l.pick("&Answer back:", "应答字符串:"));
    s.fixed(s.row(93., 9., s.width() - 93.), "", false);
    s.fixed_check(
        39.,
        l.pick(
            "&Use background color to erase screen",
            "擦除屏幕时使用背景色",
        ),
        true,
        l.pick(
            "The terminal handles background color erase.",
            "由终端处理背景色擦除。",
        ),
    );
}

pub(super) fn bell(s: &mut Sheet<'_>, o: &mut TerminalOptions) {
    let l = s.lang;
    s.caption(0., 17., l.pick("Bell styles:", "响铃方式:"));
    if s.radio(
        s.row(0., 31., s.width()),
        l.pick("&Mute", "静音"),
        o.mute,
        true,
    ) {
        o.mute = true;
    }
    if s.radio(
        s.row(0., 61., s.width()),
        if crate::session::BEEPS {
            l.pick("&Beep using the PC speaker", "使用扬声器发出提示音")
        } else {
            l.pick("&Flash the terminal window", "闪烁终端窗口")
        },
        !o.mute,
        true,
    ) {
        o.mute = false;
    }
    s.locked_radio(
        s.row(0., 91., s.width()),
        l.pick("&Play the custom sound", "播放自定义声音"),
        false,
        s.note(),
    );
    s.display_path(s.row(0., 121., s.width()), "", true, s.note());
    s.caption(
        0.,
        159.,
        l.pick(
            "&Ignore bells received more than once within:",
            "忽略以下时间内的重复响铃:",
        ),
    );
    s.spin(
        s.row(0., 173., s.width()),
        &mut o.bell_interval,
        0..=3600,
        l.pick(" seconds", " 秒"),
    );
}

pub(super) fn mode(s: &mut Sheet<'_>, o: &mut TerminalOptions) {
    let l = s.lang;
    s.caption(0., 17., l.pick("Initial modes:", "初始模式:"));
    s.check(
        31.,
        l.pick("&Auto Wrap Mode (DECAWM)", "自动换行模式 (DECAWM)"),
        &mut o.wrap,
    );
    s.check(
        61.,
        l.pick("&New Line Mode (LNM)", "新行模式 (LNM)"),
        &mut o.new_line,
    );
    s.fixed_check(
        91.,
        l.pick("&Reverse Screen Mode (DECSCNM)", "反色模式 (DECSCNM)"),
        false,
        s.note(),
    );
    let modes = [l.pick("&Normal", "普通"), l.pick("&Application", "应用")];
    s.caption(
        0.,
        129.,
        l.pick("Cursor Keys mode (DECCKM):", "方向键模式 (DECCKM):"),
    );
    if let Some(idx) = s.choices(143., &modes, usize::from(o.cursor_keys)) {
        o.cursor_keys = idx == 1;
    }
    s.caption(
        0.,
        181.,
        l.pick("Numeric keypad mode (DECNKM):", "数字键盘模式 (DECNKM):"),
    );
    let width = (s.width() + 6.) / 2.;
    for (i, label) in modes.iter().enumerate() {
        s.locked_radio(s.row((i as f32 * width).round(), 195., width - 6.), label, i == 0,
            l.pick("Read-only. The input system does not distinguish the numeric keypad from the number row.", "只读。当前输入系统无法区分数字小键盘和主键盘数字键。"));
    }
}

pub(super) fn keyboard(s: &mut Sheet<'_>, o: &mut TerminalOptions) {
    let l = s.lang;
    let tips = [
        l.pick("Automatic", "自动"),
        "Ctrl+H (Ascii 0x08)",
        "Ctrl+? (Ascii 0x7F)",
    ];
    let names = [
        l.pick("&Automatic", "自动"),
        l.pick("&Backspace", "退格"),
        l.pick("&Delete", "删除"),
    ];
    for (y, caption, option) in [
        (
            17.,
            l.pick("Backspace sends:", "退格键发送:"),
            &mut o.backspace,
        ),
        (69., l.pick("Delete sends:", "删除键发送:"), &mut o.delete),
    ] {
        s.caption(0., y, caption);
        if let Some(i) = s.choices(y + 14., &names, *option as usize) {
            *option = [
                KeyAction::Automatic,
                KeyAction::Backspace,
                KeyAction::Delete,
            ][i];
        }
        for (i, tip) in tips.into_iter().enumerate() {
            let width = (s.width() + 6.) / 3.;
            s.explain(s.row(i as f32 * width, y + 14., width - 6.), tip);
        }
    }
    s.caption(
        0.,
        121.,
        l.pick("Modified other keys sends:", "其他修饰键发送:"),
    );
    let half = ((s.width() + 6.) / 2.).round();
    s.locked_radio(
        s.row(0., 135., half),
        l.pick("&XTerm format", "XTerm 格式"),
        true,
        s.note(),
    );
    s.locked_radio(
        s.row(half, 135., s.width() - half),
        l.pick("&Fixterm format", "Fixterm 格式"),
        false,
        s.note(),
    );
    s.caption(
        0.,
        173.,
        l.pick("&Alt modifier key sends:", "Alt 修饰键发送:"),
    );
    let modes = [
        l.pick("8-bit characters", "8 位字符"),
        l.pick("Characters preceded by ESC", "以 ESC 开头的字符"),
    ];
    s.fixed_combo(s.row(0., 187., s.width()), &modes, 0);
    s.caption(
        0.,
        224.,
        l.pick("&Meta modifier key sends:", "Meta 修饰键发送:"),
    );
    s.fixed_combo(s.row(0., 238., s.width()), &modes, 1);
}

pub(super) fn security(s: &mut Sheet<'_>) {
    let l = s.lang;
    for (y, title) in [
        (
            17.,
            l.pick(
                "When the remote wants to read the clipboard:",
                "当远程主机想要读取剪贴板时:",
            ),
        ),
        (
            69.,
            l.pick(
                "When the remote wants to overwrite the clipboard:",
                "当远程主机想要覆盖剪贴板时:",
            ),
        ),
    ] {
        s.caption(0., y, title);
        for (i, name) in [
            l.pick("&Ask", "询问"),
            l.pick("A&llow", "允许"),
            l.pick("&Forbid", "禁止"),
        ]
        .into_iter()
        .enumerate()
        {
            s.locked_radio(
                s.row(
                    (i as f32 * (s.width() + 6.) / 3.).round(),
                    y + 14.,
                    (s.width() + 6.) / 3. - 6.,
                ),
                name,
                i == 2,
                l.pick(
                    "OSC 52 clipboard access is disabled.",
                    "已禁用 OSC 52 剪贴板访问。",
                ),
            );
        }
    }
}

pub(super) fn logging(s: &mut Sheet<'_>, opts: &mut TerminalOptions) {
    use crate::{LogExisting, LogMode};
    let log = &mut opts.logging;
    let l = s.lang;
    let note = l.pick(
        "Only terminal output is recorded. It may include echoed input or sensitive data. Raw logs also contain control sequences.",
        "仅记录终端输出，其中可能包含回显的输入和敏感信息。原始日志还包含控制序列。",
    );
    s.caption(0., 17., l.pick("Log types:", "日志类型:"));
    for (i, (name, mode)) in [
        (l.pick("Log &nothing", "不记录"), LogMode::Off),
        (
            l.pick("Log &printable output", "记录可打印输出"),
            LogMode::Printable,
        ),
        (
            l.pick("Log &all session output", "记录所有会话输出"),
            LogMode::All,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let r = s.row(0., 31. + i as f32 * 30., s.width());
        if s.radio(r, name, log.mode == mode, true) {
            log.mode = mode;
        }
        s.explain(r, note);
    }
    let active = log.mode != LogMode::Off;
    s.caption(0., 129., l.pick("Log options:", "日志选项:"));
    for (y, name, action) in [
        (
            143.,
            l.pick("&Overwrite log file", "覆盖日志文件"),
            LogExisting::Overwrite,
        ),
        (
            173.,
            l.pick("&Append log file", "追加日志文件"),
            LogExisting::Append,
        ),
    ] {
        let r = s.row(0., y, s.width());
        if s.radio(r, name, active && log.existing == action, active) {
            log.existing = action;
        }
        if active && s.ui.rect_contains_pointer(r) && s.ui.input(|i| i.pointer.secondary_clicked())
        {
            log.existing = LogExisting::Create;
        }
        s.explain(r, l.pick(
            "Overwrite erases the existing file on first output. Right-click to require a new file.",
            "覆盖模式会在首次写入时清空已有文件。右键可恢复仅创建新文件。",
        ));
    }
    s.caption(0., 211., l.pick("Log &file name:", "日志文件名:"));
    let file = s.row(0., 225., s.width());
    if active {
        s.output_path(file, &mut log.file).on_hover_text(l.pick(
            "Use an absolute path or a filename under ~/WindTermPlus/logs. %n inserts the session name.",
            "请填写绝对路径或 ~/WindTermPlus/logs 下的文件名。%n 表示会话名。",
        ));
    } else {
        s.display_path(file, &log.file, true, note);
    }
    s.caption(0., 267., l.pick("Log &maximum size:", "日志最大大小:"));
    let size = s.row(150., 255., s.width() - 150.);
    if active {
        s.spin_or(size, &mut log.max_mib, 0..=u16::MAX, " MiB", "∞");
    } else {
        s.readout(size, "∞", false);
        s.arrows(size);
        s.explain(size, note);
    }
    s.caption(0., 297., l.pick("Log &content pattern:", "日志内容格式:"));
    let pattern = s.row(150., 285., s.width() - 150.);
    if log.mode == LogMode::Printable {
        s.edit(pattern, &mut log.pattern, "", false)
            .on_hover_text(l.pick(
                "Use %v once for the line text. Use %% for a literal percent sign.",
                "使用一个 %v 表示该行正文。%% 表示百分号。",
            ));
    } else {
        s.readout(pattern, &log.pattern, false);
        s.explain(
            pattern,
            l.pick(
                "Only printable logs use this pattern.",
                "此格式仅用于可打印输出。",
            ),
        );
    }
}

pub(super) fn window(
    s: &mut Sheet<'_>,
    o: &mut TerminalOptions,
    scrollback: usize,
    cursor: crate::Cursor,
) {
    let l = s.lang;

    for (i, name, val) in [
        (0, l.pick("&Columns:", "列数:"), "80"),
        (1, l.pick("&Rows:", "行数:"), "24"),
    ] {
        let r = s.row(150., 9. + i as f32 * 30., s.width() - 150.);
        s.caption(0., 21. + i as f32 * 30., name);
        s.readout(r, val, false);
        s.arrows(r);
        s.explain(
            r,
            l.pick(
                "Rows and columns adapt to the size of the pane.",
                "行数和列数根据窗格大小自动调整。",
            ),
        );
    }
    s.caption(0., 81., l.pick("&Lines of scrollback:", "回滚历史行数:"));
    let history = o.scrollback.unwrap_or(scrollback);
    let rect = s.row(150., 69., s.width() - 150.);
    let mut amount = history as f32;
    s.number(rect, &mut amount, 100.0..=100000., 1., "");
    if amount as usize != history {
        o.scrollback = Some(amount as usize);
    }
    s.caption(0., 110.5, l.pick("Caret &Style:", "光标样式:"));
    let variants = [
        crate::Cursor::Block,
        crate::Cursor::Bar,
        crate::Cursor::Underline,
        crate::Cursor::Rectangle,
    ];
    let current = variants
        .iter()
        .position(|v| *v == o.cursor.unwrap_or(cursor))
        .unwrap_or(0);
    let styles = [
        "block",
        "line",
        "underLine",
        "rectangle",
        "blinking block",
        "blinking line",
        "blinking rectangle",
        "blinking underLine",
    ];
    if let Some(i) = s.combo_with(s.row(150., 99., s.width() - 150.), &styles, current, |i| {
        i < variants.len()
    }) {
        o.cursor = Some(variants[i]);
    }
    s.caption(0., 136., l.pick("Timestamp of lines:", "行时间戳:"));
    for (y, name, value) in [
        (150., l.pick("&Time format:", "时间格式:"), "[HH:mm:ss]"),
        (
            180.,
            l.pick("&Datetime format:", "日期时间格式:"),
            "yyyy-MM-dd HH:mm:ss",
        ),
    ] {
        s.caption(0., y + 12., name);
        s.fixed(s.row(150., y, s.width() - 150.), value, false);
    }
    s.caption(
        0.,
        218.,
        l.pick("Roll the mouse wheel to scroll:", "滚动鼠标滚轮时滚动:"),
    );
    s.fixed(s.row(0., 232., s.width()), "1", false);
    s.arrows(s.row(0., 232., s.width()));
    s.caption(
        0.,
        270.,
        l.pick("When window is resized:", "当窗口大小改变时:"),
    );
    s.fixed_check(
        284.,
        l.pick(
            "&Adjust the window rows and columns",
            "调整窗口的行数和列数",
        ),
        true,
        l.pick("Always fit the current pane.", "始终适配当前窗格。"),
    );
    s.caption(
        0.,
        322.,
        l.pick("When remote title is changed:", "当远程标题改变时:"),
    );
    s.check(
        336.,
        l.pick("&Change the tab title", "更改标签标题"),
        &mut o.follow_title,
    );
}

pub(super) fn selection(s: &mut Sheet<'_>, o: &mut TerminalOptions) {
    let l = s.lang;
    let mut value = o
        .separators
        .clone()
        .unwrap_or_else(|| TerminalOptions::WORD_SEPARATORS.into());
    s.caption(0., 17., l.pick("&Word Separators:", "单词分隔符:"));
    if s.edit(s.row(0., 31., s.width()), &mut value, "", false)
        .changed()
    {
        o.separators = (value != TerminalOptions::WORD_SEPARATORS).then(|| value.clone());
    }
    s.caption(
        0.,
        69.,
        l.pick(
            "Word Separators For &Alternate Screen:",
            "备用屏幕单词分隔符:",
        ),
    );
    let field = s.row(0., 83., s.width());
    s.readout(field, &value, false);
    s.explain(
        field,
        l.pick(
            "Both screens use the same separators.",
            "两个屏幕共用相同的分隔符。",
        ),
    );
}
