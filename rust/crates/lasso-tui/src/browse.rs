use crate::{panels::*, source::Query};
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    MouseButton, MouseEventKind,
};
use lasso_core::{Collection, Record};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph},
};
#[path = "activity.rs"]
mod activity;
#[path = "browse_cards.rs"]
mod cards;
#[path = "browse_icons.rs"]
mod icons;
#[path = "browse_lab.rs"]
mod lab;
#[path = "live_logs.rs"]
mod live_logs;
#[path = "browse_page.rs"]
mod page;
#[path = "browse_security.rs"]
mod security;
pub use page::BrowsePage;
use page::{field, tabs};
pub fn demo_records(page: BrowsePage) -> Vec<Record> {
    lab::records(page)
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
    detail_tab: usize,
    detail_cursor: usize,
    security_hits: Vec<(Rect, bool, usize)>,
    paused: bool,
    frozen: bool,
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
            detail_tab: 0,
            detail_cursor: 0,
            security_hits: vec![],
            paused: false,
            frozen: false,
        }
    }
    pub fn set_playback(&mut self, paused: bool, frozen: bool) {
        self.paused = paused;
        self.frozen = frozen;
    }
    pub fn idle_operations(&self) -> bool {
        self.page() == BrowsePage::Operations
            && self
                .record()
                .is_some_and(|row| row.state == "idle" && field(row, "labDemo") == Some("yes"))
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
    pub fn selected_record(&self) -> Option<&Record> {
        self.record()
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
                    || r.fields
                        .iter()
                        .filter(|(k, _)| k != "pageHint")
                        .any(|(_, v)| v.to_lowercase().contains(&q))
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
        if self.reading() {
            if self.security_reading() {
                if let Event::Mouse(mouse) = e
                    && mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    && let Some((_, tab, index)) = self
                        .security_hits
                        .iter()
                        .find(|(r, _, _)| r.contains((mouse.column, mouse.row).into()))
                        .copied()
                {
                    if tab {
                        self.detail_tab = index;
                        self.detail_cursor = 0;
                    } else {
                        self.detail_cursor = index;
                    }
                }
                match k {
                    Some(Tab) => {
                        self.detail_tab = (self.detail_tab + 1) % self.security_tabs().len();
                        self.detail_cursor = 0;
                    }
                    Some(BackTab) => {
                        self.detail_tab = (self.detail_tab + self.security_tabs().len() - 1)
                            % self.security_tabs().len();
                        self.detail_cursor = 0;
                    }
                    Some(Down | Char('j')) => {
                        self.detail_cursor = (self.detail_cursor + 1)
                            .min(self.security_rows().len().saturating_sub(1));
                    }
                    Some(Up | Char('k')) => {
                        self.detail_cursor = self.detail_cursor.saturating_sub(1)
                    }
                    Some(Esc | Enter | Char('v')) => self.details = false,
                    _ => {}
                }
                return false;
            }
            match k {
                Some(Esc | Enter | Char('v')) => {
                    self.details = false;
                    self.offset = 0;
                }
                Some(PageDown) => self.offset = (self.offset + 5).min(self.limit),
                Some(PageUp) => self.offset = self.offset.saturating_sub(5),
                Some(Down | Char('j') | Char(']')) => {
                    self.offset = (self.offset + 1).min(self.limit)
                }
                Some(Up | Char('k') | Char('[')) => self.offset = self.offset.saturating_sub(1),
                _ => {
                    if let Event::Mouse(mouse) = e {
                        match mouse.kind {
                            MouseEventKind::Down(MouseButton::Left)
                                if Rect::new(
                                    self.inspector.right().saturating_sub(10),
                                    self.inspector.y,
                                    7,
                                    1,
                                )
                                .contains((mouse.column, mouse.row).into())
                                    || Rect::new(
                                        self.inspector.x + 3,
                                        self.inspector.bottom().saturating_sub(2),
                                        15,
                                        1,
                                    )
                                    .contains((mouse.column, mouse.row).into()) =>
                            {
                                self.details = false;
                                self.offset = 0;
                            }
                            MouseEventKind::ScrollUp => self.offset = self.offset.saturating_sub(3),
                            MouseEventKind::ScrollDown => {
                                self.offset = (self.offset + 3).min(self.limit)
                            }
                            _ => {}
                        }
                    }
                }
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
                Enter => {
                    self.details = true;
                    self.offset = 0;
                }
                Char('v') | Char('e')
                    if k == Char('v')
                        || matches!(
                            self.page(),
                            BrowsePage::Security
                                | BrowsePage::Access
                                | BrowsePage::Broker
                                | BrowsePage::Mcp
                        ) =>
                {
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
    pub fn reading(&self) -> bool {
        self.details
    }
    pub fn draw(&mut self, f: &mut Frame, r: Rect, hits: &mut Hits, loaded: bool) {
        self.hits.clear();
        self.reads.clear();
        self.inspector = Rect::default();
        self.limit = 0;
        self.cols = 1;
        if r.width < 6 || r.height < 4 {
            return;
        }
        let r = Rect::new(r.x + 1, r.y, r.width - 2, r.height);
        self.draw_tabs(f, Rect::new(r.x, r.y, r.width, 1), hits);
        let body = Rect::new(r.x, r.y + 1, r.width, r.height - 1);
        if loaded && lab::draw(self, f, body, hits) {
            if self.section == 5 && !self.rows.iter().any(|r| field(r, "labDemo") == Some("yes")) {
                let hint = match self.page() {
                    BrowsePage::Catalog => "a Install package · Enter details",
                    BrowsePage::Register => {
                        "a Register release · exact commit + manifest SHA256 required"
                    }
                    BrowsePage::Updates => {
                        "c Check · w Download · a Install if Core grants · Enter details"
                    }
                    _ => "Enter details",
                };
                text(
                    f,
                    body.x,
                    body.bottom().saturating_sub(1),
                    body.width,
                    hint,
                    CYAN,
                    BG,
                );
            }
            if self.edit.is_some() {
                self.draw_hint(f, body, hits);
            }
            if self.reading() {
                self.read_dialog(f, body);
            }
            return;
        }
        if self.section == 4 {
            let area = Rect::new(body.x, body.y, body.width, body.height);
            if loaded {
                if self.page() == BrowsePage::LiveLogs {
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
                } else {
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
                }
            }
            // Timeline and logs own the first content row.
            if !loaded {
                self.draw_hint(f, body, hits);
            }
        } else {
            self.draw_page(f, body, hits, loaded);
        }
        if loaded {
            let prompt = if let Some(edit) = &self.edit {
                format!(" / {}▏ ", safe(edit))
            } else if self.filter.is_empty() {
                " / Filter ".into()
            } else {
                format!(" / {} × ", safe(&self.filter))
            };
            let width = (Line::raw(&prompt).width() as u16).min(body.width.saturating_sub(25));
            let filter = Rect::new(body.right().saturating_sub(width + 2), body.y, width, 1);
            text(f, filter.x, filter.y, width, &prompt, CYAN, FOCUS);
            hits.push((filter, Char('/')));
        }
        if self.reading() && loaded {
            self.read_dialog(f, body);
        }
    }
    fn draw_tabs(&self, f: &mut Frame, r: Rect, hits: &mut Hits) {
        use crate::panels::{BG, CYAN, DIM, INK, PANEL};
        let items = tabs(self.section);
        let total: usize = items.iter().map(|(s, _, _)| s.len() + 3).sum();
        let overflow = total > usize::from(r.width);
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
                > usize::from(end.saturating_sub(r.x))
        {
            first += 1;
        }
        let mut x = r.x;
        for (i, (name, key, _)) in items.iter().enumerate().skip(first) {
            let width = name.len() as u16 + 2;
            if x + width > end {
                break;
            }
            let bg = if i == self.tab { FOCUS } else { BG };
            let fg = if i == self.tab { INK } else { DIM };
            let hot = name.to_ascii_lowercase().find(key.to_ascii_lowercase());
            let mut spans = vec![Span::raw(" ")];
            for (j, c) in name.chars().enumerate() {
                spans.push(Span::styled(
                    c.to_string(),
                    if hot == Some(j) {
                        Style::default().fg(CYAN).underlined().bold()
                    } else {
                        Style::default().fg(fg)
                    },
                ));
            }
            spans.push(Span::raw(" "));
            let rect = Rect::new(x, r.y, width, 1);
            f.render_widget(Line::from(spans).fg(fg).bg(bg), rect);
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
    fn draw_hint(&self, f: &mut Frame, r: Rect, hits: &mut Hits) {
        let prompt = if let Some(edit) = &self.edit {
            format!(" / {}▏", safe(edit))
        } else if self.filter.is_empty() {
            " / Filter ".into()
        } else {
            format!(" / {} × ", safe(&self.filter))
        };
        let width = (Line::raw(&prompt).width() as u16).min(r.width.saturating_sub(2));
        let filter = Rect::new(r.right().saturating_sub(width + 1), r.y, width, 1);
        let reported_hint = self.rows.first().and_then(|row| field(row, "pageHint"));
        let mut hint = reported_hint.unwrap_or(self.page().hint()).to_string();
        if reported_hint.is_none()
            && self.page() == BrowsePage::Runtime
            && let Some(profile) = self.rows.iter().find_map(|row| field(row, "profile"))
        {
            hint.push_str(" · ");
            hint.push_str(&safe(profile));
        }
        text(
            f,
            r.x + 1,
            r.y,
            r.width.saturating_sub(width + 4),
            &clipped(&hint, r.width.saturating_sub(width + 4)),
            DIM,
            BG,
        );
        text(f, filter.x, filter.y, filter.width, &prompt, CYAN, FOCUS);
        hits.push((filter, Char('/')));
    }
    fn draw_page(&mut self, f: &mut Frame, r: Rect, hits: &mut Hits, loaded: bool) {
        if !loaded || !matches!(self.section, 5..=7) {
            self.draw_hint(f, r, hits);
        }
        if loaded && self.section == 5 {
            self.draw_catalog(f, r);
            return;
        }
        if loaded && self.section == 6 {
            self.draw_infrastructure(f, r);
            return;
        }
        let left = ((u32::from(r.width) * 59) / 100) as u16;
        if left < 8 || r.width.saturating_sub(left + 1) < 8 || r.height < 4 {
            return;
        }
        let table = Rect::new(r.x, r.y, left, r.height);
        let inspector = Rect::new(table.right() + 1, table.y, r.width - left - 1, table.height);
        self.inspector = inspector;
        go_box(
            f,
            table,
            &clipped(self.title(), left.saturating_sub(15)),
            CYAN,
        );
        let inspector_title = match self.page() {
            BrowsePage::Runtime => "Runtime",
            BrowsePage::Instances => "Profile",
            BrowsePage::Security => "Security",
            BrowsePage::Access => "Identity",
            BrowsePage::Broker => "Lease",
            BrowsePage::Mcp => "Tool",
            BrowsePage::Startup => "Startup",
            _ => "Probe",
        };
        go_box(f, inspector, inspector_title, LINE);
        let count = if loaded { self.visible.len() } else { 0 };
        text(
            f,
            table.right().saturating_sub(11),
            table.y,
            9,
            &format!(
                " {}/{} ",
                if count == 0 { 0 } else { self.cursor + 1 },
                count
            ),
            DIM,
            PANEL,
        );
        if !loaded {
            if self.kind().is_none()
                && !matches!(self.page(), BrowsePage::Runtime | BrowsePage::LiveLogs)
            {
                text(
                    f,
                    table.x + 2,
                    table.y + 2,
                    table.width.saturating_sub(4),
                    "Not reported by Core",
                    AMBER,
                    PANEL,
                );
                let width = inspector.width.saturating_sub(4);
                let lines = go_wrap(self.page().unavailable(), width);
                f.render_widget(
                    Paragraph::new(lines.join("\n")).fg(INK).bg(PANEL),
                    Rect::new(
                        inspector.x + 2,
                        inspector.y + 2,
                        width,
                        inspector.height.saturating_sub(4),
                    ),
                );
            }
            return;
        }
        if count == 0 {
            text(
                f,
                table.x + 2,
                table.y + 2,
                table.width.saturating_sub(4),
                if self.filter.is_empty() {
                    "No records reported"
                } else {
                    "No matches · clear filter"
                },
                AMBER,
                PANEL,
            );
            return;
        }
        let usable = table.width.saturating_sub(6);
        let first = usable * 40 / 100;
        let third = (usable * 29 / 100).min(18);
        let second = usable.saturating_sub(first + third);
        let x = table.x + 3;
        let y = table.y + 1;
        let labels = match self.page() {
            BrowsePage::Runtime => ("Component", "Context", "Runtime state"),
            BrowsePage::Access => ("Principal", "Role", "Access"),
            BrowsePage::Instances => ("Instance", "Address", "Connection"),
            BrowsePage::Security => ("Control", "Scope", "Protection"),
            BrowsePage::Broker => ("Binding", "Lease", "Delivery"),
            BrowsePage::Mcp => ("Capability", "Tool", "Policy"),
            BrowsePage::Startup => ("Setting", "Scope", "Policy"),
            _ => ("Service", "Port", "Readiness"),
        };
        for (xx, label) in [
            (x, labels.0),
            (x + first, labels.1),
            (x + first + second, labels.2),
        ] {
            text(
                f,
                xx,
                y,
                table.right().saturating_sub(xx + 1),
                label,
                DIM,
                PANEL,
            );
        }
        let stride = if self.page() == BrowsePage::Diagnostics {
            1
        } else if table.height >= 25 {
            4
        } else {
            2
        };
        let capacity = usize::from(table.height.saturating_sub(3) / stride).max(1);
        let start = self
            .cursor
            .saturating_sub(capacity - 1)
            .min(count.saturating_sub(capacity));
        for (pos, idx) in self.visible.iter().enumerate().skip(start).take(capacity) {
            let row = &self.rows[*idx];
            let yy = y + 1 + (pos - start) as u16 * stride;
            let selected = pos == self.cursor;
            let bg = if selected { FOCUS } else { PANEL };
            let rect = Rect::new(table.x + 1, yy, table.width - 2, stride);
            f.buffer_mut().set_style(rect, Style::default().bg(bg));
            if selected {
                text(f, rect.x, yy, 1, "›", CYAN, bg);
            }
            text(
                f,
                x,
                yy,
                first.saturating_sub(1),
                &clipped(&row.name, first.saturating_sub(1)),
                if selected { CYAN } else { INK },
                bg,
            );
            text(
                f,
                x + first,
                yy,
                second.saturating_sub(1),
                &clipped(primary(row), second.saturating_sub(1)),
                DIM,
                bg,
            );
            text(
                f,
                x + first + second,
                yy,
                third,
                &clipped(&row.state, third),
                tone(&row.state),
                bg,
            );
            if stride > 1 {
                text(
                    f,
                    x,
                    yy + 1,
                    usable,
                    &clipped(self.detail(row).lines().next().unwrap_or(""), usable),
                    DIM,
                    bg,
                );
            }
            if stride >= 4 {
                text(f, x, yy + 2, usable, "v Read details", CYAN, bg);
                self.reads
                    .push((Rect::new(x, yy + 2, 14.min(usable), 1), pos));
                text(
                    f,
                    x,
                    yy + 3,
                    usable,
                    &"─".repeat(usize::from(usable)),
                    LINE,
                    bg,
                );
            }
            self.hits.push((rect, pos));
        }
        self.draw_inspector(f, inspector);
    }
    fn detail(&self, row: &Record) -> String {
        if let Some(detail) = field(row, "detail") {
            return detail.lines().map(safe).collect::<Vec<_>>().join("\n");
        }
        let mut detail = row.summary.lines().map(safe).collect::<Vec<_>>().join("\n");
        for (key, value) in &row.fields {
            if !matches!(
                key.as_str(),
                "value" | "history" | "historyCaption" | "profile" | "purpose" | "pageHint"
            ) && !value.is_empty()
            {
                detail.push('\n');
                detail.push_str(&format!("{}  {}", safe(key), safe(value)));
            }
        }
        detail
    }
    fn draw_inspector(&mut self, f: &mut Frame, r: Rect) {
        let Some(row) = self.record().cloned() else {
            return;
        };
        if r.width < 5 || r.height < 7 {
            return;
        }
        let x = r.x + 2;
        let y = r.y + 2;
        let width = r.width - 4;
        text(f, x, y, width, &clipped(&row.name, width), CYAN, PANEL);
        text(
            f,
            x,
            y + 1,
            width,
            &clipped(&format!("{}  ·  {}", primary(&row), row.state), width),
            tone(&row.state),
            PANEL,
        );
        text(
            f,
            x,
            y + 2,
            width,
            &"─".repeat(usize::from(width)),
            LINE,
            PANEL,
        );
        let lines = go_wrap(&self.detail(&row), width);
        let capacity = usize::from(r.height.saturating_sub(9));
        self.limit = lines.len().saturating_sub(capacity);
        self.offset = self.offset.min(self.limit);
        f.render_widget(
            Paragraph::new(
                lines
                    .iter()
                    .skip(self.offset)
                    .take(capacity)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .fg(INK)
            .bg(PANEL),
            Rect::new(x, y + 4, width, capacity as u16),
        );
        if self.limit > 0 {
            text(
                f,
                x,
                r.bottom() - 3,
                width,
                &format!("PgUp/Dn  {}/{}", self.offset + capacity, lines.len()),
                DIM,
                PANEL,
            );
        }
        let label = if row.service.is_some() {
            " ↵ Service details "
        } else {
            " ↵ Inspect "
        };
        let width = (Line::raw(label).width() as u16).min(width);
        let hit = Rect::new(x, r.bottom() - 2, width, 1);
        text(f, hit.x, hit.y, hit.width, label, BG, CYAN);
        self.reads.push((hit, self.cursor));
    }
    fn read_dialog(&mut self, f: &mut Frame, _r: Rect) {
        if self.security_reading() {
            self.draw_security(f);
            return;
        }
        let Some(row) = self.record().cloned() else {
            return;
        };
        let screen = f.area();
        if screen.width < 12 || screen.height < 10 {
            return;
        }
        let content = format!("{} · {}\n\n{}", primary(&row), row.state, self.detail(&row));
        let estimate = go_wrap(&content, screen.width.saturating_sub(12).min(68)).len();
        let width = screen.width.saturating_sub(6).min(74);
        let height = (estimate as u16 + 7).clamp(10, screen.height.saturating_sub(3).min(21));
        let rect = Rect::new(
            (screen.width - width) / 2,
            (screen.height - height) / 2,
            width,
            height,
        );
        self.inspector = rect;
        go_box(f, rect, &clipped(&row.name, width.saturating_sub(15)), CYAN);
        text(f, rect.right() - 10, rect.y, 7, " Esc × ", DIM, PANEL);
        let lines = go_wrap(&content, width - 6);
        let capacity = usize::from(height - 6);
        self.limit = lines.len().saturating_sub(capacity);
        self.offset = self.offset.min(self.limit);
        f.render_widget(
            Paragraph::new(
                lines
                    .into_iter()
                    .skip(self.offset)
                    .take(capacity)
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .fg(INK)
            .bg(PANEL),
            Rect::new(rect.x + 3, rect.y + 2, width - 6, capacity as u16),
        );
        if self.limit > 0 {
            text(
                f,
                rect.x + 3,
                rect.bottom() - 4,
                width - 6,
                "↑ ↓ Scroll",
                DIM,
                PANEL,
            );
        }
        text(
            f,
            rect.x + 3,
            rect.bottom() - 2,
            15,
            " Enter · Close ",
            CYAN,
            FOCUS,
        );
    }
}
const LINE: Color = Color::Rgb(45, 67, 85);
const CYAN: Color = Color::Rgb(77, 225, 210);
const BG: Color = Color::Rgb(9, 16, 23);
const PANEL: Color = Color::Rgb(14, 24, 34);
const DIM: Color = Color::Rgb(132, 156, 178);
const INK: Color = Color::Rgb(194, 211, 224);
const LAV: Color = Color::Rgb(184, 156, 255);
const GREEN: Color = Color::Rgb(99, 222, 159);
const AMBER: Color = Color::Rgb(255, 189, 86);
fn text(f: &mut Frame, x: u16, y: u16, width: u16, value: &str, fg: Color, bg: Color) {
    f.buffer_mut().set_stringn(
        x,
        y,
        safe(value),
        usize::from(width),
        Style::default().fg(fg).bg(bg),
    );
}
fn clipped(value: &str, width: u16) -> String {
    let value = safe(value);
    if Line::raw(&value).width() <= usize::from(width) {
        return value;
    }
    if width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in value.chars() {
        let n = Line::raw(c.to_string()).width();
        if used + n > usize::from(width - 1) {
            break;
        }
        out.push(c);
        used += n;
    }
    out.push('…');
    out
}
fn primary(row: &Record) -> &str {
    field(row, "value")
        .or_else(|| field(row, "installedVersion"))
        .or_else(|| field(row, "declaredVersion"))
        .or_else(|| field(row, "baseUrl"))
        .or_else(|| field(row, "provider"))
        .or_else(|| field(row, "actorKind"))
        .or_else(|| field(row, "permissionId"))
        .or_else(|| field(row, "packageId"))
        .unwrap_or(&row.summary)
}
fn go_box(f: &mut Frame, r: Rect, title: &str, color: Color) {
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(color)
            .bg(PANEL),
        r,
    );
    let title = format!(" {title} ");
    text(
        f,
        r.x + 2,
        r.y,
        r.width
            .saturating_sub(3)
            .min(Line::raw(&title).width() as u16),
        &title,
        color,
        PANEL,
    );
}
fn tone(state: &str) -> Color {
    match state.to_ascii_lowercase().as_str() {
        "healthy" | "active" | "ok" | "ready" | "running" | "enabled" | "pass" | "info"
        | "connected" | "installed" | "valid" | "online" | "open" | "allowed" | "available"
        | "verified" | "complete" | "success" | "listening" => GREEN,
        "degraded" | "pending" | "warn" | "warning" | "stale" | "review" | "preview" | "queued"
        | "unread" | "expiring" | "drift" | "update" => AMBER,
        "error" | "failed" | "blocked" | "denied" | "critical" | "removed" | "unhealthy" => {
            Color::Rgb(255, 108, 118)
        }
        "off" | "offline" | "stopped" | "disabled" | "closed" | "read" => DIM,
        _ => LAV,
    }
}
fn go_wrap(value: &str, width: u16) -> Vec<String> {
    let width = usize::from(width.max(1));
    let mut out = vec![];
    for row in value.split('\n') {
        let mut remaining = safe(row);
        while Line::raw(&remaining).width() > width {
            let mut cut = 0;
            let mut used = 0;
            for (i, c) in remaining.char_indices() {
                let n = Line::raw(c.to_string()).width();
                if used + n > width {
                    break;
                }
                cut = i + c.len_utf8();
                used += n;
            }
            if cut == 0 {
                cut = remaining.chars().next().unwrap().len_utf8();
            }
            let prefix = &remaining[..cut];
            if let Some(space) = prefix.rfind(' ')
                && space > prefix.len() / 2
            {
                cut = space;
            }
            out.push(remaining[..cut].into());
            remaining = remaining[cut..].trim_start().into();
        }
        out.push(remaining);
    }
    out
}

#[cfg(test)]
#[path = "browse352_tests.rs"]
mod visual_352;
