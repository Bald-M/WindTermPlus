use super::*;
use crate::{Language, TabAction, TabNumbers};
use controls::Sheet;

impl Language {
    /// A position in the layout. The labels, and so the fields, differ in width.
    fn at(self, english: f32, chinese: f32) -> f32 {
        match self {
            Self::English => english,
            Self::SimplifiedChinese => chinese,
        }
    }
}

mod connectors;
mod group;
mod pages;
pub(in crate::ui::dialogs) use pages::editing_engine;
pub(in crate::ui) use pages::reset_engines;

impl Sheet<'_> {
    pub(super) fn group_box(&self, name: &str, y: f32, end: f32) {
        // A centered caption in the integral-width rectangle provided by the group box.
        let phase = if name.is_ascii() {
            // Qt's advance of a space falls just short of the other glyphs. This only
            // shows where the total would otherwise be a whole number of points.
            let width = name.len() as f32 * 7.2 - 0.02 * name.matches(' ').count() as f32;
            (width.floor() - theme::ui_width(name)) * 0.5
        } else {
            // A Chinese character advances 11.5 points.
            -0.25 * (name.chars().count() % 2) as f32
        };
        let middle = if name.is_ascii() { 10. } else { 9. };
        self.caption(4. + phase, y + middle, name);
        let r = Rect::from_min_max(self.at(1., y + 20.), self.at(self.width(), end));
        group::paint(self.ui, r, self.p.dark);
    }
    pub(super) fn pref(&self, x: f32, y: f32) -> Rect {
        self.row(x, y, self.width() - x - 12.)
    }
    pub(super) fn pref_check(&mut self, y: f32, name: &str, option: &mut bool) {
        self.check_at(self.pref(12., y), name, option);
    }
    /// Choose one of the named values. The original combo boxes end one point early.
    fn option<T: Copy + PartialEq>(&mut self, r: Rect, value: &mut T, items: &[(T, &str)]) {
        let names: Vec<_> = items.iter().map(|(_, name)| *name).collect();
        let current = items.iter().position(|(v, _)| v == value).unwrap_or(0);
        if let Some(i) = self.combo(r, &names, current) {
            *value = items[i].0;
        }
    }
    fn pref_locked(&mut self, y: f32, name: &str, checked: bool, hint: &str) {
        let r = self.pref(12., y);
        self.paint_check(r, name, checked, false);
        self.explain(r, hint);
    }
}

/// What the pages need from the application, and what they ask it to do.
pub(in crate::ui::dialogs) struct Commands<'a> {
    pub mcp: &'a mut crate::ui::mcp::State,
    pub workspace: &'a Workspace,
    pub keyboard: &'a mut Keyboard,
    pub settings_path: Option<&'a std::path::Path>,
    /// Whether any command is saved on this computer.
    pub saved: bool,
    pub clear: bool,
}

fn appearance(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Application", "应用"), 9., 134.);
    let right = l.at(126., 116.);
    for (name, y) in [
        (l.pick("* &Language:", "语言:(&L)"), 40.),
        (l.pick("&Theme:", "主题:(&T)"), 69.),
        (l.pick("&Window opacity:", "窗口不透明度:(&W)"), 98.),
    ] {
        let width = crate::ui::widgets::label_width(s.ui, &name.replace('&', ""));
        controls::label(
            s.ui,
            s.at(
                right - 6. - width.ceil(),
                y + if y < 98. { 11.5 } else { 12. },
            ),
            name,
            s.p.text,
        );
    }
    let combo = |sheet: &Sheet<'_>, y| {
        let r = sheet.pref(right, y);
        r.with_max_y(r.bottom() - 1.)
    };
    let names = ["English", "简体中文"];
    if let Some(i) = s.combo(
        combo(s, 40.),
        &names,
        usize::from(cfg.language == Language::SimplifiedChinese),
    ) {
        cfg.language = [Language::English, Language::SimplifiedChinese][i];
    }
    let names = [
        "dige-black",
        "dige-black-and-white",
        "dige-white",
        l.pick("Follow System", "跟随系统"),
    ];
    let variants = [
        Theme::Dark,
        Theme::BlackAndWhite,
        Theme::Light,
        Theme::System,
    ];
    if let Some(i) = s.combo(
        combo(s, 69.),
        &names,
        variants.iter().position(|v| *v == cfg.theme).unwrap_or(0),
    ) {
        cfg.theme = variants[i];
    }
    let r = s.pref(right, 98.);
    #[cfg(target_os = "macos")]
    s.number_or(
        r,
        &mut cfg.interface.opacity,
        0.1..=1.0,
        0.01,
        "",
        l.pick("Transparent", "透明"),
    );
    #[cfg(not(target_os = "macos"))]
    s.fixed(r, "1.00", false);
}

