use super::{
    Language, Palette, SessionIcon, egui, hit, label,
    library::{self, Library},
};
use crate::ui::widgets::text;
use egui::{Align2, Rect, Sense, Ui, vec2};

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Group {
    #[default]
    All,
    Recent,
    Favorites,
    Custom,
    Work,
    Shapes,
    Systems,
    Cloud,
    Ai,
    Virtual,
    Data,
    Ops,
    Network,
    Dev,
    Apps,
    Home,
    Games,
}

use Group::*;
const GROUPS: &[(Group, &str, &str)] = &[
    (All, "All icons", "全部图标"),
    (Recent, "Recent", "最近使用"),
    (Favorites, "Favorites", "我的收藏"),
    (Custom, "Custom", "自定义"),
    (Work, "Environments", "环境与用途"),
    (Shapes, "Markers", "彩色标记"),
    (Systems, "OS & shells", "系统与终端"),
    (Cloud, "Cloud", "云服务"),
    (Ai, "AI", "人工智能"),
    (Virtual, "Containers & VM", "容器与虚拟化"),
    (Data, "Databases", "数据库"),
    (Ops, "Operations", "运维工具"),
    (Network, "Networking", "网络与安全"),
    (Dev, "Development", "开发工具"),
    (Apps, "Apps & brands", "应用与品牌"),
    (Home, "NAS & home", "NAS 与家庭"),
    (Games, "Games", "游戏平台"),
];

// IDs are persisted in settings, independent of how the picker groups them.
fn group(id: usize) -> Group {
    match id {
        0..=99 => Shapes,
        100..=112 | 115..=125 => Systems,
        113 | 126..=129 | 170..=172 | 174 | 190..=209 => Cloud,
        175..=179 | 210..=223 => Ai,
        114 | 130..=132 | 224..=232 => Virtual,
        140..=147 | 233..=242 => Data,
        133..=137 | 139 | 148..=149 | 243..=256 => Ops,
        257..=266 => Network,
        138 | 150..=159 | 267..=276 => Dev,
        160..=169 | 173 | 180..=189 | 277..=295 => Apps,
        296..=302 => Home,
        303..=307 => Games,
        308..=319 => Work,
        _ => Custom,
    }
}

#[derive(Clone, Default)]
struct State {
    query: String,
    group: Group,
    error: Option<String>,
}

fn name(lib: &Library, lang: Language, icon: SessionIcon) -> String {
    lib.name(icon)
        .map(str::to_owned)
        .unwrap_or_else(|| label(lang, icon))
}

fn matches(lib: &Library, icon: SessionIcon, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    if let Some(custom) = lib.name(icon) {
        return custom.to_lowercase().contains(query);
    }
    let aliases = match icon.index() {
        130 => "k8s",
        210 => "openai chatgpt",
        243 => "baota bt",
        279 => "rednote xhs",
        281 => "sina weibo",
        286 => "feishu",
        313 => "jump host",
        _ => "",
    };
    let en = label(Language::English, icon);
    let zh = label(Language::SimplifiedChinese, icon);
    let terms = format!("{en} {zh} {aliases}").to_lowercase();
    query.split_whitespace().all(|q| terms.contains(q))
}

impl State {
    fn results(&self, lib: &Library) -> Vec<SessionIcon> {
        let query = self.query.trim().to_lowercase();
        let mut items = match self.group {
            Favorites => lib.favorites.clone(),
            Recent => lib.recent.clone(),
            Custom => lib.imported().collect(),
            _ => (0..SessionIcon::COUNT)
                .map(|i| SessionIcon::try_from(i).unwrap())
                .chain(lib.imported())
                .filter(|icon| self.group == All || group(icon.index()) == self.group)
                .collect(),
        };
        items.retain(|i| matches(lib, *i, &query));
        items
    }
}

fn pane(ui: &mut Ui, rect: Rect) -> Ui {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    child
}

