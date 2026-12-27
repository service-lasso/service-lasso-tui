#[path = "chrome.rs"]
mod chrome;
#[path = "group_cards.rs"]
mod group_cards;
#[cfg(test)]
#[path = "lab_cells.rs"]
mod lab_cells;
#[path = "managed_terminal_app.rs"]
mod managed_terminal_app;
#[path = "stack_forms.rs"]
mod stack_forms;
use crate::{
    browse::Browse,
    logs::Logs,
    operations::Operations,
    panels::*,
    source::{self, Data, Query, ResultSet},
    utc_now,
};
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use lasso_core::{Error, LifecycleAction};
use lasso_ui::{
    Action, Stack,
    visual::{Dashboard, Graph},
};
use ratatui::layout::Constraint::{Length, Min};
use ratatui::{
    prelude::*,
    widgets::{Block, Clear, Paragraph},
};

// Shared lab chrome: dim inactive controls, a single bounded selected tab.
fn chrome_buttons(
    f: &mut Frame,
    hits: &mut Hits,
    r: Rect,
    items: &[(&str, KeyCode)],
    active: usize,
    gap: u16,
) -> u16 {
    let mut x = r.x;
    for (i, &(label, key)) in items.iter().enumerate() {
        let width = Line::raw(label).width() as u16;
        if x + width > r.right() {
            break;
        }
        let rect = Rect::new(x, r.y, width, 1);
        f.render_widget(
            if active == i {
                Line::from(label.bg(CYAN).fg(BG))
            } else {
                Line::from(label.bg(PANEL).fg(DIM))
            },
            rect,
        );
        hits.push((rect, key));
        x += width + gap;
    }
    x
}

fn health_counts(rows: &[lasso_ui::Row]) -> [usize; 4] {
    let mut counts = [0; 4];
    for row in rows {
        let index = if row.running == "no" {
            2
        } else if row.health_status == "healthy" {
            0
        } else if row.health_status == "unhealthy" {
            1
        } else {
            3
        };
        counts[index] += 1;
    }
    counts
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Stack,
    Dashboard,
    Graph,
    Logs,
    Details,
    Explore,
}
use View::{
    Dashboard as Dash, Details as Detail, Explore, Graph as Map, Logs as Log, Stack as List,
};

