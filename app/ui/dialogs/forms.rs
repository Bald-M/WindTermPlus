use super::*;
use egui::{Rect, Sense, Stroke, StrokeKind};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
pub(in crate::ui) enum Page {
    #[default]
    General,
    Appearance,
    Safety,
    Tabs,
    Terminal,
    History,
    Tracking,
    Keyboard,
    Text,
    Font,
    Cursor,
    Widgets,
    Files,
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
    tree_size: egui::Vec2,
    page: &mut Page,
    links: &[(Page, &str)],
    contents: impl FnOnce(&mut Ui, Page),
) {
    let size = vec2(ui.available_width(), tree_size.y);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let left = area.with_max_x(area.left() + tree_size.x);
    ui.painter().rect_filled(left, 0., p.canvas);
    ui.painter()
        .rect_stroke(left, 0., Stroke::new(1_f32, p.line), StrokeKind::Inside);
    let tree = &mut sub_ui(ui, left.shrink(1.), "navigation");
    tree.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical().id_salt("pages").show(tree, |ui| {
        let mut collapsed = false;
        for &(id, label) in links {
            let group = matches!(
                id,
                Page::Terminal | Page::Text | Page::Widgets | Page::Window | Page::Transport
            );
            let root = group
                || matches!(
                    id,
                    Page::General
                        | Page::Appearance
                        | Page::Safety
                        | Page::Tabs
                        | Page::UnavailableRoot
                );
            if !root && collapsed {
                continue;
            }
            let enabled = !matches!(id, Page::Unavailable | Page::UnavailableRoot);
            let item = list_row(ui, p, label, id == *page);
            if root {
                collapsed = false;
            }
            if group {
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
                item.rect.left_center() + vec2(if root { 23. } else { 43. }, 0.),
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
    labeled(ui, label, 66., show);
}

fn labeled(ui: &mut Ui, label: &str, width: f32, show: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(width, 23.), Sense::hover());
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
    line(ui, label, |ui| readout(ui, p, value));
}

fn readout(ui: &mut Ui, p: Palette, value: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::hover());
    ui.painter().rect_filled(r, 0., p.canvas);
    ui.painter()
        .rect_stroke(r, 0., Stroke::new(1_f32, p.line), StrokeKind::Inside);
    clipped(ui, r.shrink2(vec2(4., 0.)), value, 12., p.muted);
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

mod preferences;
mod session;
pub(super) use preferences::preferences;
pub(super) use session::connection;