fn application(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Startup", "启动"), 9., 252.);
    if s.radio(
        s.pref(12., 40.),
        l.pick("&No session", "无会话(&N)"),
        !cfg.interface.restore_shells && !cfg.interface.startup_shell,
        true,
    ) {
        cfg.interface.restore_shells = false;
        cfg.interface.startup_shell = false;
    }
    let last = s.pref(12., 70.);
    if s.radio(
        last,
        l.pick("&Last sessions", "上次会话(&L)"),
        cfg.interface.restore_shells,
        true,
    ) {
        cfg.interface.restore_shells = true;
        cfg.interface.startup_shell = false;
    }
    s.explain(
        last,
        l.pick(
            "Reopens local shells. Remote sessions are never restored automatically.",
            "重新打开本地终端。不会自动恢复远程会话。",
        ),
    );
    if s.radio(
        s.pref(12., 100.),
        l.pick(
            "A &specific session or set of sessions",
            "指定一个会话或一组会话(&S)",
        ),
        !cfg.interface.restore_shells && cfg.interface.startup_shell,
        true,
    ) {
        cfg.interface.restore_shells = false;
        cfg.interface.startup_shell = true;
    }
    let shells: Vec<_> = Shell::installed().collect();
    let shell_names: Vec<_> = shells.iter().map(|shell| shell.label()).collect();
    let specific = !cfg.interface.restore_shells && cfg.interface.startup_shell;
    for (i, slot) in cfg.interface.startup_sessions.iter_mut().enumerate() {
        let y = 130. + 29. * i as f32;
        let name = if l == Language::English {
            format!("Session &{}:", i + 1)
        } else {
            format!("会话 &{}:", i + 1)
        };
        s.caption(12., y + 11.5, &name);
        let r = s.pref(l.at(90., 63.), y);
        if specific {
            let none = if i == 0 {
                l.pick("Default shell", "默认终端")
            } else {
                l.pick("None", "无")
            };
            let names: Vec<_> = std::iter::once(none)
                .chain(shell_names.iter().map(String::as_str))
                .collect();
            let current = slot
                .and_then(|shell| shells.iter().position(|x| *x == shell))
                .map_or(0, |pos| pos + 1);
            if let Some(n) = s.combo(r, &names, current) {
                *slot = n.checked_sub(1).map(|index| shells[index]);
            }
        } else {
            s.disabled_combo(
                r,
                "",
                l.pick(
                    "Select a specific session to open local shells at startup.",
                    "选择指定会话后，可设置启动时打开的本地终端。",
                ),
            );
        }
    }
    s.group_box(l.pick("Close And Exit", "关闭并退出"), 258., 355.);
    s.pref_check(
        289.,
        l.pick(
            "Show close &tab confirmation dialog",
            "显示关闭标签页确认对话框(&T)",
        ),
        &mut cfg.interface.confirm_tab,
    );
    s.pref_check(
        319.,
        l.pick(
            "Show close &window confirmation dialog",
            "显示关闭窗口确认对话框(&W)",
        ),
        &mut cfg.interface.confirm_quit,
    );
}