pub struct App {
    stack: Stack,
    log_copy: Option<crate::log_viewer::copy::Ticket>,
    stack_tab: usize,
    form: stack_forms::Form,
    variable_offset: usize,
    variable_hits: Vec<(Rect, usize)>,
    group_member_hits: Vec<(Rect, lasso_ui::Group, String)>,
    group_filter: String,
    group_edit: Option<String>,
    pub endpoint: String,
    pub setup: bool,
    pub logout: bool,
    pub cycle_profile: bool,
    pub ops: Operations,
    terminal: Option<crate::managed_terminal::view::View>,
    terminal_notice: Option<&'static str>,
    browse: Browse,
    palette: crate::palette::Palette,
    dock: Option<(String, Result<lasso_core::LogPage, Error>)>,
    dock_rect: Rect,
    channel: usize,
    dock_tabs: Vec<Rect>,
    log_ids: Vec<String>,
    incidents: Option<Vec<lasso_ui::visual::Incident>>,
    tail: Option<Result<Vec<lasso_core::LogRow>, Error>>,
    dock_offset: usize,
    dock_requested: Option<String>,
    dash: Dashboard,
    graph: Graph,
    logs: Logs,
    details: Details,
    view: View,
    back: Vec<View>,
    anchor: String,
    demo: bool,
    pub epoch: u64,
    pub pending: bool,
    paused: bool,
    busy: bool,
    loaded: bool,
    partial: bool,
    error: Option<String>,
    stamp: String,
    health: Option<[usize; 4]>,
    need_health: bool,
    hits: Hits,
    log_area: Rect,
    help: bool,
    small: bool,
    dock_rows: Option<u16>,
    drag_dock: bool,
    menu: Option<String>,
    focus: bool,
    still: bool,
    settings: bool,
    setting: usize,
    interval: usize,
    hide_guides: bool,
    marked: std::collections::BTreeSet<String>,
}
impl App {
    pub fn new(endpoint: &str, demo: bool) -> Self {
        let mut graph = Graph::default();
        graph.set_topology(true);
        Self {
            log_copy: None,
            graph,
            endpoint: endpoint.into(),
            setup: false,
            logout: false,
            cycle_profile: false,
            ops: Operations::default(),
            terminal: None,
            terminal_notice: None,
            browse: Browse::default(),
            palette: Default::default(),
            dock: None,
            channel: usize::from(!demo),
            dock_tabs: vec![],
            log_ids: vec![],
            incidents: None,
            tail: None,
            dock_offset: 0,
            dock_rect: Rect::default(),
            dock_requested: None,
            stack: {
                let mut stack = Stack::new(endpoint, demo);
                if demo {
                    stack.seed_demo_favourites()
                }
                stack
            },
            stack_tab: 0,
            form: Default::default(),
            variable_offset: 0,
            variable_hits: vec![],
            group_member_hits: vec![],
            group_filter: String::new(),
            group_edit: None,
            dash: Dashboard::default(),

            logs: Logs::default(),
            details: Details::default(),
            view: List,
            back: vec![],
            anchor: if demo { "api".into() } else { String::new() },
            demo,
            epoch: 0,
            pending: true,
            paused: false,
            busy: false,
            loaded: false,
            partial: false,
            error: None,
            stamp: String::new(),
            health: None,
            need_health: false,
            hits: vec![],
            log_area: Rect::default(),
            help: false,
            small: false,
            dock_rows: None,
            drag_dock: false,
            menu: None,
            focus: false,
            still: false,
            settings: false,
            setting: 0,
            interval: 0,
            hide_guides: false,
            marked: Default::default(),
        }
    }
    fn select_stack_tab(&mut self, tab: usize) {
        if self.ops.locked() {
            self.ops.open = true;
            return;
        }
        let id = self
            .stack
            .selected()
            .map(|row| row.service_id.clone())
            .unwrap_or_default();
        let previous = self.stack_tab;
        self.group_filter.clear();
        self.group_edit = None;
        self.form = Default::default();
        self.stack_tab = tab;
        self.stack.group(None);
        self.stack.favourites(tab == 1);
        self.variable_offset = 0;
        self.dock = None;
        self.dock_requested = None;
        if tab == 4 {
            self.anchor = id;
            self.details = Default::default();
        }
        if tab > 1 || previous > 1 {
            self.reset();
        }
    }
    fn stack_page(&mut self, f: &mut Frame, r: Rect) {
        if self.stack_tab == 2 {
            self.group_cards(f, r)
        } else {
            self.draw_form(f, r)
        }
    }
    fn selected(&self) -> Option<&str> {
        match self.view {
            Explore => self.browse.service(),
            List => self.stack.selected().map(|r| r.service_id.as_str()),
            Dash if self.loaded => self.dash.selected(),
            Map if self.loaded => self.graph.selected(),
            _ => Some(&self.anchor)
                .filter(|s| !s.is_empty())
                .map(String::as_str),
        }
    }
    fn navigate(&mut self, v: View, remember: bool) {
        if v == self.view {
            return;
        }
        let id = self
            .selected()
            .unwrap_or(if self.demo && !self.loaded { "api" } else { "" })
            .to_owned();
        if matches!(v, Detail | Log)
            && (id.is_empty() || self.view == Map && (!self.loaded || !self.graph.can_open()))
        {
            return;
        }
        if remember {
            if matches!(v, Log | Detail) {
                if self.back.last() == Some(&v) {
                    self.back.pop();
                } else {
                    self.back.push(self.view)
                }
            } else {
                self.back.clear()
            }
        }
        self.anchor = id;
        self.view = v;
        self.drag_dock = false;
        self.menu = None;
        if v == List && self.stack_tab > 1 {
            self.stack_tab = 0;
            self.stack.favourites(false)
        }
        if !matches!(v, Dash | Map) {
            self.focus = false;
        }
        self.dock = None;
        self.dock_requested = None;
        self.details = Details::default();
        self.logs = Logs::default();
        self.reset();
        if v == List {
            self.stack.select_service(&self.anchor);
            self.stack.loading();
        }
    }
    fn reset(&mut self) {
        self.close_terminal();
        self.terminal_notice = None;
        self.log_copy = None;
        self.epoch += 1;
        self.pending = true;
        self.busy = false;
        self.loaded = false;
        self.error = None;
        self.partial = false;
        self.health = None;
        self.need_health = false;
        self.stamp.clear();
    }
    pub fn query(&self) -> Query {
        match self.view {
            Explore => self
                .browse
                .query((!self.anchor.is_empty()).then(|| self.anchor.clone())),
            List if self.stack_tab == 4 && !self.anchor.is_empty() => {
                Query::Detail(self.anchor.clone())
            }
            List => Query::Stack,
            Dash => Query::Dashboard,
            Map => Query::Graph,
            Detail
                if matches!(
                    self.details.tab_label(),
                    "Logs" | "Metrics" | "Health history" | "Operation history"
                ) =>
            {
                Query::DetailPage(self.anchor.clone(), self.details.tab_label())
            }
            Detail => Query::Detail(self.anchor.clone()),
            Log => self.logs.query(&self.anchor),
        }
    }
    pub fn following(&self) -> bool {
        !self.ops.open
            && !self.paused
            && (self.view != Log
                || !self.logs.historical
                    && self.logs.edit.is_none()
                    && self.logs.focus.edit.is_none()
                    && (!self.logs.focus.active || self.logs.focus.following && !self.small))
    }
    pub fn started(&mut self) {
        self.pending = false;
        self.busy = true;
        if self.view == List && self.stack_tab <= 1 {
            self.stack.loading()
        }
    }
    pub fn dock_query(&mut self) -> Option<Query> {
        if self.need_health
            && self.loaded
            && !self.paused
            && !self.ops.open
            && self.error.is_none()
            && !self.pending
        {
            self.need_health = false;
            return Some(Query::HealthStrip);
        }
        if self.view != List
            || self.stack_tab > 1
            || self.dock_rect.is_empty()
            || self.ops.open
            || self.stack.modal()
            || !self.loaded
            || self.error.is_some()
        {
            return None;
        }
        let id = self.selected()?.to_string();
        if self.dock_requested.as_ref() == Some(&id) {
            return None;
        }
        self.dock_requested = Some(id.clone());
        if self.channel == 2 {
            return None;
        }
        if self.channel == 0 && !self.demo {
            return Some(Query::AllLogs(id, self.log_ids.clone()));
        }
        Some(Query::Dock(id))
    }
    pub fn receive(&mut self, epoch: u64, result: ResultSet) {
        let result = match result {
            Ok(Data::TerminalStarted) => return,
            Ok(Data::HealthStrip(rows)) => {
                if epoch == self.epoch && self.loaded && self.error.is_none() && !self.paused {
                    self.health = rows.as_deref().map(health_counts);
                }
                return;
            }
            Ok(Data::Op(Ok(crate::operations::Update::LegacyProposal(original, proposal)))) => {
                self.ops
                    .receive_legacy(original, *proposal, epoch, self.epoch);
                return;
            }
            Ok(Data::Op(Ok(crate::operations::Update::LegacyFailure(error)))) => {
                if !self.ops.finish_legacy_epoch(epoch, self.epoch) {
                    return;
                }
                let revoked = matches!(
                    error,
                    lasso_core::LifecycleError::Core(Error::Authentication)
                );
                self.ops.receive(Err(error));
                if revoked {
                    Err(Error::Authentication)
                } else {
                    return;
                }
            }
            Ok(Data::Op(reply)) => {
                if !self.ops.open && matches!(self.view, List | Detail) {
                    self.pending = true
                }
                let revoked = matches!(
                    reply,
                    Err(lasso_core::LifecycleError::Core(Error::Authentication))
                );
                self.ops.receive(reply);
                if !revoked {
                    return;
                }
                Err(Error::Authentication)
            }
            Ok(Data::AllLogs(id, rows)) => {
                if epoch == self.epoch
                    && self.view == List
                    && self.channel == 0
                    && self.selected() == Some(&id)
                {
                    self.tail = Some(rows);
                } else {
                    self.dock_requested = None
                }
                return;
            }
            Ok(Data::Dock(id, page)) => {
                if epoch == self.epoch && self.view == List && self.selected() == Some(&id) {
                    self.dock = Some((id, page))
                } else {
                    self.dock_requested = None
                }
                return;
            }
            other => other,
        };

        if self.epoch != epoch
            && !matches!(result, Err(Error::Authentication | Error::PermissionDenied))
        {
            return;
        }
        // Late authorization errors revoke the cache. They do not own a
        // newer pending request or change whether it should follow.
        let superseded = self.epoch != epoch && self.pending;
        let continuation = self.view == Log && self.logs.historical;
        self.busy = false;
        let time = utc_now();
        // Paused secondary views do not schedule a separate health request.
        // The offline inventory is authoritative only in explicit simulation.
        self.health = if self.demo && self.paused && result.is_ok() {
            match crate::fixture::load(Query::HealthStrip) {
                Ok(Data::HealthStrip(Some(rows))) => Some(health_counts(&rows)),
                _ => None,
            }
        } else {
            None
        };
        self.need_health = false;
        let res = result.and_then(|data| {
            match data {
                Data::TerminalStarted
                | Data::Op(_)
                | Data::AllLogs(..)
                | Data::Dock(..)
                | Data::HealthStrip(_) => {
                    unreachable!()
                }
                Data::Records(rows) => self.browse.load(rows),
                Data::ActivityLogs(scope, rows) => self.browse.load_logs(scope, rows),
                Data::Stack(data, partial, ports, edges) => {
                    self.dock_requested = None;
                    self.partial = partial;
                    self.health = Some(health_counts(&data.rows));
                    self.dash.observe(&data);
                    self.incidents = data.incidents;
                    let ids: Vec<_> = data.rows.iter().map(|r| r.service_id.clone()).collect();
                    if ids != self.log_ids {
                        self.tail = None;
                        self.log_ids = ids;
                    }
                    if self.demo
                        && self.channel == 0
                        && let Ok(Data::AllLogs(_, rows)) =
                            crate::fixture::load(Query::AllLogs(String::new(), vec![]))
                    {
                        self.tail = Some(rows);
                    }
                    self.marked
                        .retain(|id| data.rows.iter().any(|row| row.service_id == *id));
                    self.stack.loaded(data.rows, &time);
                    self.stack.observe_resources(data.resources.as_deref());
                    self.stack.set_runtime(data.runtime);
                    self.stack.set_dependencies(edges);
                    if self.demo {
                        self.stack.seed_history(crate::fixture::demo_cpu_history());
                    }
                    self.stack.set_ports(ports);
                    self.stack.set_partial(partial);
                    if !self.loaded {
                        self.stack.select_service(&self.anchor)
                    }
                }
                Data::Dashboard(data, partial) => {
                    self.partial = partial;
                    self.health = Some(health_counts(&data.rows));
                    self.dash.load(data);
                    if self.demo {
                        self.dash
                            .seed_demo_cpu_history(crate::fixture::demo_cpu_history());
                    }
                    if !self.loaded {
                        self.dash.select(&self.anchor)
                    }
                }
                Data::LiveGraph(data, rows, mut resources, metadata) => {
                    self.health = Some(health_counts(&rows));
                    self.graph.load(data);
                    let readings = rows
                        .into_iter()
                        .map(|row| {
                            let status = if row.running == "no" {
                                "stopped".to_string()
                            } else {
                                row.health_status
                            };
                            let consumer =
                                resources.rows.remove(&row.service_id).unwrap_or_default();
                            (row.service_id, (status, consumer))
                        })
                        .collect();
                    self.graph.set_observations(readings);
                    self.graph.set_metadata(metadata);
                    if !self.loaded {
                        self.graph.select(&self.anchor)
                    }
                }
                Data::Graph(data) => {
                    self.graph.load(data);
                    if self.demo {
                        self.graph.set_simulation(crate::fixture::graph_readings());
                        self.graph.set_history(crate::fixture::demo_cpu_history());
                        self.graph.set_metadata(crate::fixture::graph_metadata());
                    }
                    if !self.loaded {
                        self.graph.select(&self.anchor)
                    }
                }
                Data::Detail(data) => self.details.data = Some(data),
                Data::DetailPage(data, tab, rows) => {
                    self.details.data = Some(data);
                    self.details.set_records(tab, rows);
                }
                Data::Logs(page) => {
                    self.logs.accept(page)?;
                    self.logs.ingest_focus(self.epoch, &self.anchor)?;
                }
            }
            Ok(())
        });
        if let Err(e) = res {
            let keep = source::retain(e);
            if !keep {
                self.close_terminal();
            }
            if self.view == List || matches!(e, Error::Authentication | Error::PermissionDenied) {
                self.stack
                    .failed(&format!("{} · F6 connection · F5 retry", e), keep)
            }
            if !keep {
                self.loaded = false;
                self.variable_hits.clear();
                self.details = Details::default();
                self.logs.latest();
                self.group_member_hits.clear();
                self.marked.clear();
                self.menu = None;
                self.group_filter.clear();
                self.group_edit = None;
                self.form = Default::default();
                self.tail = None;
                self.log_ids.clear();
                self.incidents = None;
                self.ops.cancel_batch();
                self.dash = Dashboard::default();
                self.graph = Graph::default();
                self.graph.set_topology(true);
                self.dock = None;
                self.browse.load(vec![]);
                if superseded && !continuation {
                    self.error = None;
                    return;
                }
                if self.view == Log {
                    self.pending = false;
                    self.logs.historical = true
                }
            }
            self.error = Some(e.to_string().replace("inventory", "data"));
        } else {
            self.error = None;
            self.loaded = true;
            self.stamp = time;
            self.need_health = self.health.is_none() && matches!(self.view, Map | Explore);
        }
    }
    fn refresh(&mut self) {
        if self.view == Log {
            self.logs.latest();
            self.reset()
        } else {
            self.pending = true
        }
    }
    fn pause(&mut self) {
        self.paused = !self.paused;
        if self.demo {
            crate::fixture::pause_clock(self.paused);
        }
        self.stack.set_paused(self.paused);
        if !self.paused && self.following() {
            self.pending = true
        }
    }
    fn log_copy_binding(&self) -> Option<(crate::log_viewer::copy::Binding, &str)> {
        if self.demo
            || self.small
            || self.view != Log
            || !self.loaded
            || self.error.is_some()
            || self.busy
            || self.pending
            || self.ops.open
            || self.ops.locked()
            || !self.logs.focus.active
            || self.logs.focus.edit.is_some()
            || self.logs.edit.is_some()
            || !self.logs.fresh()
        {
            return None;
        }
        let segment = self.logs.focus.cache.segment();
        let scope = segment.scope()?;
        if scope.service != self.anchor
            || scope.stream != crate::logs::STREAMS[self.logs.stream]
            || scope.search != self.logs.search
        {
            return None;
        }
        let row = segment.rows().get(self.logs.focus.selected)?;
        let page = self.logs.page()?;
        if row.value.service_id != self.anchor {
            return None;
        }
        Some((
            crate::log_viewer::copy::Binding {
                epoch: self.epoch,
                endpoint: self.endpoint.clone(),
                service: self.anchor.clone(),
                snapshot: page.snapshot_id.clone(),
                source: page.source_revision.clone(),
                row: row.value.row_id.clone(),
                segment: segment.version(),
                stamp: row.stamp,
                expires: chrono::DateTime::parse_from_rfc3339(&page.expires_at)
                    .ok()?
                    .with_timezone(&chrono::Utc),
            },
            &row.value.text,
        ))
    }
    fn prepare_log_copy(&mut self) {
        let terminal = std::env::var("TERM").unwrap_or_default();
        self.log_copy = self.log_copy_binding().and_then(|(binding, text)| {
            crate::log_viewer::copy::Ticket::new(binding, text, &terminal)
        });
        self.logs.focus.status = if self.log_copy.is_some() {
            None
        } else {
            Some("Clipboard unavailable for this source")
        };
    }
    pub fn emit_log_copy(&mut self, writer: &mut impl std::io::Write) -> bool {
        let terminal = std::env::var("TERM").unwrap_or_default();
        self.emit_log_copy_for_terminal(writer, &terminal)
    }
    fn emit_log_copy_for_terminal(
        &mut self,
        writer: &mut impl std::io::Write,
        terminal: &str,
    ) -> bool {
        let Some(ticket) = self.log_copy.take() else {
            return false;
        };
        let result = match self.log_copy_binding() {
            Some((binding, text)) => ticket.emit(&binding, text, terminal, writer),
            None => Err("Clipboard source is no longer current"),
        };
        self.logs.focus.status = Some(match result {
            Ok(()) => "Clipboard sequence emitted",
            Err(error) => error,
        });
        true
    }
    fn log_input(&mut self, key: KeyCode) {
        let history = self.logs.historical;
        if self.logs.key(key) {
            self.reset();
            if self.logs.page().is_some() {
                self.pending = false;
                self.loaded = true
            }
        } else if self.logs.historical && !history {
            self.freeze()
        }
    }
    fn freeze(&mut self) {
        if self.loaded {
            self.epoch += 1;
            self.pending = false;
            self.busy = false
        }
    }
    pub fn input(&mut self, event: Event) -> bool {
        if self.terminal_active() {
            return self.terminal_input(event);
        }
        if self.small || matches!(event,Event::Key(k) if k.kind==KeyEventKind::Release) {
            return false;
        }
        if self.view == List
            && self.stack_tab == 2
            && (self.group_editing()
                || self.group_filtered() && matches!(event,Event::Key(k) if k.code==Esc))
        {
            let key = if let Event::Key(k) = event {
                Some(k.code)
            } else {
                None
            };
            self.group_input(&event, key);
            return false;
        }
        if self.view == List && self.stack_tab >= 3 && self.form.editing {
            let key = if let Event::Key(k) = event {
                Some(k.code)
            } else {
                None
            };
            self.form_key(&event, key);
            return false;
        }
        if self.view == Dash
            && (self.dash.editing()
                || self.dash.filtered() && matches!(event,Event::Key(k) if k.code==Esc))
        {
            self.dash.input(event);
            return false;
        }
        if self.view == List && self.stack.modal() {
            return self.stack.input(event) == Some(Action::Quit);
        }
        if self.view == Map && self.graph.modal() && !self.ops.open {
            self.graph.input(event);
            return false;
        }
        let key = match event {
            Event::Key(k) if k.modifiers == KeyModifiers::ALT && k.code == Char('c') => Some(Null),
            Event::Key(k) if k.modifiers == KeyModifiers::CONTROL && k.code == Char('k') => {
                Some(Char(':'))
            }
            Event::Key(k) if k.modifiers == KeyModifiers::CONTROL && k.code == Char('r') => {
                Some(F(5))
            }
            Event::Key(k)
                if !k
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                Some(k.code)
            }
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => self
                .hits
                .iter()
                .find(|(r, _)| r.contains((m.column, m.row).into()))
                .map(|x| x.1),
            Event::Mouse(m) if matches!(self.view, Detail | Log) => match m.kind {
                MouseEventKind::ScrollUp => Some(Up),
                MouseEventKind::ScrollDown => Some(Down),
                _ => None,
            },
            _ => None,
        };
        if self.ops.open {
            if self.ops.input(key, event) && matches!(self.view, List | Detail) {
                self.pending = true
            }
            return false;
        }
        if self.view == Explore && (self.browse.edit.is_some() || self.browse.reading()) {
            self.browse.input(key, event);
            return false;
        }
        if self.view == Explore
            && self.browse.page() == crate::browse::BrowsePage::Queue
            && key == Some(Char('M'))
        {
            if self.loaded && self.error.is_none() && !self.paused {
                self.ops.queue(self.demo);
            }
            return false;
        }
        if self.view == Explore
            && self.browse.page() == crate::browse::BrowsePage::Inbox
            && key == Some(Char('M'))
        {
            if self.loaded && self.error.is_none() && !self.paused {
                self.ops.inbox(self.demo);
            }
            return false;
        }
        if self.view == List && self.stack_tab == 3 && key == Some(Char('M')) {
            if self.loaded && self.error.is_none() && !self.paused {
                self.ops.fleet(self.demo);
            }
            return false;
        }
        if self.view == Map && key == Some(Char('M')) {
            if self.loaded
                && self.error.is_none()
                && !self.paused
                && self.graph.can_open()
                && let Some(id) = self.graph.selected().map(str::to_owned)
            {
                self.ops.metadata(&id, self.demo);
            }
            return false;
        }
        if let Some(id) = self.menu.clone() {
            if let Some(Char(code @ ('c' | 'R' | 'e' | 'a' | 't' | 'D' | 'h' | 'o'))) = key {
                self.menu = None;
                if self.loaded
                    && self.error.is_none()
                    && !self.paused
                    && self.selected() == Some(&id)
                {
                    if code == 'o' {
                        self.ops
                            .start(&id, LifecycleAction::RecoveryDoctor, self.demo);
                    } else if code == 'h' {
                        self.ops.history(&id, self.demo);
                    } else if matches!(code, 'a' | 't' | 'D') {
                        self.ops.service_form(
                            &id,
                            match code {
                                'a' => 0,
                                't' => 1,
                                _ => 2,
                            },
                            self.demo,
                        );
                    } else if code == 'e' {
                        self.ops.config(&id, self.demo);
                    } else {
                        self.ops.start(
                            &id,
                            if code == 'c' {
                                LifecycleAction::Configure
                            } else {
                                LifecycleAction::Reload
                            },
                            self.demo,
                        );
                    }
                }
                return false;
            }
            if matches!(key, Some(Esc | Char('q'))) {
                self.menu = None;
            }
            if let Some(code @ (Char('d' | 'l' | 's' | 'r' | 'x' | 'm') | Enter)) = key {
                self.menu = None;
                if self.loaded
                    && self.error.is_none()
                    && self.view == List
                    && self.selected() == Some(&id)
                {
                    return self.input(Event::Key(crossterm::event::KeyEvent::new(
                        code,
                        KeyModifiers::NONE,
                    )));
                }
            }
            return false;
        }
        if self.settings {
            self.settings_key(key);
            return false;
        }
        if self.help {
            if matches!(key, Some(Esc | Char('?') | F(1) | Enter)) {
                self.help = false
            }
            return false;
        }
        if self.view == Log && self.logs.focus.active {
            if let Event::Key(k) = event
                && k.modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
            {
                if k.modifiers == KeyModifiers::CONTROL
                    && k.code == Char('u')
                    && let Some(edit) = &mut self.logs.focus.edit
                {
                    edit.clear();
                }
                return false;
            }
            if let Some(code) = key {
                if self.logs.focus.edit.is_none() && code == Char('y') {
                    self.prepare_log_copy();
                    return false;
                }
                self.log_copy = None;
                let was_following = self.logs.focus.following;
                if self.logs.focus.edit.is_none() && code == Char('s') {
                    self.logs.retire_focus_query();
                    self.logs.stream = (self.logs.stream + 1) % crate::logs::STREAMS.len();
                    self.logs.latest();
                    self.logs.historical = !self.logs.focus.following;
                    self.logs.focus.cache = Default::default();
                    self.reset();
                } else {
                    self.logs.focus.key(code);
                    if !self.logs.focus.active {
                        self.logs.restore_focus_origin();
                    }
                    self.logs.historical = !self.logs.focus.following;
                    if was_following && !self.logs.focus.following {
                        self.freeze();
                    }
                    if !was_following
                        && self.logs.focus.following
                        && self.loaded
                        && self.error.is_none()
                    {
                        if self.logs.index > 0 {
                            self.logs.latest();
                            self.logs.focus.cache = Default::default();
                            self.reset();
                        } else {
                            self.pending = true;
                        }
                    }
                }
            }
            return false;
        }
        if self.view == Log
            && key == Some(Enter)
            && self.logs.edit.is_none()
            && self.loaded
            && self.error.is_none()
            && self.logs.fresh()
        {
            if self.logs.ingest_focus(self.epoch, &self.anchor).is_ok() {
                self.logs.enter_focus();
            } else {
                self.error = Some("Log source refused".into());
            }
            return false;
        }
        if self.view == Log && self.logs.edit.is_some() {
            if let (Event::Key(_), Some(k)) = (event, key) {
                self.log_input(k)
            }
            return false;
        }
        if self.palette.open {
            if let Some((target, tab)) = self.palette.input(key, event) {
                let press = |k| Event::Key(crossterm::event::KeyEvent::new(k, KeyModifiers::NONE));
                self.input(press(target));
                if let Some(c) = tab {
                    self.input(press(Char(c)));
                }
            }
            return false;
        }
        if self.view == List {
            if let Some(Tab | BackTab) = key {
                self.select_stack_tab((self.stack_tab + if key == Some(Tab) { 1 } else { 4 }) % 5);
                return false;
            }
            if self.stack_tab <= 1
                && let Event::Mouse(m) = event
            {
                if m.kind == MouseEventKind::Down(MouseButton::Left)
                    && self.dock_offset > 0
                    && m.row == self.dock_rect.y
                    && m.column + 15 >= self.dock_rect.right()
                {
                    self.dock_offset = 0;
                    return false;
                }
                if m.kind == MouseEventKind::Down(MouseButton::Left)
                    && let Some(i) = self
                        .dock_tabs
                        .iter()
                        .position(|r| r.contains((m.column, m.row).into()))
                {
                    self.channel = i;
                    self.dock_requested = None;
                    self.tail = None;
                    self.dock_offset = 0;
                    if self.demo
                        && i == 0
                        && let Ok(Data::AllLogs(_, rows)) =
                            crate::fixture::load(Query::AllLogs(String::new(), vec![]))
                    {
                        self.tail = Some(rows);
                    }
                    return false;
                }
                if self.dock_rect.contains((m.column, m.row).into()) {
                    match m.kind {
                        MouseEventKind::ScrollUp => {
                            self.dock_offset = self.dock_offset.saturating_add(3);
                            return false;
                        }
                        MouseEventKind::ScrollDown => {
                            self.dock_offset = self.dock_offset.saturating_sub(3);
                            return false;
                        }
                        _ => {}
                    }
                }
                match m.kind {
                    MouseEventKind::Down(MouseButton::Left)
                        if m.row == self.dock_rect.y
                            && m.column > 15
                            && m.column + 18 < self.dock_rect.right() =>
                    {
                        self.drag_dock = true;
                        return false;
                    }
                    MouseEventKind::Drag(MouseButton::Left) if self.drag_dock => {
                        self.dock_rows = Some(self.dock_rect.bottom().saturating_sub(m.row));
                        return false;
                    }
                    MouseEventKind::Up(_) => self.drag_dock = false,
                    _ => {}
                }
            }
            if self.stack_tab == 2 && self.group_input(&event, key) {
                return false;
            }
            if self.stack_tab >= 3 && self.form_key(&event, key) {
                return false;
            }
            if self.stack_tab == 3 {
                if key == Some(Char('c')) {
                    self.marked.clear();
                    self.variable_offset = 0;
                    return false;
                }
                if let Some(Char(verb @ ('s' | 'x' | 'r'))) = key
                    && self.loaded
                    && self.error.is_none()
                    && !self.paused
                    && !self.marked.is_empty()
                {
                    let action = match verb {
                        's' => LifecycleAction::Start,
                        'x' => LifecycleAction::Stop,
                        _ => LifecycleAction::Restart,
                    };
                    self.review_marked(action);
                    return false;
                }
            }
            if self.stack_tab != 0 && key == Some(Esc) {
                self.select_stack_tab(0);
                return false;
            }
        }
        if self.view == List
            && self.stack_tab == 4
            && let Event::Mouse(m) = event
            && m.kind == MouseEventKind::Down(MouseButton::Left)
            && let Some((_, index)) = self
                .variable_hits
                .iter()
                .find(|(r, _)| r.contains((m.column, m.row).into()))
        {
            self.variable_offset = *index;
            self.variable_hits.clear();
            self.group_member_hits.clear();
            return false;
        }
        if self.view == List
            && let Some(Char(c)) = key
            && let Some(tab) = "SFGBV".find(c)
        {
            self.select_stack_tab(tab);
            return false;
        }
        if self.view == List && self.stack_tab > 1 {
            if self.stack_tab == 4
                && let Some(code) = key
                && let Some(next) = scroll(code, self.variable_offset)
            {
                self.variable_offset = next;
                return false;
            }
            if matches!(key, Some(Char('s' | 'x' | 'r'))) {
                return false;
            }
        }
        if self.view == Detail {
            if key == Some(Enter) && self.details.tab_label() == "Terminal" {
                self.begin_terminal();
                return false;
            }
            if let Event::Mouse(m) = event
                && m.kind == MouseEventKind::Down(MouseButton::Left)
                && self.details.pointer(m.column, m.row)
            {
                return false;
            }
            if let Some(k) = key
                && self.details.owns_key(k)
            {
                let previous = self.details.tab_label();
                self.details.key(k);
                if self.details.tab_label() != previous {
                    self.reset();
                }
                return false;
            }
        }
        if self.view == Explore && self.browse.section == 5 && self.loaded && self.error.is_none() {
            use crate::browse::BrowsePage;
            let page = self.browse.page();
            if matches!(key, Some(Char('a'))) && page == BrowsePage::Register {
                self.ops.register(self.demo);
                return false;
            }
            if let Some(row) = self.browse.selected_record() {
                if page == BrowsePage::Catalog && key == Some(Char('a')) {
                    self.ops.catalog(&row.id.clone(), self.demo);
                    return false;
                }
                if page == BrowsePage::Updates
                    && let Some(id) = row.service.clone()
                {
                    let action = match key {
                        Some(Char('c')) => Some(lasso_core::LifecycleAction::UpdateCheck),
                        Some(Char('w')) => Some(lasso_core::LifecycleAction::UpdateDownload),
                        Some(Char('a')) => Some(lasso_core::LifecycleAction::UpdateInstall),
                        _ => None,
                    };
                    if let Some(action) = action {
                        self.ops.start(&id, action, self.demo);
                        return false;
                    }
                }
            }
        }
        // Footer buttons and keyboard input must take the same guarded route.
        let event = if matches!(event, Event::Mouse(_))
            && let Some(code) = key
        {
            Event::Key(crossterm::event::KeyEvent::new(code, KeyModifiers::NONE))
        } else {
            event
        };
        match key {
            Some(Char('z')) if matches!(self.view, Dash | Map) => self.focus = !self.focus,
            Some(Char('m')) if matches!(self.view, Dash | Map) => self.still = !self.still,
            Some(Esc) if self.view == Dash && self.dash.clear_inspection() => {}
            Some(Esc) if self.view == Map && self.graph.close_overlay() => {}
            Some(Esc) if self.focus => self.focus = false,
            Some(Char('m'))
                if self.view == List
                    && self.stack_tab <= 1
                    && self.loaded
                    && self.error.is_none() =>
            {
                if let Some(id) = self.selected().map(str::to_owned)
                    && !self.marked.remove(&id)
                {
                    self.marked.insert(id);
                }
            }
            Some(Char('b')) if self.view == List => self.select_stack_tab(3),
            Some(Char(',')) => self.settings = true,
            Some(F(4)) => self.admin('D'),
            Some(F(2)) => {
                self.input(Event::Key(crossterm::event::KeyEvent::new(
                    Char('7'),
                    KeyModifiers::NONE,
                )));
                self.input(Event::Key(crossterm::event::KeyEvent::new(
                    Char('I'),
                    KeyModifiers::NONE,
                )));
            }
            Some(Char(':')) => {
                self.palette = Default::default();
                self.palette.open = true
            }

            Some(Null)
                if !self.demo
                    && self.view == Explore
                    && self.browse.page() == crate::browse::BrowsePage::Instances =>
            {
                if self.ops.session_locked() {
                    self.ops.open = true;
                } else {
                    self.cycle_profile = true;
                }
            }
            Some(F(10)) if !self.demo => {
                if self.ops.session_locked() {
                    self.ops.open = true;
                } else {
                    self.logout = true;
                }
            }
            Some(Enter)
                if self.demo
                    && self.view == Explore
                    && self.browse.page() == crate::browse::BrowsePage::Instances =>
            {
                self.settings = true
            }
            Some(F(6)) if self.demo => self.settings = true,
            Some(F(6)) => {
                if self.ops.session_locked() {
                    self.ops.open = true
                } else {
                    self.setup = true
                }
            }
            Some(F(3)) => self.ops.open = true,
            Some(F(8))
                if matches!(self.view, List | Detail)
                    && self.loaded
                    && self.error.is_none()
                    && !self.paused =>
            {
                self.menu = self.selected().map(str::to_owned);
            }
            Some(Char('s' | 'x' | 'r'))
                if matches!(self.view, List | Detail) && self.loaded && self.error.is_none() =>
            {
                if let Some(id) = self.selected().map(str::to_owned) {
                    let action = match key {
                        Some(Char('s')) => LifecycleAction::Start,
                        Some(Char('x')) => LifecycleAction::Stop,
                        _ => LifecycleAction::Restart,
                    };
                    self.ops.start(&id, action, self.demo)
                }
            }
            Some(Char('q')) if self.ops.session_locked() => self.ops.open = true,
            Some(Char('q')) => return true,
            Some(Char('1')) => self.navigate(List, true),
            Some(Char('2')) => self.navigate(Dash, true),
            Some(Char('3')) => self.navigate(Map, true),
            Some(Char(c @ '4'..='7')) => {
                let section = c as u8 - b'0';
                if self.view != Explore || self.browse.section != section {
                    self.navigate(Explore, true);
                    self.browse = Browse::new(section);
                    self.reset()
                }
            }
            Some(Char('l')) => self.navigate(Log, true),
            Some(Enter) if self.view == List && self.stack_tab <= 1 => self.navigate(Detail, true),
            Some(Enter)
                if self.view == Explore
                    && self.browse.page() == crate::browse::BrowsePage::LiveLogs
                    && self.browse.service().is_some() =>
            {
                self.navigate(Log, true)
            }
            Some(Enter) if self.view == Explore && self.browse.idle_operations() => {
                self.navigate(List, true)
            }
            Some(Enter) if self.view == Explore && self.browse.service().is_none() => {
                self.browse.input(Some(Enter), event);
            }
            Some(Enter) if self.view == Explore => self.navigate(Detail, true),
            Some(Esc) if self.view == Explore && self.browse.filtered() => {
                self.browse.input(key, event);
            }

            Some(Char('d')) => self.navigate(Detail, true),
            Some(Esc) if self.view != List => {
                let v = self.back.pop().unwrap_or(List);
                self.navigate(v, false)
            }
            Some(Char(' ')) => self.pause(),
            Some(F(5))
                if self.demo
                    && !matches!(event, Event::Key(k) if k.modifiers == KeyModifiers::CONTROL) =>
            {
                self.settings = true
            }
            Some(F(5)) => self.refresh(),
            Some(Char('?') | F(1)) => self.help = true,
            _ => match self.view {
                Explore => {
                    if self.browse.input(key, event) {
                        self.reset()
                    }
                }
                List if self.stack_tab <= 1 => {
                    let action = self.stack.input(event);
                    if self.loaded && self.error.is_none() {
                        if let Some(id) = self.stack.take_mark()
                            && !self.marked.remove(&id)
                        {
                            self.marked.insert(id);
                        }
                        if let Some(id) = self.stack.take_menu()
                            && self.selected() == Some(&id)
                        {
                            self.menu = Some(id);
                        }
                    } else {
                        self.stack.take_mark();
                        self.stack.take_menu();
                    }
                    match action {
                        Some(Action::Quit) => return true,
                        Some(Action::Refresh) => self.refresh(),
                        Some(Action::Pause) => self.pause(),
                        Some(Action::Dashboard) => self.navigate(Dash, true),
                        Some(Action::Graph) => self.navigate(Map, true),
                        Some(Action::Details) => self.navigate(Detail, true),
                        None => {}
                    }
                }
                Dash | Map if self.loaded => {
                    let open = if self.view == Dash {
                        self.dash.input(event)
                    } else {
                        self.graph.input(event)
                    };
                    if self.view == Dash
                        && let Some((action, target)) = self.dash.take_navigation()
                    {
                        match (action, target) {
                            ("storage", _) => {
                                self.navigate(Explore, true);
                                self.browse = Browse::new(6);
                                let key = Char('S');
                                self.browse.input(
                                    Some(key),
                                    Event::Key(crossterm::event::KeyEvent::new(
                                        key,
                                        KeyModifiers::NONE,
                                    )),
                                );
                            }
                            ("health", Some(id)) if self.selected() == Some(id.as_str()) => {
                                self.navigate(Detail, true);
                                self.details.key(Char('B'));
                                self.details.key(Char('h'));
                            }
                            ("checks", _) => {
                                self.dash.input(Event::Key(crossterm::event::KeyEvent::new(
                                    Char('H'),
                                    KeyModifiers::NONE,
                                )));
                            }
                            _ => {}
                        }
                        return false;
                    }
                    if self.view == Map
                        && let Some((id, action)) = self.graph.take_action()
                        && self.error.is_none()
                    {
                        self.ops.start(
                            &id,
                            match action {
                                Char('s') => LifecycleAction::Start,
                                Char('x') => LifecycleAction::Stop,
                                Char('r') => LifecycleAction::Restart,
                                _ => return false,
                            },
                            self.demo,
                        );
                    }
                    if let Some(id) = open {
                        self.navigate(List, true);
                        self.anchor = id;
                        self.stack.select_service(&self.anchor)
                    }
                }
                Detail => {
                    if let Some(k) = key {
                        self.details.key(k)
                    }
                }
                Log => {
                    if let Some(k) = key {
                        self.log_input(k)
                    } else if let Event::Mouse(m) = event
                        && m.kind == MouseEventKind::Down(MouseButton::Left)
                        && self.log_area.contains((m.column, m.row).into())
                    {
                        let row = self.logs.first + (m.row - self.log_area.y) as usize;
                        if self.logs.page().is_some_and(|page| row < page.rows.len()) {
                            self.logs.select(row);
                            self.freeze()
                        }
                    }
                }
                _ => {}
            },
        }
        false
    }
    fn status_row(&mut self, f: &mut Frame, r: Rect) {
        f.render_widget(Clear, r);
        f.buffer_mut().set_style(r, Style::new().fg(DIM).bg(BG));
        let pause = format!("Ⅱ Pause · {}s", self.refresh_interval().as_secs());
        let resume = format!("▶ Resume · {}s", self.refresh_interval().as_secs());
        let control = if self.paused {
            &resume
        } else if self.busy {
            "↻ Refreshing"
        } else {
            &pause
        };
        let time = if self.demo {
            crate::fixture::clock()
        } else if self.stamp.is_empty() {
            utc_now()
        } else {
            self.stamp.clone()
        };
        let time = time.trim_end_matches(" UTC");
        let pad = if self.paused { " " } else { "  " };
        let right = format!("{time}  {control}{pad}");
        let right_width = Line::raw(&right).width() as u16;
        let available = r.width.saturating_sub(right_width + 2);
        let error = self.error.as_deref().or_else(|| {
            (self.view == List && !self.loaded)
                .then(|| self.stack.failure_label())
                .flatten()
        });
        let endpoint = format!("◆ {} ▾ ", safe(&self.endpoint));
        let mut endpoint_width = (Line::raw(&endpoint).width() as u16)
            .min(available)
            .min(if error.is_some() { 14 } else { 28 });
        let mut spans = vec![];
        if let Some(error) = error {
            let error = if self.view == List {
                self.stack.failure_label().unwrap_or(error)
            } else {
                error
            };
            spans.push(
                format!(
                    " {} · {}",
                    if self.loaded { "Stale" } else { "Unavailable" },
                    safe(error)
                )
                .fg(AMBER),
            );
        } else if let Some(notice) = self.terminal_notice {
            spans.push(format!(" Terminal · {notice}").fg(AMBER));
        } else if !self.loaded {
            spans.push(" Loading…".fg(DIM));
        } else {
            spans.push(if self.partial {
                " Partial ".fg(AMBER)
            } else if self.demo {
                " ".fg(DIM)
            } else {
                " Current ".fg(GREEN)
            });
            if let Some([healthy, bad, stopped, unknown]) = self.health {
                let state_width = spans.iter().map(Span::width).sum::<usize>();
                let mut counts = vec![
                    format!("● {healthy} healthy  ").fg(GREEN),
                    format!("▲ {bad} unhealthy  ").fg(AMBER),
                    format!("○ {stopped} stopped  ").fg(DIM),
                    format!("? {unknown} unrated").fg(DIM),
                ];
                if self.demo && unknown == 0 {
                    let (ok, slow, off) = if r.width < 94 {
                        ("ok", "slow", "off")
                    } else {
                        ("healthy", "degraded", "stopped")
                    };
                    counts = vec![
                        format!("● {healthy} {ok}  ").fg(GREEN),
                        format!("▲ {bad} {slow}  ").fg(AMBER),
                        format!("○ {stopped} {off}").fg(DIM),
                    ];
                }
                if self.demo && unknown == 0 && r.width < 94 {
                    counts = vec![
                        format!("● {healthy}  ").fg(GREEN),
                        format!("▲ {bad}  ").fg(AMBER),
                        format!("○ {stopped}").fg(DIM),
                    ];
                }
                if state_width + counts.iter().map(Span::width).sum::<usize>()
                    > available.saturating_sub(endpoint_width) as usize
                {
                    counts = vec![
                        format!("●{healthy} ").fg(GREEN),
                        format!("▲{bad} ").fg(AMBER),
                        format!("○{stopped} ").fg(DIM),
                        format!("?{unknown}").fg(DIM),
                    ];
                    let width = state_width + counts.iter().map(Span::width).sum::<usize>();
                    endpoint_width = endpoint_width.min(
                        available
                            .saturating_sub(width.min(u16::MAX as usize) as u16)
                            .max(6),
                    );
                    if width > available.saturating_sub(endpoint_width) as usize {
                        counts = vec!["Counts …".fg(DIM)];
                    }
                }
                spans.extend(counts);
            }
        }
        self.hits
            .push((Rect::new(r.x + 1, r.y, endpoint_width, 1), F(2)));
        f.render_widget(endpoint.fg(INK), Rect::new(r.x + 1, r.y, endpoint_width, 1));
        f.render_widget(
            Line::from(spans),
            Rect::new(
                r.x + 1 + endpoint_width,
                r.y,
                available.saturating_sub(endpoint_width),
                1,
            ),
        );
        f.render_widget(
            Line::from(vec![time.fg(DIM), format!("  {control}{pad}").fg(CYAN)]),
            Rect::new(r.right() - right_width, r.y, right_width, 1),
        );
        if self.paused || !self.busy {
            let width = Line::raw(control).width() as u16;
            self.hits.push((
                Rect::new(r.right() - width - pad.len() as u16, r.y, width, 1),
                Char(' '),
            ));
        }
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let r = f.area();
        self.hits.clear();
        self.variable_hits.clear();
        self.group_member_hits.clear();
        self.log_area = Rect::default();
        self.small = r.width < 80 || r.height < 24;
        if self.draw_terminal(f) {
            return;
        }
        if self.small {
            f.render_widget(
                Paragraph::new("Resize to 80 × 24 or larger · input suspended · Ctrl+C exits")
                    .fg(AMBER)
                    .centered()
                    .wrap(ratatui::widgets::Wrap { trim: true }),
                Rect::new(0, r.height / 2, r.width, r.height - r.height / 2),
            );
            return;
        }
        let [top, status, body, foot] =
            Layout::vertical([Length(1), Length(1), Min(1), Length(2)]).areas(r);
        f.buffer_mut().set_style(r, Style::default().fg(INK).bg(BG));
        self.browse.set_playback(self.paused, self.error.is_some());
        self.graph.set_still(self.still || self.paused);
        self.dash.set_still(self.still || self.paused);
        let immersive = self.focus && self.loaded && matches!(self.view, Dash | Map);
        self.dash.show_guides(!self.hide_guides);
        if immersive {
            self.focus_bar(f, top);
            let full = Rect::new(0, 1, r.width, r.height - 1);
            if self.view == Dash {
                self.dash.draw_focused(f, full)
            } else {
                self.graph.draw_focused(f, full)
            }
        } else {
            if self.view == List && self.stack_tab <= 1 {
                let dock_height = self
                    .dock_rows
                    .unwrap_or((((r.height - 5) as u32 * 3 + 5) / 10) as u16);
                self.stack.set_marked(&self.marked);
                let [stack, dock, _] = Layout::vertical([
                    Min(14),
                    Length(dock_height.clamp(4, r.height - 17)),
                    Length(2),
                ])
                .areas(r);
                self.stack.draw_in(f, stack);
                if self.loaded
                    && self.error.is_none()
                    && !self.stack.modal()
                    && let (Some(rect), Some(row)) =
                        (self.stack.summary_area(), self.stack.selected())
                {
                    let controls: &[(&str, KeyCode, Color)] = match row.running.as_str() {
                        "yes" => &[
                            ("[r] Restart", Char('r'), CYAN),
                            ("[x] Stop", Char('x'), Color::Rgb(255, 108, 118)),
                        ],
                        "no" => &[("[s] Start", Char('s'), GREEN)],
                        _ => &[],
                    };
                    let mut x = rect.x + 2;
                    for &(label, code, fg) in controls {
                        let len = label.len() as u16;
                        let area = Rect::new(x, rect.bottom() - 2, len, 1);
                        f.render_widget(label.fg(fg).bg(PANEL), area);
                        self.hits.push((area, code));
                        x += len + 1;
                    }
                }
                f.buffer_mut().set_style(dock, Style::default().bg(BG));
                let dock = dock.inner(Margin::new(1, 0));
                self.dock_rect = dock;
                if !dock.is_empty() {
                    let current_id = self.selected().unwrap_or("").to_owned();
                    let id = current_id.as_str();
                    let block = Block::bordered()
                        .border_type(ratatui::widgets::BorderType::Rounded)
                        .border_style(Color::Rgb(45, 67, 85))
                        .bg(PANEL);
                    let rect = block.inner(dock);
                    f.render_widget(block, dock);
                    let label = if self.dock_offset > 0 {
                        " ▶ Follow "
                    } else if self.error.is_some() {
                        " Stale "
                    } else {
                        " ● Following "
                    };
                    let x = dock.right() - 2 - Line::raw(label).width() as u16;
                    f.render_widget(
                        label
                            .fg(if self.dock_offset > 0 || self.error.is_some() {
                                AMBER
                            } else {
                                GREEN
                            })
                            .bg(PANEL),
                        Rect::new(x, dock.y, 15.min(dock.right() - x), 1),
                    );
                    self.dock_tabs.clear();
                    let mut pos = dock.x + 2;
                    for (i, name) in ["All logs", id, "Events"].into_iter().enumerate() {
                        let name = if i == 1 {
                            safe(name)
                                .chars()
                                .take((x - pos).saturating_sub(13) as usize)
                                .collect()
                        } else {
                            name.to_owned()
                        };
                        let label = format!(" {name} ");
                        let tab = Rect::new(pos, dock.y, Line::raw(&label).width() as u16, 1);
                        self.dock_tabs.push(tab);
                        f.render_widget(
                            label
                                .fg(if self.channel == i { CYAN } else { DIM })
                                .bg(PANEL),
                            tab,
                        );
                        pos += tab.width + 1;
                    }
                    self.hits
                        .push((Rect::new(x, dock.y, dock.right() - x, 1), Char(' ')));
                    let rows = match self.channel {
                        0 => self.tail.as_ref().map(|v| v.as_deref().map_err(|e| *e)),
                        1 => self
                            .dock
                            .as_ref()
                            .filter(|(owner, _)| owner == id)
                            .map(|(_, v)| v.as_ref().map(|p| p.rows.as_slice()).map_err(|e| *e)),
                        _ => None,
                    };
                    let mut lines: Vec<Line> = if self.channel == 2 {
                        match &self.incidents {
                            Some(v) if v.is_empty() => vec![" No recent events".fg(DIM).into()],
                            Some(v) => v
                                .iter()
                                .rev()
                                .map(|e| {
                                    Line::from(vec![
                                        format!(" {}  ", e.at.get(11..19).unwrap_or("—")).fg(DIM),
                                        "EVENT  ".fg(LAV),
                                        format!(
                                            "{:<12}",
                                            safe(&e.service_id)
                                                .chars()
                                                .take(11)
                                                .collect::<String>()
                                        )
                                        .fg(CYAN),
                                        safe(&e.kind).fg(INK),
                                    ])
                                })
                                .collect(),
                            None => vec![" Event history unavailable".fg(DIM).into()],
                        }
                    } else {
                        match rows {
                            Some(Ok([])) => vec![" No log records".fg(DIM).into()],
                            Some(Ok(rows)) => rows
                                .iter()
                                .map(|row| {
                                    Line::from(vec![
                                        format!(" {}  ", row.time.get(11..19).unwrap_or("—"))
                                            .fg(DIM),
                                        format!("{:<7}", row.stream).fg(
                                            if matches!(row.stream.as_str(), "stderr" | "WARN") {
                                                AMBER
                                            } else {
                                                GREEN
                                            },
                                        ),
                                        format!(
                                            "{:<12}",
                                            safe(&row.service_id)
                                                .chars()
                                                .take(11)
                                                .collect::<String>()
                                        )
                                        .fg(CYAN),
                                        safe(&row.text).fg(INK),
                                    ])
                                })
                                .collect(),
                            Some(Err(e)) => vec![
                                format!(" {}", e.to_string().replace("inventory", "logs"))
                                    .fg(AMBER)
                                    .into(),
                            ],
                            None => vec![
                                if id.is_empty() {
                                    " Select a service"
                                } else {
                                    " Reading logs…"
                                }
                                .fg(DIM)
                                .into(),
                            ],
                        }
                    };
                    self.dock_offset = self
                        .dock_offset
                        .min(lines.len().saturating_sub(rect.height as usize));
                    lines.truncate(lines.len() - self.dock_offset);
                    let lines = lines.split_off(lines.len().saturating_sub(rect.height as usize));
                    f.render_widget(Paragraph::new(lines), rect);
                    self.hits.push((dock, Char('l')))
                }
            } else {
                f.buffer_mut().set_style(r, Style::new().fg(INK).bg(BG));
                match self.view {
                    List => self.stack_page(
                        f,
                        Rect::new(body.x, body.y + 1, body.width, body.height - 1),
                    ),
                    Explore => self.browse.draw(f, body, &mut self.hits, self.loaded),
                    Dash if self.loaded => self.dash.draw(f, body),
                    Map if self.loaded => self.graph.draw(f, body),
                    Detail if self.loaded => self.details.draw(f, body, &mut self.hits),
                    Log if self.logs.focus.active => {
                        self.log_area = Rect::default();
                        if self.loaded && self.error.is_none() && self.logs.fresh() {
                            self.logs.focus.draw(f, body);
                        } else {
                            f.render_widget(
                                Paragraph::new("Logs unavailable · Esc return")
                                    .style(Style::default().fg(AMBER)),
                                body,
                            );
                        }
                    }
                    Log => self.log_area = self.logs.draw(f, body, &mut self.hits),
                    _ => {}
                }
                if !self.loaded {
                    let rect = Rect::new(body.x, body.y + body.height / 2, body.width, 1);
                    f.render_widget(
                        Paragraph::new(if self.error.is_some() {
                            "F5 retry · Esc back"
                        } else {
                            "Reading snapshot…"
                        })
                        .centered()
                        .fg(DIM),
                        rect,
                    )
                }
            }
            self.status_row(f, status);
            f.render_widget(Clear, top);
            f.buffer_mut()
                .set_style(top, Style::new().fg(INK).bg(PANEL));
            f.render_widget(" SL ".fg(BG).bg(CYAN), Rect::new(1, 0, 4, 1));
            let mut nav_x = 6;
            if r.width >= 134 {
                f.render_widget(
                    "Service Lasso".fg(Color::Rgb(194, 211, 224)).bg(PANEL),
                    Rect::new(6, 0, 15, 1),
                );
                nav_x = 22;
            }
            let labels = if r.width >= 111 {
                [
                    " 1 Stack ",
                    " 2 Dashboard ",
                    " 3 Graph ",
                    " 4 Activity ",
                    " 5 Catalog ",
                    " 6 Infrastructure ",
                    " 7 Administration ",
                ]
            } else {
                [
                    " 1 Stack ",
                    " 2 Dash ",
                    " 3 Graph ",
                    " 4 Activity ",
                    " 5 Catalog ",
                    " 6 Infra ",
                    " 7 Admin ",
                ]
            };
            let nav = labels
                .iter()
                .enumerate()
                .map(|(i, l)| (*l, Char((b'1' + i as u8) as char)))
                .collect::<Vec<_>>();
            let active = match self.view {
                List | Detail => 0,
                Dash => 1,
                Map => 2,
                Log => 3,
                Explore => self.browse.section as usize - 1,
            };
            let end = chrome_buttons(
                f,
                &mut self.hits,
                Rect::new(nav_x, 0, r.width - nav_x - 6, 1),
                &nav,
                active,
                u16::from(r.width >= 117),
            );
            let long = if self.demo {
                "[ RUST · SIMULATION ]"
            } else {
                "[ RUST · CORE ]"
            };
            let short = if self.demo { " SIM " } else { " CORE " };
            let label = if r.width.saturating_sub(end) >= Line::raw(long).width() as u16 {
                long
            } else {
                short
            };
            let width = Line::raw(label).width() as u16;
            let badge = Rect::new(r.width - width, 0, width, 1);
            f.render_widget(
                label.fg(if self.demo { LAV } else { CYAN }).bg(PANEL),
                badge,
            );
            self.hits
                .push((badge, if self.demo { Char('?') } else { F(6) }));
            if self.view == List {
                let mut tabs = vec![
                    (" Services ", Char('S')),
                    (" Favourites ", Char('F')),
                    (" Service groups ", Char('G')),
                    (" Bulk operations ", Char('B')),
                ];
                if r.width >= 80 {
                    tabs.push((" Variables ", Char('V')));
                }
                let row = Rect::new(1, 2, r.width - 2, 1);
                f.render_widget(Clear, row);
                f.buffer_mut().set_style(row, Style::new().fg(INK).bg(BG));
                let mut x = row.x;
                for (index, (label, code)) in tabs.into_iter().enumerate() {
                    let width = Line::raw(label).width() as u16;
                    if x + width > row.right() {
                        break;
                    }
                    let a = Rect::new(x, 2, width, 1);
                    f.render_widget(
                        if index == self.stack_tab {
                            label.fg(INK).bg(FOCUS)
                        } else {
                            label.fg(DIM).bg(BG)
                        },
                        a,
                    );
                    if let Char(c) = code
                        && let Some(offset) = label.to_ascii_uppercase().find(c)
                    {
                        f.buffer_mut()[(x + offset as u16, 2)]
                            .set_fg(CYAN)
                            .set_style(Style::new().underlined().bold());
                    }
                    self.hits.push((a, code));
                    x += width + 1;
                }
            }
            self.footer(f, foot);
        }
        if let Some(id) = self.menu.as_deref() {
            self.hits.clear();
            let area = Rect::new((r.width - 54) / 2, (r.height - 17) / 2, 54, 17);
            f.render_widget(Clear, area);
            let a = pane(f, area, format!(" {} · Actions ", safe(id)));
            let mut entries = vec![
                ("d  Service details", Char('d')),
                ("l  Logs", Char('l')),
                ("m  Toggle mark", Char('m')),
                ("s  Start…", Char('s')),
                ("r  Restart…", Char('r')),
                ("x  Stop…", Char('x')),
                ("c  Configure…", Char('c')),
                ("R  Reload…", Char('R')),
                ("e  Configuration fields…", Char('e')),
                ("a  Declared actions…", Char('a')),
                ("t  Setup steps…", Char('t')),
                ("D  Remove · retain data…", Char('D')),
                ("h  Configuration history…", Char('h')),
                ("Esc  Close", Esc),
            ];
            if !self.demo {
                entries.insert(entries.len() - 1, ("o  Recovery Doctor…", Char('o')));
            }
            for (index, (label, code)) in entries.iter().enumerate() {
                buttons(
                    f,
                    &mut self.hits,
                    Rect::new(a.x + 2, a.y + index as u16, a.width - 4, 1),
                    &[(label, *code)],
                    None,
                );
            }
            return;
        }
        if self.settings {
            self.settings_panel(f);
            return;
        }
        if self.palette.open {
            self.hits.clear();
            self.palette.draw(f);
            return;
        }
        if self.ops.open {
            self.ops.draw(f, &mut self.hits, &self.endpoint);
            return;
        }
        if self.help {
            self.hits.clear();
            let area = Rect::new((r.width - 76) / 2, (r.height - 16) / 2, 76, 16);
            f.render_widget(Clear, area);
            f.render_widget(Paragraph::new("\n  1 Stack   2 Dashboard   3 Graph   4 Activity   l Logs   d Details\n  ↑ ↓ or j k · wheel · click rows and tabs · Home / End · PgUp/Dn\n\n  5 Catalog · 6 Infrastructure · 7 Admin · Tab sections · / filter\n  Dashboard   t range · c compare · a alert · ← → inspect · o sort\n  Graph     e edges · +/- zoom · i scope · w warnings · z focus · m motion\n  Details     ← → or Tab sections · l logs\n  Logs        ← → streams · / search · n older · p newer · t latest\n              [ ] scroll message · selecting a row holds history\n  F6 Core · F10 Logout · Instances Alt+C profiles\n  F5 or Ctrl+R refresh latest · Space pause · Esc back · q quit").block(Block::bordered().title(" Navigation ").border_style(CYAN)).bg(PANEL).fg(INK),area);
            buttons(
                f,
                &mut self.hits,
                Rect::new(area.x + 2, area.bottom() - 2, 20, 1),
                &[(" Esc Close ", Esc)],
                None,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture;
    use crossterm::event::{KeyEvent, MouseEvent};
    use ratatui::{Terminal, backend::TestBackend};
    fn key(app: &mut App, k: KeyCode) {
        assert!(!app.input(Event::Key(KeyEvent::new(k, KeyModifiers::NONE))))
    }
    fn load(app: &mut App) {
        app.started();
        app.receive(app.epoch, fixture::load(app.query()));
        assert!(app.loaded)
    }
    fn render(app: &mut App, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| app.draw(f)).unwrap();
        t.backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect()
    }
    fn click(app: &mut App, column: u16, row: u16) {
        assert!(!app.input(Event::Mouse(MouseEvent {
            column,
            row,
            kind: MouseEventKind::Down(MouseButton::Left),
            modifiers: KeyModifiers::NONE
        })));
    }
    #[test]
    fn settings_drive_guides_interval_and_pointer_without_leaking_keys() {
        let mut a = App::new("local-dev", true);
        key(&mut a, Char('2'));
        load(&mut a);
        let before = render(&mut a, 128, 39).matches('·').count();
        key(&mut a, Char(','));
        assert!(render(&mut a, 128, 39).contains("Chart guides       shown"));
        key(&mut a, Enter);
        assert!(
            !a.settings && a.hide_guides && render(&mut a, 128, 39).matches('·').count() < before
        );
        key(&mut a, Char(','));
        render(&mut a, 128, 39);
        click(&mut a, 28, 12);
        assert_eq!(a.refresh_interval().as_secs(), 1);
        assert!(a.view == Dash && !a.settings);
        key(&mut a, Char('D'));
        let disk = render(&mut a, 128, 39);
        assert!(disk.contains("/data/postgres") && !disk.contains("━…"));
        key(&mut a, Char('H'));
        key(&mut a, Char('/'));
        key(&mut a, Char('q'));
        key(&mut a, Esc);
        assert!(a.view == Dash && !a.dash.editing());
    }
    #[test]
    fn dashboard_health_shortcuts_follow_the_visible_metric() {
        let mut a = App::new("fixture", true);
        key(&mut a, Char('2'));
        load(&mut a);
        assert!(render(&mut a, 128, 39).contains("t Range"));
        key(&mut a, Char('h'));
        assert!(render(&mut a, 128, 39).contains("↵ Open"));
        key(&mut a, Char('A'));
        assert!(render(&mut a, 128, 39).contains("redis"));
        key(&mut a, Char('v'));
        assert!(render(&mut a, 128, 39).contains("t Range"));
    }
    #[test]
    fn status_inventory_is_scoped_and_pause_is_clickable() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('5'));
        load(&mut a);
        let epoch = a.epoch;
        let query = a.dock_query().unwrap();
        assert!(matches!(query, Query::HealthStrip));
        assert!(a.dock_query().is_none());
        key(&mut a, Char('6'));
        load(&mut a);
        a.receive(epoch, fixture::load(query));
        assert!(a.health.is_none());
        let query = a.dock_query().unwrap();
        a.receive(a.epoch, fixture::load(query));
        assert!(a.health.is_some());
        assert!(render(&mut a, 128, 39).contains("F4 Diagnostics"));
        click(&mut a, 121, 1);
        assert!(a.paused && a.dock_query().is_none());
        render(&mut a, 128, 39);
        click(&mut a, 121, 1);
        assert!(!a.paused);
        a.receive(epoch, Err(Error::Authentication));
        assert!(!a.loaded && a.health.is_none());
    }
    #[test]
    fn shared_status_keeps_active_snapshot_counts_and_error_pause_cues() {
        fn status(a: &mut App, width: u16) -> String {
            let mut terminal = Terminal::new(TestBackend::new(width, 36)).unwrap();
            terminal.draw(|f| a.draw(f)).unwrap();
            (0..width)
                .map(|x| terminal.backend().buffer()[(x, 1)].symbol())
                .collect()
        }
        let mut a = App::new("fixture", true);
        load(&mut a);
        assert!(status(&mut a, 240).contains("healthy"));
        for tab in '1'..='7' {
            key(&mut a, Char(tab));
            if !a.loaded {
                assert!(a.health.is_none());
            }
            load(&mut a);
            let line = status(&mut a, 240);
            assert!(
                line.starts_with(" ◆ fixture")
                    && line.matches(':').count() >= 2
                    && line.ends_with("Ⅱ Pause · 2s  ")
            );
            assert_eq!(line.contains("healthy"), matches!(tab, '1' | '2'));
        }
        key(&mut a, Char('1'));
        load(&mut a);
        a.partial = true;
        assert!(status(&mut a, 240).contains("Partial"));
        key(&mut a, Char(' '));
        assert!(status(&mut a, 80).contains("Resume"));
        a.receive(a.epoch, Err(Error::Unavailable));
        let line = status(&mut a, 128);
        assert!(line.contains("Stale") && line.contains("Core inventory unavailable"));
        assert!(!line.contains("healthy") && a.health.is_none());
        a.receive(a.epoch, Err(Error::Authentication));
        assert!(status(&mut a, 128).contains("Unavailable"));
        assert!(a.health.is_none());
        let old_epoch = a.epoch;
        a.reset();
        a.receive(old_epoch, Err(Error::Authentication));
        assert!(a.pending && a.error.is_none());
        let line = status(&mut a, 128);
        assert!(line.contains("Unavailable") && line.contains("authentication required"));
    }

    #[test]
    fn compact_status_keeps_complete_counts_at_eighty_and_one_hundred_columns() {
        let mut a = App::new("http://127.0.0.1:12345", false);
        let mut result = fixture::load(a.query());
        let Ok(Data::Stack(data, ..)) = &mut result else {
            panic!("Stack fixture")
        };
        data.rows = (0..17)
            .map(|i| lasso_ui::Row {
                service_id: format!("service-{i}"),
                running: if i < 12 { "no" } else { "unknown" }.into(),
                health_status: "unknown".into(),
                ..Default::default()
            })
            .collect();
        a.receive(a.epoch, result);
        for width in [80, 100] {
            let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
            terminal.draw(|f| a.draw(f)).unwrap();
            let line: String = (0..width)
                .map(|x| terminal.backend().buffer()[(x, 1)].symbol())
                .collect();
            assert!(line.contains("●0 ▲0 ○12 ?5"), "{width}: {line}");
            assert!(line.matches(':').count() >= 2 && line.ends_with("Ⅱ Pause · 2s  "));
            assert!(!line.contains("healthy") && !line.contains("unrated"));
        }
        a.busy = true;
        for width in [80, 100] {
            let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
            terminal.draw(|f| a.draw(f)).unwrap();
            let line: String = (0..width)
                .map(|x| terminal.backend().buffer()[(x, 1)].symbol())
                .collect();
            assert!(line.contains("●0 ▲0 ○12 ?5") && line.contains("Refreshing"));
        }
        a.busy = false;
        let screen = render(&mut a, 240, 36);
        assert!(
            screen.contains("● 0 healthy")
                && screen.contains("○ 12 stopped")
                && screen.contains("? 5 unrated")
        );
    }

    #[test]
    fn health_categories_preserve_unknown_and_stopped_observations() {
        let rows = [
            ("yes", "healthy"),
            ("yes", "unhealthy"),
            ("no", "unknown"),
            ("unknown", "unknown"),
        ]
        .map(|(running, health_status)| lasso_ui::Row {
            running: running.into(),
            health_status: health_status.into(),
            ..Default::default()
        });
        assert_eq!(health_counts(&rows), [1, 1, 1, 1]);
    }

    #[test]
    fn health_and_resource_views_keep_independent_service_selections() {
        let mut a = App::new("local-dev", true);
        load(&mut a);
        key(&mut a, Char('2'));
        load(&mut a);
        render(&mut a, 128, 39);
        let original = a.selected().unwrap().to_owned();
        key(&mut a, Char('H'));
        render(&mut a, 128, 39);
        assert_eq!(a.selected(), Some("traefik"));
        key(&mut a, Down);
        let health = a.selected().unwrap().to_owned();
        key(&mut a, Char('R'));
        render(&mut a, 128, 39);
        assert_eq!(a.selected(), Some(original.as_str()));
        key(&mut a, Char('H'));
        render(&mut a, 128, 39);
        assert_eq!(a.selected(), Some(health.as_str()));
    }
    #[test]
    fn paused_fixture_keeps_health_strip_without_late_live_data() {
        for demo in [true, false] {
            let mut a = App::new("local-dev", demo);
            key(&mut a, Char('5'));
            load(&mut a);
            key(&mut a, Char(' '));
            key(&mut a, Char('I'));
            load(&mut a);
            let screen = render(&mut a, 128, 39);
            assert!(a.paused);
            assert_eq!(screen.contains("10 healthy"), demo);
        }
    }

    #[test]
    fn monitor_links_route_to_admitted_reads() {
        let mut a = App::new("local-dev", true);
        load(&mut a);
        key(&mut a, Char('2'));
        load(&mut a);
        render(&mut a, 128, 39);
        key(&mut a, Char('H'));
        render(&mut a, 128, 39);
        let id = a.selected().unwrap().to_owned();
        key(&mut a, Enter);
        assert!(matches!(a.query(),Query::DetailPage(service,"Health history") if service==id));
        key(&mut a, Esc);
        load(&mut a);
        key(&mut a, Char('D'));
        render(&mut a, 128, 39);
        key(&mut a, Enter);
        assert!(matches!(
            a.query(),
            Query::Browse(crate::browse::BrowsePage::Storage)
        ));
    }
    #[test]
    fn group_drilldown_and_bulk_are_scoped_to_the_selected_rows() {
        let mut a = App::new("local-dev", true);
        load(&mut a);
        key(&mut a, Char('G'));
        load(&mut a);
        assert!(render(&mut a, 128, 39).contains("Observability"));
        key(&mut a, Right);
        key(&mut a, Enter);
        load(&mut a);
        assert!(a.stack.filter_label().unwrap().contains("Application"));
        assert!(matches!(
            a.selected(),
            Some("api" | "worker" | "auth" | "scheduler")
        ));
        render(&mut a, 128, 39);
        key(&mut a, Esc);
        assert!(a.stack.filter_label().is_none());
        key(&mut a, Char('m'));
        key(&mut a, Down);
        key(&mut a, Char('m'));
        key(&mut a, Char('B'));
        load(&mut a);
        assert_eq!(a.marked.len(), 2);
        key(&mut a, Char('r'));
        assert!(a.ops.open && a.ops.take().is_none());
        key(&mut a, Esc);
        key(&mut a, Char('c'));
        assert!(a.marked.is_empty());
    }
    #[test]
    fn stack_subtabs_use_session_pins_and_admitted_metadata_only() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        let screen = render(&mut a, 128, 36);
        for label in [
            "Services",
            "Favourites",
            "Service groups",
            "Bulk operations",
        ] {
            assert!(screen.contains(label));
        }
        key(&mut a, Char('F'));
        assert!(render(&mut a, 128, 39).contains("Favourites · 3"));
        for _ in 0..3 {
            key(&mut a, Char('*'));
        }
        assert_eq!(a.selected(), None);
        key(&mut a, Char('S'));
        key(&mut a, Char('*'));
        let pinned = a.selected().unwrap().to_owned();
        key(&mut a, Char('F'));
        assert_eq!(a.selected(), Some(pinned.as_str()));
        key(&mut a, Char('*'));
        assert_eq!(a.selected(), None);
        assert!(render(&mut a, 128, 36).contains("No session favourites"));
        key(&mut a, Char('S'));
        key(&mut a, Char('G'));
        load(&mut a);
        let selected = a.selected().map(str::to_owned);
        assert!(render(&mut a, 80, 24).contains("Edge"));
        key(&mut a, Char('s'));
        key(&mut a, Down);
        assert!(!a.ops.open);
        assert_eq!(a.selected(), selected.as_deref());
        click(&mut a, 47, 2);
        assert_eq!(a.stack_tab, 3);
        load(&mut a);
        assert!(render(&mut a, 128, 36).contains("Start all"));
        click(&mut a, 65, 2);
        assert_eq!(a.stack_tab, 4);
        assert!(matches!(a.query(), Query::Detail(_)));
        load(&mut a);
        let screen = render(&mut a, 128, 36);
        assert!(screen.contains("Variables · 48") && screen.contains("Resolved value"));
        a.receive(a.epoch, Err(Error::Authentication));
        assert!(!a.loaded && a.details.data.is_none() && a.selected().is_none());
    }

    #[test]
    fn variables_selection_updates_inspector_and_denial_clears_hits() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('V'));
        load(&mut a);
        a.demo = false;
        let rows = &mut a.details.data.as_mut().unwrap().variable_metadata;
        let mut second = rows[0].clone();
        second.name = "SECOND_METADATA".into();
        second.scope = "service".into();
        rows.push(second);
        render(&mut a, 128, 36);
        let (rect, _) = a.variable_hits[1];
        click(&mut a, rect.x, rect.y);
        assert_eq!(a.variable_offset, 1);
        let screen = render(&mut a, 128, 36);
        assert!(screen.contains("Resolution") && screen.contains("SECOND_METADATA"));
        key(&mut a, Up);
        assert_eq!(a.variable_offset, 0);
        a.receive(a.epoch, Err(Error::Authentication));
        let screen = render(&mut a, 128, 36);
        assert!(a.variable_hits.is_empty());
        assert!(!screen.contains("SECOND_METADATA") && !screen.contains("SERVICE_TOKEN"));
    }

    #[test]
    fn stack_chrome_retains_filter_and_specific_failure_under_subtabs() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        render(&mut a, 128, 36);
        for c in "/api".chars() {
            key(&mut a, Char(c));
        }
        assert!(render(&mut a, 128, 36).contains("/ api▏"));
        key(&mut a, Esc);
        a.receive(a.epoch, Err(Error::Unavailable));
        let screen = render(&mut a, 128, 36);
        assert!(screen.contains("Core inventory unavailable") && screen.contains("Stale"));
        assert!(screen.contains("Service groups") && screen.contains("Bulk operations"));
        key(&mut a, Char('?'));
        assert!(render(&mut a, 80, 24).contains("Navigation"));
        key(&mut a, Esc);
        assert!(render(&mut a, 80, 24).contains("Core inventory unavailable"));
    }

    #[test]
    fn profile_cycle_is_instances_scoped_and_logout_respects_operations() {
        let mut app = App::new("fixture", false);
        load(&mut app);
        let cycle = Event::Key(crossterm::event::KeyEvent::new(
            Char('c'),
            KeyModifiers::ALT,
        ));
        app.input(cycle.clone());
        assert!(!app.cycle_profile);
        key(&mut app, F(2));
        app.input(cycle);
        assert!(app.cycle_profile);
        app.cycle_profile = false;
        app.ops.start("fixture", LifecycleAction::Start, false);
        app.ops.open = false;
        key(&mut app, F(10));
        assert!(!app.logout && app.ops.open);
        let mut app = App::new("fixture", false);
        load(&mut app);
        key(&mut app, F(10));
        assert!(app.logout);
        assert!(render(&mut app, 80, 24).contains("Stack"));
    }

    #[test]
    fn navigation_preserves_shortcuts_and_close_row() {
        let mut app = App::new("fixture", true);
        load(&mut app);
        for (width, height) in [(80, 24), (128, 39), (240, 54)] {
            key(&mut app, Char('?'));
            let frame = render(&mut app, width, height);
            for label in [
                "Navigation",
                "w warnings · z focus · m motion",
                "F5 or Ctrl+R refresh latest · Space pause · Esc back · q quit",
                "Esc Close",
            ] {
                assert!(frame.contains(label), "{width}×{height}: {label}");
            }
            click(&mut app, (width - 76) / 2 + 3, (height - 16) / 2 + 14);
            assert!(!app.help);
            key(&mut app, Char('?'));
            key(&mut app, Esc);
            assert!(!app.help);
        }
    }

    #[test]
    fn inspector_links_use_existing_graph_and_detail_navigation() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        render(&mut a, 120, 36);
        click(&mut a, 110, 3);
        assert_eq!(a.view, Map);
        load(&mut a);
        key(&mut a, Char('1'));
        load(&mut a);
        render(&mut a, 120, 36);
        click(&mut a, 84, 4);
        assert_eq!(a.view, Detail);
        assert!(matches!(a.query(), Query::Detail(_)));
    }

    #[test]
    fn dashboard_header_covers_the_terminal_between_tabs_and_controls() {
        let mut app = App::new("fixture", true);
        load(&mut app);
        key(&mut app, Char('2'));
        load(&mut app);
        let mut terminal = Terminal::new(TestBackend::new(240, 54)).unwrap();
        terminal.draw(|f| app.draw(f)).unwrap();
        let cells = terminal.backend().buffer();
        for x in 0..240 {
            assert!(matches!(cells[(x, 0)].bg, PANEL | CYAN), "header cell {x}");
        }
        assert_eq!(cells[(140, 0)].bg, PANEL);
        let header: String = (0..240).map(|x| cells[(x, 0)].symbol()).collect();
        let dashboard = header.find("2 Dashboard").expect("selected tab label");
        assert_eq!(cells[(dashboard as u16, 0)].bg, CYAN);
        assert_eq!(cells[(6, 0)].bg, PANEL);
    }

    #[test]
    fn navigation_preserves_service_and_editors_own_shortcuts() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        render(&mut a, 80, 24);
        key(&mut a, Up);
        key(&mut a, Down);
        key(&mut a, Char('/'));
        key(&mut a, Char('3'));
        key(&mut a, Esc);
        assert_eq!(a.selected(), Some("api"));
        render(&mut a, 80, 24);
        click(&mut a, 17, 0);
        assert_eq!(a.view, Dash);
        for (view, text) in [
            (Dash, "System overview"),
            (Map, "Impact"),
            (Detail, "Readiness"),
            (Log, "Request processed"),
        ] {
            assert_eq!(a.view, view);
            load(&mut a);
            assert_eq!(a.selected(), Some("api"));
            for (w, h) in [(80, 24), (172, 48)] {
                let frame = render(&mut a, w, h);
                assert!(
                    frame.contains(text)
                        && frame.contains(if w == 80 {
                            " SIM "
                        } else {
                            "[ RUST · SIMULATION ]"
                        }),
                    "{text}"
                );
            }
            match view {
                Dash => key(&mut a, Char('3')),
                Map => {
                    key(&mut a, Enter);
                    assert_eq!(a.view, List);
                    load(&mut a);
                    key(&mut a, Char('d'));
                }
                Detail => {
                    key(&mut a, Char('e'));
                    load(&mut a);
                    assert!(render(&mut a, 80, 24).contains("8080"));
                    a.navigate(Log, true)
                }
                _ => {}
            }
        }
        click(&mut a, 8, 7);
        assert!(!a.following());
        key(&mut a, Char('/'));
        key(&mut a, Char('q'));
        key(&mut a, Char('2'));
        key(&mut a, Enter);
        assert_eq!(a.logs.search, "q2");
        load(&mut a);
        assert!(render(&mut a, 80, 24).contains("No matching records"));
        render(&mut a, 79, 24);
        key(&mut a, Char('1'));
        assert_eq!(a.view, Log);
        render(&mut a, 80, 24);
        key(&mut a, Esc);
        assert_eq!(a.view, Detail);
        key(&mut a, Esc);
        assert_eq!(a.view, List);
    }
    #[test]
    fn stale_scope_and_denial_never_restore_sensitive_rows() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('l'));
        load(&mut a);
        let epoch = a.epoch;
        let old = fixture::load(a.query());
        key(&mut a, Char('e'));
        a.receive(epoch, old);
        assert!(a.logs.page().is_none() && a.pending);
        load(&mut a);
        a.receive(a.epoch, Err(Error::Timeout));
        assert!(render(&mut a, 80, 24).contains("Stale"));
        a.receive(a.epoch, Err(Error::PermissionDenied));
        assert!(a.logs.page().is_none() && a.stack.selected().is_none());
        assert!(!render(&mut a, 80, 24).contains("Health probe"));
    }
    #[test]
    fn obsolete_denial_revokes_cache_without_stopping_new_log_follow() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('d'));
        let old = a.epoch;
        a.started();
        key(&mut a, Char('l'));
        a.receive(old, Err(Error::PermissionDenied));
        assert!(a.pending && a.error.is_none() && a.stack.selected().is_none());
        load(&mut a);
        assert!(a.following() && a.logs.page().is_some());
    }
    #[test]
    fn return_to_stack_reveals_service_outside_old_filter() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        render(&mut a, 80, 24);
        for c in "/traefik".chars() {
            key(&mut a, Char(c))
        }
        key(&mut a, Enter);
        key(&mut a, Char('2'));
        load(&mut a);
        render(&mut a, 80, 24);
        key(&mut a, Home);
        assert_eq!(a.selected(), Some("api"));
        key(&mut a, Char('1'));
        load(&mut a);
        assert_eq!(a.selected(), Some("api"));
    }
    #[test]
    fn continuation_binds_identity_and_rejects_cycles() {
        for bad in 0..6 {
            let mut a = App::new("fixture", true);
            load(&mut a);
            key(&mut a, Char('l'));
            load(&mut a);
            let first = a.logs.page().unwrap().clone();
            key(&mut a, Char('n'));
            let Data::Logs(mut next) = fixture::load(a.query()).unwrap() else {
                panic!()
            };
            match bad {
                0 => next.snapshot_id.push('x'),
                1 => next.source_revision.push('x'),
                2 => next.expires_at.push('x'),
                3 => next.rows[0].row_id = first.rows[0].row_id.clone(),
                4 => next.next_cursor = first.next_cursor,
                _ => {}
            }
            a.started();
            a.receive(a.epoch, Ok(Data::Logs(next)));
            assert_eq!(a.loaded, bad == 5);
            assert!(!a.following());
            if bad == 5 {
                key(&mut a, Char('p'));
                assert!(!a.pending && a.loaded);
                key(&mut a, Char('t'));
                assert!(a.following() && a.pending)
            } else {
                assert!(a.logs.page().is_none())
            }
        }
    }

    #[test]
    fn palette_routes_tabs_and_filter_owns_input() {
        let mut a = App::new("offline", true);
        load(&mut a);
        for c in ":routes".chars() {
            key(&mut a, Char(c))
        }
        assert!(render(&mut a, 80, 24).contains("Infrastructure · Routes"));
        key(&mut a, Enter);
        assert_eq!(a.browse.kind(), Some(lasso_core::Collection::Routes));
        load(&mut a);
        for c in "/q7".chars() {
            key(&mut a, Char(c))
        }
        key(&mut a, Enter);
        assert!(render(&mut a, 80, 24).contains("No matches"));
        key(&mut a, Esc);
        assert!(render(&mut a, 80, 24).contains("Inspector"));
        for n in '4'..='7' {
            key(&mut a, Char(n));
            load(&mut a);
            let screen = render(&mut a, 80, 24);
            assert!(screen.contains(if n == '5' {
                "prometheus"
            } else if n == '7' {
                "Runtime"
            } else if n == '4' {
                "Live logs"
            } else {
                "Inspector"
            }));
            if n == '4' {
                assert!(screen.contains("Live logs"));
            }
        }
    }
    #[test]
    fn dock_and_operations_do_not_cross_targets() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        render(&mut a, 122, 36);
        let q = a.dock_query().unwrap();
        key(&mut a, Down);
        a.receive(a.epoch, fixture::load(q));
        assert!(a.dock.is_none());
        assert!(matches!(a.dock_query(),Some(Query::Dock(id)) if id=="worker"));
        key(&mut a, Char('r'));
        assert!(a.ops.open && a.ops.take().is_none());
        assert!(render(&mut a, 80, 24).contains("Offline demo"));
        key(&mut a, Esc);
        assert!(!a.ops.open);
    }

    #[test]
    fn paused_stack_purges_rows_even_on_late_unauthenticated_read() {
        let mut a = App::new("offline", true);
        load(&mut a);
        render(&mut a, 122, 36);
        let q = a.dock_query().unwrap();
        a.receive(a.epoch, fixture::load(q));
        assert!(a.dock.is_some());
        key(&mut a, Char(' '));
        a.receive(a.epoch + 1, Err(Error::Authentication));
        assert!(!a.following() && !a.loaded && a.stack.selected().is_none() && a.dock.is_none());
        let screen = render(&mut a, 122, 36);
        assert!(screen.contains("authentication required") && !screen.contains("traefik"));
    }
    #[test]
    fn service_sections_admit_only_opened_sources_and_reject_late_results() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        render(&mut a, 128, 40);
        key(&mut a, Enter);
        load(&mut a);
        assert!(matches!(a.query(), Query::Detail(_)));
        key(&mut a, Char('B'));
        assert!(matches!(a.query(), Query::DetailPage(ref id,"Logs") if id == "api"));
        let old = a.epoch;
        load(&mut a);
        render(&mut a, 128, 40);
        key(&mut a, Char('m'));
        assert!(a.epoch > old);
        assert!(matches!(a.query(), Query::DetailPage(_, "Metrics")));
        a.receive(old, fixture::load(Query::DetailPage("api".into(), "Logs")));
        assert!(!a.loaded);
        load(&mut a);
        assert!(render(&mut a, 128, 40).contains("Uptime"));
        a.receive(a.epoch, Err(Error::PermissionDenied));
        assert!(a.details.data.is_none());
        assert!(!a.loaded);
    }
    #[test]
    fn empty_demo_operation_centre_opens_stack_without_an_operation() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('4'));
        load(&mut a);
        key(&mut a, Char('O'));
        load(&mut a);
        assert!(a.browse.idle_operations());
        let text = render(&mut a, 128, 39);
        assert!(text.contains("No requests this session") && text.contains("01   Preview"));
        key(&mut a, Enter);
        assert!(a.view == List);
        assert!(!a.ops.open);
    }
    #[test]
    fn doctor_menu_keeps_escape_inside_inner_bounds_and_demo_offline() {
        for (width, height) in [(80, 24), (120, 36)] {
            let mut app = App::new("fixture", true);
            load(&mut app);
            app.demo = false;
            key(&mut app, F(8));
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|f| app.draw(f)).unwrap();
            let screen: Vec<String> = (0..height)
                .map(|y| {
                    (0..width)
                        .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                        .collect()
                })
                .collect();
            let escape = screen
                .iter()
                .position(|l| l.contains("Esc  Close"))
                .unwrap();
            assert_eq!(escape, ((height - 17) / 2 + 15) as usize);
            assert!(screen[escape - 1].contains("Recovery Doctor"));
            key(&mut app, Esc);
            assert!(app.menu.is_none());
            assert!(app.ops.take().is_none());
        }
        let mut app = App::new("fixture", true);
        load(&mut app);
        key(&mut app, F(8));
        let screen = render(&mut app, 80, 24);
        assert!(!screen.contains("Recovery Doctor"));
        key(&mut app, Char('o'));
        assert!(app.ops.take().is_none());
        assert!(render(&mut app, 80, 24).contains("Offline demo"));
    }
    #[test]
    fn service_action_menu_adds_configure_reload_without_rebinding_navigation() {
        for (code, action) in [
            ('c', LifecycleAction::Configure),
            ('R', LifecycleAction::Reload),
            ('o', LifecycleAction::RecoveryDoctor),
        ] {
            let mut app = App::new("fixture", true);
            load(&mut app);
            app.demo = false;
            let id = app.selected().unwrap().to_owned();
            key(&mut app, F(8));
            let screen = render(&mut app, 80, 24);
            assert!(screen.contains("Configure") && screen.contains("Reload"));
            key(&mut app, Char(code));
            assert!(app.menu.is_none());
            assert!(
                matches!(app.ops.take(),Some(crate::operations::Command::Preview(actual,a)) if actual==id&&a==action)
            );
        }
        let mut app = App::new("fixture", true);
        load(&mut app);
        app.demo = false;
        key(&mut app, Enter);
        load(&mut app);
        key(&mut app, Char('C')); // Existing Config detail tab remains navigation.
        assert!(app.ops.take().is_none());
        app.paused = true;
        key(&mut app, F(8));
        assert!(app.menu.is_none());
    }
}

