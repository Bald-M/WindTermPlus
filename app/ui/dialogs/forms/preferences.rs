use super::*;
use crate::{Language, TabAction, TabNumbers};
use controls::Sheet;

mod pages;

impl Sheet<'_> {
    pub(super) fn group_box(&self, name: &str, y: f32, end: f32) {
        // A centered caption in the integral-width rectangle provided by the group box.
        let phase = if name.is_ascii() {
            let n = name.len() as f32;
            ((n * 7.2).floor() - n * theme::UI_ADVANCE) * 0.5
        } else {
            0.
        };
        self.caption(4. + phase, y + 10., name);
        let r = Rect::from_min_max(self.at(1., y + 20.), self.at(self.width(), end));
        let ink = if self.p.dark {
            theme::hex(0x2e2e2e)
        } else {
            theme::hex(0xd5d5d5)
        };
        if !self.p.dark {
            self.ui.painter().rect_filled(r, 2., theme::hex(0xe9e9e9));
        }
        self.ui
            .painter()
            .rect_stroke(r, 2., Stroke::new(1_f32, ink), egui::StrokeKind::Inside);
        self.ui.painter().rect_stroke(
            r.shrink(1.),
            1.,
            Stroke::new(
                1_f32,
                theme::hex(if self.p.dark { 0x1b1b1b } else { 0xe6e6e6 }),
            ),
            egui::StrokeKind::Inside,
        );
    }
    pub(super) fn pref(&self, x: f32, y: f32) -> Rect {
        self.row(x, y, self.width() - x - 12.)
    }
    pub(super) fn pref_check(&mut self, y: f32, name: &str, option: &mut bool) {
        self.check_at(self.pref(12., y), name, option);
    }
    fn pref_locked(&mut self, y: f32, name: &str, checked: bool, hint: &str) {
        let r = self.pref(12., y);
        self.paint_check(r, name, checked, false);
        self.explain(r, hint);
    }
}