fn local_defaults(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Local Shell", "本地终端"), 9., 106.);
    s.caption(12., 52., l.pick("&Shell:", "默认终端:(&S)"));
    let shells: Vec<_> = std::iter::once(Shell::Login)
        .chain(Shell::installed())
        .collect();
    let names: Vec<_> = shells
        .iter()
        .map(|v| {
            if *v == Shell::Login {
                l.pick("System Default", "系统默认").to_owned()
            } else {
                v.label()
            }
        })
        .collect();
    let labels: Vec<_> = names.iter().map(String::as_str).collect();
    let current = shells
        .iter()
        .position(|v| *v == cfg.shell)
        .unwrap_or_default();
    if let Some(i) = s.combo(s.pref(90., 40.), &labels, current) {
        cfg.shell = shells[i];
    }
    s.caption(12., 82., l.pick("&Directory:", "启动目录:(&D)"));
    s.path_with_hint(
        s.pref(90., 70.),
        &mut cfg.start_dir,
        true,
        l.pick("Home  ~", "主目录  ~"),
        None,
    );
    s.group_box(l.pick("Text", "文本"), 112., 209.);
    s.caption(12., 155., l.pick("Scrollback &lines:", "回滚历史行数:(&L)"));
    let mut lines = cfg.scrollback as f32;
    s.number(s.pref(148., 143.), &mut lines, 100.0..=100_000., 1., "");
    cfg.scrollback = lines as usize;
    s.pref_check(
        173.,
        l.pick("Highlight &prompt lines", "高亮提示符所在行(&P)"),
        &mut cfg.interface.highlight_prompt,
    );
}

fn tabs(s: &mut Sheet<'_>, opt: &mut crate::Interface) {
    use crate::{Elide, NextTab};
    let l = s.lang;
    s.group_box(l.pick("Tab Features", "标签功能"), 9., 259.);
    s.caption(
        12.,
        48.,
        l.pick("Activate the tab after &closing:", "关闭后激活标签页:(&C)"),
    );
    let r = s.pref(12., 62.);
    s.option(
        r,
        &mut opt.next_tab,
        &[
            (
                NextTab::Left,
                l.pick("Activate the left tab", "激活左侧标签页"),
            ),
            (
                NextTab::Right,
                l.pick("Activate the right tab", "激活右侧标签页"),
            ),
            (
                NextTab::Previous,
                l.pick(
                    "Activate the previously selected tab",
                    "激活之前选择的标签页",
                ),
            ),
        ],
    );
    s.caption(
        12.,
        99.,
        l.pick("Activate the tab after &hovering:", "悬停后激活标签页:(&H)"),
    );
    s.number_or(
        s.pref(12., 113.),
        &mut opt.hover_tab,
        0.0..=60.,
        0.1,
        l.pick(" seconds", " 秒"),
        l.pick("Never", "绝不"),
    );
    s.caption(
        12.,
        151.,
        l.pick("&Show the tab number on tabs:", "在标签页上显示编号:(&S)"),
    );
    let r = s.pref(12., 165.);
    s.option(
        r,
        &mut opt.numbers,
        &[
            (TabNumbers::None, l.pick("None tabs", "无标签")),
            (
                TabNumbers::FirstNine,
                l.pick("First nine tabs", "前九个标签"),
            ),
            (TabNumbers::All, l.pick("All tabs", "所有标签")),
        ],
    );
    let left = l.at(162., 145.);
    s.caption(
        12.,
        205.5,
        l.pick("Tab text &elide mode:", "标签文本省略方式:(&E)"),
    );
    let r = s.pref(left, 194.);
    s.option(
        r,
        &mut opt.elide,
        &[
            (Elide::None, l.pick("No elide", "没有省略")),
            (Elide::Left, l.pick("Elide left", "省略左侧")),
            (Elide::Middle, l.pick("Elide middle", "省略中间")),
            (Elide::Right, l.pick("Elide right", "省略右侧")),
        ],
    );
    s.caption(
        12.,
        235.,
        l.pick("Tab &thumbnail radio:", "标签缩略图比例:(&T)"),
    );
    s.fixed_number(
        s.pref(left, 223.),
        l.pick("Zero", "零"),
        l.pick(
            "WindTermPlus does not show tab thumbnails.",
            "WindTermPlus 不显示标签缩略图。",
        ),
    );
    s.group_box(l.pick("Mouse Actions", "鼠标操作"), 265., 389.);
    for (x, y, name, action) in [
        (
            l.at(12., 35.),
            296.,
            l.pick("&Double click:", "双击:(&D)"),
            &mut opt.double_click,
        ),
        (
            l.at(12., 35.),
            325.,
            l.pick("&Middle click:", "中键:(&M)"),
            &mut opt.middle_click,
        ),
        (
            l.at(19., 12.),
            354.,
            l.pick("&Right click:", "右键单击:(&R)"),
            &mut opt.right_click,
        ),
    ] {
        s.caption(x, y + 11.5, name);
        let r = s.pref(l.at(112., 93.), y);
        s.option(
            r,
            action,
            &[
                (TabAction::None, l.pick("No action", "无动作")),
                (TabAction::Close, l.pick("Close tab", "关闭标签页")),
                (TabAction::Rename, l.pick("Rename tab", "重命名标签页")),
                (TabAction::Duplicate, l.pick("Duplicate tab", "复制标签页")),
            ],
        );
    }
}

