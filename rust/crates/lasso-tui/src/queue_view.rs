//! The original complete Queue projection owns every choice.
use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyModifiers,
};
use lasso_core::forms::{QueueChange, QueueFilter, QueuePlanChoice, QueueSelection, QueueSnapshot};
use ratatui::{prelude::*, widgets::Paragraph};
pub enum Edit {
    None,
    Close,
    Reload(QueueFilter),
    Preview(Box<QueueSelection>),
    Plan(Box<QueuePlanChoice>),
}
pub struct QueueView {
    source: QueueSnapshot,
    cursor: usize,
    text: Option<String>,
    error: Option<&'static str>,
}
impl QueueView {
    pub fn new(source: QueueSnapshot) -> Self {
        Self {
            source,
            cursor: 0,
            text: None,
            error: None,
        }
    }
    pub fn input(&mut self, key: Option<KeyCode>, event: Event) -> Edit {
        if let Some(text) = &mut self.text {
            match (key, event) {
                (Some(Esc), _) => self.text = None,
                (Some(Enter), _) => {
                    if let Some(row) = self.source.rows().get(self.cursor) {
                        match self
                            .source
                            .select(row.id(), QueueChange::Defer(text.clone()))
                        {
                            Ok(v) => {
                                self.text = None;
                                return Edit::Preview(Box::new(v));
                            }
                            Err(_) => {
                                self.error = Some(
                                    "Invalid timestamp, expired source or Queue write unavailable",
                                )
                            }
                        }
                    }
                }
                (_, Event::Key(k))
                    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == Char('u') =>
                {
                    text.clear()
                }
                (Some(Backspace), _) => {
                    text.pop();
                }
                (_, Event::Paste(v))
                    if v.len() + text.len() <= 128 && !v.chars().any(char::is_control) =>
                {
                    text.push_str(&v)
                }
                (Some(Char(c)), _) if !c.is_control() && text.len() + c.len_utf8() <= 128 => {
                    text.push(c)
                }
                _ => {}
            }
            return Edit::None;
        }
        match key {
            Some(Esc) => return Edit::Close,
            Some(Up) => self.cursor = self.cursor.saturating_sub(1),
            Some(Down) => {
                self.cursor = (self.cursor + 1).min(self.source.rows().len().saturating_sub(1))
            }
            Some(Home) => self.cursor = 0,
            Some(End) => self.cursor = self.source.rows().len().saturating_sub(1),
            Some(Char('r')) => return Edit::Reload(self.source.filter()),
            Some(Tab) => {
                let filters = [
                    QueueFilter::All,
                    QueueFilter::Open,
                    QueueFilter::Acknowledged,
                    QueueFilter::Deferred,
                ];
                let i = filters
                    .iter()
                    .position(|f| *f == self.source.filter())
                    .unwrap_or(0);
                return Edit::Reload(filters[(i + 1) % filters.len()]);
            }
            Some(Char('Y')) => {
                self.text = Some(String::new());
                self.error = None;
            }
            Some(Char('K')) => {
                if let Some(row) = self.source.rows().get(self.cursor) {
                    match self.source.select(row.id(), QueueChange::Acknowledge) {
                        Ok(v) => return Edit::Preview(Box::new(v)),
                        Err(_) => {
                            self.error = Some(
                                "Queue write unavailable or original snapshot expired · reload",
                            )
                        }
                    }
                }
            }
            Some(Char('P')) => {
                if let Some(row) = self.source.rows().get(self.cursor) {
                    match self.source.select_plan(row.id()) {
                        Ok(v) => return Edit::Plan(Box::new(v)),
                        Err(_) => {
                            self.error =
                                Some("Queue plan unavailable or original snapshot expired · reload")
                        }
                    }
                }
            }
            _ => {}
        }
        Edit::None
    }
    pub fn draw(&self, f: &mut Frame, area: Rect, external: Option<&str>) {
        let mut lines = vec![
            Line::raw(format!(
                " Queue review · {} · {} rows",
                self.source.filter().as_str(),
                self.source.rows().len()
            ))
            .fg(CYAN),
            Line::raw(" ↑ ↓ Select · Tab Status · r Reload · K Acknowledge · Y Defer · P Plan")
                .fg(DIM),
        ];
        let height = usize::from(area.height.saturating_sub(9)).max(1);
        let start = self
            .cursor
            .saturating_sub(height / 2)
            .min(self.source.rows().len().saturating_sub(height));
        for (i, row) in self
            .source
            .rows()
            .iter()
            .enumerate()
            .skip(start)
            .take(height)
        {
            lines.push(
                Line::raw(format!(
                    " {} {} · {} · {}",
                    if i == self.cursor { "›" } else { " " },
                    safe(row.service_id()),
                    row.status(),
                    safe(row.summary())
                ))
                .fg(if i == self.cursor { AMBER } else { INK }),
            );
        }
        if let Some(row) = self.source.rows().get(self.cursor) {
            lines.push(
                Line::raw(format!(
                    " Selected {} · {} · {}",
                    safe(row.service_id()),
                    row.kind(),
                    row.status()
                ))
                .fg(CYAN),
            );
        }
        if let Some(text) = &self.text {
            lines.push(
                Line::raw(format!(" Defer until RFC3339 timestamp › {}▏", safe(text))).fg(AMBER),
            );
        }
        lines.push(Line::raw(" Original status/scope retained through review · Esc Back").fg(DIM));
        if let Some(e) = self.error.or(external) {
            lines.push(Line::raw(format!(" {}", safe(e))).fg(AMBER));
        }
        f.render_widget(Paragraph::new(lines), area);
    }
}