fn appearance(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Application", "应用"), 9., 134.);
    let right = if l == Language::English { 126. } else { 110. };
    for (name, y) in [
        (l.pick("* &Language:", "语言:(L)"), 40.),
        (l.pick("&Theme:", "主题:(T)"), 69.),
        (l.pick("&Window opacity:", "窗口不透明度:(W)"), 98.),
    ] {
        if name.is_ascii() {
            let width = (name.len() - 1) as f32 * theme::UI_ADVANCE;
            controls::label(
                s.ui,
                s.at(
                    right - 6. - width.ceil(),
                    y + if y < 98. { 11.5 } else { 12. },
                ),
                name,
                s.p.text,
            );
        } else {
            text(
                s.ui,
                s.at(right - 6., y + 12.),
                Align2::RIGHT_CENTER,
                name,
                12.,
                s.p.text,
            );
        }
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
    s.number(r, &mut cfg.interface.opacity, 0.2..=1.0, 0.01, "");
    #[cfg(not(target_os = "macos"))]
    s.fixed(r, "1.00", false);
}

fn application(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Startup", "启动"), 9., 252.);
    if s.radio(
        s.pref(12., 40.),
        l.pick("&No session", "不打开会话"),
        !cfg.interface.startup_shell,
        true,
    ) {
        cfg.interface.startup_shell = false;
    }
    s.locked_radio(
        s.pref(12., 70.),
        l.pick("&Last sessions", "上次的会话"),
        false,
        l.pick(
            "Remote sessions are never restored automatically.",
            "不会自动恢复远程会话。",
        ),
    );
    if s.radio(
        s.pref(12., 100.),
        l.pick(
            "A &specific session or set of sessions",
            "指定一个或多个本地会话",
        ),
        cfg.interface.startup_shell,
        true,
    ) {
        cfg.interface.startup_shell = true;
    }
    let shells: Vec<_> = Shell::installed().collect();
    let shell_names: Vec<_> = shells.iter().map(|shell| shell.label()).collect();
    for (i, slot) in cfg.interface.startup_sessions.iter_mut().enumerate() {
        let y = 130. + 29. * i as f32;
        let name = if l == Language::English {
            format!("Session &{}:", i + 1)
        } else {
            format!("会话 {}:", i + 1)
        };
        s.caption(12., y + 11.5, &name);
        let r = s.pref(90., y);
        if cfg.interface.startup_shell {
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
            s.inactive_field(
                r,
                "",
                true,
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
            "关闭标签时显示确认对话框",
        ),
        &mut cfg.interface.confirm_tab,
    );
    s.pref_check(
        319.,
        l.pick(
            "Show close &window confirmation dialog",
            "关闭窗口时显示确认对话框",
        ),
        &mut cfg.interface.confirm_quit,
    );
}

fn local_defaults(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Local Shell", "本地终端"), 9., 106.);
    s.caption(12., 52., l.pick("&Shell:", "默认终端:"));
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
    s.caption(12., 82., l.pick("&Directory:", "启动目录:"));
    s.path_with_hint(
        s.pref(90., 70.),
        &mut cfg.start_dir,
        true,
        l.pick("Home  ~", "主目录  ~"),
    );
}

fn tabs(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Tab Features", "标签功能"), 9., 259.);
    s.caption(
        12.,
        48.,
        l.pick("Activate the tab after &closing:", "关闭后激活标签:"),
    );
    s.fixed(
        s.pref(12., 62.),
        l.pick("Activate the adjacent tab", "激活相邻标签"),
        true,
    );
    s.caption(
        12.,
        99.,
        l.pick("Activate the tab after &hovering:", "悬停后激活标签:"),
    );
    s.fixed_number(s.pref(12., 113.), l.pick("Disabled", "禁用"), s.note());
    s.caption(
        12.,
        151.,
        l.pick("&Show the tab number on tabs:", "在标签上显示编号:"),
    );
    if let Some(i) = s.combo(
        s.pref(12., 165.),
        &[
            l.pick("First nine tabs", "前九个标签"),
            l.pick("All tabs", "所有标签"),
            l.pick("None", "不显示"),
        ],
        cfg.interface.numbers as usize,
    ) {
        cfg.interface.numbers = [TabNumbers::FirstNine, TabNumbers::All, TabNumbers::None][i];
    }
    s.caption(12., 205.5, l.pick("Tab text &elide mode:", "文本省略方式:"));
    s.fixed(s.pref(162., 194.), l.pick("Elide right", "省略右侧"), true);
    s.caption(12., 235., l.pick("Tab thumbnail radio:", "标签缩略图比例:"));
    s.fixed_number(s.pref(162., 223.), "40 %", s.note());
    s.group_box(l.pick("Mouse Actions", "鼠标操作"), 265., 389.);
    for (y, name, v) in [
        (
            296.,
            l.pick("&Double click:", "双击:"),
            &mut cfg.interface.double_click,
        ),
        (
            325.,
            l.pick("&Middle click:", "中键:"),
            &mut cfg.interface.middle_click,
        ),
    ] {
        s.caption(12., y + 11.5, name);
        if let Some(i) = s.combo(
            s.pref(112., y),
            &[
                l.pick("Rename tab", "重命名标签"),
                l.pick("Close tab", "关闭标签"),
                l.pick("No action", "无操作"),
            ],
            *v as usize,
        ) {
            *v = [TabAction::Rename, TabAction::Close, TabAction::None][i];
        }
    }
    s.caption(19., 365.5, l.pick("&Right click:", "右键:"));
    s.fixed(s.pref(112., 354.), l.pick("Show menu", "显示菜单"), true);
}

pub(in crate::ui::dialogs) fn preferences(
    ui: &mut Ui,
    p: Palette,
    cfg: &mut Settings,
    page: &mut Page,
    error: &str,
    form: &mut AssistantForm,
) {
    let l = Language::current(ui.ctx());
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
    ];
    let height = (ui.ctx().content_rect().height() - 80.).clamp(160., 528.)
        - if error.is_empty() { 0. } else { 44. };
    let width: f32 = if l == Language::English { 198. } else { 189. };
    let tree = vec2(width.min((ui.available_width() * 0.36).round()), height);
    columns(ui, p, tree, page, &pages, |ui, page| {
        let s = &mut Sheet::new(
            ui,
            p,
            match page {
                General => 356.,
                Tabs => 389.,
                Completion => 442.,
                Assistant => assistant::HEIGHT,
                Terminal | Text => 351.,
                _ => 285.,
            },
        );
        match page {
            General => application(s, cfg),
            LocalDefaults => local_defaults(s, cfg),
            Appearance => appearance(s, cfg),
            Tabs => tabs(s, cfg),
            Assistant => form.show(s, &mut cfg.ai),
            _ => pages::show(s, cfg, page),
        }
    });
}
