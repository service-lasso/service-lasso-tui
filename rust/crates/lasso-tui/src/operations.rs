//! The preview is consumed once. Only receipt reads can be retried.
use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyModifiers,
};
use lasso_core::{
    Client, LifecycleAction as Action, LifecycleError as Failure, LifecyclePlan as Plan,
    LifecycleReceipt as Receipt,
};
use ratatui::{
    prelude::*,
    widgets::{Clear, Paragraph},
};
use std::time::{Duration, Instant};

pub enum Command {
    Preview(String, Action),
    Execute(Box<Plan>, String),
    Poll(Box<Receipt>),
}
pub enum Update {
    Review(Box<Plan>),
    Receipt(Box<Receipt>),
}
pub type Reply = Result<Update, Failure>;
impl Command {
    pub fn run(self, c: &Client) -> Reply {
        match self {
            Self::Preview(id, a) => c.preview(&id, a).map(|p| Update::Review(Box::new(p))),
            Self::Execute(plan, response) => c
                .execute(*plan, &response)
                .map(|r| Update::Receipt(Box::new(r))),
            Self::Poll(receipt) => c.operation(&receipt).map(|r| Update::Receipt(Box::new(r))),
        }
    }
}
#[derive(Default)]
pub struct Operations {
    pub open: bool,
    pub queued: Option<Command>,
    busy: bool,
    plan: Option<Box<Plan>>,
    last: Option<Box<Receipt>>,
    error: Option<String>,
    input: String,
    next: Option<Instant>,
    offset: usize,
    limit: usize,
    uncertain: bool,
    remaining: std::collections::VecDeque<String>,
}
impl Operations {
    pub fn cancel_batch(&mut self) {
        self.remaining.clear();
    }
    pub fn batch(&mut self, ids: &std::collections::BTreeSet<String>, action: Action, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        let mut ids = ids.iter();
        if let Some(first) = ids.next() {
            self.start(first, action, demo);
            if !demo {
                self.remaining = ids.cloned().collect();
            }
        }
    }
    fn advance(&self) -> Option<Action> {
        self.last
            .as_ref()
            .filter(|r| {
                r.terminal()
                    && r.status() == "succeeded"
                    && !self.remaining.is_empty()
                    && !self.locked()
                    && self.error.is_none()
            })
            .map(|r| r.action())
    }
    pub fn start(&mut self, id: &str, action: Action, demo: bool) {
        self.open = true;
        if self.locked() {
            return;
        }
        self.cancel_batch();
        self.offset = 0;
        self.error = None;
        self.last = None;
        if demo {
            self.error = Some("Offline demo · lifecycle requests require live Core".into());
            return;
        }
        self.queued = Some(Command::Preview(id.to_owned(), action));
    }
    pub fn locked(&self) -> bool {
        self.uncertain
            || self.busy
            || self.queued.is_some()
            || self.last.as_ref().is_some_and(|r| !r.terminal())
    }
    pub fn take(&mut self) -> Option<Command> {
        if self.next.is_some_and(|t| Instant::now() >= t) {
            self.next = None;
            self.queued = self.last.clone().map(Command::Poll)
        }
        let cmd = self.queued.take()?;
        self.busy = true;
        Some(cmd)
    }
    pub fn receive(&mut self, reply: Reply) {
        self.busy = false;
        self.offset = 0;
        self.error = None;
        match reply {
            Ok(Update::Review(p)) => {
                self.plan = Some(p);
                self.input.clear()
            }
            Ok(Update::Receipt(r)) => {
                if !r.terminal() {
                    self.next = Some(Instant::now() + Duration::from_secs(1))
                }
                self.last = Some(r)
            }
            Err(e) => {
                self.cancel_batch();
                self.uncertain = e == Failure::Uncertain;
                self.error = Some(e.to_string())
            }
        }
    }
    pub fn input(&mut self, key: Option<KeyCode>, e: Event) -> bool {
        if self.busy || self.queued.is_some() {
            return false;
        }
        match key {
            Some(Enter) if self.advance().is_some() => {
                let action = self.advance().unwrap();
                let id = self.remaining.pop_front().unwrap();
                self.last = None;
                self.queued = Some(Command::Preview(id, action));
            }
            Some(Esc) => {
                self.cancel_batch();
                self.plan = None;
                self.input.clear();
                self.open = false;
                return true;
            }
            Some(PageUp | Up) => self.offset = self.offset.saturating_sub(4),
            Some(PageDown | Down) => self.offset = (self.offset + 4).min(self.limit),
            Some(F(5))
                if self.plan.is_none() && self.last.as_ref().is_some_and(|r| !r.terminal()) =>
            {
                self.next = Some(Instant::now())
            }
            _ => {
                if let Some(p) = &self.plan {
                    match (key, e) {
                        (Some(Enter), _)
                            if self.input == p.phrase() && self.offset == self.limit =>
                        {
                            self.queued = Some(Command::Execute(
                                self.plan.take().unwrap(),
                                std::mem::take(&mut self.input),
                            ));
                            self.error = None;
                            self.last = None
                        }
                        (Some(Enter), _) => {
                            self.error = Some(
                                if self.offset < self.limit {
                                    "Review all effects with Page Down"
                                } else {
                                    "Type the exact confirmation phrase"
                                }
                                .into(),
                            )
                        }
                        (_, Event::Paste(s))
                            if s.len() + self.input.len() <= 512
                                && !s.chars().any(char::is_control) =>
                        {
                            self.input.push_str(&s)
                        }
                        (_, Event::Key(k))
                            if k.modifiers.contains(KeyModifiers::CONTROL)
                                && k.code == Char('u') =>
                        {
                            self.input.clear()
                        }
                        (Some(Backspace), _) => {
                            self.input.pop();
                        }
                        (Some(Char(c)), _) if !c.is_control() && self.input.len() < 512 => {
                            self.input.push(c)
                        }
                        _ => {}
                    }
                }
            }
        }
        false
    }
    pub fn draw(&mut self, f: &mut Frame, hits: &mut Hits, endpoint: &str) {
        let r = f.area();
        hits.clear();
        let w = r.width.min(100) - 4;
        let h = r.height.min(36) - 2;
        let box_area = Rect::new((r.width - w) / 2, (r.height - h) / 2, w, h);
        f.render_widget(Clear, box_area);
        let area = pane(
            f,
            box_area,
            format!(" F3  /  Operations  ·  {} ", safe(endpoint)),
        );
        let [content, confirm, error, buttons_area] = Layout::vertical([
            Constraint::Min(4),
            Constraint::Length(4),
            Constraint::Length(2),
            Constraint::Length(1),
        ])
        .areas(area);
        let mut lines = vec![];
        let mut add = |s: String, c| {
            for l in wrap(&s, content.width - 2) {
                lines.push(Line::from(format!(" {l}").fg(c)))
            }
        };
        if let Some(id) = self.remaining.front() {
            add(
                format!(
                    "{} remaining · next {} · Esc cancels queue",
                    self.remaining.len(),
                    safe(id)
                ),
                LAV,
            )
        }
        if let Some(p) = &self.plan {
            add(
                format!("Review {}  /  {}", p.action().verb(), p.service_id()),
                AMBER,
            );
            add(format!("Expires  {}", p.expires_at()), DIM);
            add(format!("Targets  ·  {}", p.targets().len()), CYAN);
            for t in p.targets() {
                add(format!("  ◆ {t}"), INK)
            }
            add("Effects".into(), CYAN);
            for t in p.effects() {
                add(format!("  → {t}"), INK)
            }
            f.render_widget(
                Paragraph::new(vec![
                    " Type the exact phrase to submit".fg(DIM).into(),
                    format!(" {}", p.phrase()).fg(AMBER).into(),
                    format!(" › {}▏", safe(&self.input))
                        .fg(INK)
                        .bg(FOCUS)
                        .into(),
                ]),
                confirm,
            );
        } else if self.busy || self.queued.is_some() {
            add("Waiting for Core…".into(), CYAN)
        } else if let Some(r) = &self.last {
            add(
                format!("{}  /  {}", r.action().verb(), r.service_id()),
                CYAN,
            );
            add(
                format!("Status  {}   ·   Phase  {}", r.status(), r.phase()),
                if r.status() == "succeeded" {
                    GREEN
                } else {
                    AMBER
                },
            );
            add(format!("Operation  {}", r.operation_id()), INK);
            for t in r.targets() {
                add(format!("  ◆ {t}"), DIM)
            }
            if !r.terminal() {
                add("Tracking Core receipt · F5 reads status again".into(), LAV)
            }
        } else if self.error.is_none() {
            add("No operations this session".into(), DIM);
            add(
                "Select a service in Stack · s start · x stop · r restart".into(),
                INK,
            )
        }
        if self.locked() && !self.busy && self.queued.is_none() {
            add(
                "F3 keeps the latest receipt in this session · Ctrl+C exits".into(),
                DIM,
            );
        }
        self.limit = lines.len().saturating_sub(content.height as usize);
        self.offset = self.offset.min(self.limit);
        f.render_widget(
            Paragraph::new(lines).scroll((self.offset as u16, 0)),
            content,
        );
        if let Some(err) = &self.error {
            f.render_widget(
                Paragraph::new(safe(err))
                    .fg(AMBER)
                    .wrap(ratatui::widgets::Wrap { trim: true }),
                error,
            )
        }
        if !self.busy && self.queued.is_none() {
            buttons(
                f,
                hits,
                buttons_area,
                &[
                    (" Esc Back ", Esc),
                    (" PgUp ", PageUp),
                    (" PgDn ", PageDown),
                    if self.plan.is_some() {
                        (" Enter Confirm ", Enter)
                    } else if self.advance().is_some() {
                        (" Enter Next preview ", Enter)
                    } else {
                        (" F5 Status ", F(5))
                    },
                ],
                None,
            )
        }
    }
}

#[test]
fn marked_actions_only_queue_one_preview_and_stop_on_denial() {
    let mut ops = Operations::default();
    ops.batch(
        &["api".to_owned(), "worker".to_owned()].into(),
        Action::Stop,
        false,
    );
    assert!(matches!(ops.take(),Some(Command::Preview(id,Action::Stop)) if id=="api"));
    assert!(ops.take().is_none());
    ops.receive(Err(Failure::Core(lasso_core::Error::PermissionDenied)));
    assert!(ops.remaining.is_empty() && ops.take().is_none());
    assert!(ops.advance().is_none());
}
