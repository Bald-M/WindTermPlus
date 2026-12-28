use super::*;

mod rendering;

impl Sheet<'_> {
    pub(super) fn fixed_number(&mut self, r: Rect, value: &str, hint: &str) {
        self.readout(r, value, false);
        self.arrows(r);
        self.explain(r, hint);
    }
}

fn engines(s: &mut Sheet<'_>) {
    use crate::ui::icons::Engine;
    let l = s.lang;
    let p = s.ui.painter().clone();
    s.caption(0., 17., l.pick("Search &Engines", "搜索引擎"));
    let table = Rect::from_min_size(s.at(0., 31.), vec2(s.width(), 244.));
    let hairline = (1. / s.ui.ctx().pixels_per_point()).clamp(0.5, 1.);
    let (foot, edge) = controls::property_table(
        s,
        table,
        [l.pick("Engine", "引擎"), l.pick("Query URL", "查询网址")],
        true,
    );
    let id = s.ui.make_persistent_id("engine");
    let selected = s.ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
    let rule = egui::Color32::from_gray(if s.p.dark { 23 } else { 197 });
    // These are the original read-only URL templates. Selecting a row
    // changes only its highlight and never sends a search request.
    let providers = [
        (Engine::Google, "Google", "https://google.com/search?q={q}"),
        (Engine::Bing, "Bing", "https://bing.com/search?q={q}"),
        (Engine::Github, "Github", "https://github.com/search?q={q}"),
        (
            Engine::Stackoverflow,
            "Stackoverflow",
            "http://stackoverflow.com/search?q={q}",
        ),
        (
            Engine::Wikipedia,
            "Wikipedia",
            "https://en.wikipedia.org/wiki/{q}",
        ),
        (
            Engine::DuckDuckGo,
            "DuckDuckGo",
            "https://duckduckgo.com/?q={q}",
        ),
    ];
    let rows = providers.len() as f32;
    for (i, (provider, name, url)) in providers.into_iter().enumerate() {
        let y = 51. + i as f32 * 20.;
        let row = Rect::from_min_size(s.at(1., y), vec2(s.width() - 2., 20.));
        let response = hit(s.ui, row, name);
        if response.clicked() {
            s.ui.data_mut(|d| d.insert_temp(id, i));
            response.request_focus();
        }
        let bg = if i == selected && response.has_focus() {
            s.p.focused_selection()
        } else if i == selected {
            egui::Color32::from_gray(if s.p.dark { 46 } else { 207 })
        } else {
            s.p.canvas
        };
        response.on_hover_text(url);
        let cells = row.with_min_y(row.top() + 1.);
        for (start, end) in [(1., edge), (edge + 1., s.width() - 2.)] {
            let cell = cells
                .with_min_x(table.left() + start)
                .with_max_x(table.left() + end);
            p.rect_filled(cell, 0., bg);
        }
        p.rect_filled(
            Rect::from_min_size(row.left_bottom(), vec2(row.width() - 1., hairline)),
            0.,
            rule,
        );
        provider.paint(s.ui, row.left_center() + vec2(13., 0.), i == selected);
        let cell_label = |cell, value: &str| {
            if !s.p.dark && i == selected {
                highlighted_label(s.ui, cell, value, s.p.tree_ink());
            } else {
                clipped(s.ui, cell, value, 12., s.p.text);
            }
        };
        cell_label(
            row.with_min_x(row.left() + 27.)
                .with_max_x(table.left() + edge),
            name,
        );
        let query = row
            .with_min_x(table.left() + edge + 6.)
            .with_max_x(row.right() - 1.);
        // Elide these ASCII templates in logical columns. Egui rounds
        // advances differently on the 1x and 2x grids.
        let columns = ((query.width() - 5.) / theme::UI_ADVANCE) as usize;
        let short;
        let label = if url.len() > columns {
            short = format!("{url:.count$}…", count = columns.saturating_sub(1));
            &short
        } else {
            url
        };
        cell_label(query, label);
    }
    for x in [edge, s.width() - 2.] {
        let line = Rect::from_min_size(s.at(x, 52.), vec2(hairline, 20. * rows - 1. + hairline));
        p.rect_filled(line, 0., rule);
    }
    s.explain(foot, s.note());
}

fn security(s: &mut Sheet<'_>) {
    let l = s.lang;
    s.group_box(l.pick("Lock Screen", "锁屏"), 9., 98.);
    s.caption(12., 48., l.pick("&Lock screen timeout:", "锁屏超时:"));
    s.fixed_number(
        s.pref(12., 62.),
        l.pick("System setting", "系统设置"),
        l.pick(
            "Use the operating system's lock screen settings.",
            "锁屏时间由系统控制。",
        ),
    );
    s.group_box(l.pick("Login Wizard", "登录向导"), 104., 192.);
    s.caption(
        12.,
        142.5,
        l.pick("&Username echo mode:", "用户名回显模式:"),
    );
    s.fixed(
        s.pref(12., 157.),
        l.pick("Managed by the SSH client", "由 SSH 客户端管理"),
        true,
    );
}

