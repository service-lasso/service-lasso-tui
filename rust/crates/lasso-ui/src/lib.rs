//! Read-only operator presentation. The caller owns transport, time and terminal custody.
mod render;
pub mod visual;

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::layout::Rect;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Independent observations from one validated operator/v2 inventory row.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Row {
    pub service_id: String,
    pub display_name: String,
    pub description: String,
    pub installed: String,
    pub configured: String,
    pub running: String,
    pub health_status: String,
    pub update_status: String,
    pub inbox_unread: Option<u32>,
    pub queue_pending: Option<u32>,
    pub capability_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Refresh,
    Pause,
    Quit,
    Graph,
    Dashboard,
    Details,
}

#[derive(Clone, Copy)]
enum Hit {
    Select(usize),
    Mark(usize),
    Menu,
    SortColumn(Sort),
    Filter,
    Sort,
    Star,
    Details,
    Toggle,
    Help,
    Action(Action),
}

#[derive(Default)]
struct Viewport {
    hits: Vec<(Rect, Hit)>,
    services: Rect,
    inspector: Rect,
    bounds: Rect,
    divider: Rect,
    page: usize,
    detail_limit: usize,
}

#[derive(Default, Copy, Clone, PartialEq, Eq)]
enum Sort {
    #[default]
    Core,
    Name,
    Health,
    Port,
    Cpu,
    Memory,
    Uptime,
}
pub struct Stack {
    group: Option<Group>,
    dependencies: HashMap<String, Vec<String>>,
    consumers: HashMap<String, visual::Consumer>,
    samples: HashMap<String, Vec<f64>>,
    runtime: HashMap<String, visual::RuntimeRow>,
    ports: HashMap<String, u16>,
    favorites_only: bool,
    partial: bool,
    stars: HashSet<String>,
    sort: Sort,
    descending: bool,
    side_fraction: f64,
    dragging: bool,
    marked: BTreeSet<String>,
    mark: Option<String>,
    menu: Option<String>,
    endpoint: String,
    demo: bool,
    rows: Vec<Row>,
    visible: Vec<usize>,
    cursor: usize,
    first: usize,
    detail_offset: usize,
    query: String,
    editing: Option<(String, Option<String>)>,
    help: bool,
    details: bool,
    paused: bool,
    fetching: bool,
    last_success: Option<String>,
    failure: Option<String>,
    viewport: Viewport,
}

impl Stack {
    /// Use a display-safe endpoint label without credentials.
    pub fn new(endpoint: &str, demo: bool) -> Self {
        Self {
            consumers: HashMap::new(),
            samples: HashMap::new(),
            runtime: HashMap::new(),
            ports: HashMap::new(),
            favorites_only: false,
            group: None,
            dependencies: HashMap::new(),
            partial: false,
            stars: HashSet::new(),
            sort: Sort::Core,
            descending: false,
            side_fraction: 0.32,
            dragging: false,
            marked: BTreeSet::new(),
            mark: None,
            menu: None,
            endpoint: endpoint.to_owned(),
            demo,
            rows: vec![],
            visible: vec![],
            cursor: 0,
            first: 0,
            detail_offset: 0,
            query: String::new(),
            editing: None,
            help: false,
            details: false,
            paused: false,
            fetching: true,
            last_success: None,
            failure: None,
            viewport: Viewport::default(),
        }
    }

