//! Runtime-wide plans use their own admitted source, separate from marked service batches.
use crate::panels::*;
use crossterm::event::KeyCode::{self, *};
use lasso_core::forms::{FleetAction, FleetChoice, FleetSource};
use ratatui::{prelude::*, widgets::Paragraph};
pub enum Edit {
    None,
    Close,
    Reload,
    Preview(Box<FleetChoice>),
    Restart(Box<FleetChoice>),
}
pub struct FleetView {
    source: FleetSource,
    cursor: usize,
    error: Option<&'static str>,
}
pub fn label(action: FleetAction) -> &'static str {
    match action {
        FleetAction::StartAll => "start all",
        FleetAction::StopAll => "stop all",
        FleetAction::Reload => "reload runtime",
        FleetAction::SetAutostart(true) => "enable automatic startup",
        FleetAction::SetAutostart(false) => "disable automatic startup",
    }
}
impl FleetView {
    pub fn new(source: FleetSource) -> Self {
        Self {
            source,
            cursor: 0,
            error: None,
        }
    }
    fn rows(&self) -> Vec<(Option<FleetAction>, String)> {
        let mut rows = vec![
            (Some(FleetAction::StartAll), "Start all".into()),
            (Some(FleetAction::StopAll), "Stop all".into()),
        ];
        if self.source.availability().is_extended() {
            rows.push((Some(FleetAction::Reload), "Reload runtime".into()));
            rows.push((
                self.source
                    .availability()
                    .startup()
                    .map(|v| FleetAction::SetAutostart(!v)),
                format!(
                    "Automatic startup: {}",
                    match self.source.availability().startup() {
                        Some(true) => "on → off",
                        Some(false) => "off → on",
                        None => "unknown",
                    }
                ),
            ));
        }
        rows
    }
    pub fn input(&mut self, key: Option<KeyCode>) -> Edit {
        let rows = self.rows();
        match key {
            Some(Esc) => return Edit::Close,
            Some(Char('r')) => return Edit::Reload,
            Some(Char('W')) => match self.source.select(FleetAction::StopAll) {
                Ok(c) => return Edit::Restart(Box::new(c)),
                Err(_) => self.error = Some("Stop all unavailable · restart cannot begin"),
            },
            Some(Up) => self.cursor = self.cursor.saturating_sub(1),
            Some(Down) => self.cursor = (self.cursor + 1).min(rows.len() - 1),
            Some(Home) => self.cursor = 0,
            Some(End) => self.cursor = rows.len() - 1,
            Some(Char('A' | 'Z' | 'O' | 'U') | Enter) => {
                let index = match key {
                    Some(Char('A')) => 0,
                    Some(Char('Z')) => 1,
                    Some(Char('O')) => 2,
                    Some(Char('U')) => 3,
                    _ => self.cursor,
                };
                if let Some((Some(action), _)) = rows.get(index) {
                    self.cursor = index;
                    match self.source.select(*action) {
                        Ok(c) => return Edit::Preview(Box::new(c)),
                        Err(_) => {
                            self.error =
                                Some("Fleet action unavailable · reload for current grants")
                        }
                    }
                } else {
                    self.error = Some("Fleet action is not published by this Core");
                }
            }
            _ => {}
        }
        Edit::None
    }
    pub fn draw(&self, f: &mut Frame, area: Rect, external: Option<&str>) {
        let mut lines = vec![
            Line::raw(" Fleet runtime · Core-owned ordered targets").fg(CYAN),
            Line::raw(" Marked-service batches stay separate").fg(DIM),
            Line::raw(""),
        ];
        let availability: Vec<_> = self.source.availability().capabilities().collect();
        for (i, (action, title)) in self.rows().iter().enumerate() {
            let allowed = action.is_some() && availability.get(i).is_some_and(|(_, a)| a.available);
            lines.push(
                Line::raw(format!(
                    " {} {} · {}",
                    if i == self.cursor { "›" } else { " " },
                    title,
                    if allowed { "available" } else { "unavailable" }
                ))
                .fg(if i == self.cursor { AMBER } else { INK }),
            );
        }
        lines.push(Line::raw(" ↑ ↓ Select · Enter Review · A Start all · Z Stop all").fg(DIM));
        if self.source.availability().is_extended() {
            lines.push(Line::raw(" O Reload · U Automatic startup").fg(DIM));
        }
        lines.push(Line::raw(" W Restart all · separate Stop and Start confirmations").fg(DIM));
        lines.push(Line::raw(" r Reload source · Esc Back · no automatic phase execution").fg(DIM));
        if let Some(e) = self.error.or(external) {
            lines.push(Line::raw(format!(" {}", safe(e))).fg(AMBER));
        }
        f.render_widget(Paragraph::new(lines), area);
    }
}
