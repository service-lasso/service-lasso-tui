//! Terminal cells shared by the seven workspaces. Coordinates follow the Rust lab.
use super::*;

fn hints(f: &mut Frame, hits: &mut Hits, y: u16, end: u16, items: &[(&str, KeyCode)]) {
    let mut x = 1;
    for &(label, code) in items {
        let width = Line::raw(label).width() as u16;
        if x + width >= end {
            break;
        }
        let (key, rest) = label.split_once(' ').unwrap_or((label, ""));
        let rect = Rect::new(x, y, width, 1);
        f.render_widget(
            Line::from(vec![key.fg(CYAN), format!(" {rest}").fg(DIM)]).bg(PANEL),
            rect,
        );
        hits.push((rect, code));
        x += width + 2;
    }
}

impl App {
    pub(super) fn footer(&mut self, f: &mut Frame, area: Rect) {
        let w = area.width;
        let y = area.y;
        f.render_widget(Clear, area);
        f.buffer_mut().set_style(area, Style::new().fg(INK).bg(BG));
        let stack = self.view == List && self.stack_tab <= 1;
        let prompt = stack.then(|| self.stack.filter_label()).flatten();
        if let Some(prompt) = prompt {
            f.render_widget(safe(&prompt).fg(CYAN).bg(FOCUS), Rect::new(1, y, w - 2, 1));
        } else if let Some(error) = self.error.as_deref() {
            f.render_widget(safe(error).fg(AMBER), Rect::new(1, y, w - 2, 1));
        } else {
            let mut common = vec![
                (": Find", Char(':')),
                ("F5 Refresh", F(5)),
                ("Tab Next", Tab),
            ];
            if self.view != Detail && (self.view != Explore || self.browse.service().is_some()) {
                common.push(("d Service", Char('d')));
            }
            common.push(("F3 Operations", F(3)));
            common.extend([("F4 Diagnostics", F(4)), ("F2 Instances", F(2))]);
            if !self.demo {
                common.push(("F6 Setup", F(6)))
            }
            hints(f, &mut self.hits, y, w, &common);
        }
        let items: &[(&str, KeyCode)] = match self.view {
            List if stack => &[
                ("↓ Select", Down),
                ("/ Filter", Char('/')),
                ("o Sort", Char('o')),
                ("↵ Details", Enter),
                ("* Pin", Char('*')),
                ("r Restart", Char('r')),
                ("s Start", Char('s')),
                ("x Stop", Char('x')),
                ("l Logs", Char('l')),
            ],
            List => &[
                ("↓ Select", Down),
                ("S Services", Char('S')),
                ("V Variables", Char('V')),
            ],
            Dash => &[
                ("t Range", Char('t')),
                ("a Alerts", Char('a')),
                ("o Sort", Char('o')),
                ("← Earlier", Left),
                ("→ Later", Right),
                ("↓ Select", Down),
                ("↵ Details", Enter),
                ("Esc Back", Esc),
            ],
            Map => &[
                ("g Layout", Char('g')),
                ("w Warnings", Char('w')),
                ("f Fit", Char('f')),
                ("0 Reset", Char('0')),
                ("i Scope", Char('i')),
                ("+ Zoom", Char('+')),
                ("− Out", Char('-')),
                ("↵ Details", Enter),
                ("Esc Back", Esc),
            ],
            Explore if self.browse.section == 5 => &[
                ("← Left", Left),
                ("→ Right", Right),
                ("↓ Row", Down),
                ("/ Filter", Char('/')),
                ("v Details", Char('v')),
                ("PgDn Page", PageDown),
                ("Esc Back", Esc),
            ],
            Explore => &[
                ("↓ Select", Down),
                ("/ Filter", Char('/')),
                ("v Read", Char('v')),
                ("PgDn Page", PageDown),
                ("Esc Back", Esc),
            ],
            Detail => &[
                ("← Previous", Left),
                ("→ Next", Right),
                ("l Logs", Char('l')),
                ("Esc Back", Esc),
            ],
            Log => &[
                ("↓ Select", Down),
                ("/ Search", Char('/')),
                ("n Older", Char('n')),
                ("p Newer", Char('p')),
                ("t Latest", Char('t')),
                ("Esc Back", Esc),
            ],
        };
        hints(f, &mut self.hits, y + 1, w - 16, items);
        for (x, label, code, color) in [
            (w - 15, "? Help", Char('?'), CYAN),
            (w - 7, "q Quit", Char('q'), INK),
        ] {
            let rect = Rect::new(x, y + 1, 6, 1);
            f.render_widget(label.fg(color).bg(PANEL), rect);
            self.hits.push((rect, code));
        }
    }
}
