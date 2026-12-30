use crate::{
    connection::{Shell, Target, expand_home},
    layout::{Axis, Node},
    session::{Session, log::Writers, login::Login, size},
    settings::{NextTab, Settings},
};
use eframe::egui;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub struct Pane {
    pub target: Target,
    pub session: Result<Session, crate::language::UiError>,
    /// Tells apart the open panes of one session, from 1.
    pub copy: usize,
    /// Printed something while another pane was in use.
    pub unread: bool,
    /// The notice of an ended session was closed.
    pub dismissed: bool,
    /// The text is not coloured by its meaning.
    pub plain: bool,
}

impl Pane {
    pub fn new(
        target: Target,
        cfg: &Settings,
        ctx: &egui::Context,
        integration: Option<&Path>,
        writers: &mut Writers,
        password: Option<String>,
    ) -> Self {
        let session = target.launch().and_then(|mut cmd| {
            let login = match (&target, password) {
                (Target::Remote(_, server), Some(password)) => {
                    Some(Login::prepare(&mut cmd, server, password, ctx))
                }
                _ => None,
            };
            if let Some(dir) = integration
                && cfg.ai.enabled
                && cfg.ai.shell_integration
                && matches!(target, Target::Local(..))
            {
                crate::session::integration::prepare(&mut cmd, dir);
            }
            let mut session =
                Session::spawn_named(cmd, size(96, 28), cfg, ctx, &target.name(), writers)?;
            if let Some(login) = login {
                session.set_login(login);
            }
            Ok(session)
        });
        Self {
            target,
            session,
            copy: 1,
            unread: false,
            dismissed: false,
            plain: false,
        }
    }
    pub fn live(&self) -> bool {
        self.session.as_ref().is_ok_and(|s| !s.exited())
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Group {
    #[default]
    Main,
    Shell,
}

pub struct Tab {
    pub group: Group,
    pub root: Node,
    pub active: u64,
    pub custom_title: String,
    pub maximized: bool,
}

impl Tab {
    pub fn title(&self, pane: &Pane) -> String {
        if self.custom_title.is_empty() {
            if let Ok(session) = &pane.session
                && session.profile.follow_title
                && !session.title.is_empty()
            {
                return session.title.clone();
            }
            let name = pane.target.name();
            match pane.copy {
                1 => name,
                n => format!("{name}:{n}"),
            }
        } else {
            self.custom_title.clone()
        }
    }
}

#[derive(Default)]
pub struct Workspace {
    pub(crate) log_writers: Writers,
    pub tabs: Vec<Tab>,
    pub focused: Group,
    selected: [Option<usize>; 2],
    /// The panes in the order of their last selection.
    visited: Vec<u64>,
    pub panes: BTreeMap<u64, Pane>,
    sequence: u64,
    /// Which tab follows a closed one.
    pub next_tab: NextTab,
    /// Where the bundled shell hooks are kept, if there is a settings directory.
    pub integration: Option<PathBuf>,
}

pub fn local(cfg: &Settings, shell: Shell) -> Target {
    Target::Local(
        shell,
        expand_home(cfg.start_dir.trim()),
        cfg.session_defaults.local.clone(),
    )
}

impl Workspace {
    pub fn index(&self, group: Group) -> Option<usize> {
        self.selected[group as usize]
    }

    pub fn current(&self, group: Group) -> Option<&Tab> {
        self.tabs.get(self.index(group)?)
    }

    pub fn tab_of(&self, id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.root.ids().contains(&id))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let index = self.index(self.focused)?;
        self.tabs.get_mut(index)
    }

    pub fn active_id(&self) -> Option<u64> {
        Some(self.current(self.focused)?.active)
    }
    pub fn active(&self) -> Option<&Pane> {
        self.panes.get(&self.active_id()?)
    }
    pub fn open(
        &mut self,
        target: Target,
        cfg: &Settings,
        ctx: &egui::Context,
        axis: Option<Axis>,
    ) -> u64 {
        self.open_in(target, cfg, ctx, axis, Group::Main)
    }

    pub fn open_in(
        &mut self,
        target: Target,
        cfg: &Settings,
        ctx: &egui::Context,
        axis: Option<Axis>,
        group: Group,
    ) -> u64 {
        self.insert(target, cfg, ctx, axis, group, None)
    }

    /// `password` answers the first password prompt of the SSH client.
    pub fn insert(
        &mut self,
        target: Target,
        cfg: &Settings,
        ctx: &egui::Context,
        axis: Option<Axis>,
        group: Group,
        password: Option<String>,
    ) -> u64 {
        self.sequence += 1;
        let id = self.sequence;
        let mut pane = Pane::new(
            target,
            cfg,
            ctx,
            self.integration.as_deref(),
            &mut self.log_writers,
            password,
        );
        // A split starts a tab group of its own, whose names start afresh.
        if axis.is_none() {
            let name = pane.target.name();
            let used: Vec<usize> = self
                .tabs
                .iter()
                .filter(|tab| tab.group == group)
                .map(|tab| &self.panes[&tab.root.ids()[0]])
                .filter(|pane| pane.target.name() == name)
                .map(|pane| pane.copy)
                .collect();
            pane.copy = (1..).find(|n| !used.contains(n)).unwrap();
        }
        self.panes.insert(id, pane);
        if let (Some(axis), Some(tab)) = (axis, self.active_tab_mut()) {
            tab.root.split(tab.active, id, axis);
            tab.active = id;
            tab.maximized = false;
        } else {
            self.focused = group;
            self.selected[group as usize] = Some(self.tabs.len());
            self.tabs.push(Tab {
                group,
                root: Node::Pane(id),
                active: id,
                custom_title: String::new(),
                maximized: false,
            });
        }
        self.visit(id);
        id
    }

    /// Bring the tab of a pane to the front of its group.
    pub fn select(&mut self, id: u64) -> Option<Group> {
        let index = self.tabs.iter().position(|t| t.root.ids().contains(&id))?;
        let tab = &mut self.tabs[index];
        tab.active = id;
        self.selected[tab.group as usize] = Some(index);
        let group = tab.group;
        self.visit(id);
        Some(group)
    }

    pub fn focus(&mut self, id: u64) {
        if let Some(group) = self.select(id) {
            self.focused = group;
        }
    }

    fn visit(&mut self, id: u64) {
        self.visited.retain(|v| *v != id);
        self.visited.push(id);
    }

    /// The tab of a group that takes over from the closed tab, which was at `index`.
    fn after(&self, group: Group, index: usize) -> Option<usize> {
        let member = |t: &Tab| t.group == group;
        let left = || self.tabs[..index].iter().rposition(member);
        let right = || {
            let next = self.tabs[index..].iter().position(member)?;
            Some(index + next)
        };
        match self.next_tab {
            NextTab::Left => left().or_else(right),
            NextTab::Right => right().or_else(left),
            NextTab::Previous => self
                .visited
                .iter()
                .rev()
                .find_map(|id| {
                    self.tabs
                        .iter()
                        .position(|t| member(t) && t.root.ids().contains(id))
                })
                .or_else(left)
                .or_else(right),
        }
    }

    /// Move a tab to the place of another one.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from.max(to) >= self.tabs.len() {
            return;
        }
        let shown = self.selected.map(|i| i.map(|i| self.tabs[i].active));
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.selected = shown.map(|id| self.tabs.iter().position(|t| Some(t.active) == id));
    }

    pub fn cycle_pane(&mut self, offset: isize) {
        if let Some(tab) = self.active_tab_mut() {
            let ids = tab.root.ids();
            let index = ids.iter().position(|id| *id == tab.active).unwrap_or(0);
            tab.active = ids[(index as isize + offset).rem_euclid(ids.len() as isize) as usize];
        }
    }

    pub fn close(&mut self, id: u64, whole_tab: bool) {
        let Some(idx) = self.tabs.iter().position(|t| t.root.ids().contains(&id)) else {
            return;
        };
        let mut tab = self.tabs.remove(idx);
        let ids = tab.root.ids();
        if whole_tab || ids.len() == 1 {
            for item in ids {
                self.panes.remove(&item);
                self.visited.retain(|other| *other != item);
            }
            for group in [Group::Main, Group::Shell] {
                self.selected[group as usize] = match self.selected[group as usize] {
                    Some(n) if n == idx => self.after(group, idx),
                    Some(n) if n > idx => Some(n - 1),
                    other => other,
                };
            }
        } else {
            self.panes.remove(&id);
            tab.root = tab.root.remove(id).expect("split kept at least one pane");
            if tab.active == id {
                let index = ids.iter().position(|p| *p == id).unwrap_or(0);
                tab.active = tab.root.ids()[index.min(ids.len() - 2)];
                // The tab keeps its latest place among the visited ones.
                let place = |id| self.visited.iter().position(|other| *other == id);
                if let Some(n) = place(id).filter(|n| Some(*n) > place(tab.active)) {
                    self.visited[n] = tab.active;
                }
            }
            self.visited.retain(|other| *other != id);
            tab.maximized = false;
            self.tabs.insert(idx, tab);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn missing() -> Target {
        Target::Local(
            Shell::Sh,
            "invalid relative path".into(),
            Default::default(),
        )
    }

    #[test]
    fn duplicate_and_reconnect_keep_the_local_terminal_settings_at_open_time() {
        let mut cfg = Settings::default();
        cfg.session_defaults.local.wrap = false;
        let opened = local(&cfg, Shell::Sh);
        cfg.session_defaults.local.wrap = true;
        assert_ne!(opened.clone(), local(&cfg, Shell::Sh));
        cfg.session_defaults.local.wrap = false;
        assert_eq!(opened, local(&cfg, Shell::Sh));
    }

    #[test]
    fn closing_a_split_pane_keeps_the_place_of_its_tab() {
        let ctx = egui::Context::default();
        let cfg = Settings::default();
        for cycle in [false, true] {
            let mut desk = Workspace::default();
            let a = desk.open(missing(), &cfg, &ctx, None);
            let b = desk.open(missing(), &cfg, &ctx, Some(Axis::Across));
            let x = desk.open(missing(), &cfg, &ctx, None);
            desk.focus(if cycle { b } else { a });
            if cycle {
                desk.cycle_pane(1);
            }
            assert_eq!(desk.active_id(), Some(a));
            desk.close(a, false);
            let y = desk.open(missing(), &cfg, &ctx, None);
            desk.close(y, true);
            assert_eq!(desk.active_id(), Some(b));
            assert!(desk.panes.contains_key(&x));
        }
    }

    #[test]
    fn moving_a_tab_keeps_every_selection() {
        let ctx = egui::Context::default();
        let cfg = Settings::default();
        let mut desk = Workspace::default();
        let ids: Vec<_> = [Group::Main, Group::Shell, Group::Main]
            .into_iter()
            .map(|group| desk.open_in(missing(), &cfg, &ctx, None, group))
            .collect();
        desk.focus(ids[0]);
        desk.move_tab(0, 2);
        let order: Vec<_> = desk.tabs.iter().map(|t| t.active).collect();
        assert_eq!(order, [ids[1], ids[2], ids[0]]);
        assert_eq!(desk.active_id(), Some(ids[0]));
        assert_eq!(desk.current(Group::Shell).unwrap().active, ids[1]);
        desk.move_tab(2, 1);
        assert_eq!(desk.active_id(), Some(ids[0]));
    }

    #[test]
    fn closing_a_tab_returns_to_the_one_used_before_it() {
        let ctx = egui::Context::default();
        let cfg = Settings::default();
        let mut desk = Workspace::default();
        let ids: Vec<_> = (0..4)
            .map(|_| desk.open(missing(), &cfg, &ctx, None))
            .collect();
        desk.focus(ids[0]);
        desk.focus(ids[2]);
        desk.close(ids[2], true);
        assert_eq!(desk.active_id(), Some(ids[0]));
        desk.close(ids[0], true);
        assert_eq!(desk.active_id(), Some(ids[3]));
    }

    #[test]
    fn closing_tabs_preserves_the_selected_session() {
        let ctx = egui::Context::default();
        let cfg = Settings::default();
        let mut desk = Workspace::default();
        let a = desk.open(missing(), &cfg, &ctx, None);
        let b = desk.open(missing(), &cfg, &ctx, None);
        let c = desk.open(missing(), &cfg, &ctx, None);
        assert_eq!(desk.active_id(), Some(c));
        desk.close(a, true);
        assert_eq!(desk.active_id(), Some(c));
        desk.focus(b);
        desk.close(c, true);
        assert_eq!(desk.active_id(), Some(b));
        desk.close(b, false);
        assert!(desk.tabs.is_empty() && desk.panes.is_empty() && desk.active_id().is_none());
    }

    #[test]
    fn closing_the_active_tab_follows_the_chosen_order() {
        let ctx = egui::Context::default();
        let cfg = Settings::default();
        for (next_tab, expected) in [
            (NextTab::Left, 0),
            (NextTab::Right, 2),
            (NextTab::Previous, 3),
        ] {
            let mut desk = Workspace {
                next_tab,
                ..Default::default()
            };
            let ids: Vec<_> = (0..4)
                .map(|_| desk.open(missing(), &cfg, &ctx, None))
                .collect();
            desk.focus(ids[1]);
            desk.close(ids[1], true);
            assert_eq!(desk.active_id(), Some(ids[expected]), "{next_tab:?}");
        }
        // The last tab has nothing on its right.
        let mut desk = Workspace {
            next_tab: NextTab::Right,
            ..Default::default()
        };
        let a = desk.open(missing(), &cfg, &ctx, None);
        let b = desk.open(missing(), &cfg, &ctx, None);
        desk.close(b, true);
        assert_eq!(desk.active_id(), Some(a));
    }

    #[test]
    fn split_focus_close_and_maximize_are_scoped_to_their_tab() {
        let ctx = egui::Context::default();
        let cfg = Settings::default();
        let mut desk = Workspace::default();
        let a = desk.open(missing(), &cfg, &ctx, None);
        let b = desk.open(missing(), &cfg, &ctx, Some(Axis::Across));
        let c = desk.open(missing(), &cfg, &ctx, Some(Axis::Down));
        assert_eq!(desk.tabs[0].root.ids(), [a, b, c]);
        assert_eq!(desk.active_id(), Some(c));
        desk.tabs[0].maximized = true;
        desk.close(b, false);
        assert!(!desk.tabs[0].maximized);
        assert_eq!(desk.active_id(), Some(c));
        desk.cycle_pane(1);
        assert_eq!(desk.active_id(), Some(a));
        desk.close(a, true);
        assert!(desk.tabs.is_empty() && desk.panes.is_empty());
    }
}
