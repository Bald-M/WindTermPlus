use super::*;
use egui::{Rect, Sense};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
pub(in crate::ui) enum Page {
    #[default]
    General,
    Appearance,
    LocalDefaults,
    Safety,
    Tabs,
    Terminal,
    History,
    Tracking,
    Bell,
    Mode,
    Keyboard,
    Logging,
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
    Proxy,
    Authentication,
    Agent,
    Ciphers,
    Exchange,
    Hashes,
    Identity,
    Sftp,
    X11,
    Modem,
    Serial,
    AppProxy,
    SearchEngines,
    Completion,
    Binary,
    Highlight,
    Wrap,
    QuickBar,
    Assistant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProtocolTab {
    Shell,
    Ssh,
    Telnet,
    Tcp,
    Serial,
}

pub(in crate::ui) struct ConnectionForm {
    page: Page,
    fields_active: bool,
    tab: ProtocolTab,
    cursor: crate::Cursor,
    scrollback: usize,
    modem: usize,
    selected_algorithm: [usize; 4],
    groups: Vec<String>,
    pub local_options: crate::TerminalOptions,
    pub shell: Shell,
    pub directory: String,
    pub title: String,
    pub window: PanelSize,
    pub focus_group: bool,
    platform: crate::connection::Platform,
    identity_visited: [bool; 3],
}

impl ConnectionForm {
    pub fn local(&self) -> bool {
        self.tab == ProtocolTab::Shell
    }
    pub fn remote(&self) -> bool {
        self.tab == ProtocolTab::Ssh
    }
    pub fn new(cfg: &Settings) -> Self {
        let mut groups: Vec<_> = cfg
            .servers
            .iter()
            .map(|server| server.group.trim())
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        groups.sort();
        groups.dedup();
        Self {
            groups,
            local_options: cfg.session_defaults.local.clone(),
            page: Page::General,
            fields_active: false,
            tab: ProtocolTab::Ssh,
            cursor: cfg.cursor,
            scrollback: cfg.scrollback,
            modem: 0,
            selected_algorithm: [0; 4],
            shell: cfg.shell,
            directory: cfg.start_dir.clone(),
            title: String::new(),
            window: PanelSize::session(),
            focus_group: false,
            platform: crate::connection::Platform::HOST,
            identity_visited: [false; 3],
        }
    }
}

fn columns(
    ui: &mut Ui,
    p: Palette,
    tree_size: egui::Vec2,
    page: &mut Page,
    fields_active: Option<&mut bool>,
    links: &[(Page, &str)],
    contents: impl FnOnce(&mut Ui, Page),
) {
    let lang = crate::Language::current(ui.ctx());
    let size = vec2(ui.available_width(), tree_size.y);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let left = area.with_max_x(area.left() + tree_size.x);
    let right = area.with_min_x(left.right() + 9.);
    // Mouse clicks on checkboxes and tabs don't take egui's text focus.
    // Remember the last active column only for the lifetime of this form.
    let active_column = || {
        let target = ui
            .ctx()
            .interaction_snapshot(|s| s.clicked)
            .or_else(|| ui.memory(|m| m.focused()));
        if let Some(response) = target.and_then(|id| ui.ctx().read_response(id))
            && response.layer_id == ui.layer_id()
        {
            let center = response.rect.center();
            if left.contains(center) || right.contains(center) {
                return Some(right.contains(center));
            }
        }
        None
    };
    let in_fields = if let Some(active) = fields_active {
        if let Some(right) = active_column() {
            *active = right;
        }
        *active
    } else {
        *page == Page::SearchEngines && active_column() == Some(true)
    };
    let mut tree_colors = p;
    tree_colors.selected = match (p.dark, in_fields) {
        (_, false) => p.focused_selection(),
        // The inactive selection also shades the tree's thin right edge.
        (true, true) => egui::Color32::from_rgba_unmultiplied(51, 51, 51, 128),
        (false, true) => p.selected,
    };
    let border = if p.dark {
        theme::hex(0x161616)
    } else {
        theme::hex(0xb6b6b6)
    };
    let edge = left
        .with_max_x(left.right() - 0.5)
        .with_max_y(left.bottom() - 0.5);
    ui.painter().rect_filled(edge, 0., border);
    if !p.dark {
        let inset = edge.shrink(0.5);
        // The recessed border has diagonal joins on the light theme.
        if ui.ctx().pixels_per_point() == 2. {
            let half = egui::Vec2::splat(0.5);
            for r in [
                Rect::from_min_max(inset.min, inset.max - half),
                Rect::from_min_max(inset.min + half, inset.max),
            ] {
                ui.painter().rect_filled(r, 0., p.raised);
            }
        } else {
            ui.painter().rect_filled(inset, 0., p.raised);
        }
    }
    let inner = if p.dark {
        egui::Rect::from_min_max(edge.min + vec2(0.5, 0.5), edge.max - vec2(1., 1.))
    } else {
        left.shrink(1.)
    };
    ui.painter().rect_filled(inner, 0., p.canvas);
    let tree = &mut sub_ui(ui, left.shrink(1.), "navigation");
    tree.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical()
        .id_salt(("pages", lang))
        .show(tree, |ui| {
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
                            | Page::Modem
                            | Page::AppProxy
                            | Page::SearchEngines
                            | Page::Assistant
                    );
                if !root && collapsed {
                    continue;
                }
                let selected = id == *page || (id == Page::General && *page == Page::LocalDefaults);
                let item = list_row(ui, tree_colors, label, selected);
                if root {
                    collapsed = false;
                }
                if group {
                    let key = ui.make_persistent_id(("fold-section", id as usize));
                    collapsed = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                    if item.clicked()
                        && item
                            .interact_pointer_pos()
                            .is_some_and(|pos| pos.x < item.rect.left() + 20.)
                    {
                        collapsed = !collapsed;
                        ui.data_mut(|d| d.insert_temp(key, collapsed));
                    }
                    crate::ui::icons::disclosure(
                        ui,
                        item.rect.left_center() + vec2(10., 0.),
                        !collapsed,
                        selected,
                    );
                }
                let at = item.rect.left_center() + vec2(if root { 23. } else { 43. }, 0.);
                if !p.dark && selected && !in_fields {
                    highlighted_label(ui, item.rect.with_min_x(at.x), label, p.tree_ink());
                } else {
                    text(ui, at, Align2::LEFT_CENTER, label, 12., p.tree_ink());
                }
                if item.clicked() {
                    *page = id;
                }
            }
        });
    let body = &mut sub_ui(ui, right, ("fields", *page as usize));
    body.spacing_mut().item_spacing.y = 6.;
    ScrollArea::vertical()
        .auto_shrink([false, true])
        .show(body, |ui| {
            contents(ui, *page);
        });
}

mod assistant;
mod authentication;
mod general;
mod preferences;
mod session;
mod terminal;
mod transport;
pub(in crate::ui) use assistant::AssistantForm;
pub(in crate::ui) use preferences::reset_engines;
pub(super) use preferences::{Commands, editing_engine, preferences};
pub(super) use session::connection;
