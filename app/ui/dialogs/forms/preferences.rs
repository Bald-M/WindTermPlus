use super::*;

fn appearance(ui: &mut Ui, p: Palette, theme: &mut Theme) {
    let name = |choice| match choice {
        Theme::Dark => "dige-black",
        Theme::Light => "dige-white",
        Theme::System => "跟随系统",
    };
    labeled(ui, "语言:(L)", 98., |ui| {
        readout(ui, p, "Chinese (Simplified) - 简体中文");
    });
    labeled(ui, "主题:(T)", 98., |ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = p.canvas;
        egui::ComboBox::from_id_salt("dige-theme")
            .width(ui.available_width())
            .selected_text(name(*theme))
            .show_ui(ui, |ui| {
                for value in [Theme::Dark, Theme::Light, Theme::System] {
                    ui.selectable_value(theme, value, name(value));
                }
            });
    });
    labeled(ui, "窗口不透明度:(W)", 98., |ui| {
        readout(ui, p, "1.00")
    });
}

fn font(ui: &mut Ui, p: Palette, cfg: &mut Settings) {
    value(ui, p, "字体", "Roboto Mono");
    line(ui, "终端字号", |ui| {
        ui.add(
            egui::Slider::new(&mut cfg.font_size, 10.0..=32.0)
                .step_by(1.)
                .suffix(" pt"),
        );
    });
    ui.label(
        RichText::new("Aa 012345  中文")
            .monospace()
            .size(cfg.font_size),
    );
}

fn cursor(ui: &mut Ui, cfg: &mut Settings) {
    for (style, name) in [
        (crate::settings::Cursor::Bar, "竖线"),
        (crate::settings::Cursor::Block, "方块"),
        (crate::settings::Cursor::Underline, "下划线"),
    ] {
        ui.radio_value(&mut cfg.cursor, style, name);
    }
    ui.checkbox(&mut cfg.blink, "闪烁");
}

fn group(ui: &mut Ui, p: Palette, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.label(title);
    Frame::group(ui.style())
        .corner_radius(2)
        .fill(p.raised.lerp_to_gamma(p.text, 0.015))
        .stroke(Stroke::new(1_f32, p.raised.lerp_to_gamma(p.line, 0.55)))
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

pub(in crate::ui::dialogs) fn preferences(
    ui: &mut Ui,
    mut p: Palette,
    cfg: &mut Settings,
    page: &mut Page,
    error: &str,
) {
    use Page::*;
    let pages = [
        (General, "应用"),
        (Appearance, "外观"),
        (UnavailableRoot, "代理"),
        (UnavailableRoot, "搜索"),
        (Safety, "安全"),
        (Tabs, "标签"),
        (Terminal, "终端"),
        (Unavailable, "Auto Completion"),
        (History, "命令历史"),
        (Tracking, "鼠标追踪"),
        (Text, "文本"),
        (Unavailable, "二进制"),
        (Cursor, "插入符"),
        (Font, "字体"),
        (Unavailable, "高亮"),
        (Unavailable, "换行"),
        (Widgets, "小部件"),
        (Files, "文件管理器"),
        (Unavailable, "快捷栏"),
    ];
    if !p.dark {
        p.selected = theme::hex(0xc0c0c0);
        p.text = theme::hex(0x444444);
        p.line = theme::hex(0xb6b6b6);
    }
    let height = (ui.ctx().content_rect().height() - 80.).clamp(160., 528.)
        - if error.is_empty() { 0. } else { 44. };
    let tree = vec2(189_f32.min((ui.available_width() * 0.36).round()), height);
    columns(ui, p, tree, page, &pages, |ui, page| match page {
        General | Widgets | Files => {
            group(ui, p, "启动", |ui| {
                if page == General {
                    line(ui, "默认终端", |ui| choose_shell(ui, &mut cfg.shell));
                }
                line(ui, "启动目录", |ui| {
                    path_field(ui, &mut cfg.start_dir, "主目录  ~", true)
                });
                caption(ui, p, "新建本地会话和文件管理器使用此目录。");
            });
            if page == General {
                group(ui, p, "关闭并退出", |ui| {
                    caption(ui, p, "关闭仍在运行的会话或退出时，显示确认对话框。");
                });
            }
        }
        Appearance => group(ui, p, "应用", |ui| appearance(ui, p, &mut cfg.theme)),
        Safety => group(ui, p, "剪贴板", |ui| {
            caption(ui, p, "粘贴多行或超过 4,096 字节的文本时，显示确认对话框。");
            caption(ui, p, "终端不接受 OSC 52 剪贴板请求。");
        }),
        Tabs => {
            ui.label("键盘快捷键");
            shortcuts(ui, p);
        }
        Terminal | History => group(ui, p, "滚动缓冲区", |ui| {
            line(ui, "历史行数", |ui| {
                ui.add(
                    egui::DragValue::new(&mut cfg.scrollback)
                        .range(100..=100000)
                        .speed(100.),
                );
            });
            caption(ui, p, "终端输出仅保留在内存中。");
            if page == History {
                caption(
                    ui,
                    p,
                    "WindTermPlus 从最近 200 行回显中识别命令，不保存命令记录。",
                );
            }
        }),
        Tracking => group(ui, p, "鼠标追踪", |ui| {
            caption(ui, p, "终端程序接管鼠标时，按住 Shift 拖动可选取本地文本。");
        }),
        Text | Font | Cursor => {
            if page != Cursor {
                group(ui, p, "字体", |ui| font(ui, p, cfg));
            }
            if page != Font {
                group(ui, p, "光标", |ui| cursor(ui, cfg));
            }
        }
        _ => unreachable!(),
    });
}
