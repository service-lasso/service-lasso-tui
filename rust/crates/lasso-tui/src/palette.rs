//! Keyboard and pointer shortcuts to existing, guarded routes.
use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    MouseButton, MouseEventKind,
};
use ratatui::{prelude::*, widgets::Clear};

const ITEMS: &[(&str, KeyCode, Option<char>)] = &[
    ("Stack · Services", Char('1'), None),
    ("Dashboard · Runtime", Char('2'), None),
    ("Graph · Dependencies", Char('3'), None),
    ("Service details", Char('d'), None),
    ("Service logs", Char('l'), None),
    ("Operations · Last receipt", F(3), None),
    ("Connection setup", F(6), None),
    ("Activity · Inbox", Char('4'), Some('I')),
    ("Activity · Queue", Char('4'), Some('Q')),
    ("Activity · Audit", Char('4'), Some('A')),
    ("Catalog · Browse", Char('5'), Some('B')),
    ("Catalog · Installed", Char('5'), Some('I')),
    ("Infrastructure · Network", Char('6'), Some('N')),
    ("Infrastructure · Routes", Char('6'), Some('R')),
    ("Infrastructure · Telemetry", Char('6'), Some('T')),
    ("Administration · Security", Char('7'), Some('S')),
    ("Administration · MCP", Char('7'), Some('M')),
];
#[derive(Default)]
pub struct Palette {
    pub open: bool,
    query: String,
    cursor: usize,
    hits: Vec<(Rect, usize)>,
}
impl Palette {
    fn matches(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        ITEMS
            .iter()
            .enumerate()
            .filter_map(|(i, (name, _, _))| name.to_lowercase().contains(&q).then_some(i))
            .collect()
    }
    pub fn input(&mut self, k: Option<KeyCode>, e: Event) -> Option<(KeyCode, Option<char>)> {
        let rows = self.matches();
        let mut activate = false;
        if let Event::Mouse(m) = e {
            match m.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some((_, i)) = self
                        .hits
                        .iter()
                        .find(|(r, _)| r.contains((m.column, m.row).into()))
                    {
                        self.cursor = *i;
                        activate = true
                    } else {
                        self.open = false
                    }
                }
                MouseEventKind::ScrollDown => self.cursor += 1,
                MouseEventKind::ScrollUp => self.cursor = self.cursor.saturating_sub(1),
                _ => {}
            }
        } else {
            match k {
                Some(Esc) => self.open = false,
                Some(Enter) => activate = true,
                Some(Backspace) => {
                    self.query.pop();
                    self.cursor = 0
                }
                Some(Char(c)) if !c.is_control() && self.query.len() < 48 => {
                    self.query.push(c);
                    self.cursor = 0
                }
                Some(key) => {
                    if let Some(i) = scroll(key, self.cursor) {
                        self.cursor = i
                    }
                }
                _ => {}
            }
        }
        self.cursor = self.cursor.min(rows.len().saturating_sub(1));
        if activate && let Some(i) = rows.get(self.cursor) {
            self.open = false;
            let (_, key, tab) = ITEMS[*i];
            return Some((key, tab));
        }
        None
    }
    pub fn draw(&mut self, f: &mut Frame) {
        self.hits.clear();
        let r = f.area();
        let area = Rect::new((r.width - 66) / 2, (r.height - 17) / 2, 66, 17);
        f.render_widget(Clear, area);
        let inside = pane(f, area, " :  Find a view ".into());
        let line = |y| Rect::new(inside.x + 1, inside.y + y, inside.width - 2, 1);
        f.render_widget(
            format!(" › {}▏", safe(&self.query)).fg(CYAN).bg(FOCUS),
            line(0),
        );
        let rows = self.matches();
        if rows.is_empty() {
            f.render_widget(" No matching views".fg(DIM), line(2))
        }
        let start = self.cursor.saturating_sub(10);
        for (i, &id) in rows.iter().enumerate().skip(start).take(11) {
            let (name, key, tab) = ITEMS[id];
            let key = match key {
                Char(c) => c.to_string(),
                F(n) => format!("F{n}"),
                _ => String::new(),
            };
            let a = line(2 + (i - start) as u16);
            self.hits.push((a, i));
            let item = Line::from(vec![
                format!("  {key:<3} {}    ", tab.unwrap_or(' ')).fg(LAV),
                name.fg(INK),
            ])
            .bg(if i == self.cursor { FOCUS } else { PANEL });
            f.render_widget(item, a)
        }
        f.render_widget(" ↑ ↓ Select    Enter Open    Esc Close".fg(DIM), line(14));
    }
}
