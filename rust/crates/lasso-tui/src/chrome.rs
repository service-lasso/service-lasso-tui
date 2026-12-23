//! Terminal cells shared by the seven workspaces. Coordinates follow the standalone lab.
use super::*;

fn hints(
    f: &mut Frame,
    hits: &mut Hits,
    y: u16,
    end: u16,
    global: bool,
    items: &[(&str, KeyCode)],
) {
    let mut x = 1;
    for &(label, code) in items {
        let width = Line::raw(label).width() as u16;
        if x + width > end {
            break;
        }
        let (key, rest) = label.split_once(' ').unwrap_or((label, ""));
        let rect = Rect::new(x, y, width, 1);
        f.render_widget(
            if global {
                Line::from(label.fg(DIM).bg(BG))
            } else {
                Line::from(vec![key.fg(CYAN), format!(" {rest}").fg(DIM)]).bg(PANEL)
            },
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
            hints(
                f,
                &mut self.hits,
                y,
                w - 1,
                true,
                &[
                    (": Find", Char(':')),
                    ("Tab Next", Tab),
                    ("d Service", Char('d')),
                    ("F3 Operations", F(3)),
                    (", Settings", Char(',')),
                    ("F4 Connection", F(4)),
                    ("F2 Instances", F(2)),
                ],
            );
        }
        let items: &[(&str, KeyCode)] = match self.view {
            List if stack => &[
                ("↓ Select", Down),
                ("/ Filter", Char('/')),
                ("↵ Details", Enter),
                ("* Pin", Char('*')),
                ("r Restart", Char('r')),
                ("s Start", Char('s')),
                ("x Stop", Char('x')),
                ("l Logs", Char('l')),
                ("o Sort", Char('o')),
            ],
            List => &[
                ("↓ Select", Down),
                ("S Services", Char('S')),
                ("V Variables", Char('V')),
            ],
            Dash => &[
                ("↓ Select", Down),
                ("↵ Inspect", Enter),
                ("t Range", Char('t')),
                ("o Sort", Char('o')),
            ],
            Map => &[
                ("→ Move", Right),
                ("+ Zoom", Char('+')),
                ("- Out", Char('-')),
                ("f Fit", Char('f')),
                ("i Impact", Char('i')),
                ("↵ Inspect", Enter),
                ("r Restart", Char('r')),
            ],
            Explore => &[
                ("↓ Select", Down),
                ("↵ Open", Enter),
                ("/ Filter", Char('/')),
                ("v Inspect", Char('v')),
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
        f.buffer_mut()
            .set_style(Rect::new(0, y + 1, w, 1), Style::new().fg(DIM).bg(PANEL));
        hints(f, &mut self.hits, y + 1, w - 16, false, items);
        for (x, label, code, color) in [
            (w - 15, "? Help", Char('?'), CYAN),
            (w - 7, "q Quit", Char('q'), DIM),
        ] {
            let rect = Rect::new(x, y + 1, 6, 1);
            f.render_widget(label.fg(color).bg(PANEL), rect);
            self.hits.push((rect, code));
        }
    }
}
