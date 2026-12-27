use super::*;

fn protocols(ui: &mut Ui, p: Palette, form: &mut ConnectionForm, editing: bool, focus: &mut bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::hover());
    let bar = r.expand2(vec2(9., 0.));
    let width = bar.width() / 5.;
    for (n, label) in ["Shell", "SSH", "Telnet", "Tcp", "Serial"]
        .into_iter()
        .enumerate()
    {
        let rect = Rect::from_min_size(
            bar.min + vec2(n as f32 * width, 0.),
            vec2(width - 1., bar.height()),
        );
        let selected = n == usize::from(!form.local);
        let enabled = n == 1 || (n == 0 && !editing);
        ui.painter()
            .rect_filled(rect, 0., if selected { p.tab() } else { p.inactive_tab });
        let color = if enabled {
            p.text
        } else {
            p.muted.gamma_multiply(0.6)
        };
        let label_rect = text(ui, rect.center(), Align2::CENTER_CENTER, label, 12., color);
        let x = label_rect.left() + if n == 0 { 7. } else { 0. };
        ui.painter().hline(
            x..=x + 6.,
            label_rect.bottom() + 1.,
            Stroke::new(1_f32, color),
        );
        if !enabled {
            let reason = if n == 0 {
                "已保存的远程连接不能转换为本地 Shell"
            } else {
                "WindTermPlus 暂不支持此协议"
            };
            ui.interact(rect, ui.id().with(label), Sense::hover())
                .on_hover_text(reason);
        } else if hit(ui, rect, label).clicked() {
            form.local = n == 0;
            form.page = Page::General;
            *focus = true;
        }
    }
    ui.add_space(9.);
}

fn identity(ui: &mut Ui, p: Palette, draft: &mut Server) {
    line(ui, "身份文件", |ui| {
        path_field(ui, &mut draft.identity, "使用系统 SSH 配置或代理", false);
    });
    caption(
        ui,
        p,
        "请在终端中核对主机指纹并输入口令。应用不会保存口令。",
    );
}

fn sftp(ui: &mut Ui, p: Palette, draft: &mut Server) {
    line(ui, "Sftp:", |ui| {
        let (r, button) = ui.allocate_exact_size(vec2(32., 16.), Sense::click());
        let label = ui.add(egui::Label::new("仅打开 SFTP 会话").sense(Sense::click()));
        if button.clicked() || label.clicked() {
            draft.protocol = if draft.protocol == Protocol::Ssh {
                Protocol::Sftp
            } else {
                Protocol::Ssh
            };
        }
        let checked = draft.protocol == Protocol::Sftp;
        ui.painter()
            .rect_filled(r, 8., if checked { p.accent } else { p.line });
        ui.painter().circle_filled(
            r.center() + vec2(if checked { 8. } else { -8. }, 0.),
            6.,
            egui::Color32::WHITE,
        );
        button.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                true,
                checked,
                "仅打开 SFTP 会话",
            )
        });
    });
}

fn destination(ui: &mut Ui, draft: &mut Server, focus: &mut bool) {
    line(ui, "主机:(H)", |ui| {
        let host = ui.add(field(&mut draft.host, "主机地址或 SSH 别名"));
        if std::mem::take(focus) {
            host.request_focus();
        }
        if host.has_focus() {
            ui.painter().rect_stroke(
                host.rect,
                0.,
                Stroke::new(1_f32, ui.visuals().selection.bg_fill),
                StrokeKind::Inside,
            );
        }
    });
    line(ui, "端口:(P)", |ui| {
        ui.add(field(&mut draft.port, "22").char_limit(5));
    });
    line(ui, "用户:(U)", |ui| {
        ui.add(field(&mut draft.user, "使用 SSH 配置"));
    });
}

fn process(ui: &mut Ui, form: &mut ConnectionForm) {
    line(ui, "Shell:(S)", |ui| choose_shell(ui, &mut form.shell));
    line(ui, "启动目录", |ui| {
        path_field(ui, &mut form.directory, "主目录  ~", true)
    });
}

