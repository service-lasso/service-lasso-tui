//! Rust Lab Stack lists with a separate input model for private metadata and guarded previews.
use super::{App as Shell, *};
use ratatui::{
    prelude::*,
    widgets::{BorderType, Borders},
};
const LINE: Color = Color::Rgb(45, 67, 85);
const GOLD: Color = AMBER;
const FG: Color = INK;
const RED: Color = Color::Rgb(255, 108, 118);
const SEL: Color = FOCUS;
const SCOPES: [&str; 5] = ["All", "Service", "Runtime", "Instance", "Broker"];
#[derive(Default)]
pub(super) struct Form {
    pub(super) editing: bool,
    scope: usize,
    filter: String,
    scroll: usize,
    detail: usize,
    controls: Vec<(Rect, String)>,
    items: Vec<Item>,
    row: usize,
    tab: &'static str,
    demo: bool,
    page_size: usize,
    max_scroll: usize,
}
#[derive(Clone, Default)]
struct Item {
    name: String,
    value: String,
    state: String,
    detail: String,
    action: String,
    verb: Option<LifecycleAction>,
}
impl Form {
    fn items(&self) -> Vec<Item> {
        self.items.clone()
    }
    fn hit(&mut self, r: Rect, action: impl Into<String>) {
        self.controls.push((r, action.into()));
    }
}
fn text(f: &mut Frame, x: u16, y: u16, w: u16, s: &str, c: Color, b: Color) {
    f.buffer_mut()
        .set_stringn(x, y, s, w as usize, Style::default().fg(c).bg(b));
}
#[allow(clippy::too_many_arguments)]
fn button(
    f: &mut Frame,
    a: &mut Form,
    x: u16,
    y: u16,
    s: &str,
    key: &str,
    c: Color,
    b: Color,
) -> u16 {
    let w = Line::raw(s).width() as u16;
    text(f, x, y, w, s, c, b);
    a.hit(Rect::new(x, y, w, 1), key);
    x + w
}
fn panel(f: &mut Frame, r: Rect, title: &str, c: Color) {
    f.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(format!(" {title} ").fg(c))
            .border_style(if c == CYAN { CYAN } else { LINE })
            .bg(PANEL),
        r,
    );
}
fn body_text(f: &mut Frame, r: Rect, s: &str, offset: &mut usize) -> usize {
    let mut lines = Vec::new();
    for line in s.lines() {
        let mut part = String::new();
        for word in line.split_inclusive(' ') {
            if Line::raw(&part).width() + Line::raw(word).width() > r.width as usize
                && !part.is_empty()
            {
                lines.push(std::mem::take(&mut part))
            }
            for ch in word.chars() {
                part.push(ch);
                if part.chars().count() == r.width as usize {
                    lines.push(std::mem::take(&mut part))
                }
            }
        }
        if !part.is_empty() || line.is_empty() {
            lines.push(part)
        }
    }
    let max = lines.len().saturating_sub(r.height as usize);
    *offset = (*offset).min(max);
    f.render_widget(Paragraph::new(lines[*offset..].join("\n")).fg(FG), r);
    max
}
fn explorer(f: &mut Frame, a: &mut Form, r: Rect) {
    let items = a.items();
    a.row = a.row.min(items.len().saturating_sub(1));
    let [l, _, d] = Layout::horizontal([
        Constraint::Percentage(54),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(r);
    panel(f, l, &format!("{} · {}", a.tab, items.len()), CYAN);
    panel(f, d, "Inspector", DIM);
    button(f, a, l.right() - 12, l.y, " / Filter ", "/", CYAN, PANEL);
    let n = l.height as usize - 4;
    let start = (a.row + n / 3 + 1)
        .saturating_sub(n)
        .min(items.len().saturating_sub(n));
    let width = l.width - 4;
    let col = width * 45 / 100;
    let val = width * 28 / 100;
    for (i, it) in items.iter().enumerate().skip(start).take(n) {
        let y = l.y + 1 + (i - start) as u16;
        let bg = if a.row == i { SEL } else { PANEL };
        let x = l.x + 2;
        let line = Rect::new(x - 1, y, width + 2, 1);
        f.buffer_mut().set_style(line, Style::default().bg(bg));
        a.hit(line, format!("row:{i}"));
        if a.row == i {
            text(f, x - 1, y, 1, "›", CYAN, bg)
        }
        text(
            f,
            x,
            y,
            col - 1,
            &it.name,
            if a.row == i { CYAN } else { FG },
            bg,
        );
        text(f, x + col, y, val - 1, &it.value, DIM, bg);
        text(
            f,
            x + col + val,
            y,
            width - col - val,
            &it.state,
            match it.state.as_str() {
                "healthy" | "ready" | "active" | "enabled" | "INFO" | "installed" => GREEN,
                "error" | "failed" | "ERROR" => RED,
                "WARN" | "degraded" | "warning" => GOLD,
                _ => LAV,
            },
            bg,
        );
    }
    if let Some(it) = items.get(a.row) {
        text(f, d.x + 2, d.y + 1, d.width - 4, &it.name, CYAN, PANEL);
        text(
            f,
            d.x + 2,
            d.y + 2,
            d.width - 4,
            &format!("{}  ·  {}", it.value, it.state),
            LAV,
            PANEL,
        );
        a.max_scroll = body_text(
            f,
            Rect::new(d.x + 2, d.y + 4, d.width - 4, d.height - 8),
            &it.detail,
            &mut a.detail,
        );
        let label = if it.action.is_empty() {
            "Read details"
        } else {
            &it.action
        };
        button(
            f,
            a,
            d.x + 2,
            d.bottom() - 2,
            &format!(
                " ↵ {} ",
                label.chars().take(d.width as usize - 9).collect::<String>()
            ),
            "enter",
            BG,
            CYAN,
        );
        text(
            f,
            l.x + 2,
            l.bottom() - 2,
            width,
            &format!("{} / {}   {}", a.row + 1, items.len(), a.filter),
            DIM,
            PANEL,
        );
    } else {
        text(
            f,
            l.x + 2,
            l.y + 2,
            width,
            "No matches · Esc clears filter",
            GOLD,
            PANEL,
        )
    }
}
fn variables(f: &mut Frame, a: &mut Form, r: Rect) {
    let rows = a.items();
    let n = rows.len();
    a.row = a.row.min(n.saturating_sub(1));
    let left = r.width * 60 / 100;
    let x = r.x + left + 1;
    let w = r.width - left - 1;
    panel(
        f,
        Rect::new(r.x, r.y, left, r.height),
        &format!("Variables · {n}"),
        CYAN,
    );
    panel(f, Rect::new(x, r.y, w, r.height), "Resolution", DIM);
    let mut dx = r.x + 1;
    for (i, name) in SCOPES.iter().enumerate() {
        let selected = a.scope == i;
        dx = button(
            f,
            a,
            dx,
            r.y + 1,
            &format!(" {name} "),
            &format!("scope:{i}"),
            if selected { BG } else { DIM },
            if selected { CYAN } else { PANEL },
        );
    }
    let col = if left >= 56 { 19 } else { 15 };
    let at = r.x + 2;
    text(f, at, r.y + 3, col, "Variable", DIM, PANEL);
    text(f, at + col, r.y + 3, col, "Service", DIM, PANEL);
    text(
        f,
        at + 2 * col,
        r.y + 3,
        left - 2 * col - 3,
        if a.demo { "Value" } else { "Resolution" },
        DIM,
        PANEL,
    );
    a.page_size = (r.height - 6) as usize;
    a.scroll = a
        .scroll
        .min(a.row)
        .min(n.saturating_sub(a.page_size))
        .max((a.row + 1).saturating_sub(a.page_size));
    for (i, row) in rows.iter().enumerate().skip(a.scroll).take(a.page_size) {
        let y = r.y + 4 + (i - a.scroll) as u16;
        let hit = Rect::new(at - 1, y, left - 2, 1);
        let bg = if a.row == i { SEL } else { PANEL };
        f.buffer_mut().set_style(hit, Style::default().bg(bg));
        text(
            f,
            at,
            y,
            col,
            &row.name,
            if a.row == i { CYAN } else { FG },
            bg,
        );
        text(f, at + col, y, col - 1, &row.state, FG, bg);
        text(f, at + 2 * col, y, left - 2 * col - 3, &row.value, LAV, bg);
        a.hit(hit, format!("row:{i}"));
    }
    let query = if a.filter.is_empty() {
        "Filter by name, service or source"
    } else {
        &a.filter
    };
    text(
        f,
        at,
        r.bottom() - 2,
        left - 4,
        &format!("/ {query}"),
        CYAN,
        PANEL,
    );
    a.hit(Rect::new(at, r.bottom() - 2, left - 4, 1), "/");
    if let Some(it) = rows.get(a.row) {
        let (scope, source) = it.detail.split_once('\n').unwrap();
        let masked = scope == "Broker";
        for (i, (name, val)) in [
            ("Variable", it.name.as_str()),
            ("Service", &it.state),
            ("Scope", scope),
            ("Source", source),
            (
                if !a.demo {
                    "Resolution · metadata only"
                } else if masked {
                    "Masked reference"
                } else {
                    "Resolved value"
                },
                &it.value,
            ),
        ]
        .iter()
        .enumerate()
        {
            let y = r.y + 1 + i as u16 * 3;
            text(f, x + 2, y, w - 4, name, DIM, PANEL);
            text(
                f,
                x + 2,
                y + 1,
                w - 4,
                val,
                if i == 4 { LAV } else { FG },
                PANEL,
            );
        }
        button(
            f,
            a,
            x + 2,
            r.bottom() - 3,
            &format!(" ↵ Open {} ", it.action),
            "enter",
            BG,
            CYAN,
        );
    } else {
        text(
            f,
            at,
            r.y + 5,
            left - 4,
            "No matches · change scope or filter",
            GOLD,
            PANEL,
        );
    }
}
impl Shell {
    fn variable_items(&self) -> Vec<Item> {
        let mut out = vec![];
        if self.demo {
            for (id, _, port, ..) in crate::fixture::SERVICES {
                for (i, (name, value, source)) in [
                    ("TRACE", "off".into(), "Service settings"),
                    ("PORT", port.to_string(), "Listener allocation"),
                    ("ENVIRONMENT", "local-dev".into(), "Active profile"),
                    ("SERVICE_TOKEN", "••••••••".into(), "Secret reference"),
                ]
                .into_iter()
                .enumerate()
                {
                    if self.form.scope != 0 && self.form.scope != i + 1 {
                        continue;
                    }
                    out.push(Item {
                        name: name.into(),
                        state: id.into(),
                        value,
                        detail: format!("{}\n{source}", SCOPES[i + 1]),
                        action: if i == 3 { "Secrets" } else { "Variables" }.into(),
                        ..Default::default()
                    });
                }
            }
        } else if let Some(data) = &self.details.data
            && data.summary.service_id == self.anchor
        {
            for v in &data.variable_metadata {
                if self.form.scope != 0 && !v.scope.eq_ignore_ascii_case(SCOPES[self.form.scope]) {
                    continue;
                }
                out.push(Item {
                    name: safe(&v.name),
                    state: data.summary.service_id.clone(),
                    value: safe(&v.resolution),
                    detail: format!("{}\nValue remains private", safe(&v.scope)),
                    action: "Variables".into(),
                    ..Default::default()
                });
            }
        }
        out
    }
    fn plans(&self) -> Vec<Item> {
        let mut rows = vec![];
        let eligible = |v: Option<LifecycleAction>, marked: bool| {
            let mut count = 0;
            let ids: Vec<_> = self
                .stack
                .inventory()
                .iter()
                .filter(|s| !marked || self.marked.contains(&s.service_id))
                .inspect(|_| count += 1)
                .filter(|s| match v {
                    Some(LifecycleAction::Start) => s.running == "no",
                    Some(_) => s.running == "yes",
                    None => true,
                })
                .map(|s| s.service_id.clone())
                .collect();
            let summary = if self.demo {
                let mut affected: std::collections::BTreeSet<_> = ids.iter().cloned().collect();
                if matches!(v, Some(LifecycleAction::Stop | LifecycleAction::Restart)) {
                    let edges = crate::fixture::edges();
                    loop {
                        let before = affected.len();
                        for row in self.stack.inventory() {
                            if row.running == "yes"
                                && edges.iter().any(|e| {
                                    e.to_service_id == row.service_id
                                        && affected.contains(&e.from_service_id)
                                })
                            {
                                affected.insert(row.service_id.clone());
                            }
                        }
                        if affected.len() == before {
                            break;
                        }
                    }
                }
                for id in &ids {
                    affected.remove(id);
                }
                format!(
                    "Instance   local-dev\nEligible   {}   ·   Skipped   {}\n\nOther dependents at risk ({})\n{}\n\nTargets\n{}",
                    ids.len(),
                    count - ids.len(),
                    affected.len(),
                    if affected.is_empty() {
                        "None".to_owned()
                    } else {
                        affected.into_iter().collect::<Vec<_>>().join(", ")
                    },
                    ids.join(", ")
                )
            } else {
                format!(
                    "Core inventory · {} candidates\n\n{}\n\n{}",
                    ids.len(),
                    if marked {
                        "Confirm each server preview separately."
                    } else {
                        "Mark individual services on Stack to request previews."
                    },
                    ids.join(", ")
                )
            };
            let name = match v {
                Some(LifecycleAction::Start) => "Start",
                Some(LifecycleAction::Stop) => "Stop",
                Some(LifecycleAction::Restart) => "Restart",
                None => "Reload runtime",
                Some(other) => other.verb(),
            };
            Item {
                name: if v.is_none() {
                    name.into()
                } else {
                    format!("{name} {}", if marked { "selected" } else { "all" })
                },
                value: format!("{} targets", ids.len()),
                state: if self.demo || marked {
                    "preview"
                } else {
                    "inventory"
                }
                .into(),
                detail: summary,
                action: if self.demo || marked {
                    "Review"
                } else {
                    "Select on Stack"
                }
                .into(),
                verb: if marked { v } else { None },
            }
        };
        if !self.marked.is_empty() {
            for action in [
                LifecycleAction::Restart,
                LifecycleAction::Stop,
                LifecycleAction::Start,
            ] {
                rows.push(eligible(Some(action), true));
            }
            rows.push(Item {
                name: "Clear selection".into(),
                value: self.marked.len().to_string(),
                state: "marked".into(),
                detail: "Remove all bulk marks.".into(),
                action: "Clear".into(),
                ..Default::default()
            });
        }
        for action in [
            LifecycleAction::Start,
            LifecycleAction::Stop,
            LifecycleAction::Restart,
        ] {
            rows.push(eligible(Some(action), false));
        }
        if self.demo {
            rows.push(eligible(None, false))
        }
        rows
    }
    pub(super) fn draw_form(&mut self, f: &mut Frame, r: Rect) {
        if !self.loaded {
            return;
        }
        let query = self.form.filter.to_lowercase();
        self.form.items = if self.stack_tab == 4 {
            self.variable_items()
        } else {
            self.plans()
        }
        .into_iter()
        .filter(|it| {
            query.is_empty()
                || [&it.name, &it.state, &it.detail]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
        })
        .collect();
        self.form.demo = self.demo;
        self.form.tab = if self.stack_tab == 4 {
            "Variables"
        } else {
            "Bulk operations"
        };
        self.form.controls.clear();
        self.form.row = self.variable_offset;
        let area = r.inner(Margin::new(1, 0));
        if self.stack_tab == 4 {
            variables(f, &mut self.form, area)
        } else {
            explorer(f, &mut self.form, area)
        }
        self.variable_offset = self.form.row;
        for (rect, key) in &self.form.controls {
            if let Some(i) = key.strip_prefix("row:").and_then(|i| i.parse().ok()) {
                self.variable_hits.push((*rect, i));
            }
        }
        if self.form.editing {
            f.render_widget(
                format!(" / {}▏", self.form.filter).fg(CYAN).bg(PANEL),
                Rect::new(area.x + 1, area.bottom() - 2, area.width / 2, 1),
            )
        }
    }
    pub(super) fn form_key(&mut self, event: &Event, mut k: Option<KeyCode>) -> bool {
        if self.form.editing {
            match k {
                Some(Enter) => self.form.editing = false,
                Some(Esc) => {
                    self.form.editing = false;
                    self.form.filter.clear()
                }
                Some(Backspace) => {
                    self.form.filter.pop();
                }
                Some(Char(c)) if !c.is_control() && self.form.filter.len() < 128 => {
                    self.form.filter.push(c)
                }
                _ => {}
            }
            self.variable_offset = 0;
            return true;
        }
        if let Event::Mouse(m) = event {
            if m.kind == MouseEventKind::Down(MouseButton::Left)
                && let Some((_, action)) = self
                    .form
                    .controls
                    .iter()
                    .find(|(r, _)| r.contains((m.column, m.row).into()))
            {
                if let Some(scope) = action.strip_prefix("scope:").and_then(|i| i.parse().ok()) {
                    self.form.scope = scope;
                    self.variable_offset = 0;
                    return true;
                }
                if let Some(i) = action.strip_prefix("row:").and_then(|i| i.parse().ok()) {
                    self.variable_offset = i;
                    return true;
                }
                k = match action.as_str() {
                    "enter" => Some(Enter),
                    "/" => Some(Char('/')),
                    _ => k,
                };
            } else if m.kind == MouseEventKind::ScrollDown {
                k = Some(Down)
            } else if m.kind == MouseEventKind::ScrollUp {
                k = Some(Up)
            }
        }
        match k {
            Some(Char('/')) => self.form.editing = true,
            Some(Esc) if !self.form.filter.is_empty() => self.form.filter.clear(),
            Some(Left | Right | Char('f')) if self.stack_tab == 4 => {
                self.form.scope = (self.form.scope + if k == Some(Left) { 4 } else { 1 }) % 5;
                self.variable_offset = 0
            }
            Some(Enter) if self.loaded && self.error.is_none() => {
                if let Some(item) = self.form.items.get(self.variable_offset).cloned() {
                    if self.stack_tab == 4 {
                        self.navigate(Detail, true);
                        self.anchor = item.state;
                        if item.action == "Secrets" {
                            self.details.key(Char('S'));
                            self.details.key(Char('e'))
                        } else {
                            self.details.key(Char('C'));
                            self.details.key(Char('a'))
                        }
                    } else if item.action == "Clear" {
                        self.marked.clear();
                        self.variable_offset = 0
                    } else if let Some(v) = item.verb {
                        self.review_marked(v)
                    } else {
                        self.select_stack_tab(0)
                    }
                }
            }
            Some(Char('v')) if self.stack_tab == 3 => {
                self.form.detail = if self.form.detail == 0 {
                    self.form.max_scroll
                } else {
                    0
                };
            }
            Some(Char(']')) => self.form.detail = (self.form.detail + 1).min(self.form.max_scroll),
            Some(Char('[')) => self.form.detail = self.form.detail.saturating_sub(1),
            Some(key) if scroll(key, self.variable_offset).is_some() => {
                self.variable_offset = scroll(key, self.variable_offset)
                    .unwrap()
                    .min(self.form.items.len().saturating_sub(1));
                self.form.detail = 0;
            }
            _ => return false,
        }
        true
    }
    pub(super) fn review_marked(&mut self, action: LifecycleAction) {
        if self.paused || !self.loaded || self.error.is_some() {
            return;
        }
        let ids = self
            .stack
            .inventory()
            .iter()
            .filter(|s| {
                self.marked.contains(&s.service_id)
                    && s.running
                        == if action == LifecycleAction::Start {
                            "no"
                        } else {
                            "yes"
                        }
            })
            .map(|s| s.service_id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        if !ids.is_empty() {
            self.ops.batch(&ids, action, self.demo);
        }
    }
}