#[cfg(test)]
#[path = "graph_action_tests.rs"]
mod graph_action_tests;

#[cfg(test)]
mod catalog_action_tests {
    use super::*;
    use crate::{browse::BrowsePage, fixture, operations::Command};
    fn key(a: &mut App, k: KeyCode) {
        a.input(Event::Key(crossterm::event::KeyEvent::new(
            k,
            KeyModifiers::NONE,
        )));
    }
    fn load(a: &mut App) {
        let r = fixture::load(a.query());
        a.receive(a.epoch, r);
    }
    #[test]
    fn catalog_keys_dispatch_current_target_and_register_form_owns_input() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('5'));
        load(&mut a);
        a.demo = false;
        let package = a.browse.selected_record().unwrap().id.clone();
        key(&mut a, Char('a'));
        assert!(matches!(a.ops.take(),Some(Command::Catalog(id)) if id==package));
        a.ops = Default::default();
        key(&mut a, Char('R'));
        load(&mut a);
        assert_eq!(a.browse.page(), BrowsePage::Register);
        key(&mut a, Char('a'));
        assert!(a.ops.open && a.ops.take().is_none());
        key(&mut a, Char('1'));
        assert_eq!(a.view, Explore);
        key(&mut a, Esc);
        assert!(!a.ops.open);
    }
    #[test]
    fn demo_catalog_actions_never_submit() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('5'));
        load(&mut a);
        key(&mut a, Char('a'));
        assert!(a.ops.open && a.ops.take().is_none());
    }
}

