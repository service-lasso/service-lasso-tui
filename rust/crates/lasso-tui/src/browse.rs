use crate::{panels::*, source::Query};
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    MouseButton, MouseEventKind,
};
use lasso_core::{Collection, Record};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph, Sparkline},
};
#[path = "activity.rs"]
mod activity;
#[path = "browse_fixture.rs"]
mod examples;
#[path = "live_logs.rs"]
mod live_logs;
#[path = "browse_page.rs"]
mod page;
pub use page::BrowsePage;
use page::{field, tabs};
const SELECTED: Color = Color::Rgb(17, 39, 49);
const LINE: Color = Color::Rgb(44, 64, 80);
const BRIGHT: Color = Color::Rgb(229, 244, 250);
pub fn demo_records(page: BrowsePage) -> Vec<Record> {
    examples::records(page)
}

pub struct Browse {
    pub section: u8,
    scope: Option<String>,
    tab: usize,
    rows: Vec<Record>,
    visible: Vec<usize>,
    cursor: usize,
    cols: usize,
    filter: String,
    pub edit: Option<String>,
    hits: Vec<(Rect, usize)>,
    reads: Vec<(Rect, usize)>,
    offset: usize,
    limit: usize,
    inspector: Rect,
    details: bool,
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
            scope: None,
            tab: 0,
            rows: vec![],
            visible: vec![],
            cursor: 0,
            cols: 1,
            filter: String::new(),
            edit: None,
            hits: vec![],
            reads: vec![],
            offset: 0,
            limit: 0,
            inspector: Rect::default(),
            details: false,
        }
    }
    pub fn page(&self) -> BrowsePage {
        tabs(self.section)[self.tab].2
    }
    pub fn kind(&self) -> Option<Collection> {
        self.page().collection()
    }
    pub fn query(&self, anchor: Option<String>) -> Query {
        if self.page() == BrowsePage::LiveLogs {
            Query::ActivityLogs(anchor)
        } else {
            Query::Browse(self.page())
        }
    }
    pub fn load_logs(&mut self, scope: Option<String>, rows: Vec<Record>) {
        self.load(rows);
        self.scope = scope;
    }
    fn title(&self) -> &'static str {
        tabs(self.section)[self.tab].0
    }
    fn record(&self) -> Option<&Record> {
        self.visible
            .get(self.cursor)
            .and_then(|i| self.rows.get(*i))
    }
    pub fn service(&self) -> Option<&str> {
        self.record()?.service.as_deref()
    }
    pub fn load(&mut self, rows: Vec<Record>) {
        self.scope = None;
        let old = self.record().map(|r| r.id.clone());
        self.rows = rows;
        self.index();
        if let Some(id) = old
            && let Some(i) = self.visible.iter().position(|i| self.rows[*i].id == id)
        {
            self.cursor = i;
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
        self.hits.clear();
        self.reads.clear();
    }
    pub fn filtered(&self) -> bool {
        !self.filter.is_empty()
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
        let next = match k {
            Some(Tab) => Some((self.tab + 1) % items.len()),
            Some(BackTab) => Some((self.tab + items.len() - 1) % items.len()),
            Some(Char(c)) => items.iter().position(|(_, key, _)| *key == c),
            _ => None,
        };
        if let Some(i) = next
            && i != self.tab
        {
            *self = Self::new(self.section);
            self.tab = i;
            return true;
        }
        let previous = self.cursor;
        if let Event::Mouse(m) = e {
            let p = (m.column, m.row).into();
            match m.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some((_, i)) = self.reads.iter().find(|(r, _)| r.contains(p)) {
                        self.cursor = *i;
                        self.details = true;
                    } else if let Some((_, i)) = self.hits.iter().find(|(r, _)| r.contains(p)) {
                        self.cursor = *i;
                    }
                }
                MouseEventKind::ScrollUp if self.inspector.contains(p) => {
                    self.offset = self.offset.saturating_sub(3)
                }
                MouseEventKind::ScrollDown if self.inspector.contains(p) => {
                    self.offset = (self.offset + 3).min(self.limit)
                }
                MouseEventKind::ScrollUp => self.cursor = self.cursor.saturating_sub(self.cols),
                MouseEventKind::ScrollDown => self.cursor = self.cursor.saturating_add(self.cols),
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
                Char('v') => {
                    self.details = !self.details;
                    self.offset = 0
                }
                Char('[') => self.offset = self.offset.saturating_sub(1),
                Char(']') => self.offset = (self.offset + 1).min(self.limit),
                Left => self.cursor = self.cursor.saturating_sub(1),
                Right => self.cursor = self.cursor.saturating_add(1),
                Up | Char('k') => self.cursor = self.cursor.saturating_sub(self.cols),
                Down | Char('j') => self.cursor = self.cursor.saturating_add(self.cols),
                _ => {
                    if let Some(n) = scroll(k, self.cursor) {
                        self.cursor = n;
                    }
                }
            }
        }
        self.cursor = self.cursor.min(self.visible.len().saturating_sub(1));
        if self.cursor != previous {
            self.offset = 0;
        }
        false
    }
    pub fn draw(&mut self, f: &mut Frame, r: Rect, hits: &mut Hits, loaded: bool) {
        self.hits.clear();
        self.reads.clear();
        self.inspector = Rect::default();
        self.limit = 0;
        if r.width < 4 || r.height < 3 {
            return;
        }
        let administration = self.section == 7;
        let [tabbar, bar, area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(u16::from(!administration)),
            Constraint::Min(0),
        ])
        .areas(r);
        self.draw_tabs(f, tabbar, hits);
        if !administration {
            text(
                f,
                bar.x + 1,
                bar.y,
                bar.width.saturating_sub(14),
                &self.summary(area),
                INK,
                BG,
            );
        }
        let bar = if administration {
            Rect::new(area.x, area.y, admin_width(area.width), 1)
        } else {
            bar
        };
        let prompt = if let Some(s) = &self.edit {
            format!("/ {}▏  Enter apply · Esc cancel", safe(s))
        } else if !self.filter.is_empty() {
            format!("/ {}", safe(&self.filter))
        } else {
            " / Filter ".into()
        };
        let title_width = if administration {
            Line::raw(format!(" {} · {} ", self.title(), self.visible.len())).width() as u16 + 3
        } else {
            1
        };
        let width = (Line::raw(&prompt).width() as u16).min(bar.width.saturating_sub(title_width));
        let filter = Rect::new(bar.right().saturating_sub(width + 1), bar.y, width, 1);
        let paint_filter =
            |f: &mut Frame| text(f, filter.x, filter.y, filter.width, &prompt, CYAN, PANEL);
        if !administration {
            paint_filter(f);
        }
        hits.push((filter, Char('/')));
        if !loaded {
            if self.kind().is_none()
                && !matches!(self.page(), BrowsePage::Runtime | BrowsePage::LiveLogs)
            {
                self.unavailable(f, area);
            }
            if administration {
                paint_filter(f);
            }
            return;
        }
        if self.page() == BrowsePage::LiveLogs {
            self.cols = 1;
            let rendered = live_logs::draw(
                f,
                area,
                live_logs::LogView {
                    rows: &self.rows,
                    visible: &self.visible,
                    cursor: self.cursor,
                    offset: self.offset,
                    scope: self.scope.as_deref(),
                },
            );
            self.hits = rendered.hits;
            hits.extend(rendered.actions);
            self.inspector = rendered.inspector;
            self.limit = rendered.limit;
            self.offset = self.offset.min(self.limit);
            return;
        }
        if self.visible.is_empty() {
            self.empty(f, area);
            if administration {
                paint_filter(f);
            }
            return;
        }
        if self.section == 4 {
            self.cols = 1;
            let rendered = activity::draw(
                f,
                area,
                activity::ActivityView {
                    rows: &self.rows,
                    visible: &self.visible,
                    cursor: self.cursor,
                    offset: self.offset,
                    title: self.title(),
                },
            );
            self.hits = rendered.hits;
            hits.extend(rendered.actions);
            self.inspector = rendered.inspector;
            self.limit = rendered.limit;
            self.offset = self.offset.min(self.limit);
        } else if self.page().cards() {
            self.catalog(f, area);
        } else if self.section == 7 {
            self.admin(f, area);
        } else {
            self.infrastructure(f, area);
        }
        if administration {
            paint_filter(f);
        }
    }
    fn summary(&self, area: Rect) -> String {
        if !self.page().cards() {
            return format!(
                "{} · {} / {}",
                self.title(),
                self.visible.len(),
                self.rows.len()
            );
        }
        let mut grid = area;
        if self.details && area.width >= 60 {
            grid.width -= (area.width / 3).clamp(28, 56);
        }
        let layout = Grid::new(grid, self.visible.len(), self.cursor);
        let cells = layout.cells();
        let first = cells.first().map_or(0, |(i, _)| i + 1);
        let last = cells.last().map_or(0, |(i, _)| i + 1);
        let mut value = format!(
            "{} · {first}–{last} of {}",
            self.title(),
            self.visible.len()
        );
        if self.page() == BrowsePage::Catalog {
            let available = self
                .visible
                .iter()
                .filter(|i| self.rows[**i].state == "available")
                .count();
            let installed = self
                .visible
                .iter()
                .filter(|i| self.rows[**i].state == "installed")
                .count();
            value.push_str(&format!(
                "    {available} available · {installed} installed"
            ));
        }
        value
    }
    fn draw_tabs(&self, f: &mut Frame, r: Rect, hits: &mut Hits) {
        let items = tabs(self.section);
        let total: usize = items.iter().map(|(s, _, _)| s.len() + 3).sum();
        let overflow = total > r.width as usize;
        let end = if overflow {
            r.right().saturating_sub(7)
        } else {
            r.right()
        };
        let mut first = 0;
        while first < self.tab
            && items[first..=self.tab]
                .iter()
                .map(|(s, _, _)| s.len() + 3)
                .sum::<usize>()
                > end.saturating_sub(r.x) as usize
        {
            first += 1;
        }
        let mut x = r.x;
        for (i, (name, key, _)) in items.iter().enumerate().skip(first) {
            let width = name.len() as u16 + 2;
            if x + width > end {
                break;
            }
            let bg = if i == self.tab { SELECTED } else { BG };
            let mut spans = vec![Span::raw(" ")];
            let hot = name.to_ascii_lowercase().find(key.to_ascii_lowercase());
            for (j, c) in name.chars().enumerate() {
                let style = if hot == Some(j) {
                    Style::default().fg(CYAN).underlined().bold()
                } else {
                    Style::default().fg(if i == self.tab { INK } else { DIM })
                };
                spans.push(Span::styled(c.to_string(), style));
            }
            spans.push(Span::raw(" "));
            let rect = Rect::new(x, r.y, width, 1);
            f.render_widget(Line::from(spans).bg(bg), rect);
            hits.push((rect, Char(*key)));
            x = rect.right() + 1;
        }
        if overflow {
            for (dx, label, key) in [(0, " ‹ ", BackTab), (3, " › ", Tab)] {
                let rect = Rect::new(end + 1 + dx, r.y, 3, 1);
                text(f, rect.x, rect.y, 3, label, CYAN, PANEL);
                hits.push((rect, key));
            }
        }
    }
    fn unavailable(&self, f: &mut Frame, r: Rect) {
        let inner = pane(f, r, format!(" {} · source unavailable ", self.title()));
        let lines = vec![
            Line::from("Not reported by Core".fg(AMBER).bold()),
            Line::raw(""),
            Line::from(self.page().unavailable().fg(INK)),
            Line::raw(""),
            Line::from("Live data is never replaced with a simulation.".fg(DIM)),
        ];
        f.render_widget(
            Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }),
            inner,
        );
    }
    fn empty(&self, f: &mut Frame, r: Rect) {
        let inner = pane(f, r, format!(" {} · 0 ", self.title()));
        f.render_widget(
            Paragraph::new(if self.filter.is_empty() {
                "No records reported"
            } else {
                "No matches · Esc clears filter"
            })
            .fg(DIM),
            inner,
        );
    }
    fn catalog(&mut self, f: &mut Frame, r: Rect) {
        let (grid, inspect) = if self.details && r.width >= 60 {
            let side = (r.width / 3).clamp(28, 56);
            let [g, i] =
                Layout::horizontal([Constraint::Min(1), Constraint::Length(side)]).areas(r);
            (g, Some(i))
        } else {
            (r, None)
        };
        let layout = Grid::new(grid, self.visible.len(), self.cursor);
        self.cols = layout.cols;
        for (pos, rect) in layout.cells() {
            let row = &self.rows[self.visible[pos]];
            let read = package(f, rect, row, pos == self.cursor);
            self.hits.push((rect, pos));
            self.reads.push((read, pos));
        }
        if let Some(rect) = inspect {
            self.inspect(f, rect);
        }
    }
    fn infrastructure(&mut self, f: &mut Frame, r: Rect) {
        let left = (r.width * 63 / 100).max(49).min(r.width.saturating_sub(29));
        if left < 12 || r.height < 4 {
            return;
        }
        let list = Rect::new(r.x, r.y, left, r.height);
        let inspect = Rect::new(list.right() + 1, r.y, r.width - left - 1, r.height);
        self.cols = 1;
        let height = (r.height.saturating_sub(1) / self.visible.len().max(1) as u16).clamp(
            4,
            if self.page() == BrowsePage::Network {
                6
            } else {
                5
            },
        );
        let cap = (r.height / height).max(1) as usize;
        let first = page_start(self.cursor, self.visible.len(), cap);
        let gap = u16::from((height + 1) as usize * self.visible.len() <= r.height as usize);
        for (pos, idx) in self.visible.iter().enumerate().skip(first).take(cap) {
            let y = r.y + (pos - first) as u16 * (height + gap);
            if y + height > r.bottom() {
                break;
            }
            let rect = Rect::new(list.x, y, list.width, height);
            horizontal(f, rect, &self.rows[*idx], pos == self.cursor, self.page());
            self.hits.push((rect, pos));
        }
        self.inspect(f, inspect);
    }
    fn admin(&mut self, f: &mut Frame, r: Rect) {
        let left = admin_width(r.width);
        if left < 12 || r.height < 5 {
            return;
        }
        let list = Rect::new(r.x, r.y, left, r.height);
        let inspect = Rect::new(list.right() + 1, r.y, r.width - left - 1, r.height);
        let inner = pane(
            f,
            list,
            format!(" {} · {} ", self.title(), self.visible.len()),
        );
        self.cols = 1;
        let cols = self.page().columns();
        let one = (inner.width * 40 / 100).clamp(12, 32).min(inner.width);
        let third = if inner.width >= 51 { 15 } else { 10 }.min(inner.width.saturating_sub(one));
        let two = inner.width.saturating_sub(one + third);
        let state_heading = if Line::raw(cols.2).width() > usize::from(third.saturating_sub(1)) {
            "State"
        } else {
            cols.2
        };
        for (x, w, s) in [
            (inner.x, one, cols.0),
            (inner.x + one, two, cols.1),
            (inner.x + one + two, third, state_heading),
        ] {
            text(f, x, inner.y, w.saturating_sub(1), s, DIM, PANEL);
        }
        let stride = if self.page() == BrowsePage::Diagnostics {
            1
        } else if inner.height >= 23 {
            4
        } else {
            3
        };
        let cap = (inner.height.saturating_sub(2) / stride).max(1) as usize;
        let first = page_start(self.cursor, self.visible.len(), cap);
        for (pos, idx) in self.visible.iter().enumerate().skip(first).take(cap) {
            let row = &self.rows[*idx];
            let y = inner.y + 1 + (pos - first) as u16 * stride;
            if y + stride > inner.bottom() {
                break;
            }
            let rect = Rect::new(inner.x, y, inner.width, stride);
            let selected = pos == self.cursor;
            let bg = if selected { SELECTED } else { PANEL };
            f.buffer_mut().set_style(rect, Style::default().bg(bg));
            let value = primary(row);
            text(
                f,
                inner.x,
                y,
                one.saturating_sub(1),
                &safe(&row.name),
                if selected { CYAN } else { INK },
                bg,
            );
            text(f, inner.x + one, y, two.saturating_sub(1), value, LAV, bg);
            text(
                f,
                inner.x + one + two,
                y,
                third,
                &format!("{} {}", badge(&row.state).0, safe(&row.state)),
                badge(&row.state).1,
                bg,
            );
            if stride > 1 {
                text(f, inner.x, y + 1, inner.width, &safe(&row.summary), DIM, bg);
            }
            if stride >= 4 {
                text(
                    f,
                    inner.x,
                    y + 2,
                    inner.width,
                    "v Read details",
                    if selected { CYAN } else { DIM },
                    bg,
                );
                text(
                    f,
                    inner.x,
                    y + 3,
                    inner.width,
                    &"─".repeat(inner.width as usize),
                    LINE,
                    bg,
                );
            }
            if selected {
                for rail in 0..stride {
                    text(f, inner.x.saturating_sub(1), y + rail, 1, "▌", CYAN, bg);
                }
            }
            self.hits.push((rect, pos));
        }
        self.inspect(f, inspect);
    }
    fn inspect(&mut self, f: &mut Frame, r: Rect) {
        self.inspector = r;
        let inner = pane(
            f,
            r,
            if self.page() == BrowsePage::Access {
                " Identity ".into()
            } else {
                " Inspector ".into()
            },
        );
        let Some(row) = self.record().cloned() else {
            return;
        };
        if inner.height < 4 {
            return;
        }
        text(
            f,
            inner.x + 1,
            inner.y,
            inner.width.saturating_sub(2),
            &safe(&row.name),
            BRIGHT,
            PANEL,
        );
        text(
            f,
            inner.x + 1,
            inner.y + 1,
            inner.width.saturating_sub(2),
            primary(&row),
            LAV,
            PANEL,
        );
        text(
            f,
            inner.x + 1,
            inner.y + 2,
            inner.width.saturating_sub(2),
            &format!("{} {}", badge(&row.state).0, safe(&row.state)),
            badge(&row.state).1,
            PANEL,
        );
        let body = Rect::new(
            inner.x + 1,
            inner.y + 4,
            inner.width.saturating_sub(2),
            inner.height.saturating_sub(5),
        );
        let mut lines = vec![];
        for (label, value) in [
            ("Summary", row.summary.as_str()),
            ("Service", row.service.as_deref().unwrap_or("")),
        ]
        .into_iter()
        .chain(
            row.fields
                .iter()
                .filter(|(k, _)| k != "history")
                .map(|(k, v)| (k.as_str(), v.as_str())),
        ) {
            if value.is_empty() {
                continue;
            }
            lines.push(Line::from(safe(label).fg(DIM)));
            for part in wrap(value, body.width.max(1)) {
                lines.push(Line::from(part.fg(INK)));
            }
            lines.push(Line::raw(""));
        }
        self.limit = lines.len().saturating_sub(body.height as usize);
        self.offset = self.offset.min(self.limit);
        f.render_widget(
            Paragraph::new(lines).scroll((self.offset.min(u16::MAX as usize) as u16, 0)),
            body,
        );
        if inner.height > 0 {
            text(
                f,
                inner.x + 1,
                inner.bottom() - 1,
                inner.width.saturating_sub(2),
                if row.service.is_some() {
                    "d Service · [ ] Read"
                } else {
                    "[ ] Read details"
                },
                CYAN,
                PANEL,
            );
        }
    }
}
fn admin_width(width: u16) -> u16 {
    ((u32::from(width) * 59 / 100) as u16)
        .max(43)
        .min(width.saturating_sub(29))
}
fn text(f: &mut Frame, x: u16, y: u16, w: u16, s: &str, fg: Color, bg: Color) {
    f.buffer_mut()
        .set_stringn(x, y, safe(s), w as usize, Style::default().fg(fg).bg(bg));
}
fn primary(row: &Record) -> &str {
    field(row, "value")
        .or_else(|| field(row, "actorKind"))
        .or_else(|| field(row, "permissionId"))
        .or_else(|| field(row, "packageId"))
        .unwrap_or(&row.summary)
}
fn badge(state: &str) -> (&'static str, Color) {
    match state {
        "available" => ("+", CYAN),
        "installed" | "healthy" | "running" | "allocated" | "on" | "valid" | "current" => {
            ("●", GREEN)
        }
        "stopped" | "off" | "unallocated" => ("○", DIM),
        "failure" | "denied" | "offline" => ("×", AMBER),
        "degraded" | "expiring" => ("▲", AMBER),
        _ => ("◆", LAV),
    }
}
fn package(f: &mut Frame, r: Rect, row: &Record, selected: bool) -> Rect {
    let bg = if selected { SELECTED } else { PANEL };
    let b = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if selected { CYAN } else { LINE })
        .bg(bg);
    f.render_widget(b, r);
    if r.height < 6 || r.width < 20 {
        return r;
    }
    let id = field(row, "packageId").unwrap_or(&row.id);
    crate::icons::draw(f, r.x + 2, r.y + 1 + (r.height - 6) / 2, id, bg);
    let x = r.x + 12;
    let w = r.width.saturating_sub(14);
    text(f, x, r.y + 1, w, &row.name, BRIGHT, bg);
    f.buffer_mut()
        .set_style(Rect::new(x, r.y + 1, w, 1), Style::default().bold());
    text(
        f,
        x,
        r.y + 2,
        w,
        field(row, "purpose").unwrap_or(&row.summary),
        INK,
        bg,
    );
    let version = field(row, "installedVersion")
        .or_else(|| field(row, "declaredVersion"))
        .or_else(|| field(row, "version"));
    let version = version
        .map(|v| {
            if v.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                format!("v{v}")
            } else {
                v.into()
            }
        })
        .unwrap_or_else(|| "Version not reported".into());
    text(f, x, r.y + 3, w, &version, crate::icons::accent(id), bg);
    if r.height >= 7 {
        text(
            f,
            x,
            r.y + 4,
            w,
            &format!("{} {}", badge(&row.state).0, row.state),
            badge(&row.state).1,
            bg,
        );
    }
    let label = " v Details › ";
    let rw = (Line::raw(label).width() as u16).min(r.width.saturating_sub(3));
    let read = Rect::new(r.right() - rw - 2, r.bottom() - 2, rw, 1);
    text(
        f,
        read.x,
        read.y,
        read.width,
        label,
        if selected { BG } else { CYAN },
        if selected { CYAN } else { bg },
    );
    if r.height >= 8 {
        if let Some(port) = field(row, "port").filter(|s| !s.is_empty()) {
            text(
                f,
                r.x + 2,
                r.bottom() - 2,
                r.width.saturating_sub(rw + 5),
                &format!(":{port}"),
                DIM,
                bg,
            );
        } else if let Some(source) = field(row, "source") {
            text(
                f,
                r.x + 2,
                r.bottom() - 2,
                r.width.saturating_sub(rw + 5),
                source,
                DIM,
                bg,
            );
        }
    }
    read
}
fn horizontal(f: &mut Frame, r: Rect, row: &Record, selected: bool, page: BrowsePage) {
    let bg = if selected { SELECTED } else { PANEL };
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(if selected { CYAN } else { LINE })
            .bg(bg),
        r,
    );
    if r.height < 3 {
        return;
    }
    let x = r.x + 2;
    let width = r.width.saturating_sub(4);
    let state = format!("{} {}", badge(&row.state).0, safe(&row.state));
    let sw = (Line::raw(&state).width() as u16).min(width);
    let namew = (width * 40 / 100).max(14).min(width.saturating_sub(sw + 2));
    text(
        f,
        x,
        r.y + 1,
        namew,
        &row.name,
        if selected { CYAN } else { BRIGHT },
        bg,
    );
    let valuex = x + namew + 1;
    let valuew = r.right().saturating_sub(2 + sw + valuex);
    text(f, valuex, r.y + 1, valuew, primary(row), LAV, bg);
    text(
        f,
        r.right() - 2 - sw,
        r.y + 1,
        sw,
        &state,
        badge(&row.state).1,
        bg,
    );
    text(
        f,
        x,
        r.y + 2,
        width,
        &row.summary,
        if selected { INK } else { DIM },
        bg,
    );
    if r.height >= 5 {
        if let Some(history) = field(row, "history") {
            let data: Vec<u64> = history
                .split(',')
                .filter_map(|v| v.parse().ok())
                .take(120)
                .collect();
            if !data.is_empty() {
                let chart = Rect::new(x + 19, r.y + 3, width.saturating_sub(19), 1);
                text(f, x, r.y + 3, 18, "Observed samples", DIM, bg);
                f.render_widget(
                    Sparkline::default()
                        .data(&data)
                        .style(Style::default().fg(CYAN).bg(bg)),
                    chart,
                );
            }
        } else if let (Some(used), Some(total)) = (
            field(row, "used").and_then(|v| v.parse::<f64>().ok()),
            field(row, "total").and_then(|v| v.parse::<f64>().ok()),
        ) {
            if used.is_finite() && total.is_finite() && total > 0. && used >= 0. {
                let n = ((used / total).clamp(0., 1.) * width as f64) as usize;
                text(
                    f,
                    x,
                    r.y + 3,
                    width,
                    &"╱".repeat(n),
                    if used < total { AMBER } else { GREEN },
                    bg,
                );
            }
        } else if matches!(page, BrowsePage::Telemetry | BrowsePage::Network) {
            text(
                f,
                x,
                r.y + 3,
                width,
                "Resource measurements not reported",
                DIM,
                bg,
            );
        }
    }
}
fn page_start(cursor: usize, count: usize, capacity: usize) -> usize {
    let capacity = capacity.max(1);
    (cursor / capacity * capacity).min(count.saturating_sub(capacity))
}
struct Grid {
    area: Rect,
    cols: usize,
    rows: usize,
    height: u16,
    first: usize,
    count: usize,
}
impl Grid {
    fn new(area: Rect, count: usize, cursor: usize) -> Self {
        let cols = ((area.width as usize + 1) / 38).clamp(1, 6);
        let rows = ((area.height as usize + 1) / if area.height >= 26 { 9 } else { 7 }).max(1);
        let height = ((area.height as usize + 1) / rows).saturating_sub(1).min(8) as u16;
        let max = count.div_ceil(cols).saturating_sub(rows);
        let first = (cursor / cols).saturating_sub(rows - 1).min(max) * cols;
        Self {
            area,
            cols,
            rows,
            height,
            first,
            count,
        }
    }
    fn cells(&self) -> Vec<(usize, Rect)> {
        let mut out = vec![];
        if self.height < 2 {
            return out;
        }
        for pos in self.first..self.count.min(self.first + self.cols * self.rows) {
            let i = pos - self.first;
            let col = i % self.cols;
            let row = i / self.cols;
            let left = col as u32 * (self.area.width as u32 + 1) / self.cols as u32;
            let right = (col + 1) as u32 * (self.area.width as u32 + 1) / self.cols as u32 - 1;
            let y = self.area.y + row as u16 * (self.height + 1);
            if y + self.height > self.area.bottom() {
                break;
            }
            out.push((
                pos,
                Rect::new(
                    self.area.x + left as u16,
                    y,
                    (right - left) as u16,
                    self.height,
                ),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyEvent, KeyModifiers};
    use ratatui::{Terminal, backend::TestBackend};
    fn key(view: &mut Browse, key: KeyCode) -> bool {
        view.input(
            Some(key),
            Event::Key(KeyEvent::new(key, KeyModifiers::NONE)),
        )
    }
    fn render(view: &mut Browse, width: u16, height: u16, loaded: bool) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|f| view.draw(f, f.area(), &mut vec![], loaded))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }
    #[test]
    fn every_administration_heading_fits_compact_state_column() {
        for (_, hotkey, page) in tabs(7) {
            let mut view = Browse::new(7);
            key(&mut view, Char(*hotkey));
            view.load(demo_records(*page));
            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
            terminal
                .draw(|f| view.draw(f, f.area(), &mut vec![], true))
                .unwrap();
            let heading = terminal.backend().buffer().content[160..240]
                .iter()
                .map(|c| c.symbol())
                .collect::<String>();
            let (first, second, third) = page.columns();
            assert!(
                heading.contains(first) && heading.contains(second),
                "{page:?}: {heading}"
            );
            let expected = if matches!(
                page,
                BrowsePage::Runtime | BrowsePage::Instances | BrowsePage::Security
            ) {
                "State"
            } else {
                third
            };
            assert!(heading.contains(expected), "{page:?}: {heading}");
            for partial in ["Runtime s", "Connectio", "Protectio"] {
                assert!(!heading.contains(partial), "{page:?}: {heading}");
            }
        }
    }
    #[test]
    fn administration_count_and_filter_share_pane_border_without_extra_summary_row() {
        let mut view = Browse::new(7);
        view.load(demo_records(view.page()));
        let mut terminal = Terminal::new(TestBackend::new(128, 39)).unwrap();
        let mut hits = vec![];
        terminal
            .draw(|f| view.draw(f, f.area(), &mut hits, true))
            .unwrap();
        let rows = terminal
            .backend()
            .buffer()
            .content
            .chunks(128)
            .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<_>>();
        assert!(rows[1].contains("Runtime · 3") && rows[1].contains("/ Filter"));
        assert!(rows[2].contains("Component") && rows[2].contains("Runtime state"));
        assert!(!rows.join("\n").contains("Runtime · 3 / 3"));
        let filter = hits.iter().find(|(_, key)| *key == Char('/')).unwrap().0;
        assert_eq!(filter.y, 1);
        assert!(filter.right() <= admin_width(128));
        key(&mut view, Char('/'));
        assert!(view.edit.is_some());
    }
    #[test]
    fn activity_default_keeps_scoped_empty_logs_distinct_from_missing_service() {
        let mut view = Browse::new(4);
        assert_eq!(view.page(), BrowsePage::LiveLogs);
        view.load_logs(Some("selected-service".into()), vec![]);
        let screen = render(&mut view, 128, 36, true);
        assert!(
            screen.contains("Service: selected-service") && !screen.contains("No running service")
        );
        view.load_logs(None, vec![]);
        assert!(render(&mut view, 128, 36, true).contains("No running service"));
        assert!(key(&mut view, Char('I')));
        assert_eq!(view.kind(), Some(Collection::Inbox));
        assert!(view.scope.is_none());
    }
    #[test]
    fn every_lab_browse_tab_resizes_and_keeps_selected_record_visible() {
        for section in 5..=7 {
            let mut view = Browse::new(section);
            for (_, hotkey, page) in tabs(section) {
                key(&mut view, Char(*hotkey));
                assert_eq!(view.page(), *page);
                view.load(demo_records(*page));
                for (width, height) in [(4, 3), (28, 10), (80, 24), (120, 36), (158, 46), (240, 64)]
                {
                    let screen = render(&mut view, width, height, true);
                    assert!(!screen.contains("\x1b"));
                    key(&mut view, End);
                    render(&mut view, width, height, true);
                    assert!(view.cursor < view.visible.len().max(1));
                    for (rect, index) in &view.hits {
                        assert!(rect.right() <= width && rect.bottom() <= height);
                        assert!(*index < view.visible.len());
                    }
                    key(&mut view, Home);
                }
            }
        }
    }
    #[test]
    fn catalog_range_counts_only_the_visible_page_and_reported_states() {
        let mut view = Browse::new(5);
        view.load(demo_records(view.page()));
        let screen = render(&mut view, 128, 35, true);
        assert!(screen.contains("1–9 of 15") && screen.contains("3 available · 12 installed"));
        key(&mut view, End);
        let screen = render(&mut view, 128, 35, true);
        assert!(screen.contains("7–15 of 15"));
    }
    #[test]
    fn unavailable_sources_are_explicit_and_do_not_show_demo_records() {
        let mut view = Browse::new(6);
        key(&mut view, Char('S'));
        assert!(view.kind().is_none());
        let screen = render(&mut view, 80, 24, false);
        assert!(screen.contains("Not reported by Core"));
        assert!(view.rows.is_empty() && view.hits.is_empty());
    }
    #[test]
    fn filter_owns_hotkeys_and_refresh_preserves_record_identity() {
        let mut view = Browse::new(5);
        view.load(demo_records(view.page()));
        key(&mut view, Right);
        let id = view.record().unwrap().id.clone();
        let mut rows = demo_records(view.page());
        rows.reverse();
        view.load(rows);
        assert_eq!(view.record().unwrap().id, id);
        key(&mut view, Char('/'));
        assert!(!key(&mut view, Char('S')));
        assert_eq!(view.page(), BrowsePage::Catalog);
        key(&mut view, Enter);
        assert_eq!(view.filter, "S");
        key(&mut view, Esc);
        assert!(!view.filtered());
    }
}
