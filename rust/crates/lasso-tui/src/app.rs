use crate::{
    logs::Logs,
    panels::*,
    source::{self, Data, Query, ResultSet},
    utc_now,
};
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use lasso_core::Error;
use lasso_ui::{
    Action, Stack,
    visual::{Dashboard, Graph},
};
use ratatui::layout::Constraint::{Length, Min};
use ratatui::{
    prelude::*,
    widgets::{Block, Clear, Paragraph},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Stack,
    Dashboard,
    Graph,
    Logs,
    Details,
}
use View::{Dashboard as Dash, Details as Detail, Graph as Map, Logs as Log, Stack as List};

pub struct App {
    stack: Stack,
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
    hits: Hits,
    log_area: Rect,
    help: bool,
    small: bool,
}
impl App {
    pub fn new(endpoint: &str, demo: bool) -> Self {
        Self {
            stack: Stack::new(endpoint, demo),
            dash: Dashboard::default(),
            graph: Graph::default(),
            logs: Logs::default(),
            details: Details::default(),
            view: List,
            back: vec![],
            anchor: String::new(),
            demo,
            epoch: 0,
            pending: true,
            paused: false,
            busy: false,
            loaded: false,
            partial: false,
            error: None,
            stamp: String::new(),
            hits: vec![],
            log_area: Rect::default(),
            help: false,
            small: false,
        }
    }
    fn selected(&self) -> Option<&str> {
        match self.view {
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
    }
    pub fn query(&self) -> Query {
        match self.view {
            List => Query::Stack,
            Dash => Query::Dashboard,
            Map => Query::Graph,
            Detail => Query::Detail(self.anchor.clone()),
            Log => self.logs.query(&self.anchor),
        }
    }
    pub fn following(&self) -> bool {
        !self.paused && (self.view != Log || !self.logs.historical && self.logs.edit.is_none())
    }
    pub fn started(&mut self) {
        self.pending = false;
        self.busy = true;
        if self.view == List {
            self.stack.loading()
        }
    }
    pub fn receive(&mut self, epoch: u64, result: ResultSet) {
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
        let res = result.and_then(|data| {
            match data {
                Data::Stack(rows) => {
                    self.stack.loaded(rows, &time);
                    if !self.loaded {
                        self.stack.select_service(&self.anchor)
                    }
                }
                Data::Dashboard(data, partial) => {
                    self.partial = partial;
                    self.dash.load(data);
                    if !self.loaded {
                        self.dash.select(&self.anchor)
                    }
                }
                Data::Graph(data) => {
                    self.graph.load(data);
                    if !self.loaded {
                        self.graph.select(&self.anchor)
                    }
                }
                Data::Detail(data) => self.details.data = Some(data),
                Data::Logs(page) => self.logs.accept(page)?,
            }
            Ok(())
        });
        if let Err(e) = res {
            let keep = source::retain(e);
            if self.view == List || matches!(e, Error::Authentication | Error::PermissionDenied) {
                self.stack.failed(&e.to_string(), keep)
            }
            if !keep {
                self.loaded = false;
                self.details.data = None;
                self.logs.latest();
                self.dash = Dashboard::default();
                self.graph = Graph::default();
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
        let key = match event {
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
        match key {
            Some(Char('q')) => return true,
            Some(Char('1')) => self.navigate(List, true),
            Some(Char('2')) => self.navigate(Dash, true),
            Some(Char('3')) => self.navigate(Map, true),
            Some(Char('4' | 'l')) => self.navigate(Log, true),
            Some(Char('d')) => self.navigate(Detail, true),
            Some(Esc) if self.view != List => {
                let v = self.back.pop().unwrap_or(List);
                self.navigate(v, false)
            }
            Some(Char(' ')) => self.pause(),
            Some(F(5)) => self.refresh(),
            Some(Char('?') | F(1)) if self.view != List => self.help = true,
            _ => match self.view {
                List => match self.stack.input(event) {
                    Some(Action::Quit) => return true,
                    Some(Action::Refresh) => self.refresh(),
                    Some(Action::Pause) => self.pause(),
                    None => {}
                },
                Dash | Map if self.loaded => {
                    let open = if self.view == Dash {
                        self.dash.input(event)
                    } else {
                        self.graph.input(event)
                    };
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
    pub fn draw(&mut self, f: &mut Frame) {
        let r = f.area();
        self.hits.clear();
        self.log_area = Rect::default();
        self.small = r.width < 80 || r.height < 24;
        if self.small {
            f.render_widget("Resize to 80 × 24 · Ctrl+C exits".fg(AMBER), r);
            return;
        }
        let [top, status, body, foot] =
            Layout::vertical([Length(1), Length(1), Min(1), Length(1)]).areas(r);
        if self.view == List {
            self.stack.draw(f)
        } else {
            f.buffer_mut().set_style(r, Style::new().fg(INK).bg(BG));
            let state = if let Some(e) = &self.error {
                format!(
                    "{} · {e}",
                    if self.loaded { "Stale" } else { "Unavailable" }
                )
            } else if !self.loaded {
                "Loading…".into()
            } else if self.partial {
                "Partial runtime coverage".into()
            } else {
                format!("Current · {}", self.stamp)
            };
            let label: &str = if matches!(self.view, Detail | Log) {
                &self.anchor
            } else {
                ""
            };
            f.render_widget(
                Line::from(vec![
                    format!(" {state} ").fg(if self.error.is_some() || self.partial {
                        AMBER
                    } else {
                        GREEN
                    }),
                    if self.paused { " Paused " } else { "" }.fg(AMBER),
                    if self.busy && self.loaded {
                        " ↻ "
                    } else {
                        ""
                    }
                    .fg(DIM),
                    label.fg(CYAN),
                ]),
                status,
            );
            match self.view {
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
            buttons(
                f,
                &mut self.hits,
                foot,
                &[
                    (" Esc Back ", Esc),
                    (" F5 Refresh ", F(5)),
                    (
                        if self.paused {
                            " Space Resume "
                        } else {
                            " Space Pause "
                        },
                        Char(' '),
                    ),
                    (" ? Help ", Char('?')),
                    (" q Quit ", Char('q')),
                ],
                None,
            );
        }
        f.render_widget(Clear, top);
        f.render_widget(" SL ".fg(BG).bg(CYAN).bold(), top);
        buttons(
            f,
            &mut self.hits,
            Rect::new(5, 0, r.width - 26, 1),
            &[
                (" 1 Stack ", Char('1')),
                (" 2 Dashboard ", Char('2')),
                (" 3 Graph ", Char('3')),
                (" 4 Logs ", Char('4')),
                (" d Details ", Char('d')),
            ],
            Some(self.view as usize),
        );
        f.render_widget(
            if self.demo {
                "[ DEMO · READ ONLY ]".fg(LAV)
            } else {
                "[ CORE · READ ONLY ]".fg(DIM)
            },
            Rect::new(r.width - 20, 0, 20, 1),
        );
        if self.help {
            self.hits.clear();
            let area = Rect::new((r.width - 72) / 2, (r.height - 14) / 2, 72, 14);
            f.render_widget(Clear, area);
            f.render_widget(Paragraph::new("\n  1 Stack   2 Dashboard   3 Graph   4 / l Logs   d Details\n  ↑ ↓ or j k · wheel · click rows and tabs · Home / End · PgUp/Dn\n\n  Dashboard   Tab incidents · ← → uptime/restarts · Enter details\n  Graph       ← → relations · i impact · w warning · Enter focus/open\n  Details     ← → or Tab sections · l logs\n  Logs        ← → streams · / search · n older · p newer · t latest\n              [ ] scroll message · selecting a row holds history\n\n  F5 or Ctrl+R refresh latest · Space pause · Esc back · q quit").block(Block::bordered().title(" Navigation ").border_style(CYAN)).bg(PANEL).fg(INK),area);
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
    fn navigation_preserves_service_and_editors_own_shortcuts() {
        let mut a = App::new("fixture", true);
        load(&mut a);
        render(&mut a, 80, 24);
        key(&mut a, Down);
        key(&mut a, Char('/'));
        key(&mut a, Char('3'));
        key(&mut a, Esc);
        assert_eq!(a.selected(), Some("api"));
        render(&mut a, 80, 24);
        click(&mut a, 17, 0);
        assert_eq!(a.view, Dash);
        for (view, text) in [
            (Dash, "Core uptime"),
            (Map, "Impact"),
            (Detail, "Provider"),
            (Log, "Request processed"),
        ] {
            assert_eq!(a.view, view);
            load(&mut a);
            assert_eq!(a.selected(), Some("api"));
            for (w, h) in [(80, 24), (172, 48)] {
                let frame = render(&mut a, w, h);
                assert!(frame.contains(text) && frame.contains("DEMO"), "{text}");
            }
            match view {
                Dash => key(&mut a, Char('3')),
                Map => key(&mut a, Enter),
                Detail => {
                    click(&mut a, 28, 5);
                    assert!(render(&mut a, 80, 24).contains("8080"));
                    key(&mut a, Char('l'))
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
        key(&mut a, Char('4'));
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
        for c in "/gateway".chars() {
            key(&mut a, Char(c))
        }
        key(&mut a, Enter);
        key(&mut a, Char('2'));
        load(&mut a);
        render(&mut a, 80, 24);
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
            key(&mut a, Char('4'));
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
}