#[cfg(test)]
mod focused_logs_tests {
    use super::*;
    use crate::fixture;
    use crossterm::event::KeyEvent;
    use ratatui::{Terminal, backend::TestBackend};
    fn key(a: &mut App, k: KeyCode) {
        assert!(!a.input(Event::Key(KeyEvent::new(k, KeyModifiers::NONE))));
    }
    fn load(a: &mut App) {
        a.started();
        a.receive(a.epoch, fixture::load(a.query()));
        assert!(a.loaded);
    }
    fn render(a: &mut App, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| a.draw(f)).unwrap();
        t.backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }
    #[test]
    fn focused_logs_keep_local_query_stream_and_root_keys_separate() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('l'));
        load(&mut a);
        key(&mut a, Enter);
        assert!(a.logs.focus.active);
        assert!(render(&mut a, 80, 24).contains("Focused Logs"));
        key(&mut a, Char('/'));
        assert!(!a.following());
        for c in "q2Tf".chars() {
            key(&mut a, Char(c));
        }
        key(&mut a, Enter);
        assert_eq!(a.logs.focus.query, "q2Tf");
        assert!(a.logs.search.is_empty());
        assert_eq!(a.view, Log);
        key(&mut a, Char('/'));
        a.input(Event::Key(KeyEvent::new(Char('u'), KeyModifiers::CONTROL)));
        assert_eq!(a.logs.focus.edit.as_ref().unwrap().text(), "");
        key(&mut a, Esc);
        key(&mut a, Char('s'));
        assert_eq!(a.logs.stream, 1);
        assert!(a.pending);
        load(&mut a);
        assert!(a.logs.focus.active && !a.following());
        key(&mut a, Esc);
        assert!(!a.logs.focus.active);
        assert!(a.input(Event::Key(KeyEvent::new(Char('q'), KeyModifiers::NONE))));
    }
    #[test]
    fn focused_logs_never_render_retained_cells_after_authoritative_denial() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('l'));
        load(&mut a);
        let mut page = a.logs.page().unwrap().clone();
        page.rows.truncate(1);
        page.rows[0].text = "PRIVATE-LOG-CELL-SENTINEL".into();
        a.logs.accept(page).unwrap();
        a.logs.ingest_focus(a.epoch, &a.anchor).unwrap();
        key(&mut a, Enter);
        assert!(render(&mut a, 120, 36).contains("PRIVATE-LOG-CELL-SENTINEL"));
        a.receive(a.epoch, Err(Error::Authentication));
        let output = render(&mut a, 120, 36);
        assert!(!output.contains("PRIVATE-LOG-CELL-SENTINEL"));
        assert!(output.contains("Logs unavailable"));
    }
    fn live_shape() -> App {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('l'));
        load(&mut a);
        key(&mut a, Enter);
        a.demo = false;
        a
    }
    fn prepare(a: &mut App) {
        let (binding, text) = a.log_copy_binding().unwrap();
        a.log_copy = crate::log_viewer::copy::Ticket::new(binding, text, "xterm");
        assert!(a.log_copy.is_some());
    }
    #[test]
    fn clipboard_emission_rechecks_current_app_and_consumes_the_ticket() {
        let mut a = live_shape();
        prepare(&mut a);
        let mut bytes = vec![];
        assert!(a.emit_log_copy_for_terminal(&mut bytes, "xterm"));
        assert!(bytes.starts_with(b"\x1b]52;c;"));
        let count = bytes.len();
        assert!(!a.emit_log_copy_for_terminal(&mut bytes, "xterm"));
        assert_eq!(bytes.len(), count);
        for change in 0..8 {
            let mut a = live_shape();
            prepare(&mut a);
            match change {
                0 => a.epoch += 1,
                1 => a.endpoint.push('x'),
                2 => a.anchor.push('x'),
                3 => a.demo = true,
                4 => a.busy = true,
                5 => a.pending = true,
                6 => a.error = Some("unavailable".into()),
                _ => a.logs.focus.edit = crate::log_viewer::editor::Editor::new("query"),
            };
            let mut output = vec![];
            assert!(a.emit_log_copy_for_terminal(&mut output, "xterm"));
            assert!(output.is_empty(), "changed source {change}");
            assert!(a.log_copy.is_none());
        }
        let mut demo = live_shape();
        demo.demo = true;
        assert!(demo.log_copy_binding().is_none());
    }
    #[test]
    fn entering_after_cached_back_navigation_admits_that_page_before_selection() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('l'));
        load(&mut a);
        let first = a
            .logs
            .page()
            .unwrap()
            .rows
            .iter()
            .map(|r| r.row_id.clone())
            .collect::<Vec<_>>();
        key(&mut a, Char('n'));
        load(&mut a);
        assert_eq!(a.logs.index, 1);
        key(&mut a, Char('p'));
        assert!(a.loaded && !a.pending);
        assert_eq!(a.logs.index, 0);
        key(&mut a, Enter);
        assert_eq!(
            a.logs
                .focus
                .cache
                .segment()
                .rows()
                .iter()
                .map(|r| r.value.row_id.clone())
                .collect::<Vec<_>>(),
            first
        );
        assert_eq!(a.logs.focus.cache.segment().scope().unwrap().epoch, a.epoch);
    }
    #[test]
    fn follow_or_tail_from_history_requests_latest_without_a_cursor() {
        for resume in [Char('f'), Char('G')] {
            let mut a = App::new("fixture", true);
            load(&mut a);
            key(&mut a, Char('l'));
            load(&mut a);
            key(&mut a, Char('n'));
            load(&mut a);
            key(&mut a, Enter);
            assert_eq!(a.logs.index, 1);
            assert!(!a.following());
            key(&mut a, resume);
            assert!(a.logs.focus.active && a.logs.focus.following && a.pending);
            assert!(matches!(a.query(), Query::Logs { cursor: None, .. }));
            assert_eq!(a.logs.index, 0);
            load(&mut a);
            assert!(a.following());
        }
    }
    #[test]
    fn completed_small_frame_refuses_an_earlier_copy_ticket() {
        let mut a = live_shape();
        render(&mut a, 80, 24);
        prepare(&mut a);
        render(&mut a, 79, 23);
        let mut bytes = vec![];
        assert!(a.emit_log_copy_for_terminal(&mut bytes, "xterm"));
        assert!(bytes.is_empty());
        assert!(a.log_copy.is_none());
    }
    #[test]
    fn source_intent_retires_old_query_but_keeps_the_new_staged_query() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('l'));
        load(&mut a);
        key(&mut a, Enter);
        a.logs.focus.query = "previous-stream".into();
        a.logs.focus.wrap = true;
        a.logs.focus.timestamps = false;
        a.logs.focus.refresh();
        key(&mut a, Char('s'));
        assert!(a.logs.focus.query.is_empty() && a.pending);
        assert!(a.logs.focus.wrap && !a.logs.focus.timestamps);
        key(&mut a, Char('/'));
        assert!(a.logs.focus.edit.as_ref().unwrap().text().is_empty());
        for c in "new-query".chars() {
            key(&mut a, Char(c));
        }
        key(&mut a, Enter);
        let Data::Logs(mut page) = fixture::load(a.query()).unwrap() else {
            panic!("log fixture expected")
        };
        page.rows[0].text = "new-query".into();
        a.started();
        a.receive(a.epoch, Ok(Data::Logs(page)));
        assert_eq!(a.logs.focus.query, "new-query");
        assert!(a.logs.focus.cache.total() >= 1);
        key(&mut a, Esc);
        key(&mut a, Char('/'));
        key(&mut a, Char('x'));
        key(&mut a, Enter);
        assert_eq!(a.logs.search, "x");
        assert!(a.logs.focus.query.is_empty());
    }
    #[test]
    fn focused_one_second_follow_restores_only_the_exact_admitted_origin() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('l'));
        load(&mut a);
        a.logs.select(5);
        a.freeze();
        let origin = a.logs.page().unwrap().rows[5].row_id.clone();
        key(&mut a, Enter);
        assert_eq!(a.refresh_interval().as_secs(), 1);
        key(&mut a, Char('f'));
        let mut page = a.logs.page().unwrap().clone();
        page.rows.remove(0);
        let mut last = page.rows.last().unwrap().clone();
        last.row_id = "new-row".into();
        page.rows.push(last);
        page.next_cursor = None;
        a.started();
        a.receive(a.epoch, Ok(Data::Logs(page)));
        key(&mut a, Esc);
        assert_eq!(a.logs.page().unwrap().rows[a.logs.row].row_id, origin);
        assert_eq!(a.refresh_interval().as_secs(), 2);
    }
}

