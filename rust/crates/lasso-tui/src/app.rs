#[path = "chrome.rs"]
mod chrome;
#[cfg(test)]
#[path = "lab_cells.rs"]
mod lab_cells;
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
    stack_tab: usize,
    variable_offset: usize,
    variable_hits: Vec<(Rect, usize)>,
    pub endpoint: String,
    pub setup: bool,
    pub ops: Operations,
    browse: Browse,
    palette: crate::palette::Palette,
    dock: Option<(String, Result<lasso_core::LogPage, Error>)>,
    dock_rect: Rect,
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
}
impl App {
    pub fn new(endpoint: &str, demo: bool) -> Self {
        let mut graph = Graph::default();
        graph.set_topology(true);
        Self {
            graph,
            endpoint: endpoint.into(),
            setup: false,
            ops: Operations::default(),
            browse: Browse::default(),
            palette: Default::default(),
            dock: None,
            dock_rect: Rect::default(),
            dock_requested: None,
            stack: Stack::new(endpoint, demo),
            stack_tab: 0,
            variable_offset: 0,
            variable_hits: vec![],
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
        self.stack_tab = tab;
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
        if self.stack_tab == 4 {
            self.variable_page(f, r);
            return;
        }
        let title = [
            "Services",
            "Favourites",
            "Service groups",
            "Bulk operations",
            "Variables",
        ][self.stack_tab];
        let inner = pane(f, r, format!(" {title} "));
        let mut lines = vec![];
        match self.stack_tab {
            2 => {
                lines.push(
                    " Service group inventory is not admitted by this Rust client."
                        .fg(AMBER)
                        .into(),
                );
                lines.push(
                    format!(
                        " {} services observed; no group membership is inferred.",
                        self.stack.inventory_len()
                    )
                    .fg(DIM)
                    .into(),
                );
                lines.push(
                    " S Services · 3 Graph shows admitted dependencies"
                        .fg(CYAN)
                        .into(),
                );
            }
            3 => {
                lines.push(
                    " Bulk/fleet dispatch is not admitted by this Rust client."
                        .fg(AMBER)
                        .into(),
                );
                lines.push(
                    " No batch is staged and no service action is sent from this page."
                        .fg(DIM)
                        .into(),
                );
                lines.push(
                    " S Services · use existing guarded per-service start/stop/restart"
                        .fg(CYAN)
                        .into(),
                );
                lines.push(
                    " F3 Operations retains durable in-flight operation access"
                        .fg(CYAN)
                        .into(),
                );
            }
            _ => {}
        }
        f.render_widget(Paragraph::new(lines), inner);
    }

    fn variable_page(&mut self, f: &mut Frame, r: Rect) {
        let left_width = (r.width * 3 / 5).clamp(40, r.width - 28);
        let table = pane(
            f,
            Rect::new(r.x, r.y, left_width, r.height),
            " Variables · selected service ".into(),
        );
        let inspector = pane(
            f,
            Rect::new(
                r.x + left_width + 1,
                r.y,
                r.width - left_width - 1,
                r.height,
            ),
            " Resolution ".into(),
        );
        if !self.loaded {
            f.render_widget("No admitted metadata snapshot".fg(DIM), table);
            return;
        }
        let Some(data) = self
            .details
            .data
            .as_ref()
            .filter(|d| d.summary.service_id == self.anchor)
        else {
            f.render_widget(
                "Select a service in Services, then V Variables".fg(DIM),
                table,
            );
            return;
        };
        let rows = &data.variable_metadata;
        f.render_widget(
            format!("Service {} · metadata only", safe(&self.anchor)).fg(CYAN),
            Rect::new(table.x, table.y, table.width, 1),
        );
        f.render_widget(
            "Global inventory not admitted".fg(DIM),
            Rect::new(table.x, table.y + 1, table.width, 1),
        );
        let name_width = (table.width / 2).max(12);
        let scope_width = (table.width / 4).max(8);
        f.render_widget(
            format!(
                "{:<name$} {:<scope$} Resolution",
                "Variable",
                "Scope",
                name = name_width as usize,
                scope = scope_width as usize
            )
            .fg(DIM),
            Rect::new(table.x, table.y + 3, table.width, 1),
        );
        let page = table.height.saturating_sub(6).max(1) as usize;
        self.variable_offset = self.variable_offset.min(rows.len().saturating_sub(1));
        let first = self
            .variable_offset
            .saturating_sub(page / 2)
            .min(rows.len().saturating_sub(page));
        for (i, value) in rows.iter().enumerate().skip(first).take(page) {
            let rect = Rect::new(table.x, table.y + 4 + (i - first) as u16, table.width, 1);
            let active = i == self.variable_offset;
            f.render_widget(
                format!(
                    "{:<name$} {:<scope$} {}",
                    safe(&value.name),
                    safe(&value.scope),
                    safe(&value.resolution),
                    name = name_width as usize,
                    scope = scope_width as usize
                )
                .fg(if active { CYAN } else { INK })
                .bg(if active { FOCUS } else { PANEL }),
                rect,
            );
            self.variable_hits.push((rect, i));
        }
        if let Some(value) = rows.get(self.variable_offset) {
            let lines = vec![
                "Variable".fg(DIM).into(),
                safe(&value.name).fg(CYAN).into(),
                "".into(),
                "Service".fg(DIM).into(),
                safe(&self.anchor).fg(INK).into(),
                "".into(),
                "Scope".fg(DIM).into(),
                safe(&value.scope).fg(INK).into(),
                "".into(),
                "Resolution".fg(DIM).into(),
                safe(&value.resolution).fg(LAV).into(),
                "".into(),
                "Value remains private".fg(DIM).into(),
            ];
            f.render_widget(Paragraph::new(lines), inspector);
        } else {
            f.render_widget(
                "Core reports no variable metadata".fg(DIM),
                Rect::new(table.x, table.y + 4, table.width, 1),
            );
            f.render_widget("No variable selected".fg(DIM), inspector);
        }
        f.render_widget(
            "↑ ↓ Variable · d Details · S Services".fg(CYAN),
            Rect::new(table.x, table.bottom() - 1, table.width, 1),
        );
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
        let id = self.selected().unwrap_or_default().to_owned();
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
            && (self.view != Log || !self.logs.historical && self.logs.edit.is_none())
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
        Some(Query::Dock(id))
    }
    pub fn receive(&mut self, epoch: u64, result: ResultSet) {
        let result = match result {
            Ok(Data::HealthStrip(rows)) => {
                if epoch == self.epoch && self.loaded && self.error.is_none() && !self.paused {
                    self.health = rows.as_deref().map(health_counts);
                }
                return;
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
        self.health = None;
        self.need_health = false;
        let res = result.and_then(|data| {
            match data {
                Data::Op(_) | Data::Dock(..) | Data::HealthStrip(_) => unreachable!(),
                Data::Records(rows) => self.browse.load(rows),
                Data::ActivityLogs(scope, rows) => self.browse.load_logs(scope, rows),
                Data::Stack(data, partial, ports) => {
                    self.dock_requested = None;
                    self.partial = partial;
                    self.health = Some(health_counts(&data.rows));
                    self.dash.observe(&data);
                    self.stack.loaded(data.rows, &time);
                    self.stack.observe_resources(data.resources.as_deref());
                    self.stack.set_runtime(data.runtime);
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
                    if !self.loaded {
                        self.dash.select(&self.anchor)
                    }
                }
                Data::Graph(data) => {
                    self.graph.load(data);
                    if self.demo {
                        self.graph.set_simulation(crate::fixture::graph_readings());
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
                Data::Logs(page) => self.logs.accept(page)?,
            }
            Ok(())
        });
        if let Err(e) = res {
            let keep = source::retain(e);
            if self.view == List || matches!(e, Error::Authentication | Error::PermissionDenied) {
                self.stack
                    .failed(&format!("{} · F6 connection · F5 retry", e), keep)
            }
            if !keep {
                self.loaded = false;
                self.variable_hits.clear();
                self.details = Details::default();
                self.logs.latest();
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
        self.stack.set_paused(self.paused);
        if !self.paused && self.following() {
            self.pending = true
        }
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
        if self.small || matches!(event,Event::Key(k) if k.kind==KeyEventKind::Release) {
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
        if self.help {
            if matches!(key, Some(Esc | Char('?') | F(1) | Enter)) {
                self.help = false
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
        // Footer buttons and keyboard input must take the same guarded route.
        let event = if matches!(event, Event::Mouse(_))
            && let Some(code) = key
        {
            Event::Key(crossterm::event::KeyEvent::new(code, KeyModifiers::NONE))
        } else {
            event
        };
        match key {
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
            Some(F(4) | Char(',')) if self.demo => self.help = true,
            Some(F(6)) if self.demo => {}
            Some(F(4 | 6) | Char(',')) => {
                if self.ops.locked() {
                    self.ops.open = true
                } else {
                    self.setup = true
                }
            }
            Some(F(3)) => self.ops.open = true,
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
            Some(Char('q')) if self.ops.locked() => self.ops.open = true,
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
            Some(F(5)) => self.refresh(),
            Some(Char('?') | F(1)) => self.help = true,
            _ => match self.view {
                Explore => {
                    if self.browse.input(key, event) {
                        self.reset()
                    }
                }
                List if self.stack_tab <= 1 => match self.stack.input(event) {
                    Some(Action::Quit) => return true,
                    Some(Action::Refresh) => self.refresh(),
                    Some(Action::Pause) => self.pause(),
                    Some(Action::Dashboard) => self.navigate(Dash, true),
                    Some(Action::Graph) => self.navigate(Map, true),
                    Some(Action::Details) => self.navigate(Detail, true),
                    None => {}
                },
                Dash | Map if self.loaded => {
                    let open = if self.view == Dash {
                        self.dash.input(event)
                    } else {
                        self.graph.input(event)
                    };
                    if self.view == Map
                        && let Some((id, action)) = self.graph.take_action()
                        && self.error.is_none()
                    {
                        self.ops.start(
                            &id,
                            match action {
                                Char('s') if self.demo => LifecycleAction::Start,
                                Char('x') => LifecycleAction::Stop,
                                Char('r') => LifecycleAction::Restart,
                                _ => return false,
                            },
                            self.demo,
                        );
                    }
                    if let Some(id) = open {
                        self.navigate(Detail, true);
                        self.anchor = id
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
        let pause = format!(
            "Ⅱ Pause · {}s",
            crate::refresh_interval(self.demo).as_secs()
        );
        let control = if self.paused {
            "Ⅱ Paused"
        } else if self.busy {
            "↻ Refreshing"
        } else {
            &pause
        };
        let time = if self.stamp.is_empty() {
            utc_now()
        } else {
            self.stamp.clone()
        };
        let time = time.trim_end_matches(" UTC");
        let right = format!("{time}   {control} ");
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
            Line::from(vec![
                time.fg(DIM),
                format!("   {control} ").fg(if self.paused { AMBER } else { CYAN }),
            ]),
            Rect::new(r.right() - right_width, r.y, right_width, 1),
        );
        if self.paused || !self.busy {
            let width = Line::raw(control).width() as u16;
            self.hits
                .push((Rect::new(r.right() - width - 1, r.y, width, 1), Char(' ')));
        }
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let r = f.area();
        self.hits.clear();
        self.variable_hits.clear();
        self.log_area = Rect::default();
        self.small = r.width < 80 || r.height < 24;
        if self.small {
            f.render_widget("Resize to 80 × 24 · Ctrl+C exits".fg(AMBER), r);
            return;
        }
        let [top, status, body, foot] =
            Layout::vertical([Length(1), Length(1), Min(1), Length(2)]).areas(r);
        f.buffer_mut().set_style(r, Style::default().fg(INK).bg(BG));
        if self.view == List && self.stack_tab <= 1 {
            let dock_height = (((r.height - 5) as u32 * 3) / 10) as u16;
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
                && let (Some(rect), Some(row)) = (self.stack.summary_area(), self.stack.selected())
            {
                let controls: &[(&str, KeyCode, Color)] = match row.running.as_str() {
                    "yes" => &[
                        ("[r] Restart", Char('r'), CYAN),
                        ("[x] Stop", Char('x'), Color::Rgb(255, 133, 136)),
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
                    .border_style(Color::Rgb(54, 76, 96))
                    .bg(PANEL);
                let rect = block.inner(dock);
                f.render_widget(block, dock);
                let label = if self.paused {
                    " ▶ Paused "
                } else if self.error.is_some() {
                    " Stale "
                } else {
                    " ● Following "
                };
                let x = dock.right() - 2 - Line::raw(label).width() as u16;
                f.render_widget(
                    label
                        .fg(if self.paused || self.error.is_some() {
                            AMBER
                        } else {
                            GREEN
                        })
                        .bg(PANEL),
                    Rect::new(x, dock.y, 15.min(dock.right() - x), 1),
                );
                f.render_widget(
                    format!(" Logs ─ {} ", safe(id)).fg(CYAN).bg(PANEL),
                    Rect::new(dock.x + 2, dock.y, x - dock.x - 3, 1),
                );
                self.hits
                    .push((Rect::new(x, dock.y, dock.right() - x, 1), Char(' ')));
                let lines = match &self.dock {
                    Some((owner, Ok(page))) if id == owner && !page.rows.is_empty() => page
                        .rows
                        .iter()
                        .skip(page.rows.len().saturating_sub(rect.height as usize))
                        .map(|row| {
                            Line::from(vec![
                                format!(" {}  ", row.time.get(11..19).unwrap_or("—")).fg(DIM),
                                format!("{:<7}", row.stream).fg(if row.stream == "stderr" {
                                    AMBER
                                } else {
                                    GREEN
                                }),
                                format!("{:<12}", safe(id).chars().take(11).collect::<String>())
                                    .fg(CYAN),
                                safe(&row.text).fg(INK),
                            ])
                        })
                        .collect(),
                    Some((owner, Ok(_))) if id == owner => vec![" No log records".fg(DIM).into()],
                    Some((owner, Err(e))) if id == owner => vec![
                        format!(" {}", e.to_string().replace("inventory", "logs"))
                            .fg(AMBER)
                            .into(),
                    ],
                    _ => vec![
                        if id.is_empty() {
                            " Select a service"
                        } else {
                            " Reading logs…"
                        }
                        .fg(DIM)
                        .into(),
                    ],
                };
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
                "Service Lasso".fg(Color::Rgb(223, 235, 245)).bg(PANEL),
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
            "[ SIMULATION ] "
        } else {
            "[ RUST · CORE ]"
        };
        let short = if self.demo { " SIM " } else { " CORE " };
        let label = if r.width.saturating_sub(end) >= long.len() as u16 {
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
            if self.stack_tab >= 3 {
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
                        .set_style(Style::new().underlined());
                }
                self.hits.push((a, code));
                x += width + 1;
            }
        }
        self.footer(f, foot);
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
            let area = Rect::new((r.width - 72) / 2, (r.height - 14) / 2, 72, 14);
            f.render_widget(Clear, area);
            f.render_widget(Paragraph::new("\n  1 Stack   2 Dashboard   3 Graph   4 Activity   l Logs   d Details\n  ↑ ↓ or j k · wheel · click rows and tabs · Home / End · PgUp/Dn\n\n  5 Catalog · 6 Infrastructure · 7 Admin · Tab sections · / filter\n  Dashboard   t range · ← → inspect · o sort · Tab sections · Enter details\n  Graph       g layout · +/- zoom · f fit · i impact · w warning\n  Details     ← → or Tab sections · l logs\n  Logs        ← → streams · / search · n older · p newer · t latest\n              [ ] scroll message · selecting a row holds history\n\n  F5 or Ctrl+R refresh latest · Space pause · Esc back · q quit").block(Block::bordered().title(" Navigation ").border_style(CYAN)).bg(PANEL).fg(INK),area);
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
    fn dashboard_health_shortcuts_follow_the_visible_metric() {
        let mut a = App::new("fixture", true);
        key(&mut a, Char('2'));
        load(&mut a);
        assert!(render(&mut a, 128, 39).contains("t Range"));
        key(&mut a, Char('h'));
        assert!(render(&mut a, 128, 39).contains("t Metric  i Incidents"));
        click(&mut a, 24, 38);
        assert!(render(&mut a, 128, 39).contains("Restarts"));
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
        assert!(render(&mut a, 128, 39).contains("F4 Connection"));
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
                    && line.ends_with("Ⅱ Pause · 2s ")
            );
            assert_eq!(line.contains("healthy"), matches!(tab, '1' | '2'));
        }
        key(&mut a, Char('1'));
        load(&mut a);
        a.partial = true;
        assert!(status(&mut a, 240).contains("Partial"));
        key(&mut a, Char(' '));
        assert!(status(&mut a, 80).contains("Paused"));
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
            assert!(line.matches(':').count() >= 2 && line.ends_with("Ⅱ Pause · 5s "));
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
        assert!(render(&mut a, 80, 24).contains("not admitted"));
        key(&mut a, Char('s'));
        key(&mut a, Down);
        assert!(!a.ops.open);
        assert_eq!(a.selected(), selected.as_deref());
        click(&mut a, 47, 2);
        assert_eq!(a.stack_tab, 3);
        load(&mut a);
        assert!(render(&mut a, 128, 36).contains("No batch is staged"));
        click(&mut a, 65, 2);
        assert_eq!(a.stack_tab, 4);
        assert!(matches!(a.query(), Query::Detail(_)));
        load(&mut a);
        let screen = render(&mut a, 128, 36);
        assert!(screen.contains("metadata only") && screen.contains("Value remains private"));
        a.receive(a.epoch, Err(Error::Authentication));
        assert!(!a.loaded && a.details.data.is_none() && a.selected().is_none());
    }

    #[test]
    fn variables_selection_updates_inspector_and_denial_clears_hits() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        key(&mut a, Char('V'));
        load(&mut a);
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
                        && frame.contains(if w == 80 { " SIM " } else { "[ SIMULATION ]" }),
                    "{text}"
                );
            }
            match view {
                Dash => key(&mut a, Char('3')),
                Map => key(&mut a, Enter),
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
        assert_eq!(a.view, Map);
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
        key(&mut a, Down);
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
                "Read details"
            } else if n == '7' {
                "Runtime"
            } else if n == '4' {
                "Log detail"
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
}

#[cfg(test)]
#[path = "graph_action_tests.rs"]
mod graph_action_tests;