pub(in crate::ui::dialogs) fn connection(
    ui: &mut Ui,
    p: Palette,
    draft: &mut Server,
    form: &mut ConnectionForm,
    editing: bool,
    focus: &mut bool,
    error: &str,
) {
    use Page::*;
    ui.visuals_mut().weak_text_color = Some(if p.dark {
        theme::hex(0x787878)
    } else {
        theme::hex(0x828282)
    });
    protocols(ui, p, form, editing, focus);
    let mut pages = vec![
        (General, "会话"),
        (Terminal, "终端"),
        (Unavailable, "Bell"),
        (Unavailable, "模式"),
        (Keyboard, "键盘"),
        (Security, "安全"),
        (Unavailable, "日志"),
        (Window, "窗口"),
        (Selection, "选择"),
    ];
    if form.local {
        pages.extend([(Transport, "Shell"), (Connection, "进程")]);
    } else {
        pages.extend([
            (Transport, "SSH"),
            (Connection, "连接"),
            (Unavailable, "代理"),
            (Authentication, "验证"),
            (Unavailable, "代理人"),
            (Unavailable, "密码"),
            (Unavailable, "密钥交换"),
            (Unavailable, "MAC 哈希"),
            (Identity, "公钥"),
            (Sftp, "SFTP"),
            (Unavailable, "X11"),
        ]);
    }
    pages.push((UnavailableRoot, "X/Y/Z Modem"));
    let available = (ui.ctx().content_rect().height() - 126.).max(180.);
    let height = (if form.expanded {
        available
    } else {
        available.min(531.)
    }) - if error.is_empty() { 0. } else { 44. };
    let mut page = form.page;
    let tree = vec2((ui.available_width() / 3.).round(), height);
    columns(ui, p, tree, &mut page, &pages, |ui, page| {
        match page {
            Keyboard => return shortcuts(ui, p),
            Terminal => {
                value(ui, p, "终端:(T)", "xterm-256color");
                value(ui, p, "字符集:(C)", "UTF-8");
                value(ui, p, "颜色", "True Color");
                return caption(ui, p, "终端字号、光标和历史行数可在偏好设置中修改。");
            }
            Window | Selection => {
                return caption(
                    ui,
                    p,
                    "拖动选择文本，双击选词，三击选行。按住 Option 拖动可按矩形选择。全屏程序接管鼠标时，按住 Shift 可选取文本。",
                );
            }
            Security if form.local => {
                return caption(
                    ui,
                    p,
                    "终端不接受 OSC 52 剪贴板请求。粘贴多行文本前会要求确认。",
                );
            }
            Authentication => {
                line(ui, "用户:(U)", |ui| {
                    ui.add(field(&mut draft.user, "使用 SSH 配置"));
                });
                return identity(ui, p, draft);
            }
            Security | Identity => return identity(ui, p, draft),
            Sftp => {
                sftp(ui, p, draft);
                return caption(
                    ui,
                    p,
                    "开启后使用系统 SFTP 客户端传输文件。关闭后使用 SSH 登录。",
                );
            }
            Transport | Connection if form.local => return process(ui, form),
            Transport | Connection => {
                destination(ui, draft, focus);
                sftp(ui, p, draft);
                return identity(ui, p, draft);
            }
            _ => (),
        }
        if form.local {
            process(ui, form);
            line(ui, "标签:(L)", |ui| {
                ui.add(field(&mut form.title, &form.shell.label()));
            });
            value(ui, p, "分组:(G)", "Shell sessions");
        } else {
            destination(ui, draft, focus);
            line(ui, "标签:(L)", |ui| {
                ui.add(field(&mut draft.name, "默认使用主机地址"));
            });
            line(ui, "分组:(G)", |ui| {
                ui.add(field(&mut draft.group, "会话分组").char_limit(80));
            });
        }
        if form.local || draft.protocol == Protocol::Ssh {
            value(ui, p, "终端:(T)", "xterm-256color");
            value(
                ui,
                p,
                "系统:(S)",
                if form.local {
                    std::env::consts::OS
                } else {
                    "由远端确定"
                },
            );
        }
        value(ui, p, "字符集:(C)", "UTF-8");
        if !form.local {
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(66., 23.), Sense::hover());
                text(
                    ui,
                    r.right_center(),
                    Align2::RIGHT_CENTER,
                    "描述:(D)",
                    12.,
                    p.text,
                );
                ui.add_sized(
                    [ui.available_width(), 96.],
                    TextEdit::multiline(&mut draft.description)
                        .desired_width(f32::INFINITY)
                        .char_limit(1024),
                );
            });
            sftp(ui, p, draft);
            identity(ui, p, draft);
        }
    });
    form.page = page;
    ui.add_space(9.);
}
