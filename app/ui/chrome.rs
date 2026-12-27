use super::{docks::Panel, widgets::*, *};
use egui::{Align2, CentralPanel, Frame, Rect, RichText, Ui, pos2, vec2};
use egui_phosphor::regular as ico;

mod search;
mod session_menu;
mod tabs;

impl TerminalApp {
    pub(super) fn chrome(&mut self, ctx: &Context, p: Palette, pending: &mut Option<Command>) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(p.panel))
            .show(ctx, |ui| {
                let mut area = ui.max_rect();
                if self.docks.layout.menu {
                    let menu = top(&mut area, 33.);
                    self.menubar(ui, p, menu, pending);
                }
                let status = self.docks.layout.status.then(|| bottom(&mut area, 28.));
                if self.docks.layout.quick {
                    let quick = bottom(&mut area, 28.);
                    self.quickbar(ui, p, quick, pending);
                }
                if self.find.is_some() {
                    let find = bottom(&mut area, 43.);
                    self.searchbar(ui, p, find);
                }
                self.work_area(ui, p, area, pending);
                if let Some(status) = status {
                    self.status(ui, p, status, pending);
                }
                self.reveal_tab = false;
            });
    }

    pub(super) fn layout_menu(&self, ui: &mut Ui, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        use Command::*;
        menu_items(
            ui,
            pending,
            &[
                (
                    lang.pick("Toggle Left Sidebar    ⌘B", "切换左侧窗格    ⌘B"),
                    ToggleSidebar,
                ),
                (
                    lang.pick("Toggle Right Sidebar", "切换右侧窗格"),
                    ToggleRight,
                ),
                (
                    lang.pick("Toggle Bottom Panel    ⇧⌘B", "切换底部窗格    ⇧⌘B"),
                    ToggleBottom,
                ),
            ],
        );
        ui.separator();
        let mut toggle = |ui: &mut Ui, label: &str, mut checked: bool, cmd| {
            if ui.checkbox(&mut checked, label).changed() {
                *pending = Some(cmd);
                ui.close();
            }
        };
        for panel in Panel::ALL {
            toggle(
                ui,
                panel.label(lang),
                self.docks.layout.visible[panel as usize],
                TogglePanel(panel),
            );
        }
        toggle(
            ui,
            lang.pick("Quick Bar", "快捷栏"),
            self.docks.layout.quick,
            ToggleQuick,
        );
        ui.separator();
        menu_items(
            ui,
            pending,
            &[
                (lang.pick("Sender", "发送"), ShowSender),
                ("Shell", ShowShell),
                (
                    lang.pick("Preferences...    ⌘,", "偏好设置…    ⌘,"),
                    Settings,
                ),
            ],
        );
    }

    fn menubar(&self, ui: &mut Ui, p: Palette, r: Rect, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        use Command::*;
        let ui = &mut sub_ui(ui, r, "wind-menu");
        rule(
            ui,
            p,
            Rect::from_min_size(r.left_bottom() - vec2(0., 1.), vec2(r.width(), 1.)),
        );
        if p.dark {
            for (dy, gray) in [(0., 0), (0.5, 15)] {
                ui.painter().rect_filled(
                    Rect::from_min_size(r.min + vec2(0., dy), vec2(r.width(), 0.5)),
                    0.,
                    egui::Color32::from_gray(gray),
                );
            }
        }
        let menus: [(&str, &[(&str, Command)]); 10] = [
            (lang.pick("Session", "会话"), &[]),
            (
                lang.pick("Edit", "编辑"),
                &[
                    (lang.pick("Copy    ⌘C", "复制    ⌘C"), Copy),
                    (lang.pick("Paste    ⌘V", "粘贴    ⌘V"), Paste),
                    (
                        lang.pick("Clear Scrollback    ⌘K", "清除回滚历史    ⌘K"),
                        Clear,
                    ),
                ],
            ),
            (
                lang.pick("Search", "搜索"),
                &[(lang.pick("Find...    ⌘F", "查找…    ⌘F"), Find)],
            ),
            (
                lang.pick("Selection", "选择"),
                &[
                    (lang.pick("Select All    ⌘A", "全选    ⌘A"), SelectAll),
                    (
                        lang.pick("Copy Selection    ⌘C", "复制选中内容    ⌘C"),
                        Copy,
                    ),
                ],
            ),
            (
                lang.pick("Goto", "转到"),
                &[
                    (lang.pick("First Line", "首行"), ScrollTop),
                    (lang.pick("Last Line", "末行"), ScrollBottom),
                    (
                        lang.pick("Next Tab    ⌃Tab", "下一个标签页    ⌃Tab"),
                        Cycle(1),
                    ),
                    (
                        lang.pick("Previous Tab    ⇧⌃Tab", "上一个标签页    ⇧⌃Tab"),
                        Cycle(-1),
                    ),
                    (lang.pick("Next Pane    ⌘]", "下一个窗格    ⌘]"), NextPane),
                ],
            ),
            (
                lang.pick("View", "查看"),
                &[
                    (lang.pick("Zoom In    ⌘+", "放大    ⌘+"), Zoom(1)),
                    (lang.pick("Zoom Out    ⌘−", "缩小    ⌘−"), Zoom(-1)),
                    (lang.pick("Actual Size    ⌘0", "实际大小    ⌘0"), Zoom(0)),
                    (
                        lang.pick("Toggle Timestamp", "显示或隐藏时间戳"),
                        ToggleTime,
                    ),
                    (
                        lang.pick("Toggle Line Numbers", "显示或隐藏行号"),
                        ToggleNumbers,
                    ),
                ],
            ),
            (
                lang.pick("Mode", "模式"),
                &[
                    (lang.pick("Focus Mode    ⇧⌘F", "专注模式    ⇧⌘F"), FocusMode),
                    (
                        lang.pick("Focus Mode Settings...", "专注模式设置…"),
                        FocusSettings,
                    ),
                    (lang.pick("Toggle Full Screen", "切换全屏"), Fullscreen),
                ],
            ),
            (
                lang.pick("Tool", "工具"),
                &[
                    (lang.pick("Sender", "发送"), ShowSender),
                    ("Shell", ShowShell),
                    (
                        lang.pick("Preferences...    ⌘,", "偏好设置…    ⌘,"),
                        Settings,
                    ),
                ],
            ),
            (
                lang.pick("Window", "窗口"),
                &[
                    (
                        lang.pick("Split Vertically    ⌘D", "左右分屏    ⌘D"),
                        Split(Axis::Across),
                    ),
                    (
                        lang.pick("Split Horizontally    ⇧⌘D", "上下分屏    ⇧⌘D"),
                        Split(Axis::Down),
                    ),
                    (
                        lang.pick(
                            "Maximize or Restore Pane    ⌘Enter",
                            "最大化或还原窗格    ⌘回车",
                        ),
                        Maximize,
                    ),
                    (lang.pick("Toggle Full Screen", "切换全屏"), Fullscreen),
                ],
            ),
            (
                lang.pick("Help", "帮助"),
                &[(
                    lang.pick("Keyboard Shortcuts    ⌘/", "键盘快捷键    ⌘/"),
                    Help,
                )],
            ),
        ];
        let y = r.center().y;
        let english = lang == crate::Language::English;
        let mut x = r.left() + 4.;
        for (n, (label, actions)) in menus.iter().enumerate() {
            let width = if english {
                (label.len() as f32 * 7.1875).ceil() + 14.
            } else {
                37.
            };
            let center = pos2(x + width * 0.5, y);
            x += width;
            let button = hit(ui, Rect::from_center_size(center, vec2(width, 28.)), label);
            let popup = egui::Popup::menu(&button);
            if button.hovered() || popup.is_open() {
                ui.painter().rect_filled(button.rect, 0., p.hover);
            }
            text(
                ui,
                center - vec2(0., 0.5),
                Align2::CENTER_CENTER,
                label,
                12.,
                p.text,
            );
            if n == 0 {
                self.session_menu(popup, p, pending);
                continue;
            }
            popup.show(|ui| {
                menu_items(ui, pending, actions);
                match n {
                    5 => {
                        ui.separator();
                        self.layout_menu(ui, pending);
                    }
                    7 => {
                        ui.separator();
                        self.transfer_items(ui, pending);
                    }
                    9 => {
                        ui.separator();
                        ui.hyperlink_to(
                            lang.pick("WindTerm Project", "WindTerm 项目"),
                            "https://github.com/kingToolbox/WindTerm",
                        );
                    }
                    _ => (),
                }
            });
        }
        let right = |x| pos2(r.right() - x, y);
        // On a narrow window retain all four tools as icon buttons.
        let compact = r.right() - x < if english { 236. } else { 184. };
        let (focus_x, focus_width, tunnel_x, tunnel_width, find_x) = if compact {
            (44., 24., 71., 24., 98.)
        } else if english {
            (79., 98., 172., 74., 224.)
        } else {
            (68., 78., 132., 49., 170.)
        };
        let layout = tool(
            ui,
            p,
            right(17.),
            ico::BROWSER,
            lang.pick("Window Layout", "窗口布局"),
            13.,
        );
        egui::Popup::menu(&layout).show(|ui| self.layout_menu(ui, pending));
        let focus = hit(
            ui,
            Rect::from_center_size(right(focus_x), vec2(focus_width, 24.)),
            lang.pick("Focus Mode", "专注模式"),
        );
        if focus.clicked() {
            *pending = Some(FocusMode);
        }
        let ink = if self.focus_mode.active() {
            p.on_accent
        } else {
            p.text
        };
        if self.focus_mode.active() || focus.hovered() {
            ui.painter().rect_filled(
                focus.rect,
                0.,
                if self.focus_mode.active() {
                    p.accent
                } else {
                    p.hover
                },
            );
        }
        icons::draw(
            ui,
            right(if compact {
                focus_x
            } else if english {
                119.
            } else {
                93.
            }) - vec2(0., 0.5),
            icons::Symbol::Focus,
            if self.focus_mode.active() {
                ink
            } else {
                p.muted
            },
        );
        if compact {
            focus.on_hover_text(lang.pick("Focus Mode", "专注模式"));
        } else {
            text(
                ui,
                right(if english { 109. } else { 60. }),
                if english {
                    Align2::LEFT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                lang.pick("Focus Mode", "专注模式"),
                12.,
                ink,
            );
        }
        let tunnels = hit(
            ui,
            Rect::from_center_size(right(tunnel_x), vec2(tunnel_width, 24.)),
            lang.pick("Tunnels", "隧道"),
        );
        icons::draw(
            ui,
            right(if compact {
                tunnel_x
            } else if english {
                199.
            } else {
                145.
            }) - vec2(0., 0.5),
            icons::Symbol::Tunnels,
            p.muted,
        );
        if compact {
            tunnels.clone().on_hover_text(lang.pick("Tunnels", "隧道"));
        } else {
            text(
                ui,
                right(if english { 189. } else { 124. }),
                if english {
                    Align2::LEFT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                lang.pick("Tunnels", "隧道"),
                12.,
                p.text,
            );
        }
        egui::Popup::menu(&tunnels).show(|ui| {
            ui.label(lang.pick(
                "Use a host alias from your SSH configuration to open a tunnel.",
                "可通过系统 SSH 配置中的主机别名使用隧道。",
            ));
            menu_items(
                ui,
                pending,
                &[(lang.pick("New SSH Session...", "新建 SSH 会话…"), Connect)],
            );
        });
        if tool(
            ui,
            p,
            right(find_x),
            ico::MAGNIFYING_GLASS,
            lang.pick("Find    ⌘F", "查找    ⌘F"),
            13.,
        )
        .clicked()
        {
            *pending = Some(Find);
        }
    }

    fn transfer_items(&self, ui: &mut Ui, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        match self.desk.active().map(|v| &v.target) {
            Some(target) if target.sftp_source().is_some() => menu_items(
                ui,
                pending,
                &[(lang.pick("Open SFTP", "打开 SFTP"), Command::Sftp)],
            ),
            Some(Target::Remote(Protocol::Sftp, _)) => menu_items(
                ui,
                pending,
                &[
                    (lang.pick("Upload File...", "上传文件…"), Command::Upload),
                    (
                        lang.pick("Download File...", "下载文件…"),
                        Command::Download,
                    ),
                ],
            ),
            _ => menu_items(
                ui,
                pending,
                &[(
                    lang.pick("New SSH / SFTP Session...", "新建 SSH / SFTP 会话…"),
                    Command::Connect,
                )],
            ),
        }
    }

    fn quickbar(&self, ui: &mut Ui, p: Palette, rect: Rect, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        let ui = &mut sub_ui(ui, rect, "quick");
        rule(ui, p, Rect::from_min_size(rect.min, vec2(rect.width(), 1.)));
        let pivot = rect.left_center() + vec2(26., 0.);
        let button = hit(
            ui,
            Rect::from_center_size(pivot, vec2(36., 24.)),
            lang.pick("Quick", "快速"),
        );
        if button.hovered() {
            ui.painter().rect_filled(button.rect, 0., p.hover);
        }
        let ink = if p.dark {
            p.muted
        } else {
            theme::hex(0xff0016)
        };
        icons::draw(ui, pivot - vec2(1., 0.), icons::Symbol::Tray, ink);
        egui::Popup::menu(&button).show(|ui| self.session_items(ui, pending));
        let config = tool(
            ui,
            p,
            rect.right_center() - vec2(29., 0.),
            ico::GEAR_SIX,
            lang.pick("Configure Quick Bar", "快捷栏配置"),
            12.,
        );
        egui::Popup::menu(&config).show(|ui| self.layout_menu(ui, pending));
        if tool(
            ui,
            p,
            rect.right_center() - vec2(10., 0.),
            ico::X,
            lang.pick("Close Quick Bar", "关闭快捷栏"),
            10.,
        )
        .clicked()
        {
            *pending = Some(Command::ToggleQuick);
        }
    }

    fn status(&self, ui: &mut Ui, p: Palette, r: Rect, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        let ui = &mut sub_ui(ui, r, "status");
        let y = r.center().y + 0.5;
        let main = self
            .desk
            .current(Group::Main)
            .map(|t| &self.desk.panes[&t.active]);
        let found = self.find.as_ref().filter(|f| !f.query.is_empty());
        let count = found
            .and_then(|f| f.count)
            .map(|n| crate::language::local_format!(lang, "{n} matches", "找到 {n} 个"));
        let (message, color) = if let Some(f) = found {
            let (msg, bg) = if f.miss {
                (lang.pick("No matches", "未找到"), p.danger)
            } else {
                (
                    count.as_deref().unwrap_or(lang.pick("Found", "已找到")),
                    p.accent,
                )
            };
            ui.painter().rect_filled(r, 0., bg);
            (msg, p.on_accent)
        } else if main.is_some_and(|v| !v.live()) {
            (lang.pick("Disconnected", "已断开"), p.amber)
        } else {
            (lang.pick("Ready", "就绪"), p.text)
        };
        text(
            ui,
            pos2(r.left() + 22., y),
            Align2::LEFT_CENTER,
            message,
            12.,
            color,
        );
        let english = lang == crate::Language::English;
        let mut x = r.right() - 20.;
        let lock = hit(
            ui,
            Rect::from_center_size(
                pos2(x - if english { 53. } else { 25. }, y),
                vec2(if english { 109. } else { 60. }, 22.),
            ),
            lang.pick("Lock Screen", "锁屏"),
        );
        icons::color_symbol(
            ui,
            pos2(x - if english { 99. } else { 42. }, y + 0.5),
            icons::ColorSymbol::Emoji('🔒'),
            ico::LOCK_KEY,
            p.amber,
        );
        text(
            ui,
            pos2(x - 4.375, y),
            Align2::RIGHT_CENTER,
            lang.pick("Lock Screen", "锁屏"),
            12.,
            color,
        );
        egui::Popup::menu(&lock).show(|ui| {
            ui.label(lang.pick("Press ⌃⌘Q to lock your Mac.", "按 ⌃⌘Q 锁定 macOS 屏幕。"));
        });
        x -= if english { 137. } else { 75. };
        if r.width() > 735. {
            let link = Rect::from_center_size(pos2(x - 65., y), vec2(138., 22.));
            if hit(ui, link, "WindTerm Issues")
                .on_hover_text(lang.pick(
                    "Report an issue with the original WindTerm",
                    "上游 WindTerm 问题跟踪",
                ))
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/kingToolbox/WindTerm/issues",
                ));
            }
            icons::color_symbol(
                ui,
                link.left_center() + vec2(15., 0.),
                icons::ColorSymbol::Emoji('🐛'),
                ico::BUG,
                p.amber,
            );
            text(
                ui,
                link.right_center() - vec2(0., 0.5),
                Align2::RIGHT_CENTER,
                "WindTerm Issues",
                12.,
                if found.is_some() { color } else { p.accent },
            );
            x -= if english { 149. } else { 154. };
        }
        let date = chrono::Local::now().format("%Y/%-m/%-d %H:%M").to_string();
        x = text(
            ui,
            pos2(x, y - 0.5),
            Align2::RIGHT_CENTER,
            &date,
            12.,
            color,
        )
        .left()
            - 24.;
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        if let Some(pane) = main
            && let Ok(session) = &pane.session
        {
            let (row, col) = session.lines.cursor;
            let sz = session.size;
            let system = if matches!(pane.target, Target::Local(..)) {
                std::env::consts::OS
            } else {
                pane.target.kind(lang)
            };
            let fields = [
                system.into(),
                crate::language::local_format!(lang, "Ln {row}  Ch {col}", "行 {row}  字符 {col}"),
                crate::language::local_format!(
                    lang,
                    "Window {}×{}",
                    "窗口 {}×{}",
                    sz.num_lines,
                    sz.num_cols
                ),
                lang.pick("Remote Mode", "远程模式").into(),
            ];
            for field in fields {
                if x < 130. {
                    break;
                }
                let label = text(ui, pos2(x, y), Align2::RIGHT_CENTER, &field, 12., color);
                if hit(ui, label, &field)
                    .on_hover_text(lang.pick("Terminal Settings    ⌘,", "终端设置    ⌘,"))
                    .clicked()
                {
                    *pending = Some(Command::Settings);
                }
                x = label.left() - 26.;
            }
        }
    }
    pub(super) fn notice(&mut self, ctx: &Context, p: Palette) {
        if let Some((message, at)) = &self.notice {
            if at.elapsed() >= Duration::from_secs(3) {
                self.notice = None;
                return;
            }
            ctx.request_repaint_after(Duration::from_secs(3).saturating_sub(at.elapsed()));
            egui::Area::new("notice".into())
                .order(egui::Order::Tooltip)
                .anchor(Align2::CENTER_BOTTOM, vec2(0., -49.))
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::popup(ui.style())
                        .fill(p.raised)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_max_width(460.);
                            ui.label(RichText::new(message).color(p.text));
                        });
                });
        }
    }
}
