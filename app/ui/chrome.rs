use super::{docks::Panel, widgets::*, *};
use egui::{Align2, CentralPanel, Frame, Rect, RichText, Ui, pos2, vec2};
use egui_phosphor::regular as ico;

mod search;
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
                    let quick = bottom(&mut area, self.command_bar.height(self.desk.active_id()));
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
        use Command::*;
        menu_items(
            ui,
            pending,
            &[
                ("切换左侧窗格    ⌘B", ToggleSidebar),
                ("切换右侧窗格", ToggleRight),
                ("切换底部窗格    ⇧⌘B", ToggleBottom),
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
                panel.label(),
                self.docks.layout.visible[panel as usize],
                TogglePanel(panel),
            );
        }
        toggle(
            ui,
            "快捷栏与命令输入框",
            self.docks.layout.quick,
            ToggleQuick,
        );
        ui.separator();
        menu_items(
            ui,
            pending,
            &[
                ("发送", ShowSender),
                ("Shell", ShowShell),
                ("偏好设置…    ⌘,", Settings),
            ],
        );
    }

    fn menubar(&self, ui: &mut Ui, p: Palette, r: Rect, pending: &mut Option<Command>) {
        use Command::*;
        let ui = &mut sub_ui(ui, r, "wind-menu");
        rule(
            ui,
            p,
            Rect::from_min_size(r.left_bottom() - vec2(0., 1.), vec2(r.width(), 1.)),
        );
        let menus: [(&str, &[(&str, Command)]); 10] = [
            (
                "会话",
                &[
                    ("新建会话…    ⌘N", Connect),
                    ("新建本地终端    ⌘T", New),
                    ("在文件夹中打开…    ⌘O", Folder),
                ],
            ),
            (
                "编辑",
                &[
                    ("编辑命令    ⌘L", FocusCommandBar),
                    ("复制    ⌘C", Copy),
                    ("粘贴    ⌘V", Paste),
                    ("清除回滚历史    ⌘K", Clear),
                ],
            ),
            ("搜索", &[("查找…    ⌘F", Find)]),
            (
                "选择",
                &[("全选    ⌘A", SelectAll), ("复制选中内容    ⌘C", Copy)],
            ),
            (
                "转到",
                &[
                    ("首行", ScrollTop),
                    ("末行", ScrollBottom),
                    ("下一个标签页    ⌃Tab", Cycle(1)),
                    ("上一个标签页    ⇧⌃Tab", Cycle(-1)),
                    ("下一个窗格    ⌘]", NextPane),
                ],
            ),
            (
                "查看",
                &[
                    ("放大    ⌘+", Zoom(1)),
                    ("缩小    ⌘−", Zoom(-1)),
                    ("实际大小    ⌘0", Zoom(0)),
                    ("显示或隐藏时间戳", ToggleTime),
                    ("显示或隐藏行号", ToggleNumbers),
                ],
            ),
            (
                "模式",
                &[
                    ("专注模式    ⇧⌘F", FocusMode),
                    ("专注模式设置…", FocusSettings),
                    ("切换全屏", Fullscreen),
                ],
            ),
            (
                "工具",
                &[
                    ("发送", ShowSender),
                    ("Shell", ShowShell),
                    ("偏好设置…    ⌘,", Settings),
                ],
            ),
            (
                "窗口",
                &[
                    ("左右分屏    ⌘D", Split(Axis::Across)),
                    ("上下分屏    ⇧⌘D", Split(Axis::Down)),
                    ("最大化或还原窗格    ⌘回车", Maximize),
                    ("切换全屏", Fullscreen),
                ],
            ),
            ("帮助", &[("键盘快捷键    ⌘/", Help)]),
        ];
        let y = r.center().y;
        for (n, (label, actions)) in menus.iter().enumerate() {
            let center = pos2(r.left() + 22.5 + n as f32 * 37., y);
            let button = hit(ui, Rect::from_center_size(center, vec2(37., 28.)), label);
            let popup = egui::Popup::menu(&button);
            if button.hovered() || popup.is_open() {
                ui.painter().rect_filled(button.rect, 0., p.hover);
            }
            text(ui, center, Align2::CENTER_CENTER, label, 12., p.text);
            popup.show(|ui| {
                menu_items(ui, pending, actions);
                match *label {
                    "查看" => {
                        ui.separator();
                        self.layout_menu(ui, pending);
                    }
                    "会话" => {
                        ui.separator();
                        let current = self.desk.active_id();
                        let live = self.desk.active().is_some_and(Pane::live);
                        for (label, available, action) in [
                            ("断开会话", live, current.map(Disconnect)),
                            ("重新连接会话", !live, current.map(Reconnect)),
                        ] {
                            if ui
                                .add_enabled(
                                    available && action.is_some(),
                                    egui::Button::new(label),
                                )
                                .clicked()
                            {
                                *pending = action;
                                ui.close();
                            }
                        }
                        ui.separator();
                        ui.menu_button("打开会话", |ui| self.session_items(ui, pending));
                        menu_items(ui, pending, &[("偏好设置…    ⌘,", Settings)]);
                        ui.separator();
                        menu_items(
                            ui,
                            pending,
                            &[
                                ("关闭当前窗格    ⌘W", ClosePane),
                                ("关闭标签页    ⇧⌘W", CloseTab),
                                ("退出    ⌘Q", Quit),
                            ],
                        );
                    }
                    "工具" => {
                        ui.separator();
                        self.transfer_items(ui, pending);
                    }
                    "帮助" => {
                        ui.separator();
                        ui.hyperlink_to("WindTerm 项目", "https://github.com/kingToolbox/WindTerm");
                    }
                    _ => (),
                }
            });
        }
        let right = |x| pos2(r.right() - x, y);
        let layout = tool(ui, p, right(17.), ico::BROWSER, "窗口布局", 13.);
        egui::Popup::menu(&layout).show(|ui| self.layout_menu(ui, pending));
        let focus = hit(
            ui,
            Rect::from_center_size(right(68.), vec2(78., 24.)),
            "专注模式",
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
        text(
            ui,
            right(93.),
            Align2::CENTER_CENTER,
            ico::FRAME_CORNERS,
            13.,
            ink,
        );
        text(ui, right(60.), Align2::CENTER_CENTER, "专注模式", 12., ink);
        let tunnels = hit(
            ui,
            Rect::from_center_size(right(132.), vec2(49., 24.)),
            "隧道",
        );
        text(
            ui,
            right(145.),
            Align2::CENTER_CENTER,
            ico::GIT_BRANCH,
            12.,
            p.muted,
        );
        text(ui, right(124.), Align2::CENTER_CENTER, "隧道", 12., p.text);
        egui::Popup::menu(&tunnels).show(|ui| {
            ui.label("可通过系统 SSH 配置中的主机别名使用隧道。");
            menu_items(ui, pending, &[("新建 SSH 会话…", Connect)]);
        });
        if tool(ui, p, right(170.), ico::MAGNIFYING_GLASS, "查找    ⌘F", 13.).clicked() {
            *pending = Some(Find);
        }
    }

    fn transfer_items(&self, ui: &mut Ui, pending: &mut Option<Command>) {
        match self.desk.active().map(|v| &v.target) {
            Some(Target::Remote(Protocol::Ssh, _)) => {
                menu_items(ui, pending, &[("打开 SFTP", Command::Sftp)])
            }
            Some(Target::Remote(Protocol::Sftp, _)) => menu_items(
                ui,
                pending,
                &[
                    ("上传文件…", Command::Upload),
                    ("下载文件…", Command::Download),
                ],
            ),
            _ => menu_items(ui, pending, &[("新建 SSH / SFTP 会话…", Command::Connect)]),
        }
    }

    fn quickbar(&mut self, ui: &mut Ui, p: Palette, rect: Rect, pending: &mut Option<Command>) {
        let ui = &mut sub_ui(ui, rect, "quick");
        rule(ui, p, Rect::from_min_size(rect.min, vec2(rect.width(), 1.)));
        let pivot = rect.left_center() + vec2(26., 0.);
        let button = hit(ui, Rect::from_center_size(pivot, vec2(36., 24.)), "快速");
        if button.hovered() {
            ui.painter().rect_filled(button.rect, 0., p.hover);
        }
        let mark = |points: &[(f32, f32)], color| {
            ui.painter().add(egui::Shape::convex_polygon(
                points.iter().map(|&(x, y)| pivot + vec2(x, y)).collect(),
                color,
                egui::Stroke::NONE,
            ));
        };
        let ink = if p.dark {
            p.muted
        } else {
            theme::hex(0xff0016)
        };
        mark(
            &[(-7., -7.), (7., -7.), (7., 7.), (-7., 7.), (-7., -7.)],
            ink,
        );
        mark(&[(-7., -6.), (4., -4.), (4., 4.), (-7., 6.)], p.panel);
        mark(&[(-5., -4.), (2., -3.), (2., 3.), (-5., 4.)], ink);
        egui::Popup::menu(&button).show(|ui| self.session_items(ui, pending));
        let command = Rect::from_min_max(rect.min + vec2(48., 0.), rect.max - vec2(46., 0.));
        self.command_bar(ui, p, command);
        let config = tool(
            ui,
            p,
            rect.right_center() - vec2(29., 0.),
            ico::GEAR_SIX,
            "快捷栏配置",
            12.,
        );
        egui::Popup::menu(&config).show(|ui| self.layout_menu(ui, pending));
        if tool(
            ui,
            p,
            rect.right_center() - vec2(10., 0.),
            ico::X,
            "关闭快捷栏与命令输入框",
            10.,
        )
        .clicked()
        {
            *pending = Some(Command::ToggleQuick);
        }
    }

    fn status(&self, ui: &mut Ui, p: Palette, r: Rect, pending: &mut Option<Command>) {
        let ui = &mut sub_ui(ui, r, "status");
        let y = r.center().y;
        let main = self
            .desk
            .current(Group::Main)
            .map(|t| &self.desk.panes[&t.active]);
        let found = self.find.as_ref().filter(|f| !f.query.is_empty());
        let count = found.and_then(|f| f.count).map(|n| format!("找到 {n} 个"));
        let (message, color) = if let Some(f) = found {
            let (msg, bg) = if f.miss {
                ("未找到", p.danger)
            } else {
                (count.as_deref().unwrap_or("已找到"), p.accent)
            };
            ui.painter().rect_filled(r, 0., bg);
            (msg, p.on_accent)
        } else if main.is_some_and(|v| !v.live()) {
            ("已断开", p.amber)
        } else {
            ("就绪", p.text)
        };
        text(
            ui,
            pos2(r.left() + 22., y),
            Align2::LEFT_CENTER,
            message,
            12.,
            color,
        );
        let mut x = r.right() - 20.;
        let lock = hit(
            ui,
            Rect::from_center_size(pos2(x - 25., y), vec2(60., 22.)),
            "锁屏",
        );
        text(
            ui,
            pos2(x - 43., y),
            Align2::CENTER_CENTER,
            ico::LOCK_KEY,
            15.,
            p.amber,
        );
        text(
            ui,
            pos2(x - 5., y),
            Align2::RIGHT_CENTER,
            "锁屏",
            12.,
            color,
        );
        egui::Popup::menu(&lock).show(|ui| {
            ui.label("按 ⌃⌘Q 锁定 macOS 屏幕。");
        });
        x -= 75.;
        if r.width() > 735. {
            let link = Rect::from_center_size(pos2(x - 65., y), vec2(138., 22.));
            if hit(ui, link, "WindTerm Issues")
                .on_hover_text("上游 WindTerm 问题跟踪")
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/kingToolbox/WindTerm/issues",
                ));
            }
            text(
                ui,
                link.left_center() + vec2(7., 0.),
                Align2::CENTER_CENTER,
                ico::BUG,
                14.,
                p.amber,
            );
            text(
                ui,
                link.right_center(),
                Align2::RIGHT_CENTER,
                "WindTerm Issues",
                12.,
                if found.is_some() { color } else { p.accent },
            );
            x -= 154.;
        }
        let date = chrono::Local::now().format("%Y/%-m/%-d %H:%M").to_string();
        x = text(ui, pos2(x, y), Align2::RIGHT_CENTER, &date, 12., color).left() - 24.;
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        if let Some(pane) = main
            && let Ok(session) = &pane.session
        {
            let (row, col) = session.lines.cursor;
            let sz = session.size;
            let system = if matches!(pane.target, Target::Local(..)) {
                std::env::consts::OS
            } else {
                pane.target.kind()
            };
            let fields = [
                system.into(),
                format!("行 {row}  字符 {col}"),
                format!("窗口 {}×{}", sz.num_lines, sz.num_cols),
                "远程模式".into(),
            ];
            for field in fields {
                if x < 130. {
                    break;
                }
                let label = text(ui, pos2(x, y), Align2::RIGHT_CENTER, &field, 12., color);
                if hit(ui, label, &field)
                    .on_hover_text("终端设置    ⌘,")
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
