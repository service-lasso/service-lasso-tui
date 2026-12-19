use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    MouseButton, MouseEventKind,
};
use lasso_core::{
    Collection::{self, *},
    Record,
};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph},
};

pub fn tabs(section: u8) -> &'static [(&'static str, char, Collection)] {
    match section {
        4 => &[
            ("Inbox", 'I', Inbox),
            ("Queue", 'Q', Queue),
            ("Audit", 'A', Audit),
        ],
        5 => &[("Browse", 'B', Catalog), ("Installed", 'I', Installed)],
        6 => &[
            ("Network", 'N', Network),
            ("Routes", 'R', Routes),
            ("Telemetry", 'T', Telemetry),
        ],
        _ => &[("Security", 'S', Security), ("MCP", 'M', Mcp)],
    }
}
pub struct Browse {
    pub section: u8,
    tab: usize,
    rows: Vec<Record>,
    visible: Vec<usize>,
    cursor: usize,
    cols: usize,
    filter: String,
    pub edit: Option<String>,
    hits: Vec<(Rect, usize)>,
    offset: usize,
    limit: usize,
    inspector: Rect,
}
impl Default for Browse {
    fn default() -> Self {
        Self::new(4)
    }
}
impl Browse {
    pub fn new(section: u8) -> Self {
        Self {
            section,
            tab: 0,
            rows: vec![],
            visible: vec![],
            cursor: 0,
            cols: 1,
            filter: String::new(),
            edit: None,
            hits: vec![],
            offset: 0,
            limit: 0,
            inspector: Rect::default(),
        }
    }
    pub fn kind(&self) -> Collection {
        tabs(self.section)[self.tab].2
    }
    fn record(&self) -> Option<&Record> {
        self.visible.get(self.cursor).map(|i| &self.rows[*i])
    }
    pub fn service(&self) -> Option<&str> {
        self.record()?.service.as_deref()
    }
    pub fn load(&mut self, rows: Vec<Record>) {
        let old = self.record().map(|r| r.id.clone());
        self.rows = rows;
        self.index();
        if let Some(id) = old
            && let Some(i) = self.visible.iter().position(|i| self.rows[*i].id == id)
        {
            self.cursor = i
        }
    }
    fn index(&mut self) {
        let q = self.filter.to_lowercase();
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                q.is_empty()
                    || [&r.name, &r.summary, &r.state, &r.id]
                        .iter()
                        .any(|v| v.to_lowercase().contains(&q))
                    || r.fields.iter().any(|(_, v)| v.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        self.cursor = 0;
        self.hits.clear()
    }
    pub fn input(&mut self, k: Option<KeyCode>, e: Event) -> bool {
        if let Some(s) = &mut self.edit {
            if !matches!(e, Event::Key(_)) {
                return false;
            }
            match k {
                Some(Esc) => self.edit = None,
                Some(Enter) => {
                    self.filter = self.edit.take().unwrap();
                    self.index();
                    self.offset = 0
                }
                Some(Backspace) => {
                    s.pop();
                }
                Some(Char(c)) if !c.is_control() && s.len() < 128 => s.push(c),
                _ => {}
            }
            return false;
        }
        let items = tabs(self.section);
        let tab = match k {
            Some(Tab) => Some((self.tab + 1) % items.len()),
            Some(BackTab) => Some((self.tab + items.len() - 1) % items.len()),
            Some(Char(c)) => items.iter().position(|(_, key, _)| *key == c),
            _ => None,
        };
        if let Some(i) = tab
            && i != self.tab
        {
            *self = Self::new(self.section);
            self.tab = i;
            return true;
        }
        let prev = self.cursor;
        if let Event::Mouse(m) = e {
            let p = (m.column, m.row).into();
            match m.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some((_, i)) = self.hits.iter().find(|(r, _)| r.contains(p)) {
                        self.cursor = *i
                    }
                }
                MouseEventKind::ScrollUp if self.inspector.contains(p) => {
                    self.offset = self.offset.saturating_sub(3)
                }
                MouseEventKind::ScrollDown if self.inspector.contains(p) => {
                    self.offset = (self.offset + 3).min(self.limit)
                }
                MouseEventKind::ScrollUp => self.cursor = self.cursor.saturating_sub(self.cols),
                MouseEventKind::ScrollDown => self.cursor += self.cols,
                _ => {}
            }
        }
        if let Some(k) = k {
            match k {
                Char('/') => self.edit = Some(self.filter.clone()),
                Esc => {
                    self.filter.clear();
                    self.index()
                }
                Char('[') => self.offset = self.offset.saturating_sub(1),
                Char(']') => self.offset = (self.offset + 1).min(self.limit),
                Left => self.cursor = self.cursor.saturating_sub(1),
                Right => self.cursor += 1,
                Up | Char('k') => self.cursor = self.cursor.saturating_sub(self.cols),
                Down | Char('j') => self.cursor += self.cols,
                _ => {
                    if let Some(n) = scroll(k, self.cursor) {
                        self.cursor = n
                    }
                }
            }
        }
        self.cursor = self.cursor.min(self.visible.len().saturating_sub(1));
        if prev != self.cursor {
            self.offset = 0
        }
        false
    }
    pub fn filtered(&self) -> bool {
        !self.filter.is_empty()
    }
    pub fn draw(&mut self, f: &mut Frame, r: Rect, hits: &mut Hits, loaded: bool) {
        self.hits.clear();
        let [bar, area] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(r);
        let mut x = bar.x;
        for (i, (name, key, _)) in tabs(self.section).iter().enumerate() {
            let a = Rect::new(x, bar.y, name.len() as u16 + 2, 1);
            let label = Line::from(vec![
                " ".into(),
                name[..1].fg(CYAN).underlined().bold(),
                name[1..].fg(INK),
                " ".into(),
            ])
            .bg(if i == self.tab { FOCUS } else { PANEL });
            f.render_widget(label, a);
            hits.push((a, Char(*key)));
            x = a.right() + 1
        }
        let filter = Rect::new(x, bar.y, bar.right() - x, 1);
        let prompt = match &self.edit {
            Some(s) => format!("/ {}▏  Enter apply · Esc cancel", safe(s)),
            None => format!(
                "/ Filter {}   ·   {} / {}",
                safe(&self.filter),
                self.visible.len(),
                self.rows.len()
            ),
        };
        f.render_widget(prompt.fg(LAV), filter);
        hits.push((filter, Char('/')));
        if !loaded {
            return;
        }
        if self.visible.is_empty() {
            f.render_widget(
                if self.rows.is_empty() {
                    " No records reported"
                } else {
                    " No matches · Esc clears filter"
                }
                .fg(DIM),
                area,
            );
            return;
        }
        let side = (area.width / 3).clamp(30, 56);
        let [list, inspect] =
            Layout::horizontal([Constraint::Min(1), Constraint::Length(side)]).areas(area);
        self.inspector = inspect;
        let grid = self.kind() == Catalog;
        self.cols = if grid {
            (list.width / 32).max(1) as usize
        } else {
            1
        };
        let height = if grid { 6 } else { 4 };
        let cap = (list.height / height) as usize;
        let first = (self.cursor / self.cols / cap) * cap * self.cols;
        for (pos, &idx) in self
            .visible
            .iter()
            .enumerate()
            .skip(first)
            .take(cap * self.cols)
        {
            let row = &self.rows[idx];
            let selected = pos == self.cursor;
            let w = list.width / self.cols as u16;
            let rect = Rect::new(
                list.x + (pos % self.cols) as u16 * w,
                list.y + ((pos - first) / self.cols) as u16 * height,
                w,
                height,
            );
            self.hits.push((rect, pos));
            let b = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(if selected {
                    CYAN
                } else {
                    Color::Rgb(45, 67, 85)
                })
                .bg(if selected { FOCUS } else { PANEL });
            let inner = b.inner(rect);
            f.render_widget(b, rect);
            let c = match row.state.as_str() {
                "installed" | "running" | "success" | "allocated" | "available" => GREEN,
                "failure" | "denied" | "unread" | "unallocated" | "stopped" => AMBER,
                _ => LAV,
            };
            if grid {
                let package = row
                    .fields
                    .iter()
                    .find(|(k, _)| k == "packageId")
                    .map_or(row.id.as_str(), |(_, v)| v);
                crate::icons::draw(
                    f,
                    inner.x + 1,
                    inner.y,
                    package,
                    if selected { FOCUS } else { PANEL },
                );
                let lines = vec![
                    Line::from(row.name.as_str().fg(INK).bold()),
                    Line::from(row.summary.as_str().fg(crate::icons::accent(package))),
                    Line::raw(""),
                    Line::from(format!("● {}", row.state).fg(c)),
                ];
                f.render_widget(
                    Paragraph::new(lines),
                    Rect::new(inner.x + 10, inner.y, inner.width - 10, inner.height),
                )
            } else {
                let lines = vec![
                    Line::from(vec![
                        if selected { "▌ " } else { "  " }.fg(CYAN),
                        row.name.as_str().fg(INK).bold(),
                    ]),
                    Line::from(vec![
                        format!("  {}  ", row.state).fg(c),
                        row.summary.as_str().fg(DIM),
                    ]),
                ];
                f.render_widget(Paragraph::new(lines), inner)
            }
        }
        let inner = pane(
            f,
            inspect,
            format!(" Inspector · {} / {} ", self.cursor + 1, self.visible.len()),
        );
        let Some(row) = self.record() else { return };
        let mut lines = Vec::new();
        for (label, value) in [
            ("Name", row.name.as_str()),
            ("State", row.state.as_str()),
            ("Summary", row.summary.as_str()),
            ("Service", row.service.as_deref().unwrap_or("")),
        ]
        .into_iter()
        .chain(row.fields.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        {
            if value.is_empty() {
                continue;
            }
            lines.push(Line::from(format!(" {label}").fg(DIM)));
            for s in wrap(value, inner.width - 2) {
                lines.push(Line::from(format!(" {s}").fg(INK)))
            }
        }
        self.limit = lines.len().saturating_sub(inner.height as usize);
        self.offset = self.offset.min(self.limit);
        f.render_widget(Paragraph::new(lines).scroll((self.offset as u16, 0)), inner);
    }
}
