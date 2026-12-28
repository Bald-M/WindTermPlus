use super::*;

// macOS keeps the main window's two-row shadow when it moves to a 1x
// screen. Zooming inside the app leaves the backing scale unchanged.
fn downsampled_menu_shadow(ctx: &egui::Context) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let native = ctx.native_pixels_per_point();
    let key = egui::Id::new(("menu-shadow", ctx.viewport_id()));
    let retina = ctx.data_mut(|data| {
        let seen = data.get_temp_mut_or_default::<bool>(key);
        *seen |= native == Some(2.);
        *seen
    });
    retina && native == Some(1.) && ctx.pixels_per_point() == 1.
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn menu_shadow_distinguishes_a_cold_start_from_a_display_change() {
    let ctx = egui::Context::default();
    for (scale, expected) in [
        (1., false),
        (2., false),
        (1., true),
        (1., true),
        (2., false),
    ] {
        let mut raw = egui::RawInput::default();
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let _ = ctx.run(raw, |ctx| {
            assert_eq!(downsampled_menu_shadow(ctx), expected);
        });
    }
}

impl TerminalApp {
    pub(super) fn menubar(&self, ui: &mut Ui, p: Palette, r: Rect, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        use Command::*;
        let ui = &mut sub_ui(ui, r, "wind-menu");
        rule(
            ui,
            p,
            Rect::from_min_size(r.left_bottom() - vec2(0., 1.), vec2(r.width(), 1.)),
        );
        if downsampled_menu_shadow(ui.ctx()) {
            let shade = egui::Color32::from_gray(p.panel.r().saturating_sub(26));
            ui.painter()
                .rect_filled(r.with_max_y(r.top() + 1.), 0., shade);
        } else {
            title_shadow(ui, r, p.panel.r());
        }
        let menus: [(&str, &[(&str, Command)]); 10] = [
            (lang.pick("Session", "会话"), &[]),
            (
                lang.pick("Edit", "编辑"),
                &[
                    (
                        lang.pick("Edit Command    ⌘L", "编辑命令    ⌘L"),
                        FocusCommandBar,
                    ),
                    (lang.pick("AI Command...", "AI 命令…"), Assistant),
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
                (label.len() as f32 * theme::UI_ADVANCE).ceil() + 14.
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
                p.tool_ink()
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
            p.tool_ink(),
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

    pub(super) fn transfer_items(&self, ui: &mut Ui, pending: &mut Option<Command>) {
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
}
