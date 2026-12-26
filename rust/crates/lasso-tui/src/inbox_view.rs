//! Typed Inbox rows retain the complete original projection; explorer records grant nothing.
use crate::panels::*;
use crossterm::event::KeyCode::{self, *};
use lasso_core::forms::{InboxChange, InboxFilter, InboxSelection, InboxSnapshot, Visibility};
use ratatui::{prelude::*, widgets::Paragraph};
pub enum Edit {
    None,
    Close,
    Reload(InboxFilter),
    Preview(Box<InboxSelection>),
}
pub struct InboxView {
    source: InboxSnapshot,
    cursor: usize,
    error: Option<&'static str>,
}
impl InboxView {
    pub fn new(source: InboxSnapshot) -> Self {
        Self {
            source,
            cursor: 0,
            error: None,
        }
    }
    pub fn input(&mut self, key: Option<KeyCode>) -> Edit {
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
                    InboxFilter::All,
                    InboxFilter::Unread,
                    InboxFilter::Updates,
                    InboxFilter::System,
                    InboxFilter::Workflow,
                    InboxFilter::Service,
                    InboxFilter::Errors,
                    InboxFilter::Hidden,
                ];
                let i = filters
                    .iter()
                    .position(|f| *f == self.source.filter())
                    .unwrap_or(0);
                return Edit::Reload(filters[(i + 1) % filters.len()]);
            }
            Some(Char(c @ ('m' | 'H'))) => {
                if let Some(row) = self.source.rows().get(self.cursor) {
                    let change = if c == 'm' {
                        InboxChange::MarkRead
                    } else {
                        InboxChange::Visibility(if row.visibility() == "hidden" {
                            Visibility::Visible
                        } else {
                            Visibility::Hidden
                        })
                    };
                    match self.source.select(row.id(), change) {
                        Ok(v) => return Edit::Preview(Box::new(v)),
                        Err(_) => {
                            self.error = Some(
                                "Inbox write unavailable or original snapshot expired · reload",
                            )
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
                " Inbox review · {} · {} rows",
                self.source.filter().as_str(),
                self.source.rows().len()
            ))
            .fg(CYAN),
            Line::raw(" ↑ ↓ Select · Tab Filter · r Reload · m Mark read · H Hide/unhide").fg(DIM),
        ];
        let height = usize::from(area.height.saturating_sub(8)).max(1);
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
                    row.status(),
                    row.visibility()
                ))
                .fg(CYAN),
            );
        }
        lines.push(
            Line::raw(" Original scope and filter remain bound through review · Esc Back").fg(DIM),
        );
        if let Some(e) = self.error.or(external) {
            lines.push(Line::raw(format!(" {}", safe(e))).fg(AMBER));
        }
        f.render_widget(Paragraph::new(lines), area);
    }
}
