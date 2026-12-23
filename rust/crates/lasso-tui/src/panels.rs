use crate::logs::{Logs, STREAMS};
use crossterm::event::KeyCode::{self, *};
use lasso_core::{Availability, Detail};
use ratatui::layout::Constraint::{Length, Min};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph},
};

pub const BG: Color = Color::Rgb(9, 15, 23);
pub const PANEL: Color = Color::Rgb(14, 23, 34);
pub const FOCUS: Color = Color::Rgb(21, 56, 63);
pub const INK: Color = Color::Rgb(223, 235, 245);
pub const DIM: Color = Color::Rgb(145, 167, 189);
pub const CYAN: Color = Color::Rgb(85, 228, 214);
pub const AMBER: Color = Color::Rgb(255, 197, 107);
pub const GREEN: Color = Color::Rgb(108, 222, 163);
pub const LAV: Color = Color::Rgb(179, 161, 255);
pub type Hits = Vec<(Rect, KeyCode)>;
pub fn scroll(k: KeyCode, i: usize) -> Option<usize> {
    Some(match k {
        Up | Char('k') => i.saturating_sub(1),
        Down | Char('j') => i.saturating_add(1),
        PageUp => i.saturating_sub(10),
        PageDown => i.saturating_add(10),
        Home => 0,
        End => usize::MAX,
        _ => return None,
    })
}
pub fn safe(s: &str) -> String {
    s.replace(
        |c: char| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'),
        " ",
    )
}
pub fn buttons(
    f: &mut Frame,
    hits: &mut Hits,
    r: Rect,
    items: &[(&str, KeyCode)],
    active: Option<usize>,
) {
    let mut x = r.x;
    for (i, &(label, key)) in items.iter().enumerate() {
        let w = Line::from(label).width() as u16;
        if x + w > r.right() {
            break;
        }
        let rect = Rect::new(x, r.y, w, 1);
        f.render_widget(
            if active == Some(i) {
                label.bg(CYAN).fg(BG).bold()
            } else {
                label.fg(CYAN).bg(PANEL)
            },
            rect,
        );
        hits.push((rect, key));
        x += w;
    }
}
pub fn pane(f: &mut Frame, r: Rect, title: String) -> Rect {
    let b = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(DIM)
        .bg(PANEL)
        .title(title.fg(CYAN));
    let inner = b.inner(r);
    f.render_widget(b, r);
    inner
}
pub fn wrap(s: &str, width: u16) -> Vec<String> {
    let mut lines = vec![];
    let mut line = String::new();
    let mut n = 0;
    for c in safe(s).chars() {
        let w = Span::raw(c.encode_utf8(&mut [0; 4]) as &str).width();
        if n + w > width as usize {
            lines.push(std::mem::take(&mut line));
            n = 0
        }
        line.push(c);
        n += w
    }
    lines.push(line);
    lines
}
fn availability(a: &Availability) -> &str {
    a.reason_code.as_deref().unwrap_or("available")
}
#[derive(Default)]
pub struct Details {
    pub data: Option<Box<Detail>>,
    tab: usize,
    offset: usize,
}
const TABS: [(&str, KeyCode); 6] = [
    (" Overview ", Char('v')),
    (" Dependencies ", Char('b')),
    (" Endpoints ", Char('e')),
    (" Variables ", Char('a')),
    (" Setup ", Char('s')),
    (" Actions ", Char('c')),
];
impl Details {
    pub fn key(&mut self, k: KeyCode) {
        if let Some(v) = scroll(k, self.offset) {
            self.offset = v;
            return;
        }
        self.tab = match k {
            Left | BackTab => (self.tab + 5) % 6,
            Right | Tab => (self.tab + 1) % 6,
            _ => TABS
                .iter()
                .position(|(_, key)| *key == k)
                .unwrap_or(self.tab),
        };
        self.offset = 0;
    }
    pub fn draw(&mut self, f: &mut Frame, r: Rect, hits: &mut Hits) {
        let Some(d) = &self.data else { return };
        let s = &d.summary;
        let [header, tabs, body] = Layout::vertical([Length(3), Length(1), Min(1)]).areas(r);
        let top = pane(
            f,
            header,
            format!(" {} · {} ", s.service_id, safe(&s.display_name)),
        );
        f.render_widget(
            Line::from(vec![
                " Health  ".fg(DIM),
                s.health_status
                    .as_str()
                    .fg(if s.health_status == "healthy" {
                        GREEN
                    } else {
                        AMBER
                    }),
                "    Running  ".fg(DIM),
                s.running.as_str().fg(INK),
                "    Installed  ".fg(DIM),
                s.installed.as_str().fg(INK),
                "    Configured  ".fg(DIM),
                s.configured.as_str().fg(INK),
            ]),
            top,
        );
        buttons(f, hits, tabs, &TABS, Some(self.tab));
        let mut fields = Vec::new();
        let count = |v: Option<u32>| v.map_or_else(|| "unknown".into(), |x| x.to_string());
        match self.tab {
            0 => fields.extend([
                ("Description".into(), s.description.clone()),
                (
                    "Provider".into(),
                    format!(
                        "{} · {}",
                        d.provider.role,
                        availability(&d.provider.availability)
                    ),
                ),
                ("Update".into(), s.update_status.clone()),
                (
                    "Activity".into(),
                    format!(
                        "{} unread · {} pending",
                        count(s.inbox_unread),
                        count(s.queue_pending)
                    ),
                ),
                ("Capabilities".into(), s.capability_ids.join(" · ")),
                ("Definition".into(), s.definition_revision.clone()),
                ("Generation".into(), s.generation.clone()),
                ("Model epoch".into(), s.model_epoch.clone()),
            ]),
            1 => {
                for e in &d.dependencies {
                    fields.push((
                        e.from_service_id.clone(),
                        format!("→ {} · {} · {}", e.to_service_id, e.kind, e.state),
                    ))
                }
            }
            2 => {
                for e in &d.endpoints {
                    fields.push((
                        e.label.clone(),
                        format!(
                            "{} · port {} · {}",
                            e.protocol,
                            e.port.map_or_else(|| "unknown".into(), |x| x.to_string()),
                            availability(&e.availability)
                        ),
                    ))
                }
            }
            3 => {
                for v in &d.variable_metadata {
                    fields.push((v.name.clone(), format!("{} · {}", v.scope, v.resolution)))
                }
            }
            4 => {
                for v in &d.setup_metadata {
                    fields.push((
                        v.step_id.clone(),
                        format!(
                            "{} · rerun {} · {} · {}",
                            v.status.as_deref().unwrap_or("unknown"),
                            v.rerun,
                            availability(&v.availability),
                            v.description
                        ),
                    ))
                }
            }
            _ => {
                for v in &d.action_metadata {
                    fields.push((
                        v.action_id.clone(),
                        format!(
                            "{} · {} · {}",
                            v.required_profile,
                            availability(&v.availability),
                            v.description
                        ),
                    ))
                }
            }
        }
        let inner = pane(f, body, format!("{}· {} ", TABS[self.tab].0, fields.len()));
        let mut lines = Vec::new();
        if fields.is_empty() {
            lines.push(" No entries reported".fg(DIM).into())
        }
        for (key, value) in fields {
            let names = wrap(&key, 22);
            let values = wrap(
                if value.is_empty() { "—" } else { &value },
                inner.width - 26,
            );
            for i in 0..names.len().max(values.len()) {
                let name = names.get(i).cloned().unwrap_or_default();
                let pad = " ".repeat(24 - Line::raw(&name).width());
                lines.push(Line::from(vec![
                    " ".into(),
                    name.fg(LAV),
                    pad.into(),
                    values.get(i).cloned().unwrap_or_default().fg(INK),
                ]))
            }
        }
        self.offset = self
            .offset
            .min(lines.len().saturating_sub(inner.height as usize));
        f.render_widget(
            Paragraph::new(lines.into_iter().skip(self.offset).collect::<Vec<_>>()),
            inner,
        )
    }
}
impl Logs {
    pub fn draw(&mut self, f: &mut Frame, r: Rect, hits: &mut Hits) -> Rect {
        let [tools, filter, body, inspect] =
            Layout::vertical([Length(1), Length(1), Min(5), Length(7)]).areas(r);
        buttons(
            f,
            hits,
            tools,
            &[
                (" Combined ", Char('a')),
                (" stdout ", Char('o')),
                (" stderr ", Char('e')),
                (" / Search ", Char('/')),
                (" n Older ", Char('n')),
                (" p Newer ", Char('p')),
                (" t Latest ", Char('t')),
            ],
            Some(self.stream),
        );
        let prompt = if let Some(edit) = &self.edit {
            let mut value = safe(edit);
            while Line::raw(&value).width() + 31 > filter.width as usize && !value.is_empty() {
                value.remove(0);
            }
            format!(" Enter apply · Esc cancel  / {value}▏")
        } else {
            format!(
                " {}  ·  {}  ·  / {}",
                if self.historical { "History" } else { "Latest" },
                STREAMS[self.stream],
                safe(&self.search)
            )
        };
        f.render_widget(prompt.fg(LAV), filter);
        let height = body.height as usize - 2;
        self.first = self
            .first
            .min(self.row)
            .min(
                self.page()
                    .map_or(0, |p| p.rows.len().saturating_sub(height)),
            )
            .max(self.row.saturating_sub(height - 1));
        let Some(page) = self.page() else {
            return Rect::default();
        };
        let title = format!(
            " Page {} · {} records{}{} ",
            self.index + 1,
            page.rows.len(),
            if page.truncated { " · TRUNCATED" } else { "" },
            if self.capped() {
                " · history limit"
            } else if self.older() {
                " · older available"
            } else {
                " · oldest"
            }
        );
        let inner = pane(f, body, title);
        let start = self.first;
        if page.rows.is_empty() {
            f.render_widget(" No matching records".fg(DIM), inner)
        }
        for (i, row) in page
            .rows
            .iter()
            .enumerate()
            .skip(start)
            .take(inner.height as usize)
        {
            let rect = Rect::new(inner.x, inner.y + (i - start) as u16, inner.width, 1);
            let selected = i == self.row;
            let line = Line::from(vec![
                if selected { "▌" } else { " " }.fg(CYAN),
                format!("{}  ", row.time).fg(DIM),
                format!("{}  ", row.stream).fg(if row.stream == "stderr" { AMBER } else { GREEN }),
                if row.truncated { "… " } else { "" }.fg(AMBER),
                safe(&row.text).fg(INK),
            ])
            .bg(if selected { FOCUS } else { PANEL });
            f.render_widget(line, rect)
        }
        if let Some(row) = page.rows.get(self.row) {
            let lines = wrap(&row.text, inspect.width - 2);
            let offset = self
                .message_offset
                .min(lines.len().saturating_sub(5) as u16);
            let detail = pane(
                f,
                inspect,
                format!(
                    " {} · [ ] scroll · run {} ",
                    if row.truncated {
                        "Truncated message"
                    } else {
                        "Message"
                    },
                    safe(&row.run_id)
                ),
            );
            f.render_widget(Paragraph::new(lines.join("\n")).scroll((offset, 0)), detail);
            self.message_offset = offset;
        }
        inner
    }
}
