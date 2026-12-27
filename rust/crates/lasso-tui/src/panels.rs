use crate::logs::{Logs, STREAMS};
use crossterm::event::KeyCode::{self, *};
use lasso_core::{Availability, Detail};
use ratatui::layout::Constraint::{Length, Min};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph},
};

pub const BG: Color = Color::Rgb(9, 16, 23);
pub const PANEL: Color = Color::Rgb(14, 24, 34);
pub const FOCUS: Color = Color::Rgb(21, 56, 63);
pub const INK: Color = Color::Rgb(194, 211, 224);
pub const DIM: Color = Color::Rgb(132, 156, 178);
pub const CYAN: Color = Color::Rgb(77, 225, 210);
pub const AMBER: Color = Color::Rgb(255, 189, 86);
pub const GREEN: Color = Color::Rgb(99, 222, 159);
pub const LAV: Color = Color::Rgb(184, 156, 255);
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
    row: usize,
    section: usize,
    rows: Vec<(Rect, usize)>,
    projections: std::collections::HashMap<String, Vec<(String, String)>>,
}
const GROUPS: [&str; 6] = [
    "Overview",
    "Operations",
    "Observability",
    "Configuration",
    "Security",
    "Maintenance",
];
const SECTIONS: [&[&str]; 6] = [
    &["Summary", "Health", "Dependencies", "Endpoints", "Metadata"],
    &["Lifecycle", "Service actions", "Terminal", "Recovery"],
    &["Logs", "Metrics", "Health history", "Operation history"],
    &["Settings", "Variables", "Backups", "Changes & drift"],
    &["Access", "Secrets"],
    &["Setup", "Updates", "Release information", "Removal"],
];
const LOCAL: [&str; 6] = ["uhpem", "latc", "lmho", "eabc", "ae", "eulm"];
impl Details {
    /// Extra independently admitted service-scoped sources. Callers revoke
    /// these records when their source or selected service changes.
    pub fn set_records(&mut self, tab: &str, rows: Vec<(String, String)>) {
        self.projections.insert(tab.into(), rows);
    }
    pub fn owns_key(&self, k: KeyCode) -> bool {
        matches!(
            k,
            Left | Right | Tab | BackTab | Up | Down | PageUp | PageDown | Home | End
        ) || matches!(k, Char(c) if "OPBCSM".contains(c) || LOCAL[self.tab].contains(c) || "jk".contains(c))
    }
    pub fn group_label(&self) -> &'static str {
        GROUPS[self.tab]
    }
    pub fn tab_label(&self) -> &'static str {
        SECTIONS[self.tab][self.section]
    }
    pub fn key(&mut self, k: KeyCode) {
        if let Some(v) = scroll(k, self.row) {
            self.row = v;
            return;
        }
        match k {
            Char(c) if "OPBCSM".contains(c) => {
                self.tab = "OPBCSM".find(c).unwrap_or(0);
                self.section = 0;
            }
            Left | BackTab => {
                self.section =
                    (self.section + SECTIONS[self.tab].len() - 1) % SECTIONS[self.tab].len()
            }
            Right | Tab => self.section = (self.section + 1) % SECTIONS[self.tab].len(),
            Char(c) => {
                if let Some(i) = LOCAL[self.tab].find(c) {
                    self.section = i;
                }
            }
            _ => {}
        }
        self.offset = 0;
        self.row = 0;
    }
    pub fn pointer(&mut self, x: u16, y: u16) -> bool {
        if let Some((_, row)) = self.rows.iter().find(|(r, _)| r.contains((x, y).into())) {
            self.row = *row;
            return true;
        }
        false
    }
    pub fn draw(&mut self, f: &mut Frame, r: Rect, hits: &mut Hits) {
        let Some(d) = &self.data else { return };
        let s = &d.summary;
        let [header, groups, tabs, body] =
            Layout::vertical([Length(3), Length(1), Length(1), Min(1)]).areas(r);
        let top = pane(
            f,
            header,
            format!(
                " {} · {} · {} ",
                s.service_id,
                safe(&s.display_name),
                self.group_label()
            ),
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
        let group_buttons = GROUPS
            .iter()
            .zip("OPBCSM".chars())
            .map(|(s, c)| (format!(" {s} "), Char(c)))
            .collect::<Vec<_>>();
        buttons(
            f,
            hits,
            groups,
            &group_buttons
                .iter()
                .map(|(s, k)| (s.as_str(), *k))
                .collect::<Vec<_>>(),
            Some(self.tab),
        );
        let tab_buttons = SECTIONS[self.tab]
            .iter()
            .zip(LOCAL[self.tab].chars())
            .map(|(s, c)| (format!(" {s} "), Char(c)))
            .collect::<Vec<_>>();
        buttons(
            f,
            hits,
            tabs,
            &tab_buttons
                .iter()
                .map(|(s, k)| (s.as_str(), *k))
                .collect::<Vec<_>>(),
            Some(self.section),
        );
        let tab = self.tab_label();
        self.rows.clear();
        let mut fields = Vec::new();
        let count = |v: Option<u32>| v.map_or_else(|| "unknown".into(), |x| x.to_string());
        match tab {
            "Summary" | "Metadata" => fields.extend([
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
            "Dependencies" => {
                for e in &d.dependencies {
                    fields.push((
                        e.from_service_id.clone(),
                        format!("→ {} · {} · {}", e.to_service_id, e.kind, e.state),
                    ))
                }
            }
            "Endpoints" => {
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
            "Variables" => {
                for v in &d.variable_metadata {
                    fields.push((v.name.clone(), format!("{} · {}", v.scope, v.resolution)))
                }
            }
            "Setup" => {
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
            "Service actions" => {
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
            "Health" => fields.extend([("Health status".into(), s.health_status.clone()), ("Running".into(), s.running.clone())]),
            "Updates" => fields.push(("Update status".into(), s.update_status.clone())),
            "Release information" => fields.extend([("Definition".into(), s.definition_revision.clone()), ("Generation".into(), s.generation.clone()), ("Model epoch".into(), s.model_epoch.clone())]),
            "Terminal" => fields.extend([("Read-only attachment".into(),"Enter checks terminal availability and opens a private view.".into()),("Input & process resize".into(),"F2 requests confirmation; Enter explicitly enables input and resize.".into()),("Close".into(),"Esc or Ctrl+] detaches without stopping the service.".into())]),
            "Lifecycle" => fields.extend([("Installed".into(), s.installed.clone()), ("Configured".into(), s.configured.clone()), ("Running".into(), s.running.clone())]),
            _ => fields.push((format!("{tab} unavailable"), "This projection is not reported by the admitted service detail source. Use the corresponding workspace for independently admitted records.".into())),
        }
        if let Some(rows) = self.projections.get(tab) {
            fields = rows.clone();
        }
        self.row = self.row.min(fields.len().saturating_sub(1));
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)])
                .areas(body);
        let [package, records] = Layout::vertical([Length(6), Min(1)]).areas(left);
        let package = pane(f, package, " Package ".into());
        f.render_widget(
            Paragraph::new(vec![
                Line::from(vec![safe(&s.service_id).fg(CYAN).bold()]),
                safe(&s.display_name).fg(INK).into(),
                format!(
                    "{} · {}",
                    d.provider.role,
                    availability(&d.provider.availability)
                )
                .fg(LAV)
                .into(),
                format!("Definition {}", safe(&s.definition_revision))
                    .fg(DIM)
                    .into(),
            ]),
            package,
        );
        let title = match tab {
            "Dependencies" => "Service links",
            "Variables" => "Environment",
            "Setup" => "Setup checklist",
            "Service actions" | "Lifecycle" => "Controls",
            _ => tab,
        };
        let inner = pane(f, records, format!(" {title} · {} ", fields.len()));
        let capacity = usize::from(inner.height);
        self.offset = self
            .row
            .saturating_sub(capacity / 2)
            .min(fields.len().saturating_sub(capacity));
        if fields.is_empty() {
            f.render_widget(" No entries reported".fg(DIM), inner);
        }
        for (i, (name, value)) in fields.iter().enumerate().skip(self.offset).take(capacity) {
            let rect = Rect::new(inner.x, inner.y + (i - self.offset) as u16, inner.width, 1);
            self.rows.push((rect, i));
            let active = i == self.row;
            let name_width = usize::from(inner.width.saturating_sub(3) / 2);
            let label = safe(name);
            let label = label.chars().take(name_width).collect::<String>();
            f.render_widget(
                Line::from(vec![
                    if active { "▌" } else { " " }.fg(CYAN),
                    format!("{label:<name_width$} ").fg(if active { CYAN } else { INK }),
                    safe(value).fg(DIM),
                ])
                .bg(if active { FOCUS } else { PANEL }),
                rect,
            );
        }
        let [readiness, detail] = Layout::vertical([Length(6), Min(1)]).areas(right);
        let ready = pane(f, readiness, " Readiness ".into());
        f.render_widget(
            Paragraph::new(vec![
                format!("Health      {}", safe(&s.health_status))
                    .fg(if s.health_status == "healthy" {
                        GREEN
                    } else {
                        AMBER
                    })
                    .into(),
                format!("Running     {}", safe(&s.running)).fg(INK).into(),
                format!("Installed   {}", safe(&s.installed)).fg(DIM).into(),
                format!("Configured  {}", safe(&s.configured))
                    .fg(DIM)
                    .into(),
            ]),
            ready,
        );
        let (name, value) = fields
            .get(self.row)
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .unwrap_or(("Details", "No entries reported by Core"));
        let inner = pane(f, detail, format!(" {} ", safe(name)));
        f.render_widget(
            Paragraph::new(safe(value))
                .fg(INK)
                .wrap(ratatui::widgets::Wrap { trim: false }),
            inner,
        );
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
                (" Enter Focus ", Enter),
                (" Combined ", Char('a')),
                (" stdout ", Char('o')),
                (" stderr ", Char('e')),
                (" / Search ", Char('/')),
                (" n Older ", Char('n')),
                (" p Newer ", Char('p')),
                (" t Latest ", Char('t')),
            ],
            Some(self.stream + 1),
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

#[cfg(test)]
mod service_tests {
    use super::*;
    use crate::{
        fixture,
        source::{Data, Query},
    };
    use ratatui::{Terminal, backend::TestBackend};
    fn details() -> Details {
        let Data::Detail(data) = fixture::load(Query::Detail("api".into())).unwrap() else {
            panic!("detail fixture")
        };
        Details {
            data: Some(data),
            ..Details::default()
        }
    }
    fn frame(d: &mut Details, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| d.draw(f, f.area(), &mut vec![])).unwrap();
        t.backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }
    #[test]
    fn all_lab_groups_and_sections_keep_real_metadata_or_explicit_absence() {
        let mut d = details();
        for (group, sections) in SECTIONS.iter().enumerate() {
            d.tab = group;
            for section in 0..sections.len() {
                d.section = section;
                for (w, h) in [(80, 24), (128, 40), (240, 55)] {
                    let text = frame(&mut d, w, h);
                    assert!(text.contains("Package") && text.contains("Readiness"));
                    assert!(!text.contains("localhost") && !text.contains("v1.2.3"));
                }
            }
        }
        d.tab = 3;
        d.section = 1;
        assert!(frame(&mut d, 128, 40).contains("SERVICE_TOKEN"));
        assert!(frame(&mut d, 128, 40).contains("masked"));
    }
    #[test]
    fn service_keys_and_pointer_select_exact_admitted_rows() {
        let mut d = details();
        frame(&mut d, 128, 40);
        let rect = d.rows.iter().find(|(_, i)| *i == 2).unwrap().0;
        assert!(d.pointer(rect.x, rect.y));
        assert_eq!(d.row, 2);
        d.key(Char('M'));
        d.key(Char('e'));
        assert_eq!(d.tab_label(), "Setup");
        d.key(Tab);
        assert_eq!(d.tab_label(), "Updates");
        d.key(Char('B'));
        d.key(Char('l'));
        assert_eq!(d.tab_label(), "Logs");
        d.set_records(
            "Logs",
            vec![("observed timestamp".into(), "Core log text".into())],
        );
        let text = frame(&mut d, 128, 40);
        assert!(text.contains("Core log text"));
        d.set_records("Logs", vec![]);
        assert!(frame(&mut d, 128, 40).contains("No entries reported"));
    }
}
