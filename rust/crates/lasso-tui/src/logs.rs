use crate::source::Query;
use crossterm::event::KeyCode;
use lasso_core::{Error, LogPage};

pub const STREAMS: [&str; 3] = ["combined", "stdout", "stderr"];
const LIMIT: usize = 64;
#[derive(Default)]
pub struct Logs {
    pub focus: crate::log_viewer::focus::Focus,
    pub stream: usize,
    pub search: String,
    pub edit: Option<String>,
    pages: Vec<LogPage>,
    focus_origin: Option<(lasso_core::LogRow, u16)>,
    pub index: usize,
    pub row: usize,
    pub first: usize,
    pub historical: bool,
    pub message_offset: u16,
}
impl Logs {
    pub fn retire_focus_query(&mut self) {
        self.focus.query.clear();
        self.focus.edit = None;
        self.focus.cache = Default::default();
        self.focus.selected = 0;
        self.focus.occurrence = 0;
        self.focus.match_focus = false;
        self.focus.offset = 0;
        self.focus.status = None;
        self.focus_origin = None;
    }
    pub fn restore_focus_origin(&mut self) {
        if let Some((old, offset)) = self.focus_origin.take()
            && let Some(index) = self.page().and_then(|page| {
                page.rows
                    .iter()
                    .position(|row| crate::log_viewer::same_row(row, &old))
            })
        {
            self.row = index;
            self.message_offset = offset;
        }
    }
    pub fn fresh(&self) -> bool {
        self.page()
            .and_then(|p| chrono::DateTime::parse_from_rfc3339(&p.expires_at).ok())
            .is_some_and(|expires| {
                expires > chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            })
    }
    pub fn ingest_focus(&mut self, epoch: u64, id: &str) -> Result<(), Error> {
        let page = self.page().ok_or(Error::Incomplete)?;
        let rows = page.rows.clone();
        if self.index > 0 {
            self.focus.cache = Default::default();
        }
        self.focus
            .cache
            .admit(
                crate::log_viewer::Scope {
                    epoch,
                    service: id.into(),
                    stream: STREAMS[self.stream].into(),
                    search: self.search.clone(),
                },
                rows,
            )
            .map_err(|_| Error::Incomplete)?;
        self.focus.refresh();
        Ok(())
    }
    pub fn enter_focus(&mut self) {
        self.focus_origin = self
            .page()
            .and_then(|page| page.rows.get(self.row))
            .cloned()
            .map(|row| (row, self.message_offset));
        self.focus.enter();
        self.focus.following = !self.historical;
        self.focus.selected = self
            .page()
            .and_then(|p| p.rows.get(self.row))
            .and_then(|selected| {
                self.focus
                    .cache
                    .segment()
                    .rows()
                    .iter()
                    .position(|row| row.value.row_id == selected.row_id)
            })
            .unwrap_or(0);
    }
    pub fn page(&self) -> Option<&LogPage> {
        self.pages.get(self.index)
    }
    pub fn query(&self, id: &str) -> Query {
        let cursor = self
            .index
            .checked_sub(1)
            .and_then(|i| self.pages.get(i)?.next_cursor.clone());
        Query::Logs {
            id: id.into(),
            stream: STREAMS[self.stream],
            search: self.search.clone(),
            cursor,
        }
    }
    pub fn latest(&mut self) {
        self.pages.clear();
        self.index = 0;
        self.historical = false;
        self.message_offset = 0;
    }
    pub fn accept(&mut self, page: LogPage) -> Result<(), Error> {
        if self.index > 0 {
            let first = self.pages.first().ok_or(Error::Incomplete)?;
            if page.snapshot_id != first.snapshot_id
                || page.source_revision != first.source_revision
                || page.expires_at != first.expires_at
                || self.pages.iter().any(|old| {
                    page.next_cursor.is_some() && old.next_cursor == page.next_cursor
                        || old
                            .rows
                            .iter()
                            .any(|a| page.rows.iter().any(|b| a.row_id == b.row_id))
                })
            {
                return Err(Error::Incomplete);
            }
        } else {
            self.pages.clear()
        }
        self.first = 0;
        self.row = page.rows.len().saturating_sub(1);
        self.pages.push(page);
        Ok(())
    }
    pub fn older(&self) -> bool {
        self.index + 1 < LIMIT && self.page().is_some_and(|p| p.next_cursor.is_some())
    }
    pub fn capped(&self) -> bool {
        self.index + 1 == LIMIT && self.page().is_some_and(|p| p.next_cursor.is_some())
    }
    pub fn select(&mut self, row: usize) {
        if let Some(page) = self.page() {
            self.row = row.min(page.rows.len().saturating_sub(1));
            self.historical = true;
            self.message_offset = 0;
        }
    }
    // A changed scope invalidates in-flight reads even on cached back navigation.
    pub fn key(&mut self, key: KeyCode) -> bool {
        use KeyCode::*;
        if let Some(s) = &mut self.edit {
            match key {
                Esc => self.edit = None,
                Enter => {
                    let search = self.edit.take().unwrap();
                    if search != self.search {
                        self.retire_focus_query();
                    }
                    self.search = search;
                    self.latest();
                    return true;
                }
                Backspace => {
                    s.pop();
                }
                Char(c) if !c.is_control() && s.len() + c.len_utf8() <= 256 => s.push(c),
                _ => {}
            }
            return false;
        }
        match key {
            Char('/') => self.edit = Some(self.search.clone()),
            Char('t') => {
                self.latest();
                return true;
            }
            Left | BackTab | Right | Tab | Char('a' | 'o' | 'e') => {
                let stream = match key {
                    Char('a') => 0,
                    Char('o') => 1,
                    Char('e') => 2,
                    Left | BackTab => (self.stream + 2) % 3,
                    _ => (self.stream + 1) % 3,
                };
                if stream != self.stream {
                    self.retire_focus_query();
                }
                self.stream = stream;
                self.latest();
                return true;
            }
            Char('n') if self.older() => {
                self.index += 1;
                self.historical = true;
                self.message_offset = 0;
                self.row = self.page().map_or(0, |p| p.rows.len().saturating_sub(1));
                return true;
            }
            Char('p') if self.index > 0 => {
                self.index -= 1;
                self.row = 0;
                self.message_offset = 0;
                return true;
            }
            Char(']') => {
                self.message_offset = self.message_offset.saturating_add(1);
                self.historical = true
            }
            Char('[') => self.message_offset = self.message_offset.saturating_sub(1),
            _ => {
                if let Some(i) = super::panels::scroll(key, self.row) {
                    self.select(i)
                }
            }
        }
        false
    }
}