#[cfg(test)]
mod source_form_action_tests {
    use super::*;
    use crate::{fixture, operations::Command};
    fn key(a: &mut App, k: KeyCode) {
        a.input(Event::Key(crossterm::event::KeyEvent::new(
            k,
            KeyModifiers::NONE,
        )));
    }
    fn ready() -> App {
        let mut a = App::new("fixture", true);
        a.receive(a.epoch, fixture::load(a.query()));
        a.demo = false;
        a
    }
    #[test]
    fn form_menu_binds_current_service_and_refuses_paused_source() {
        for (code, kind) in [('a', 0), ('t', 1), ('D', 2)] {
            let mut a = ready();
            let id = a.selected().unwrap().to_owned();
            key(&mut a, F(8));
            key(&mut a, Char(code));
            assert!(
                matches!(a.ops.take(),Some(Command::ServiceForm(actual,k)) if actual==id&&k==kind)
            );
            let mut a = ready();
            key(&mut a, F(8));
            a.paused = true;
            key(&mut a, Char(code));
            assert!(a.ops.take().is_none());
        }
    }
    #[test]
    fn new_form_keys_outside_menu_never_dispatch_mutations() {
        for code in ['a', 't', 'D'] {
            let mut a = ready();
            key(&mut a, Char(code));
            assert!(a.ops.take().is_none());
        }
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
#[test]
fn legacy_migration_requires_current_reducer_epoch_and_preserves_pending_root() {
    use serde_json::json;
    use std::{
        io::{Read, Write},
        os::unix::fs::{DirBuilderExt, PermissionsExt},
    };
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let directory = std::env::temp_dir().join(format!(
        "tui374-legacy-epoch-{}",
        nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .unwrap();
    let directory = std::fs::canonicalize(directory).unwrap();
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/legacy-context-cases.json"
    ))
    .unwrap();
    let raw = serde_json::to_vec(&json!({"version":2,"operationId":"mutation-op","connectionName":"default","reconciliationContext":cases[0]["digest"]})).unwrap();
    let path = directory.join("operation-reconciliation.json");
    std::fs::write(&path, &raw).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let context = json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":cases[0]["context"]});
    let server = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        for _ in 0..9 {
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && std::time::Instant::now() < deadline =>
                    {
                        std::thread::sleep(std::time::Duration::from_millis(5))
                    }
                    Err(e) => panic!("owned legacy HTTP accept: {e}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut request = vec![];
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") {
                assert!(request.len() < 8192);
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let request = String::from_utf8(request).unwrap();
            let value = if request.starts_with("GET /api/operator/v2/reconciliation-context ") {
                context.clone()
            } else {
                assert!(request.starts_with("GET /api/operator/v2/operations/mutation-op "));
                json!({"contractVersion":"service-lasso-operator.v2","requestId":"owned","generatedAt":"2026-01-01T00:00:00.000Z","data":{"operation":{"operationId":"mutation-op","serviceId":"mutator","actionId":"service_configure","targets":["mutator"],"status":"succeeded","phase":"completed","outcome":"succeeded","correlationId":"owned","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false}}})
            };
            let body = serde_json::to_vec(&value).unwrap();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    let client = lasso_core::Client::local(&endpoint).unwrap();
    let saved = lasso_core::SavedOperation::decode(&raw).unwrap();
    let store = crate::durable::Shared::owned_fixture(directory.clone());
    let mut app = App::new(&endpoint, false);
    app.ops.store = Some(store.clone());
    app.ops.queued = Some(crate::operations::Command::SavedLegacyRead(saved.clone()));
    assert!(app.ops.take_for_epoch(app.epoch).is_some());
    let proposal = client.saved_legacy_operation(&saved, "default").unwrap();
    let stale_epoch = app.epoch;
    app.epoch += 1;
    app.receive(
        stale_epoch,
        Ok(Data::Op(Ok(crate::operations::Update::LegacyProposal(
            saved.clone(),
            Box::new(proposal),
        )))),
    );
    assert_eq!(std::fs::read(&path).unwrap(), raw);
    assert_eq!(
        std::fs::read(directory.join("operation-reconciliation.json.custody")).unwrap(),
        b""
    );
    assert!(
        !app.ops.legacy_test_state().0,
        "own stale read should drain"
    );
    app.ops.queued = Some(crate::operations::Command::SavedLegacyRead(saved.clone()));
    assert!(app.ops.take_for_epoch(app.epoch).is_some());
    let proposal = client.saved_legacy_operation(&saved, "default").unwrap();
    let older_epoch = app.epoch;
    app.epoch += 1;
    app.ops.queued = Some(crate::operations::Command::Fleet);
    assert!(app.ops.take_for_epoch(app.epoch).is_some());
    let newer_state = app.ops.legacy_test_state();
    assert!(newer_state.0);
    app.receive(
        older_epoch,
        Ok(Data::Op(Ok(crate::operations::Update::LegacyProposal(
            saved.clone(),
            Box::new(proposal),
        )))),
    );
    assert_eq!(
        app.ops.legacy_test_state(),
        newer_state,
        "stale proposal invalidated newer operation"
    );
    app.receive(
        older_epoch,
        Ok(Data::Op(Ok(crate::operations::Update::LegacyFailure(
            lasso_core::LifecycleError::Core(Error::Authentication),
        )))),
    );
    assert_eq!(
        app.ops.legacy_test_state(),
        newer_state,
        "stale failure invalidated newer operation"
    );
    assert_eq!(std::fs::read(&path).unwrap(), raw);
    app.ops.receive(Err(lasso_core::LifecycleError::Stale));
    app.ops.queued = Some(crate::operations::Command::SavedLegacyRead(saved.clone()));
    assert!(app.ops.take_for_epoch(app.epoch).is_some());
    let newer_legacy_state = app.ops.legacy_test_state();
    app.receive(
        older_epoch,
        Ok(Data::Op(Ok(crate::operations::Update::LegacyFailure(
            lasso_core::LifecycleError::Core(Error::Authentication),
        )))),
    );
    assert_eq!(
        app.ops.legacy_test_state(),
        newer_legacy_state,
        "stale failure invalidated newer legacy read"
    );
    assert!(
        app.error.is_none(),
        "stale authentication failure changed current session"
    );
    let proposal = client.saved_legacy_operation(&saved, "default").unwrap();
    app.receive(
        app.epoch,
        Ok(Data::Op(Ok(crate::operations::Update::LegacyProposal(
            saved,
            Box::new(proposal),
        )))),
    );
    let current = store.pending().unwrap();
    assert!(!current.is_legacy());
    assert_eq!(current.operation_id(), "mutation-op");
    assert!(path.exists(), "migration must not infer cleanup authority");
    assert!(
        !directory
            .join("operation-reconciliation.json.publication")
            .exists()
    );
    server.join().unwrap();
    drop(app);
    drop(store);
    std::fs::remove_dir_all(directory).unwrap();
}
