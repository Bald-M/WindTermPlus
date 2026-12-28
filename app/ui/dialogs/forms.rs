use super::*;
use egui::{Rect, Sense, Stroke};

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
    pub expanded: bool,
    pub size: egui::Vec2,
    pub resize_start: Option<egui::Vec2>,
    pub focus_group: bool,
    platform: crate::connection::Platform,
}

impl ConnectionForm {
    // The initial size is also the native minimum, except when the
    // containing viewport is smaller and the two columns must scroll.
    pub const MIN_SIZE: egui::Vec2 = egui::Vec2::new(640., 636.);

    pub fn window_size(&self, viewport: egui::Vec2) -> egui::Vec2 {
        let limit = Self::size_limit(viewport);
        if self.expanded {
            limit
        } else {
            self.size.min(limit)
        }
    }

    pub fn size_limit(viewport: egui::Vec2) -> egui::Vec2 {
        viewport - vec2(6., 23.)
    }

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
            tab: ProtocolTab::Ssh,
            cursor: cfg.cursor,
            scrollback: cfg.scrollback,
            modem: 0,
            selected_algorithm: [0; 4],
            shell: cfg.shell,
            directory: cfg.start_dir.clone(),
            title: String::new(),
            expanded: false,
            size: Self::MIN_SIZE,
            resize_start: None,
            focus_group: false,
            platform: crate::connection::Platform::HOST,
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
    let lang = crate::Language::current(ui.ctx());
    let preferences = links.iter().any(|(id, _)| *id == Page::Appearance);
    let size = vec2(ui.available_width(), tree_size.y);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let left = area.with_max_x(area.left() + tree_size.x);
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
                let mut tree_colors = p;
                if preferences || id != Page::General || !TerminalApp::editing(ui.ctx()) {
                    tree_colors.selected = if p.dark {
                        p.inactive_tab
                    } else {
                        theme::hex(0xc0c0c0)
                    };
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
                    controls::triangle(
                        ui,
                        item.rect.left_center() + vec2(10., 0.),
                        !collapsed,
                        theme::hex(0x7f7f7f),
                    );
                }
                text(
                    ui,
                    item.rect.left_center() + vec2(if root { 23. } else { 43. }, 0.),
                    Align2::LEFT_CENTER,
                    label,
                    12.,
                    if p.dark { p.text } else { theme::hex(0x444444) },
                );
                if item.clicked() {
                    *page = id;
                }
            }
        });
    let right = area.with_min_x(left.right() + 9.);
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
pub(super) use preferences::preferences;
pub(super) use session::connection;
