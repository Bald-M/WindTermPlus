use super::*;
use egui::{Rect, Sense, Stroke, StrokeKind};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
pub(in crate::ui) enum Page {
    #[default]
    General,
    Appearance,
    Terminal,
    Keyboard,
    Font,
    Cursor,
    Security,
    Window,
    Selection,
    Transport,
    Connection,
    Authentication,
    Identity,
    Sftp,
    Unavailable,
    UnavailableRoot,
}

pub(in crate::ui) struct ConnectionForm {
    page: Page,
    pub local: bool,
    pub shell: Shell,
    pub directory: String,
    pub title: String,
    pub expanded: bool,
}

impl ConnectionForm {
    pub fn new(cfg: &Settings) -> Self {
        Self {
            page: Page::General,
            local: false,
            shell: cfg.shell,
            directory: cfg.start_dir.clone(),
            title: String::new(),
            expanded: false,
        }
    }
}

fn columns(
    ui: &mut Ui,
    p: Palette,
    height: f32,
    page: &mut Page,
    links: &[(Page, &str)],
    contents: impl FnOnce(&mut Ui, Page),
) {
    let size = vec2(ui.available_width(), height);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let left = area.with_max_x(area.left() + (area.width() / 3.).round());
    ui.painter().rect_filled(left, 0., p.canvas);
    ui.painter()
        .rect_stroke(left, 0., Stroke::new(1_f32, p.line), StrokeKind::Inside);
    let tree = &mut sub_ui(ui, left.shrink(1.), "navigation");
    tree.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical().id_salt("pages").show(tree, |ui| {
        let mut collapsed = false;
        for &(id, label) in links {
            let nested = !matches!(
                id,
                Page::General
                    | Page::Appearance
                    | Page::Terminal
                    | Page::Window
                    | Page::Transport
                    | Page::UnavailableRoot
            );
            if nested && collapsed {
                continue;
            }
            let enabled = !matches!(id, Page::Unavailable | Page::UnavailableRoot);
            let item = list_row(ui, p, label, id == *page);
            if !nested {
                collapsed = false;
            }
            if matches!(id, Page::Terminal | Page::Window | Page::Transport) {
                let key = ui.make_persistent_id(("fold-section", label));
                collapsed = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                if item.clicked()
                    && item
                        .interact_pointer_pos()
                        .is_some_and(|pos| pos.x < item.rect.left() + 20.)
                {
                    collapsed = !collapsed;
                    ui.data_mut(|d| d.insert_temp(key, collapsed));
                }
                text(
                    ui,
                    item.rect.left_center() + vec2(10., 0.),
                    Align2::CENTER_CENTER,
                    if collapsed { "▶" } else { "▼" },
                    9.,
                    p.muted,
                );
            }
            text(
                ui,
                item.rect.left_center() + vec2(if nested { 43. } else { 23. }, 0.),
                Align2::LEFT_CENTER,
                label,
                12.,
                if enabled {
                    p.text
                } else {
                    p.muted.gamma_multiply(0.60)
                },
            );
            if !enabled {
                item.on_hover_text("WindTermPlus 暂不提供此设置");
            } else if item.clicked() {
                *page = id;
            }
        }
    });
    let right = area.with_min_x(left.right() + 10.);
    let body = &mut sub_ui(ui, right, ("fields", *page as usize));
    body.spacing_mut().item_spacing.y = 6.;
    ScrollArea::vertical()
        .auto_shrink([false, true])
        .show(body, |ui| {
            ui.add_space(8.);
            contents(ui, *page);
        });
}

fn line(ui: &mut Ui, label: &str, show: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(66., 23.), Sense::hover());
        text(
            ui,
            r.right_center(),
            Align2::RIGHT_CENTER,
            label,
            12.,
            ui.visuals().text_color(),
        );
        show(ui);
    });
}

fn value(ui: &mut Ui, p: Palette, label: &str, value: &str) {
    line(ui, label, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::hover());
        ui.painter().rect_filled(r, 0., p.canvas);
        ui.painter()
            .rect_stroke(r, 0., Stroke::new(1_f32, p.line), StrokeKind::Inside);
        clipped(ui, r.shrink2(vec2(4., 0.)), value, 12., p.muted);
    });
}

fn choose_shell(ui: &mut Ui, shell: &mut Shell) {
    egui::ComboBox::from_id_salt("shell")
        .width(ui.available_width())
        .selected_text(if *shell == Shell::Login {
            format!("系统默认 · {}", shell.label())
        } else {
            shell.label()
        })
        .show_ui(ui, |ui| {
            for option in std::iter::once(Shell::Login).chain(Shell::installed()) {
                ui.selectable_value(
                    shell,
                    option,
                    if option == Shell::Login {
                        "系统默认".to_owned()
                    } else {
                        option.label()
                    },
                );
            }
        });
}

mod session;
pub(super) use session::connection;

pub(super) fn preferences(ui: &mut Ui, p: Palette, cfg: &mut Settings, page: &mut Page) {
    use Page::*;
    let height = (ui.ctx().content_rect().height() - 138.).clamp(200., 465.);
    columns(
        ui,
        p,
        height,
        page,
        &[
            (General, "应用"),
            (Appearance, "外观"),
            (Terminal, "终端"),
            (Keyboard, "键盘"),
            (Font, "字体"),
            (Cursor, "光标"),
        ],
        |ui, page| {
            if page == Keyboard {
                shortcuts(ui, p);
                return;
            }
            let title = match page {
                General => "启动",
                Appearance => "应用",
                Terminal => "滚动缓冲区",
                Font => "字体",
                Cursor => "光标",
                _ => unreachable!(),
            };
            ui.label(title);
            Frame::group(ui.style()).inner_margin(9).show(ui, |ui| {
                ui.set_width(ui.available_width());
                match page {
                    General => {
                        line(ui, "默认终端", |ui| choose_shell(ui, &mut cfg.shell));
                        line(ui, "启动目录", |ui| {
                            path_field(ui, &mut cfg.start_dir, "主目录  ~", true)
                        });
                        caption(ui, p, "默认终端和目录对新会话生效。");
                    }
                    Appearance => {
                        value(ui, p, "语言:(L)", "简体中文");
                        line(ui, "主题:(T)", |ui| {
                            ui.vertical(|ui| {
                                for (theme, name) in [
                                    (Theme::Dark, "dige-black"),
                                    (Theme::Light, "dige-white"),
                                    (Theme::System, "跟随系统"),
                                ] {
                                    ui.radio_value(&mut cfg.theme, theme, name);
                                }
                            });
                        });
                    }
                    Terminal => {
                        line(ui, "历史行数", |ui| {
                            ui.add(
                                egui::DragValue::new(&mut cfg.scrollback)
                                    .range(100..=100000)
                                    .speed(100.),
                            );
                        });
                        caption(ui, p, "终端输出仅保留在内存中。");
                    }
                    Font => {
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
                    Cursor => {
                        for (style, name) in [
                            (crate::settings::Cursor::Bar, "竖线"),
                            (crate::settings::Cursor::Block, "方块"),
                            (crate::settings::Cursor::Underline, "下划线"),
                        ] {
                            ui.radio_value(&mut cfg.cursor, style, name);
                        }
                        ui.checkbox(&mut cfg.blink, "闪烁");
                    }
                    _ => unreachable!(),
                }
            });
        },
    );
}
