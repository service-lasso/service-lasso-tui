//! Shared keyboard and pointer targets from the standalone Rust lab.
use super::*;

fn button(
    f: &mut Frame,
    hits: &mut Hits,
    x: u16,
    y: u16,
    label: &str,
    key: KeyCode,
    style: Style,
) -> u16 {
    let width = Line::raw(label).width() as u16;
    let rect = Rect::new(x, y, width, 1);
    f.render_widget(Span::styled(label, style), rect);
    hits.push((rect, key));
    x + width
}
fn hints(f: &mut Frame, hits: &mut Hits, y: u16, end: u16, items: &[(&str, KeyCode)]) {
    let mut x = 1;
    for &(label, code) in items {
        let width = Line::raw(label).width() as u16;
        if x + width >= end {
            break;
        }
        let (key, rest) = label.split_once(' ').unwrap_or((label, ""));
        let rect = Rect::new(x, y, width, 1);
        if label == "← → History" {
            button(f, hits, x, y, "←", Left, Style::new().fg(CYAN).bg(PANEL));
            button(
                f,
                hits,
                x + 2,
                y,
                "→ History",
                Right,
                Style::new().fg(DIM).bg(PANEL),
            );
            f.buffer_mut()[(x + 2, y)].set_fg(CYAN);
        } else {
            f.render_widget(
                Line::from(vec![key.fg(CYAN), format!(" {rest}").fg(DIM)]).bg(PANEL),
                rect,
            );
            hits.push((rect, code));
        }
        x += width + 2;
    }
}
impl App {
    pub fn start_view(&mut self, view: char, focus: bool, still: bool) {
        self.input(Event::Key(crossterm::event::KeyEvent::new(
            Char(view),
            KeyModifiers::NONE,
        )));
        self.focus = focus && matches!(self.view, Dash | Map);
        self.still = still;
    }
    pub fn set_phase(&mut self, phase: u64) {
        self.graph.set_phase(phase);
        self.dash.set_phase(phase);
    }
    pub fn animated(&self) -> bool {
        matches!(self.view, Dash | Map)
            && self.loaded
            && !self.paused
            && !self.still
            && !self.small
            && !self.ops.open
            && !self.settings
            && !self.help
            && !self.palette.open
    }
    pub(super) fn admin(&mut self, key: char) {
        for c in ['7', key] {
            self.input(Event::Key(crossterm::event::KeyEvent::new(
                Char(c),
                KeyModifiers::NONE,
            )));
        }
    }
    pub fn refresh_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(if self.view == Log && self.logs.focus.active {
            1
        } else {
            [2, 1, 5][self.interval]
        })
    }
    pub(super) fn settings_key(&mut self, key: Option<KeyCode>) {
        match key {
            Some(Esc | Char(',')) => self.settings = false,
            Some(Up | Char('k')) => self.setting = self.setting.saturating_sub(1),
            Some(Down | Char('j')) => self.setting = (self.setting + 1).min(5),
            Some(Char('m')) => self.still = !self.still,
            Some(Char(' ')) => self.pause(),
            Some(k @ (Enter | Char('1'..='6'))) => {
                if let Char(n) = k {
                    self.setting = (n as usize) - ('1' as usize);
                }
                self.settings = false;
                match self.setting {
                    0 => self.hide_guides = !self.hide_guides,
                    1 => self.pause(),
                    2 => {
                        self.interval = (self.interval + 1) % 3;
                        if self.following() {
                            self.pending = true;
                        }
                    }
                    3 => self.admin('I'),
                    4 => self.still = !self.still,
                    _ => {
                        self.interval = 0;
                        self.still = false;
                        self.hide_guides = false;
                        self.dock_rows = None;
                        self.focus = false;
                    }
                }
            }
            _ => {}
        }
    }
    pub(super) fn settings_panel(&mut self, f: &mut Frame) {
        self.hits.clear();
        let r = f.area();
        let w = (r.width - 6).min(80);
        let h = (r.height - 4).min(23);
        let rect = Rect::new((r.width - w) / 2, (r.height - h) / 2, w, h);
        f.render_widget(Clear, rect);
        pane(f, rect, " Settings ".into());
        let x = rect.x + 2;
        let y = rect.y + 2;
        let list = [
            format!(
                "Chart guides       {}",
                if self.hide_guides { "hidden" } else { "shown" }
            ),
            format!(
                "{:<19}{}",
                if self.demo {
                    "Simulation"
                } else {
                    "Core refresh"
                },
                if self.paused { "paused" } else { "running" }
            ),
            format!("Refresh interval   {}s", self.refresh_interval().as_secs()),
            format!("Switch instance    {}", self.endpoint),
            format!(
                "Motion             {}",
                if self.still { "off" } else { "on" }
            ),
            "Reset display settings".to_owned(),
        ];
        for (i, label) in list.into_iter().enumerate() {
            let row = Rect::new(x, y + i as u16, w - 4, 1);
            let style = if self.setting == i {
                Style::new().fg(CYAN).bg(FOCUS)
            } else {
                Style::new().fg(INK).bg(PANEL)
            };
            f.buffer_mut().set_style(row, style);
            f.render_widget(Span::styled(label, style), row);
            self.hits.push((row, Char((b'1' + i as u8) as char)));
        }
        button(
            f,
            &mut self.hits,
            x,
            rect.bottom() - 2,
            " ↵ Select ",
            Enter,
            Style::new().fg(BG).bg(CYAN),
        );
        button(
            f,
            &mut self.hits,
            rect.right() - 14,
            rect.bottom() - 2,
            " Esc Back ",
            Esc,
            Style::new().fg(INK).bg(FOCUS),
        );
    }
    pub(super) fn focus_bar(&mut self, f: &mut Frame, r: Rect) {
        let w = r.width;
        f.buffer_mut().set_style(r, Style::new().bg(PANEL));
        let nav = Style::new().fg(INK).bg(FOCUS);
        let cmd = Style::new().fg(CYAN).bg(PANEL);
        let (label, key, tab) = if self.view == Dash {
            (" 2 Dashboard ", '2', self.dash.tab_label())
        } else {
            (" 3 Graph ", '3', self.graph.tab_label())
        };
        let h = &mut self.hits;
        let x = button(f, h, 0, 0, " SL ", Char('1'), Style::new().fg(BG).bg(CYAN));
        let x = button(f, h, x, 0, label, Char(key), nav);
        let x = button(f, h, x + 1, 0, &format!("{tab} ›"), Tab, cmd);
        let right = w - 39;
        let info = if let Some(err) = &self.error {
            safe(err)
        } else if self.partial {
            "Partial".into()
        } else if right > x + 30 {
            format!(
                "{}  ·  {}",
                safe(&self.endpoint),
                self.stamp.trim_end_matches(" UTC")
            )
        } else {
            String::new()
        };
        f.render_widget(
            info.fg(if self.error.is_some() || self.partial {
                AMBER
            } else {
                DIM
            }),
            Rect::new(x + 1, 0, right.saturating_sub(x + 1), 1),
        );
        f.render_widget(
            if self.demo { "SIM" } else { "CORE" }.fg(LAV),
            Rect::new(right, 0, 4, 1),
        );
        button(
            f,
            h,
            right + 5,
            0,
            if self.paused {
                "▶ Resume"
            } else {
                "Ⅱ Pause"
            },
            Char(' '),
            cmd,
        );
        button(
            f,
            h,
            right + 15,
            0,
            if self.still { "m Still" } else { "m Motion" },
            Char('m'),
            cmd.fg(if self.still { DIM } else { GREEN }),
        );
        button(f, h, right + 25, 0, " z Exit ", Char('z'), nav);
        button(f, h, w - 6, 0, "? Help", Char('?'), cmd);
    }
    pub(super) fn footer(&mut self, f: &mut Frame, area: Rect) {
        let (w, y) = (area.width, area.y);
        f.render_widget(Clear, area);
        f.buffer_mut().set_style(area, Style::new().fg(INK).bg(BG));
        let stack = self.view == List && self.stack_tab <= 1;
        let visual = matches!(self.view, Dash | Map);
        if let Some(prompt) = stack.then(|| self.stack.filter_label()).flatten() {
            f.render_widget(safe(&prompt).fg(CYAN).bg(FOCUS), Rect::new(1, y, w - 2, 1));
        } else if let Some(error) = self.error.as_deref() {
            f.render_widget(safe(error).fg(AMBER), Rect::new(1, y, w - 2, 1));
        } else {
            hints(
                f,
                &mut self.hits,
                y,
                if visual { w - 28 } else { w },
                &[
                    (": Find", Char(':')),
                    (if self.demo { "F5 Lab" } else { "F5 Refresh" }, F(5)),
                    ("Tab Next", Tab),
                    ("d Service", Char('d')),
                    ("F3 Operations", F(3)),
                    (", Settings", Char(',')),
                    ("F4 Diagnostics", F(4)),
                    ("F2 Instances", F(2)),
                    ("F6 Setup", F(6)),
                ],
            );
            if visual {
                button(
                    f,
                    &mut self.hits,
                    w - 27,
                    y,
                    " z Focus ",
                    Char('z'),
                    Style::new().fg(CYAN).bg(FOCUS),
                );
                button(
                    f,
                    &mut self.hits,
                    w - 17,
                    y,
                    if self.still {
                        " m Motion off "
                    } else {
                        " m Motion on  "
                    },
                    Char('m'),
                    Style::new()
                        .fg(if self.still { DIM } else { GREEN })
                        .bg(PANEL),
                );
            }
        }
        let items: &[(&str, KeyCode)] = match self.view {
            List if !self.demo && self.stack_tab == 3 => &[
                ("↓ Select", Down),
                ("M Fleet review", Char('M')),
                ("s Start marked", Char('s')),
                ("x Stop marked", Char('x')),
                ("Esc Back", Esc),
            ],
            Explore if !self.demo && self.browse.page() == crate::browse::BrowsePage::Queue => &[
                ("↓ Select", Down),
                ("M Queue review", Char('M')),
                ("/ Filter", Char('/')),
                ("Esc Back", Esc),
            ],
            Explore if !self.demo && self.browse.page() == crate::browse::BrowsePage::Inbox => &[
                ("↓ Select", Down),
                ("M Inbox review", Char('M')),
                ("/ Filter", Char('/')),
                ("Esc Back", Esc),
            ],
            Explore if self.browse.page() == crate::browse::BrowsePage::Operations => &[
                ("↓ Request", Down),
                ("↵ Action", Enter),
                ("PgDn Targets", PageDown),
                ("Esc Back", Esc),
            ],
            List if stack => &[
                ("↓ Select", Down),
                ("/ Filter", Char('/')),
                ("m Mark", Char('m')),
                ("b Bulk", Char('b')),
                ("↵ Details", Enter),
                ("* Pin", Char('*')),
                ("r Restart", Char('r')),
                ("s Start", Char('s')),
                ("x Stop", Char('x')),
                ("l Logs", Char('l')),
                ("o Sort", Char('o')),
            ],
            List if self.stack_tab == 4 => &[
                ("f Scope", Char('f')),
                ("/ Filter", Char('/')),
                ("↓ Select", Down),
                ("↵ Inspect", Enter),
                ("PgDn Page", PageDown),
                ("Esc Back", Esc),
            ],
            List if self.stack_tab == 3 => &[
                ("↓ Select", Down),
                ("/ Filter", Char('/')),
                ("↵ Action", Enter),
                ("v Read", Char('v')),
                ("PgDn Page", PageDown),
                ("Esc Back", Esc),
            ],
            Dash if matches!(
                self.dash.tab_label(),
                "Overview" | "CPU" | "Memory" | "Network"
            ) =>
            {
                &[
                    ("t Range", Char('t')),
                    ("c Compare", Char('c')),
                    ("a Alert", Char('a')),
                    ("o Sort", Char('o')),
                    ("← → History", Left),
                    ("↓ Select", Down),
                    ("↵ Stack", Enter),
                    ("Esc Back", Esc),
                ]
            }
            Dash if self.dash.tab_label() == "Resource consumers" => &[
                ("o Sort", Char('o')),
                ("↓ Select", Down),
                ("↵ Stack", Enter),
                ("Esc Back", Esc),
            ],
            Dash => &[
                ("↓ Select", Down),
                ("/ Filter", Char('/')),
                ("↵ Open", Enter),
                ("Esc Back", Esc),
            ],
            Map if self.demo => &[
                ("e Edges", Char('e')),
                ("w Warnings", Char('w')),
                ("f Fit", Char('f')),
                ("0 Reset", Char('0')),
                ("i Scope", Char('i')),
                ("+ Zoom", Char('+')),
                ("− Out", Char('-')),
                ("↵ Stack", Enter),
                ("Esc Back", Esc),
            ],
            Map => &[
                ("e Edges", Char('e')),
                ("M Core prefs", Char('M')),
                ("w Warnings", Char('w')),
                ("f Fit", Char('f')),
                ("0 Reset", Char('0')),
                ("i Scope", Char('i')),
                ("+ Zoom", Char('+')),
                ("− Out", Char('-')),
                ("↵ Stack", Enter),
                ("Esc Back", Esc),
            ],
            Explore if self.browse.page() == crate::browse::BrowsePage::Instances && self.demo => {
                &[
                    ("F6 Setup", F(6)),
                    ("↓ Select", Down),
                    ("↵ Connect", Enter),
                    ("Esc Back", Esc),
                ]
            }
            Explore
                if matches!(
                    self.browse.page(),
                    crate::browse::BrowsePage::Security
                        | crate::browse::BrowsePage::Access
                        | crate::browse::BrowsePage::Broker
                        | crate::browse::BrowsePage::Mcp
                ) =>
            {
                &[
                    ("e Explore", Char('e')),
                    ("↓ Select", Down),
                    ("↵ Action", Enter),
                    ("v Read", Char('v')),
                    ("Esc Back", Esc),
                ]
            }
            List | Explore
                if self.view == List
                    || (self.browse.section == 5
                        && self.browse.page() != crate::browse::BrowsePage::Sources) =>
            {
                &[
                    ("← Left", Left),
                    ("→ Right", Right),
                    ("↓ Row", Down),
                    ("/ Filter", Char('/')),
                    ("↵ Action", Enter),
                    ("v Details", Char('v')),
                    ("PgDn Page", PageDown),
                    ("Esc Back", Esc),
                ]
            }
            List | Explore => &[
                ("↓ Select", Down),
                ("/ Filter", Char('/')),
                ("↵ Action", Enter),
                (
                    if self.browse.section == 6 {
                        "v Details"
                    } else {
                        "v Read"
                    },
                    Char('v'),
                ),
                ("PgDn Page", PageDown),
                ("Esc Back", Esc),
            ],
            Detail => &[
                ("← Previous", Left),
                ("→ Next", Right),
                ("B Observability", Char('B')),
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
            button(
                f,
                &mut self.hits,
                x,
                y + 1,
                label,
                code,
                Style::new().fg(color).bg(PANEL),
            );
        }
    }
}
