use super::{widgets::*, *};
use egui::{Align2, Frame, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use egui_phosphor::regular as ico;

fn side(ui: &mut Ui, p: Palette, cfg: &Settings, pending: &mut Option<Command>) {
    use Command::*;
    let rect = ui.max_rect();
    let left = rect.left();
    let top = rect.top();
    let right = rect.right();
    let bottom = rect.bottom();
    let brand = Rect::from_min_size(rect.min + vec2(17., 15.), vec2(29., 29.));
    mark(ui, p, brand);
    let word = text(
        ui,
        brand.right_center() + vec2(8., 0.),
        Align2::LEFT_CENTER,
        "WindTerm",
        19.,
        p.text,
    );
    text(
        ui,
        word.right_center() + vec2(3., 0.),
        Align2::LEFT_CENTER,
        "Plus",
        19.,
        p.accent,
    );
    let body = Rect::from_min_max(pos2(left + 13., top + 60.), pos2(right - 13., bottom - 99.));
    let mut content = ui.new_child(UiBuilder::new().max_rect(body));
    let width = content.available_width();
    content.spacing_mut().item_spacing.y = 3.;
    if primary(
        &mut content,
        p,
        &format!("{}   新建连接", ico::PLUS),
        vec2(width, 36.),
    )
    .on_hover_text("SSH 或 SFTP 连接    ⌘N")
    .clicked()
    {
        *pending = Some(Connect);
    }
    content.add_space(19.);
    section(&mut content, p, "快速启动", None);
    if row(
        &mut content,
        p,
        ico::TERMINAL_WINDOW,
        "本地终端",
        &cfg.shell.label(),
    )
    .on_hover_text("打开默认终端    ⌘T")
    .clicked()
    {
        *pending = Some(New);
    }
    if row(&mut content, p, ico::FOLDER_OPEN, "打开文件夹", "⌘O")
        .on_hover_text("以此目录为工作目录")
        .clicked()
    {
        *pending = Some(Folder);
    }
    content.add_space(17.);
    section(&mut content, p, "已保存的连接", Some(cfg.servers.len()));
    if cfg.servers.is_empty() {
        let h = content.available_height().clamp(54., 118.);
        let (area, _) = content.allocate_exact_size(vec2(width, h), Sense::hover());
        let center = area.center();
        if h > 80. {
            text(
                &content,
                center - vec2(0., 24.),
                Align2::CENTER_CENTER,
                ico::HARD_DRIVES,
                27.,
                p.muted,
            );
        }
        text(
            &content,
            center + vec2(0., if h > 80. { 5. } else { -9. }),
            Align2::CENTER_CENTER,
            "还没有保存的连接",
            13.,
            p.muted,
        );
        if hit(
            &mut content,
            Rect::from_center_size(
                center + vec2(0., if h > 80. { 29. } else { 14. }),
                vec2(125., 22.),
            ),
            "添加 SSH 主机",
        )
        .clicked()
        {
            *pending = Some(Connect);
        }
        text(
            &content,
            center + vec2(0., if h > 80. { 29. } else { 14. }),
            Align2::CENTER_CENTER,
            "添加 SSH 主机",
            13.,
            p.accent,
        );
    } else {
        ScrollArea::vertical()
            .id_salt("servers")
            .auto_shrink([false, false])
            .show(&mut content, |ui| {
                for (index, server) in cfg.servers.iter().enumerate() {
                    let response = row(
                        ui,
                        p,
                        if server.protocol == Protocol::Ssh {
                            ico::HARD_DRIVE
                        } else {
                            ico::FOLDERS
                        },
                        server.label(),
                        server.protocol.label(),
                    )
                    .on_hover_text(format!("{}  ·  右键查看更多", server.host));
                    if response.clicked() {
                        *pending = Some(Saved(index, server.protocol));
                    }
                    response.context_menu(|ui| {
                        for (label, cmd) in [
                            ("打开 SSH", Saved(index, Protocol::Ssh)),
                            ("打开 SFTP", Saved(index, Protocol::Sftp)),
                            ("编辑连接…", Edit(index)),
                        ] {
                            if ui.button(label).clicked() {
                                *pending = Some(cmd);
                                ui.close();
                            }
                        }
                    });
                }
            });
    }
    let foot = Rect::from_min_max(
        pos2(left + 13., bottom - 89.),
        pos2(right - 13., bottom - 8.),
    );
    divider(ui, p, Rect::from_min_size(foot.min, vec2(foot.width(), 1.)));
    let mut footer = ui.new_child(UiBuilder::new().max_rect(foot.translate(vec2(0., 5.))));
    footer.spacing_mut().item_spacing.y = 0.;
    if row(&mut footer, p, ico::KEYBOARD, "键盘快捷键", "⌘/").clicked() {
        *pending = Some(Help);
    }
    if row(&mut footer, p, ico::GEAR_SIX, "偏好设置", "⌘,").clicked() {
        *pending = Some(Settings);
    }
    divider(
        ui,
        p,
        Rect::from_min_size(rect.right_top() - vec2(1., 0.), vec2(1., rect.height())),
    );
}

fn section(ui: &mut Ui, p: Palette, name: &str, count: Option<usize>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::hover());
    text(
        ui,
        r.left_center() + vec2(8., 0.),
        Align2::LEFT_CENTER,
        name,
        12.5,
        p.muted,
    );
    if let Some(n) = count {
        text(
            ui,
            r.right_center() - vec2(11., 0.),
            Align2::RIGHT_CENTER,
            &n.to_string(),
            12.,
            p.muted,
        );
    }
}