fn terminal(s: &mut Sheet<'_>) {
    let l = s.lang;
    s.group_box(l.pick("Features", "功能"), 9., 76.);
    s.pref_locked(
        40.,
        l.pick("Enable &local mode", "启用本地模式"),
        false,
        s.note(),
    );
    s.group_box(l.pick("Mouse Actions", "鼠标操作"), 82., 170.);
    s.caption(12., 121., l.pick("&Right click:", "右键:"));
    s.fixed(s.pref(12., 135.), l.pick("Show menu", "显示菜单"), true);
    s.group_box(l.pick("Paste Dialog", "粘贴对话框"), 176., 295.);
    s.caption(
        12.,
        215.,
        l.pick("When pasting multiple lines:", "粘贴多行文本时:"),
    );
    let note = l.pick(
        "Multi-line paste always requires confirmation.",
        "多行粘贴始终需要确认。",
    );
    s.pref_locked(
        229.,
        l.pick(
            "Show paste dialog on the &main screen",
            "在主屏幕显示粘贴对话框",
        ),
        true,
        note,
    );
    s.pref_locked(
        259.,
        l.pick(
            "Show paste dialog on the &alternative screen",
            "在备用屏幕显示粘贴对话框",
        ),
        true,
        note,
    );
}

fn completion(s: &mut Sheet<'_>) {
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
        (40., l.pick("Enable &auto completion", "启用自动补全")),
        (70., l.pick("Enable &OneKey completion", "启用单键补全")),
        (122., l.pick("Command &Name", "命令名称")),
        (152., l.pick("Command &Option", "命令选项")),
        (182., l.pick("Command &Parameter", "命令参数")),
        (212., l.pick("&History Commands", "历史命令")),
        (242., l.pick("&Quick Commands", "快捷命令")),
    ] {
        s.pref_locked(y, name, false, s.note());
    }
    s.caption(
        12.,
        280.,
        l.pick(
            "&Start completion after entering:",
            "输入以下字符数后开始补全:",
        ),
    );
    s.fixed_number(
        s.pref(12., 294.),
        l.pick("1 character", "1 个字符"),
        s.note(),
    );
    s.group_box(l.pick("Appearance", "外观"), 336., 432.);
    s.caption(
        12.,
        379.,
        l.pick("Completion list &height:", "补全列表高度:"),
    );
    s.fixed_number(s.pref(198., 367.), l.pick("7 rows", "7 行"), s.note());
    s.caption(
        12.,
        408.,
        l.pick("&Preselect the best match:", "预选最佳匹配:"),
    );
    s.fixed(s.pref(198., 397.), l.pick("Nowhere", "无"), true);
}

fn history(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    let note = l.pick(
        "Only terminal scrollback is kept in memory. No command history is written to disk.",
        "仅在内存中保留终端滚动历史，不将命令历史写入磁盘。",
    );
    s.group_box(l.pick("Capacity", "容量"), 9., 106.);
    s.caption(12., 52., l.pick("&Days to keep history:", "历史保留天数:"));
    s.fixed_number(s.pref(169., 40.), "0", note);
    s.caption(12., 82., l.pick("&History size:", "回滚行数:"));
    let mut lines = cfg.scrollback as f32;
    s.number(s.pref(169., 70.), &mut lines, 100.0..=100_000., 1., "");
    cfg.scrollback = lines as usize;
    s.group_box(l.pick("Storage", "存储"), 112., 209.);
    s.pref_locked(
        143.,
        l.pick("&Save command history to disk", "将命令历史保存到磁盘"),
        false,
        note,
    );
    s.caption(
        12.,
        185.,
        l.pick("Saved command history:", "已保存的命令历史:"),
    );
    let r = s.pref(178., 173.);
    controls::button(s.ui, s.p, r, l.pick("&Clear", "清除"), false, false).on_hover_text(note);
}

fn tracking(s: &mut Sheet<'_>, opt: &mut crate::Interface) {
    let l = s.lang;
    s.group_box(l.pick("Tracking Events", "追踪事件"), 9., 226.);
    s.pref_check(40., l.pick("&Move event", "移动事件"), &mut opt.mouse_move);
    s.pref_check(
        70.,
        l.pick("&Wheel event", "滚轮事件"),
        &mut opt.mouse_wheel,
    );
    s.pref_check(
        100.,
        l.pick("&Click event", "单击事件"),
        &mut opt.mouse_buttons[0],
    );
    s.pref_locked(
        130.,
        l.pick("&Double click event", "双击事件"),
        opt.mouse_buttons[0],
        l.pick(
            "Uses the same setting as Click event.",
            "与单击事件使用相同的设置。",
        ),
    );
    s.pref_check(
        160.,
        l.pick("&Middle click event", "中键事件"),
        &mut opt.mouse_buttons[1],
    );
    s.pref_check(
        190.,
        l.pick("&Right click event", "右键事件"),
        &mut opt.mouse_buttons[2],
    );
}

pub(super) fn show(s: &mut Sheet<'_>, cfg: &mut Settings, page: Page) {
    let l = s.lang;
    use Page::*;
    match page {
        AppProxy => {
            let hosts = jump_hosts(cfg);
            transport::proxy(s, &mut cfg.session_defaults.ssh.jump_host, &hosts, true)
        }
        SearchEngines => engines(s),
        Safety => security(s),
        Terminal => terminal(s),
        Completion => completion(s),
        History => history(s, cfg),
        Tracking => tracking(s, &mut cfg.interface),
        Text | Binary | Cursor | Font | Highlight | Wrap => rendering::show(s, cfg, page),
        Files => {
            s.group_box(l.pick("Features", "功能"), 9., 76.);
            s.check_at(
                s.pref(18., 40.),
                l.pick("&Show hidden items", "显示隐藏项目"),
                &mut cfg.interface.hidden_files,
            );
        }
        QuickBar => {
            s.group_box(l.pick("Features", "功能"), 9., 136.);
            for (i, name) in [
                l.pick("Show group commands in &order", "按顺序显示分组命令"),
                l.pick("Show group &title", "显示分组标题"),
                l.pick("Show &multiple groups", "显示多个分组"),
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
