//! Dashboard and Graph display snapshots supplied by the session. The host owns
//! authentication, global shortcuts, error disclosure and terminal custody.
use crate::Row;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Clear},
};

#[path = "dashboard.rs"]
mod dashboard;
#[path = "graph.rs"]
mod graph;
pub use dashboard::Dashboard;
pub(crate) use dashboard::uptime;
pub use dashboard::{Consumer, Reading, Resources};
pub use graph::Graph;

/// The runtime rows may be a subset of inventory. Workspace observations are
/// supplied once, even when the caller assembled multiple runtime batches.
#[derive(Clone, Default, Debug)]
pub struct DashboardData {
    pub resources: Option<Box<Resources>>,
    pub checks: Vec<CheckHistory>,
    pub rows: Vec<Row>,
    pub runtime: Vec<RuntimeRow>,
    pub incidents: Option<Vec<Incident>>,
    pub core_uptime_ms: Option<u64>,
    pub active_operations: Option<u64>,
    pub observed_at: String,
}
#[derive(Clone, Default, Debug)]
pub struct CheckHistory {
    pub service_id: String,
    pub buckets: [Option<bool>; 30],
    pub last_passed: bool,
    pub last_ms: u64,
    pub age_seconds: u64,
}
#[derive(Clone, Default, Debug)]
pub struct RuntimeRow {
    pub service_id: String,
    pub uptime_ms: Option<u64>,
    pub restart_count: Option<u64>,
}
#[derive(Clone, Default, Debug)]
pub struct Incident {
    pub service_id: String,
    pub at: String,
    pub kind: String,
}
#[derive(Clone, Default, Debug)]
pub struct GraphData {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}
#[derive(Clone, Default, Debug)]
pub struct Node {
    pub service_id: String,
    pub role: String,
    pub presence: String,
    pub available: bool,
}
#[derive(Clone, Default, Debug)]
pub struct Edge {
    pub from_service_id: String,
    pub to_service_id: String,
    pub kind: String,
    pub state: String,
}

const BG: Color = Color::Rgb(9, 15, 23);
const PANEL: Color = Color::Rgb(14, 23, 34);
const FOCUS: Color = Color::Rgb(21, 56, 63);
const LINE: Color = Color::Rgb(54, 76, 96);
const INK: Color = Color::Rgb(223, 235, 245);
const DIM: Color = Color::Rgb(145, 167, 189);
const CYAN: Color = Color::Rgb(85, 228, 214);
const GREEN: Color = Color::Rgb(108, 222, 163);
const AMBER: Color = Color::Rgb(255, 197, 107);
const RED: Color = Color::Rgb(255, 133, 136);
const LAV: Color = Color::Rgb(179, 161, 255);

fn ready(f: &mut Frame<'_>, r: Rect) -> bool {
    if r.width < 80 || r.height < 20 || !f.area().contains((r.right() - 1, r.bottom() - 1).into()) {
        return false;
    }
    f.render_widget(Clear, r);
    f.buffer_mut().set_style(r, Style::new().fg(INK).bg(BG));
    true
}
fn line(f: &mut Frame<'_>, x: u16, y: u16, w: u16, value: &str, color: Color) {
    let safe = value.replace(
        |c: char| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'),
        " ",
    );
    if w == 0 {
        return;
    }
    let cut = Line::raw(&safe).width() > w as usize;
    f.buffer_mut().set_stringn(
        x,
        y,
        safe,
        (w - u16::from(cut)) as usize,
        Style::new().fg(color),
    );
    if cut {
        f.buffer_mut()[(x + w - 1, y)].set_symbol("…").set_fg(color);
    }
}
fn panel(f: &mut Frame<'_>, r: Rect, title: &str, accent: Color, active: bool) {
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .bg(if active { FOCUS } else { PANEL })
        .border_style(if active { accent } else { LINE });
    if !title.is_empty() {
        block = block.title(format!(" {title} ").fg(accent));
    }
    f.render_widget(block, r);
}
fn button(f: &mut Frame<'_>, x: u16, y: u16, label: &str, active: bool) -> Rect {
    let w = Line::raw(label).width() as u16;
    let r = Rect::new(x, y, w, 1);
    f.buffer_mut()
        .set_style(r, Style::new().bg(if active { CYAN } else { PANEL }));
    line(f, x, y, w, label, if active { BG } else { CYAN });
    r
}
fn key(event: &Event) -> Option<KeyCode> {
    match event {
        Event::Key(k)
            if k.kind != KeyEventKind::Release
                && !k
                    .modifiers
                    .intersects(KeyModifiers::ALT | KeyModifiers::CONTROL) =>
        {
            Some(k.code)
        }
        _ => None,
    }
}
fn pointer<T: Copy>(event: &Event, hits: &[(Rect, T)]) -> Option<T> {
    if let Event::Mouse(m) = event
        && m.kind == MouseEventKind::Down(MouseButton::Left)
    {
        return hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains((m.column, m.row).into()))
            .map(|(_, t)| *t);
    }
    None
}
fn moved(current: usize, key: KeyCode, n: usize, page: usize) -> usize {
    use KeyCode::*;
    let last = n.saturating_sub(1);
    match key {
        Up | Char('k') => current.saturating_sub(1),
        Down | Char('j') => (current + 1).min(last),
        PageUp => current.saturating_sub(page),
        PageDown => (current + page).min(last),
        Home => 0,
        End => last,
        _ => current.min(last),
    }
}
fn window(cursor: usize, len: usize, cap: usize) -> usize {
    cursor.saturating_sub(cap / 2).min(len.saturating_sub(cap))
}