pub(in crate::ui::dialogs) fn preferences(
    ui: &mut Ui,
    cfg: &mut Settings,
    page: &mut Page,
    error: &str,
    form: &mut AssistantForm,
    commands: &mut Commands,
    size: egui::Vec2,
) {
    let l = Language::current(ui.ctx());
    let mut p = Palette::new(ui.visuals().dark_mode);
    if !p.dark {
        p.accent = theme::hex(0x1e90ff);
    }
    use Page::*;
    let pages = [
        (General, l.pick("Application", "应用")),
        (Appearance, l.pick("Appearance", "外观")),
        (AppProxy, l.pick("Proxy", "代理")),
        (SearchEngines, l.pick("Search", "搜索")),
        (Safety, l.pick("Security", "安全")),
        (Tabs, l.pick("Tabs", "标签")),
        (Terminal, l.pick("Terminal", "终端")),
        (Completion, l.pick("Auto Completion", "自动补全")),
        (History, l.pick("Command History", "命令历史")),
        (Tracking, l.pick("Mouse Tracking", "鼠标追踪")),
        (Text, l.pick("Text", "文本")),
        (Binary, l.pick("Binary", "二进制")),
        (Cursor, l.pick("Caret", "插入符")),
        (Font, l.pick("Font", "字体")),
        (Highlight, l.pick("Highlight", "高亮")),
        (Wrap, l.pick("Wrap", "换行")),
        (Widgets, l.pick("Widgets", "小部件")),
        (Files, l.pick("Filer", "文件管理器")),
        (QuickBar, l.pick("Quick Bar", "快捷栏")),
        (Assistant, l.pick("AI Assistant", "AI 助手")),
        (Mcp, l.pick("MCP Connectors", "MCP 连接器")),
        (Shortcuts, l.pick("Keyboard Shortcuts", "键盘快捷键")),
    ];
    // Outer margins and footer take 42 pt. The navigation tree receives
    // one third of each additional point as the centered panel grows.
    let height = (size.y - 42.).max(160.) - if error.is_empty() { 0. } else { 44. };
    let width = ((size.x - 9.) / 3.).round();
    let tree = vec2(width.min((ui.available_width() * 0.36).round()), height);
    let mut manage_ai_keys = false;
    columns(ui, p, tree, page, None, &pages, |ui, page| {
        if page == Shortcuts {
            commands.keyboard.show(ui, cfg, p, commands.settings_path);
            return;
        }
        let s = &mut Sheet::new(
            ui,
            p,
            match page {
                General => 356.,
                Tabs => 389.,
                Completion => 442.,
                Assistant => assistant::HEIGHT,
                Mcp => connectors::height(commands),
                Terminal | Text => 351.,
                _ => 285.,
            },
        );
        match page {
            General => application(s, cfg),
            LocalDefaults => local_defaults(s, cfg),
            Appearance => appearance(s, cfg),
            Tabs => tabs(s, &mut cfg.interface),
            Assistant => manage_ai_keys = form.show(s, cfg),
            Mcp => connectors::show(s, commands),
            _ => pages::show(s, cfg, commands, page),
        }
    });
    if manage_ai_keys {
        *page = Shortcuts;
        commands.keyboard.filter(l.pick("AI Assistant", "AI 助手"));
        ui.ctx().request_repaint();
    }
}