fn target_icon(target: &Target) -> &'static str {
    match target {
        Target::Local(..) => ico::TERMINAL,
        Target::Remote(Protocol::Ssh, _) => ico::HARD_DRIVE,
        Target::Remote(Protocol::Sftp, _) => ico::FOLDERS,
    }
}

impl TerminalApp {
    pub(super) fn chrome(&mut self, ctx: &Context, p: Palette, pending: &mut Option<Command>) {
        let frame = Frame::NONE.fill(p.panel);
        if self.sidebar_visible(ctx) {
            egui::SidePanel::left("sidebar")
                .resizable(false)
                .exact_width(224.)
                .show_separator_line(false)
                .frame(frame)
                .show(ctx, |ui| side(ui, p, &self.cfg, pending));
        }
        egui::TopBottomPanel::top("toolbar")
            .exact_height(47.)
            .show_separator_line(false)
            .frame(frame)
            .show(ctx, |ui| self.toolbar(ui, p, pending));
        egui::TopBottomPanel::bottom("status")
            .exact_height(31.)
            .show_separator_line(false)
            .frame(frame)
            .show(ctx, |ui| self.status(ui, p, pending));
        if self.find.is_some() {
            egui::TopBottomPanel::top("find")
                .exact_height(46.)
                .frame(frame)
                .show(ctx, |ui| self.searchbar(ui, p));
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, p: Palette, pending: &mut Option<Command>) {
        use Command::*;
        let bar = ui.max_rect();
        let y = bar.center().y;
        divider(
            ui,
            p,
            Rect::from_min_size(bar.left_bottom() - vec2(0., 1.), vec2(bar.width(), 1.)),
        );
        if icon(
            ui,
            p,
            pos2(bar.left() + 22., y),
            ico::SIDEBAR_SIMPLE,
            "切换侧边栏    ⌘B",
        )
        .clicked()
        {
            *pending = Some(ToggleSidebar);
        }
        let mut x = bar.right() - 22.;
        for (glyph, label, cmd) in [
            (ico::MAGNIFYING_GLASS, "查找    ⌘F", Find),
            (ico::ROWS, "上下分屏    ⇧⌘D", Split(Axis::Down)),
            (ico::COLUMNS, "左右分屏    ⌘D", Split(Axis::Across)),
        ] {
            if icon(ui, p, pos2(x, y), glyph, label).clicked() {
                *pending = Some(cmd);
            }
            x -= 34.;
        }
        let divider_x = x + 10.;
        divider(
            ui,
            p,
            Rect::from_center_size(pos2(divider_x, y), vec2(1., 19.)),
        );
        let tab_rect = Rect::from_min_max(
            pos2(bar.left() + 44., bar.top()),
            pos2(divider_x - 67., bar.bottom()),
        );
        let mut list = ui.new_child(UiBuilder::new().max_rect(tab_rect));
        list.set_clip_rect(tab_rect);
        let width = if tab_rect.width() < 245. { 126. } else { 154. };
        let tabs = ScrollArea::horizontal()
            .id_salt("tabs")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut list, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    for (i, tab) in self.desk.tabs.iter().enumerate() {
                        let id = tab.active;
                        let pane = &self.desk.panes[&id];
                        let name = if tab.custom_title.is_empty() {
                            pane.target.name()
                        } else {
                            tab.custom_title.clone()
                        };
                        let selected = i == self.desk.selected;
                        let (r, _) =
                            ui.allocate_exact_size(vec2(width, bar.height()), Sense::hover());
                        let r = Rect::from_min_max(
                            pos2(r.left(), bar.top() + 6.),
                            pos2(r.right(), bar.bottom()),
                        );
                        let main = hit(ui, Rect::from_min_max(r.min, r.max - vec2(30., 0.)), &name);
                        if selected && self.reveal_tab {
                            ui.scroll_to_rect(r, None);
                        }
                        let hover = ui.rect_contains_pointer(r);
                        if selected || hover {
                            ui.painter().rect_filled(
                                r,
                                egui::CornerRadius {
                                    nw: 7,
                                    ne: 7,
                                    sw: 0,
                                    se: 0,
                                },
                                if selected { p.canvas } else { p.hover },
                            );
                        }
                        let tint = if !pane.live() {
                            p.amber
                        } else if selected {
                            p.accent
                        } else {
                            p.muted
                        };
                        let glyph = if matches!(tab.root, Node::Split { .. }) {
                            ico::COLUMNS
                        } else {
                            target_icon(&pane.target)
                        };
                        text(
                            ui,
                            r.left_center() + vec2(18., 0.),
                            Align2::CENTER_CENTER,
                            glyph,
                            18.,
                            tint,
                        );
                        clipped(
                            ui,
                            Rect::from_min_max(r.min + vec2(34., 0.), r.max - vec2(31., 0.)),
                            &name,
                            14.,
                            if selected { p.text } else { p.muted },
                        );
                        if selected || hover {
                            let close = hit(
                                ui,
                                Rect::from_center_size(
                                    r.right_center() - vec2(16., 0.),
                                    vec2(23., 23.),
                                ),
                                "关闭标签页",
                            );
                            if close.hovered() {
                                ui.painter().rect_filled(close.rect, 5., p.hover);
                            }
                            text(
                                ui,
                                close.rect.center(),
                                Align2::CENTER_CENTER,
                                ico::X,
                                13.,
                                p.muted,
                            );
                            if close.on_hover_text("关闭标签页    ⇧⌘W").clicked() {
                                *pending = Some(Close(id, true));
                            }
                        }
                        if main.double_clicked() {
                            *pending = Some(Rename(id));
                        } else if main.clicked() {
                            *pending = Some(Focus(id));
                        } else if main.middle_clicked() {
                            *pending = Some(Close(id, true));
                        }
                        let title = pane
                            .session
                            .as_ref()
                            .map(|s| s.title.as_str())
                            .unwrap_or_default();
                        main.on_hover_text(format!("{name}  {title}\n双击重命名，右键查看更多"))
                            .context_menu(|ui| {
                                for (label, cmd) in [
                                    ("重命名…", Rename(id)),
                                    ("复制会话", Duplicate(id)),
                                    ("关闭标签页", Close(id, true)),
                                ] {
                                    if ui.button(label).clicked() {
                                        *pending = Some(cmd);
                                        ui.close();
                                    }
                                }
                            });
                    }
                });
            });
        self.reveal_tab = false;
        let left = tab_rect.left() + tabs.content_size.x.min(tab_rect.width());
        if icon(ui, p, pos2(left + 19., y), ico::PLUS, "新建本地终端    ⌘T").clicked() {
            *pending = Some(New);
        }
        let more = icon(
            ui,
            p,
            pos2(left + 46., y),
            ico::CARET_DOWN,
            "选择终端或连接",
        );
        egui::Popup::menu(&more).show(|ui| {
            ui.set_min_width(165.);
            for shell in Shell::ALL {
                let label = if shell == Shell::Login {
                    format!("默认终端 · {}", shell.label())
                } else {
                    shell.label()
                };
                if ui.button(label).clicked() {
                    *pending = Some(NewShell(shell));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("新建 SSH / SFTP 连接…").clicked() {
                *pending = Some(Connect);
                ui.close();
            }
            for (i, server) in self.cfg.servers.iter().enumerate() {
                if ui
                    .button(format!(
                        "{}  ·  {}",
                        server.protocol.label(),
                        server.label()
                    ))
                    .clicked()
                {
                    *pending = Some(Saved(i, server.protocol));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("偏好设置…").clicked() {
                *pending = Some(Settings);
                ui.close();
            }
        });
    }

    fn status(&self, ui: &mut Ui, p: Palette, pending: &mut Option<Command>) {
        let r = ui.max_rect();
        divider(ui, p, Rect::from_min_size(r.min, vec2(r.width(), 1.)));
        let Some(pane) = self.desk.active() else {
            return;
        };
        let y = r.center().y;
        let live = pane.live();
        ui.painter().circle_filled(
            pos2(r.left() + 16., y),
            3.5,
            if live { p.accent } else { p.amber },
        );
        let label = if live {
            pane.target.kind()
        } else {
            "已结束"
        };
        let info = text(
            ui,
            pos2(r.left() + 27., y),
            Align2::LEFT_CENTER,
            label,
            12.5,
            if live { p.accent } else { p.amber },
        );
        let mut x = r.right() - 14.;
        if let Ok(session) = &pane.session {
            let sz = session.size;
            let mut fields = vec![
                format!("{} × {}", sz.num_cols, sz.num_lines),
                "UTF-8".into(),
            ];
            if r.width() > 660. {
                fields.push("xterm-256color".into());
            }
            for field in fields {
                let label = text(ui, pos2(x, y), Align2::RIGHT_CENTER, &field, 12.5, p.muted);
                x = label.left() - 18.;
            }
        }
        let title = match &pane.target {
            Target::Local(shell, _) => shell.label(),
            Target::Remote(_, server) => {
                if server.user.is_empty() {
                    server.host.clone()
                } else {
                    format!("{}@{}", server.user, server.host)
                }
            }
        };
        let action = match pane.target {
            Target::Remote(Protocol::Ssh, _) => Some((ico::FOLDERS, "打开 SFTP", Command::Sftp)),
            Target::Remote(Protocol::Sftp, _) => {
                Some((ico::UPLOAD_SIMPLE, "上传文件", Command::Upload))
            }
            _ => None,
        };
        if let Some((glyph, label, cmd)) = action {
            let button = Rect::from_center_size(pos2(x - 47., y), vec2(90., 26.));
            if hit(ui, button, label).clicked() {
                *pending = Some(cmd);
            }
            text(
                ui,
                button.center(),
                Align2::CENTER_CENTER,
                &format!("{glyph}  {label}"),
                13.,
                p.accent,
            );
            x -= 98.;
            if cmd == Command::Upload {
                if icon(ui, p, pos2(x - 14., y), ico::DOWNLOAD_SIMPLE, "下载文件…").clicked()
                {
                    *pending = Some(Command::Download);
                }
                x -= 36.;
            }
        }
        clipped(
            ui,
            Rect::from_min_max(pos2(info.right() + 10., r.top()), pos2(x, r.bottom())),
            &title,
            12.5,
            p.muted,
        );
    }

    fn searchbar(&mut self, ui: &mut Ui, p: Palette) {
        let r = ui.max_rect().shrink2(vec2(13., 6.));
        let Some(search) = &mut self.find else {
            return;
        };
        let y = r.center().y;
        let width = (r.width() - 194.).clamp(120., 380.);
        let field = Rect::from_min_size(r.min, vec2(width, 32.));
        let input = ui.place(
            field,
            egui::TextEdit::singleline(&mut search.query)
                .hint_text("在当前会话中查找")
                .desired_width(width)
                .margin(egui::Margin::symmetric(8, 6)),
        );
        if search.focus {
            input.request_focus();
            search.focus = false;
        }
        let prev = icon(
            ui,
            p,
            pos2(r.right() - 82., y),
            ico::CARET_UP,
            "上一个    ⇧回车",
        )
        .clicked();
        let next = icon(
            ui,
            p,
            pos2(r.right() - 49., y),
            ico::CARET_DOWN,
            "下一个    回车",
        )
        .clicked();
        let (enter, shift, escape) = ui.input(|i| {
            (
                i.key_pressed(Key::Enter),
                i.modifiers.shift,
                i.key_pressed(Key::Escape),
            )
        });
        let close = icon(ui, p, pos2(r.right() - 14., y), ico::X, "关闭查找    Esc").clicked();
        if let Some(s) = self.desk.active().and_then(|p| p.session.as_ref().ok()) {
            if input.changed() || enter || prev || next {
                let found = s.find(
                    &search.query,
                    prev || (enter && shift),
                    prev || enter || next,
                );
                search.miss = !search.query.is_empty() && !found;
                input.request_focus();
            }
            if search.miss {
                text(
                    ui,
                    field.right_center() + vec2(12., 0.),
                    Align2::LEFT_CENTER,
                    "未找到",
                    13.,
                    p.amber,
                );
            }
        }
        if close || escape {
            self.find = None;
            ui.ctx().request_repaint();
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