pub(super) fn show(ui: &mut Ui, p: Palette, body: Rect, selected: &mut Option<SessionIcon>) {
    let lang = Language::current(ui.ctx());
    let key = ui.id().with("icon-filter");
    let mut state = ui.data(|d| d.get_temp::<State>(key)).unwrap_or_default();
    let before = state.group;
    let mut lib = library::current(ui.ctx());
    let header = body.with_max_y(body.top() + 42.);
    let footer = body.with_min_y(body.bottom() - 29.);
    let content = body.with_min_y(header.bottom()).with_max_y(footer.top());
    let side = content.with_max_x(body.left() + 120.);
    let grid = content
        .with_min_x(side.right() + 5.)
        .shrink2(vec2(0., (content.height() % 30.) / 2.));
    ui.painter().rect_filled(side, 0., p.panel);
    for y in [header.bottom(), footer.top()] {
        ui.painter().hline(body.x_range(), y, (1., p.line));
    }

    let import = header
        .shrink2(vec2(9., 8.))
        .with_min_x(header.right() - 109.);
    let search = header.shrink2(vec2(9., 8.)).with_max_x(import.left() - 8.);
    let mut bar = pane(ui, header);
    let input = bar.put(
        search,
        egui::TextEdit::singleline(&mut state.query)
            // Enter in an ordinary single-line field submits the outer session form.
            .return_key(None)
            .vertical_align(egui::Align::Center)
            .char_limit(80)
            .hint_text(lang.pick("Search icons…", "搜索图标…")),
    );
    if input.changed() {
        state.error = None;
    }
    if bar
        .put(import, egui::Button::new(lang.pick("Import…", "导入图标…")))
        .on_hover_text("PNG / SVG · 1 MiB")
        .clicked()
        && let Some(file) = rfd::FileDialog::new()
            .add_filter("PNG / SVG", &["png", "svg"])
            .pick_file()
    {
        match lib.import(ui.ctx(), &file) {
            Ok(_) => {
                state = State {
                    group: Custom,
                    ..Default::default()
                };
                lib = library::current(ui.ctx());
            }
            Err(e) => state.error = Some(e.text(lang)),
        }
    }

    egui::ScrollArea::vertical()
        .id_salt("categories")
        .auto_shrink([false, false])
        .show(&mut pane(ui, side), |ui| {
            for &(group, en, zh) in GROUPS {
                let title = lang.pick(en, zh);
                let (r, _) = ui.allocate_exact_size(vec2(112., 25.), Sense::hover());
                let tab = hit(ui, r, title);
                if tab.clicked() {
                    state.group = group;
                    state.error = None;
                }
                let active = state.group == group;
                if active || tab.hovered() {
                    ui.painter()
                        .rect_filled(r, 0., if active { p.selected } else { p.hover });
                }
                if active {
                    ui.painter()
                        .rect_filled(r.with_max_x(r.left() + 3.), 0., p.accent);
                }
                text(
                    ui,
                    r.left_center() + vec2(9., 0.),
                    Align2::LEFT_CENTER,
                    title,
                    12.,
                    p.text,
                );
            }
        });

    let items = state.results(&lib);
    let columns = ((grid.width() - 10.) / 30.).floor().max(1.) as usize;
    let cell = vec2(((grid.width() - 10.) / columns as f32).min(32.), 30.);
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("icons")
        .auto_shrink([false, false]);
    if before != state.group || input.changed() {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    let mut hovered = None;
    if items.is_empty() {
        let msg = match state.group {
            Favorites if state.query.is_empty() => {
                lang.pick("Right-click an icon to favorite it", "右键点击图标即可收藏")
            }
            Custom if state.query.is_empty() => lang.pick(
                "Import a PNG or SVG to get started",
                "点击上方导入 PNG 或 SVG",
            ),
            Recent if state.query.is_empty() => {
                lang.pick("No recently used icons", "暂无最近使用的图标")
            }
            _ => lang.pick("No matching icons", "没有匹配的图标"),
        };
        text(ui, grid.center(), Align2::CENTER_CENTER, msg, 12., p.muted);
    }
    scroll.show(&mut pane(ui, grid), |ui| {
        let rows = items.len().div_ceil(columns);
        let (area, _) = ui.allocate_exact_size(
            vec2(cell.x * columns as f32, cell.y * rows as f32),
            Sense::hover(),
        );
        for (i, &icon) in items.iter().enumerate() {
            let pos = area.min + vec2((i % columns) as f32 * cell.x, (i / columns) as f32 * cell.y);
            let r = Rect::from_min_size(pos, cell);
            if !ui.is_rect_visible(r) {
                continue;
            }
            let title = name(&lib, lang, icon);
            let item = ui
                .interact(r, ui.id().with(icon.index()), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(&title);
            item.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
            if item.hovered() || item.has_focus() {
                hovered = Some(title);
                ui.painter().rect_filled(r.shrink(1.), 4., p.hover);
            }
            if Some(icon) == *selected {
                ui.painter().rect_stroke(
                    r.shrink(1.),
                    4.,
                    (1.5, p.accent),
                    egui::StrokeKind::Inside,
                );
            }
            if lib.favorites.contains(&icon) {
                ui.painter()
                    .circle_filled(r.right_top() + vec2(-5., 5.), 2.5, p.amber);
            }
            super::paint(ui, r.center(), icon);
            if item.secondary_clicked() {
                state.error = lib.favorite(ui.ctx(), icon).err().map(|e| e.text(lang));
            }
            if item.clicked() {
                *selected = Some(icon);
                if let Err(e) = lib.remember(ui.ctx(), icon) {
                    state.error = Some(e.text(lang));
                } else {
                    ui.close();
                }
            }
        }
    });
    let hint = lang.pick("Right-click to toggle favorite", "右键收藏或取消收藏");
    let status = state
        .error
        .as_deref()
        .or(hovered.as_deref())
        .unwrap_or(hint);
    let status_rect = footer
        .shrink2(vec2(9., 0.))
        .with_max_x(footer.right() - 54.);
    text(
        &pane(ui, status_rect),
        status_rect.left_center(),
        Align2::LEFT_CENTER,
        status,
        12.,
        if state.error.is_some() {
            p.danger
        } else {
            p.muted
        },
    );
    if state.error.is_some() {
        ui.interact(status_rect, key.with("error"), Sense::hover())
            .on_hover_text(status);
    }
    text(
        ui,
        footer.right_center() - vec2(10., 0.),
        Align2::RIGHT_CENTER,
        &items.len().to_string(),
        12.,
        p.muted,
    );
    ui.data_mut(|d| d.insert_temp(key, state));
}

#[test]
fn categories_cover_all_builtins_and_search_accepts_both_languages() {
    let lib = Library::default();
    let find = |group, query: &str| {
        State {
            group,
            query: query.into(),
            ..Default::default()
        }
        .results(&lib)
    };
    let all = find(All, "");
    let mut listed: Vec<_> = GROUPS[4..]
        .iter()
        .flat_map(|(g, _, _)| find(*g, ""))
        .collect();
    listed.sort_by_key(|i| i.index());
    assert_eq!(listed, all);
    for (query, id) in [
        ("openAI", 210),
        ("堡垒", 313),
        ("七牛", 194),
        ("脸书", 180),
        ("k8s", 130),
        ("jenkins", 137),
    ] {
        let icons = find(All, query);
        assert_eq!(icons.len(), 1, "{query}");
        assert_eq!(icons[0].index(), id);
    }
    assert!(find(Cloud, "ChatGPT").is_empty());
}