    /// An in-flight retry does not restore freshness.
    pub fn loading(&mut self) {
        self.fetching = true;
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Atomically replace a complete snapshot. Restore the selected ID, not its old index.
    pub fn loaded(&mut self, rows: Vec<Row>, observed_at: &str) {
        let anchor = self.selected().map(|s| s.service_id.clone());
        self.runtime.clear();
        self.ports.clear();
        self.consumers.clear();
        self.rows = rows;
        self.fetching = false;
        self.failure = None;
        self.last_success = Some(observed_at.to_owned());
        self.reindex(anchor.as_deref());
    }

    /// Pass a bounded public error label, never a transport error or response body.
    /// Authorization and malformed-response failures must set `retain` to false.
    pub fn failed(&mut self, safe_message: &str, retain: bool) {
        self.fetching = false;
        self.failure = Some(safe_message.into());
        if !retain {
            self.rows.clear();
            self.dependencies.clear();
            self.stars.clear();
            self.group = None;
            self.runtime.clear();
            self.consumers.clear();
            self.samples.clear();
            self.ports.clear();
            self.query.clear();
            self.editing = None;
            self.reindex(None);
        }
    }

    pub fn seed_demo_favourites(&mut self) {
        if self.demo {
            self.stars
                .extend(["api", "postgres", "redis"].map(String::from));
        }
    }
    /// Session-only pins; this does not write Core metadata.
    pub fn favourites(&mut self, enabled: bool) {
        let anchor = self.selected().map(|row| row.service_id.clone());
        self.favorites_only = enabled;
        self.reindex(anchor.as_deref());
    }
    pub fn failure_label(&self) -> Option<&str> {
        self.failure.as_deref()
    }
    pub fn filter_label(&self) -> Option<String> {
        if self.editing.is_some() {
            Some(format!("/ {}▏ · Enter apply · Esc cancel", self.query))
        } else if !self.query.is_empty() {
            Some(format!("Filter {} · Esc clear", self.query))
        } else {
            self.group.map(|g| format!("{} · Esc clear", g.name()))
        }
    }
    pub fn set_partial(&mut self, partial: bool) {
        self.partial = partial;
    }
    pub fn set_dependencies(&mut self, edges: Vec<visual::Edge>) {
        self.dependencies.clear();
        for edge in edges {
            self.dependencies
                .entry(edge.to_service_id)
                .or_default()
                .push(edge.from_service_id);
        }
    }
    pub fn seed_history(&mut self, points: HashMap<String, Vec<f64>>) {
        if self.demo {
            self.samples = points;
            self.samples.retain(|id, _| self.consumers.contains_key(id));
        }
    }
    pub fn inventory(&self) -> &[Row] {
        &self.rows
    }
    pub fn inventory_len(&self) -> usize {
        self.rows.len()
    }
    /// Only consume per-service readings from the same admitted snapshot.
    pub fn observe_resources(&mut self, resources: Option<&visual::Resources>) {
        self.consumers.clear();
        if let Some(r) = resources.filter(|r| self.demo == r.demo) {
            for row in &self.rows {
                if row.running != "yes" {
                    continue;
                }
                let id = &row.service_id;
                if let Some(current) = r.rows.get(id) {
                    self.consumers.insert(id.clone(), current.clone());
                }
            }
        }
        self.samples
            .retain(|id, _| self.consumers.get(id).and_then(|c| c.cpu).is_some());
        for (id, reading) in &self.consumers {
            if let Some(cpu) = reading.cpu {
                let samples = self.samples.entry(id.clone()).or_default();
                // Explicit offline sessions start with the lab's sparkline history.
                // A live session only accumulates individually observed samples.
                if self.demo {
                    samples.clear();
                    samples.extend((1..60).map(|i| {
                        let phase = i as f64 * 0.43 + cpu;
                        cpu * (0.75 + 0.23 * phase.sin() + 0.15 * (phase * 3.1).cos())
                    }));
                }
                if samples.len() == 80 {
                    samples.remove(0);
                }
                samples.push(cpu);
            }
        }
        let anchor = self.selected().map(|r| r.service_id.clone());
        self.reindex(anchor.as_deref());
    }

    pub fn set_ports(&mut self, ports: HashMap<String, u16>) {
        self.ports = ports;
        let anchor = self.selected().map(|r| r.service_id.clone());
        self.reindex(anchor.as_deref());
    }

    pub fn summary_area(&self) -> Option<Rect> {
        (!self.details && self.detail_offset == 0 && self.selected().is_some())
            .then_some(self.viewport.inspector)
    }
    pub fn selected(&self) -> Option<&Row> {
        self.visible
            .get(self.cursor)
            .map(|&index| &self.rows[index])
    }

    /// Attach runtime to the last inventory. Clear absent values on every refresh.
    pub fn set_runtime(&mut self, rows: Vec<visual::RuntimeRow>) {
        self.runtime = rows
            .into_iter()
            .map(|r| (r.service_id.clone(), r))
            .collect();
        let anchor = self.selected().map(|r| r.service_id.clone());
        self.reindex(anchor.as_deref())
    }

    /// Marking is session-owned by the host; the view only emits selected IDs.
    pub fn set_marked(&mut self, marked: &BTreeSet<String>) {
        self.marked = marked.clone();
    }
    pub fn take_mark(&mut self) -> Option<String> {
        self.mark.take()
    }
    pub fn take_menu(&mut self) -> Option<String> {
        self.menu.take()
    }
    fn sort_column(&mut self, sort: Sort) {
        self.descending = if self.sort == sort {
            !self.descending
        } else {
            matches!(sort, Sort::Cpu | Sort::Memory | Sort::Uptime)
        };
        self.sort = sort;
        let anchor = self.selected().map(|r| r.service_id.clone());
        self.reindex(anchor.as_deref());
    }
    fn sort_next(&mut self) {
        let next = match self.sort {
            Sort::Cpu => Sort::Memory,
            Sort::Memory => Sort::Uptime,
            Sort::Uptime => Sort::Name,
            Sort::Name => Sort::Core,
            _ => Sort::Cpu,
        };
        self.sort_column(next);
    }
    fn star(&mut self) {
        if let Some(id) = self.selected().map(|r| r.service_id.clone()) {
            if !self.stars.remove(&id) {
                self.stars.insert(id.clone());
            }
            self.reindex(Some(&id))
        }
    }

    fn reindex(&mut self, anchor: Option<&str>) {
        self.viewport.hits.clear();
        let q = self.query.to_lowercase();
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                self.group.is_none_or(|g| g.contains(row))
                    && (!self.favorites_only || self.stars.contains(&row.service_id))
                    && (q.is_empty()
                        || [
                            &row.service_id,
                            &row.display_name,
                            &row.health_status,
                            &row.update_status,
                        ]
                        .iter()
                        .any(|field| field.to_lowercase().contains(&q)))
            })
            .map(|(i, _)| i)
            .collect();
        fn observed<T>(
            a: Option<T>,
            b: Option<T>,
            descending: bool,
            cmp: impl FnOnce(T, T) -> std::cmp::Ordering,
        ) -> std::cmp::Ordering {
            match (a, b) {
                (Some(a), Some(b)) => {
                    let ord = cmp(a, b);
                    if descending { ord.reverse() } else { ord }
                }
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                _ => std::cmp::Ordering::Equal,
            }
        }
        self.visible.sort_by(|&i, &j| {
            let a = &self.rows[i];
            let b = &self.rows[j];
            let ra = self.runtime.get(&a.service_id);
            let rb = self.runtime.get(&b.service_id);
            let ca = self.consumers.get(&a.service_id);
            let cb = self.consumers.get(&b.service_id);
            let direction =
                |ord: std::cmp::Ordering| if self.descending { ord.reverse() } else { ord };
            match self.sort {
                Sort::Core => std::cmp::Ordering::Equal,
                Sort::Name => direction(a.service_id.cmp(&b.service_id)),
                Sort::Health => direction(a.health_status.cmp(&b.health_status)),
                Sort::Port => observed(
                    self.ports.get(&a.service_id),
                    self.ports.get(&b.service_id),
                    self.descending,
                    Ord::cmp,
                ),
                Sort::Cpu => observed(
                    ca.and_then(|r| r.cpu),
                    cb.and_then(|r| r.cpu),
                    self.descending,
                    |a, b| a.total_cmp(&b),
                ),
                Sort::Memory => observed(
                    ca.and_then(|r| r.mib),
                    cb.and_then(|r| r.mib),
                    self.descending,
                    |a, b| a.cmp(&b),
                ),
                Sort::Uptime => observed(
                    ra.and_then(|r| r.uptime_ms),
                    rb.and_then(|r| r.uptime_ms),
                    self.descending,
                    |a, b| a.cmp(&b),
                ),
            }
        });
        let restored = anchor.and_then(|id| {
            self.visible
                .iter()
                .position(|&i| self.rows[i].service_id == id)
        });
        self.cursor = restored.unwrap_or(0);
        if restored.is_none() {
            self.first = 0;
            self.detail_offset = 0;
            self.details = false;
        }
    }

    fn move_cursor(&mut self, to: usize) {
        let to = to.min(self.visible.len().saturating_sub(1));
        if self.cursor != to {
            self.cursor = to;
            self.detail_offset = 0;
            self.viewport.hits.clear();
        }
    }

    fn scroll(&mut self, amount: isize, details: bool) {
        if details {
            self.detail_offset = self
                .detail_offset
                .saturating_add_signed(amount)
                .min(self.viewport.detail_limit);
        } else {
            self.move_cursor(self.cursor.saturating_add_signed(amount));
        }
    }

    fn filter(&mut self) {
        self.details = false;
        self.editing = Some((
            self.query.clone(),
            self.selected().map(|s| s.service_id.clone()),
        ));
    }

    fn key(&mut self, key: KeyEvent) -> Option<Action> {
        use KeyCode::*;
        if key.kind == KeyEventKind::Release {
            return None;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == Char('c') {
            return Some(Action::Quit);
        }
        if self.help {
            if matches!(key.code, Esc | F(1) | Char('?') | Enter) {
                self.help = false;
            }
            return None;
        }
        if self.editing.is_some() {
            match key.code {
                Esc => {
                    let (previous, anchor) = self.editing.take().unwrap_or_default();
                    self.query = previous;
                    self.reindex(anchor.as_deref());
                    return None;
                }
                Enter => {
                    self.editing = None;
                    return None;
                }
                Backspace => {
                    self.query.pop();
                }
                Char(c)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::ALT | KeyModifiers::CONTROL)
                        && !c.is_control()
                        && self.query.len() < 256 =>
                {
                    self.query.push(c)
                }
                _ => return None,
            }
            self.reindex(None);
            return None;
        }
        if key.modifiers == KeyModifiers::CONTROL && key.code == Char('r') {
            return Some(Action::Refresh);
        }
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return None;
        }
        let page = self.viewport.page.max(1) as isize;
        match key.code {
            Char('q') => return Some(Action::Quit),
            F(5) => return Some(Action::Refresh),
            Char(' ') => return Some(Action::Pause),
            F(1) | Char('?') => self.help = true,
            Char('/') => self.filter(),
            Char('o') => self.sort_next(),
            Char('*') => self.star(),
            Esc if self.details => self.details = false,
            Esc => {
                let id = self.selected().map(|r| r.service_id.clone());
                self.query.clear();
                self.group = None;
                self.reindex(id.as_deref())
            }
            Tab | BackTab | Enter => self.details = !self.details && self.selected().is_some(),
            Left => self.details = false,
            Right => self.details = self.selected().is_some(),
            Up | Char('k') => self.scroll(-1, self.details),
            Down | Char('j') => self.scroll(1, self.details),
            PageUp => self.scroll(-page, self.details),
            PageDown => self.scroll(page, self.details),
            Home => self.scroll(isize::MIN, self.details),
            End => self.scroll(isize::MAX, self.details),
            _ => {}
        }
        None
    }

    /// Dispatch events against the most recent frame. The host redraws after input.
    pub fn input(&mut self, event: Event) -> Option<Action> {
        if matches!(event, Event::Resize(..)) {
            self.viewport = Viewport::default();
            self.dragging = false;
            return None;
        }
        if let Event::Mouse(m) = event
            && self.editing.is_none()
            && !self.help
        {
            let pos = (m.column, m.row).into();
            match m.kind {
                MouseEventKind::Down(MouseButton::Left) if self.viewport.divider.contains(pos) => {
                    self.dragging = true;
                    return None;
                }
                MouseEventKind::Drag(MouseButton::Left) if self.dragging => {
                    let bounds = self.viewport.bounds;
                    if bounds.width >= 80 {
                        self.side_fraction = f64::from(
                            bounds
                                .right()
                                .saturating_sub(m.column + 1)
                                .clamp(27, bounds.width - 50),
                        ) / f64::from(bounds.width - 2);
                    }
                    return None;
                }
                MouseEventKind::Up(_) => self.dragging = false,
                MouseEventKind::Down(MouseButton::Right) => {
                    if let Some((_, Hit::Select(i))) = self
                        .viewport
                        .hits
                        .iter()
                        .find(|(r, h)| r.contains(pos) && matches!(h, Hit::Select(_)))
                    {
                        let i = *i;
                        self.move_cursor(i);
                        self.menu = self.selected().map(|r| r.service_id.clone());
                    }
                    return None;
                }
                _ => {}
            }
        }
        if self.viewport.page == 0 {
            return match event {
                Event::Key(k)
                    if k.kind != KeyEventKind::Release
                        && k.code == KeyCode::Char('c')
                        && k.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    Some(Action::Quit)
                }
                _ => None,
            };
        }
        match event {
            Event::Key(key) => self.key(key),
            Event::Mouse(m) if self.editing.is_none() => {
                let pos = (m.column, m.row).into();
                match m.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        let hit = self
                            .viewport
                            .hits
                            .iter()
                            .rev()
                            .find(|(r, _)| r.contains(pos))?
                            .1;
                        if self.help && !matches!(hit, Hit::Help) {
                            return None;
                        }
                        match hit {
                            Hit::Select(i) => {
                                self.details = false;
                                self.move_cursor(i)
                            }
                            Hit::Mark(i) => {
                                self.move_cursor(i);
                                self.mark = self.selected().map(|r| r.service_id.clone());
                            }
                            Hit::Menu => self.menu = self.selected().map(|r| r.service_id.clone()),
                            Hit::SortColumn(sort) => self.sort_column(sort),
                            Hit::Filter => self.filter(),
                            Hit::Sort => self.sort_next(),
                            Hit::Star => self.star(),
                            Hit::Details => self.details = self.selected().is_some(),
                            Hit::Toggle => {
                                self.details = !self.details && self.selected().is_some()
                            }
                            Hit::Help => self.help = !self.help,
                            Hit::Action(a) => return Some(a),
                        }
                    }
                    MouseEventKind::ScrollUp | MouseEventKind::ScrollDown if !self.help => {
                        let inspector = self.viewport.inspector.contains(pos);
                        if inspector || self.viewport.services.contains(pos) {
                            self.details = inspector && self.selected().is_some();
                            self.scroll(
                                if m.kind == MouseEventKind::ScrollUp {
                                    -1
                                } else {
                                    1
                                },
                                inspector,
                            );
                        }
                    }
                    _ => {}
                }
                None
            }
            _ => None,
        }
    }
}

mod groups;
pub use groups::Group;
