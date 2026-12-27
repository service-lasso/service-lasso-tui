//! Paged redacted history. Display hashes bind selections; no host paths are opened.
use crate::panels::*;
use crossterm::event::KeyCode::{self, *};
use lasso_core::forms::{ConfigBackups, ConfigDiff, ConfigDrift, ConfigRevision};
use ratatui::{prelude::*, widgets::Paragraph};
use std::collections::HashSet;
pub struct RestoreChoice {
    pub service: String,
    pub revision: String,
    pub backup_hash: String,
    pub current_hash: String,
}
pub enum Edit {
    None,
    Close,
    More(String),
    Reload,
    Diff(String),
    Drift,
    Restore(RestoreChoice),
}
pub struct HistoryView {
    pub service: String,
    rows: Vec<ConfigRevision>,
    hash: String,
    next: Option<String>,
    cursors: HashSet<String>,
    pages: usize,
    index: usize,
    diff: Option<ConfigDiff>,
    drift: Option<ConfigDrift>,
    offset: usize,
    limit: usize,
    invalid: bool,
    error: Option<&'static str>,
}
impl HistoryView {
    pub fn new(service: String, page: ConfigBackups) -> Self {
        Self {
            service,
            rows: page.revisions().to_vec(),
            hash: page.current_hash().into(),
            next: page.next_cursor().map(str::to_owned),
            cursors: HashSet::new(),
            pages: 1,
            index: 0,
            diff: None,
            drift: None,
            offset: 0,
            limit: 0,
            invalid: false,
            error: None,
        }
    }
    pub fn append(&mut self, page: ConfigBackups) {
        if self.pages >= 128
            || page.current_hash() != self.hash
            || page
                .revisions()
                .iter()
                .any(|r| self.rows.iter().any(|old| old.revision_id == r.revision_id))
            || page.next_cursor().is_some_and(|v| self.cursors.contains(v))
        {
            self.invalid = true;
            self.error = Some("History source changed or repeated · reload before review");
            return;
        }
        self.pages += 1;
        self.rows.extend_from_slice(page.revisions());
        self.next = page.next_cursor().map(str::to_owned);
        self.error = None;
    }
    pub fn diff(&mut self, d: ConfigDiff) {
        if self
            .rows
            .get(self.index)
            .is_none_or(|r| r.previous_hash != d.backup_hash())
            || d.current_hash() != self.hash
        {
            self.invalid = true;
            self.error = Some("Diff source changed · reload history");
            return;
        }
        self.diff = Some(d);
        self.drift = None;
        self.offset = 0;
        self.limit = usize::MAX;
        self.error = None;
    }
    pub fn drift(&mut self, d: ConfigDrift) {
        self.drift = Some(d);
        self.diff = None;
        self.offset = 0;
        self.limit = usize::MAX;
        self.error = None;
    }
    pub fn input(&mut self, key: Option<KeyCode>) -> Edit {
        let reviewing = self.diff.is_some() || self.drift.is_some();
        match key {
            Some(Esc) if reviewing => {
                self.diff = None;
                self.drift = None;
                self.offset = 0
            }
            Some(Esc) => return Edit::Close,
            Some(Up) if !reviewing => self.index = self.index.saturating_sub(1),
            Some(Down) if !reviewing => {
                self.index = (self.index + 1).min(self.rows.len().saturating_sub(1))
            }
            Some(Up | PageUp) => self.offset = self.offset.saturating_sub(4),
            Some(Down | PageDown) => self.offset = self.offset.saturating_add(4).min(self.limit),
            Some(Char('r')) => return Edit::Reload,
            Some(Char('v')) => return Edit::Drift,
            Some(Char('n')) if !reviewing && !self.invalid => {
                if let Some(c) = self.next.take() {
                    self.cursors.insert(c.clone());
                    return Edit::More(c);
                }
            }
            Some(Enter) if !self.invalid => {
                if let Some(r) = self.rows.get(self.index) {
                    return Edit::Diff(r.revision_id.clone());
                }
            }
            Some(Char('p')) => {
                if self.invalid {
                    self.error = Some("History source changed · reload before restore")
                } else if self.diff.is_none() {
                    self.error = Some("Read the selected redacted diff before restore")
                } else if self.offset < self.limit {
                    self.error = Some("Review all redacted diff lines with Page Down")
                } else if let Some(r) = self.rows.get(self.index) {
                    return Edit::Restore(RestoreChoice {
                        service: self.service.clone(),
                        revision: r.revision_id.clone(),
                        backup_hash: r.previous_hash.clone(),
                        current_hash: self.hash.clone(),
                    });
                }
            }
            _ => {}
        }
        Edit::None
    }
    pub fn draw(&mut self, f: &mut Frame, area: Rect, external: Option<&str>) {
        let mut rows = vec![Line::raw(" Configuration history · redacted source").fg(CYAN)];
        if let Some(d) = &self.diff {
            rows.push(
                Line::raw(if d.truncated {
                    " Diff truncated by Core · restore summary remains source-bound"
                } else {
                    " Redacted selected backup diff"
                })
                .fg(AMBER),
            );
            for l in &d.lines {
                let text = format!(
                    "{} {}",
                    match l.kind.as_str() {
                        "added" => "+",
                        "removed" => "-",
                        _ => " ",
                    },
                    safe(&l.text)
                );
                for line in wrap(&text, area.width.saturating_sub(2)) {
                    rows.push(Line::raw(format!(" {line}")).fg(INK));
                }
            }
        } else if let Some(d) = &self.drift {
            rows.push(
                Line::raw(format!(
                    " Drift {} of {} · configured {}",
                    d.summary.drifted, d.summary.total, d.configured
                ))
                .fg(AMBER),
            );
            for file in &d.files {
                rows.push(
                    Line::raw(format!(" {} · {}", safe(&file.path), safe(&file.status))).fg(INK),
                );
            }
        } else {
            let height = usize::from(area.height.saturating_sub(5));
            let start = self.index.saturating_sub(height.saturating_sub(1));
            for (i, r) in self.rows.iter().enumerate().skip(start).take(height) {
                rows.push(
                    Line::raw(format!(
                        " {} {} · {} · {}",
                        if i == self.index { "›" } else { " " },
                        safe(&r.revision_id),
                        safe(&r.actor),
                        safe(&r.validation_status)
                    ))
                    .fg(if i == self.index { AMBER } else { INK }),
                );
            }
            if self.rows.is_empty() {
                rows.push(Line::raw(" No configuration backups").fg(DIM));
            }
        }
        let content_height = area.height.saturating_sub(3);
        self.limit = if self.diff.is_some() || self.drift.is_some() {
            rows.len().saturating_sub(usize::from(content_height))
        } else {
            0
        };
        self.offset = self.offset.min(self.limit);
        f.render_widget(
            Paragraph::new(rows).scroll((self.offset as u16, 0)),
            Rect::new(area.x, area.y, area.width, content_height),
        );
        f.render_widget(
            Paragraph::new(" Enter Redacted diff  v Drift  n More  r Reload  p Restore  Esc Back")
                .fg(DIM),
            Rect::new(area.x, area.y + content_height, area.width, 1),
        );
        if let Some(e) = self.error.or(external) {
            f.render_widget(
                Paragraph::new(safe(e)).fg(AMBER),
                Rect::new(area.x, area.y + content_height + 1, area.width, 2),
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use serde_json::{Value, json};
    fn envelope(data: Value) -> Vec<u8> {
        json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":data}).to_string().into_bytes()
    }
    fn page() -> ConfigBackups {
        let cases: Value = serde_json::from_str(include_str!(
            "../../lasso-core/tests/fixtures/history-go.json"
        ))
        .unwrap();
        let data: Value =
            serde_json::from_str(cases["cases"][0]["data"].as_str().unwrap()).unwrap();
        ConfigBackups::decode(&envelope(data), "demo").unwrap()
    }
    fn diff(hash: &str, lines: usize) -> ConfigDiff {
        ConfigDiff::decode(&envelope(json!({"serviceId":"demo","revisionId":"backup-1","backupHash":"a".repeat(64),"currentHash":hash.repeat(64),"lines":(0..lines).map(|_|json!({"kind":"added","text":"long public redacted change ".repeat(8)})).collect::<Vec<_>>(),"truncated":false})),"demo","backup-1").unwrap()
    }
    #[test]
    fn restore_requires_matching_diff_and_complete_wrapped_review() {
        let mut h = HistoryView::new("demo".into(), page());
        assert!(matches!(h.input(Some(Char('p'))), Edit::None));
        h.diff(diff("b", 15));
        let mut t = ratatui::Terminal::new(TestBackend::new(80, 24)).unwrap();
        t.draw(|f| h.draw(f, f.area(), None)).unwrap();
        assert!(h.limit > 0);
        assert!(matches!(h.input(Some(Char('p'))), Edit::None));
        h.offset = h.limit;
        let Edit::Restore(s) = h.input(Some(Char('p'))) else {
            panic!("restore selection missing")
        };
        assert_eq!(s.revision, "backup-1");
        assert_eq!(s.current_hash, "b".repeat(64));
        assert_eq!(s.backup_hash, "a".repeat(64));
    }
    #[test]
    fn history_hash_drift_and_duplicate_rows_retire_restore_authority() {
        let mut h = HistoryView::new("demo".into(), page());
        h.diff(diff("c", 0));
        assert!(h.invalid);
        assert!(matches!(h.input(Some(Char('p'))), Edit::None));
        let mut h = HistoryView::new("demo".into(), page());
        h.append(page());
        assert!(h.invalid);
        assert!(matches!(h.input(Some(Enter)), Edit::None));
    }
    #[test]
    fn repeated_continuation_is_refused() {
        let mut h = HistoryView::new("demo".into(), page());
        h.next = Some("cursor".into());
        assert!(matches!(h.input(Some(Char('n'))),Edit::More(c) if c=="cursor"));
        let raw = envelope(
            json!({"serviceId":"demo","revisions":[],"page":{"nextCursor":"cursor"},"currentHash":"b".repeat(64)}),
        );
        h.append(ConfigBackups::decode(&raw, "demo").unwrap());
        assert!(h.invalid);
        assert!(matches!(h.input(Some(Char('n'))), Edit::None));
    }
}
