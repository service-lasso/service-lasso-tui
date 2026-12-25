use crate::{options::Options, panels::*, source::Reader};
use crossterm::event::{
    Event, KeyCode::*, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use lasso_core::Client;
use ratatui::{
    prelude::*,
    widgets::{Clear, Paragraph, Wrap},
};

pub struct Setup {
    pub endpoint: String,
    token: String,
    auth: bool,
    pub error: Option<&'static str>,
    field: usize,
    hits: Hits,
}
pub enum Decision {
    Stay,
    Cancel,
    Submit,
}
impl Setup {
    pub fn new(o: &Options) -> Self {
        Self {
            endpoint: o.api.clone(),
            token: String::new(),
            auth: !o.demo && (o.require_token || std::env::var_os(&o.token_env).is_some()),
            field: 0,
            hits: vec![],
            error: None,
        }
    }
    pub fn open(&self, o: &Options) -> Result<Reader, &'static str> {
        let client = if !self.token.is_empty() {
            Client::new(&self.endpoint, &self.token)
        } else if self.auth {
            if self.endpoint != o.api {
                return Err("Enter a token for this endpoint or select local access.");
            }
            let t = std::env::var(&o.token_env)
                .map_err(|_| "Token variable missing. Enter a token or select local access.")?;
            Client::new(&self.endpoint, &t)
        } else {
            Client::local(&self.endpoint)
        };
        Reader::live(
            client.map_err(|_| "Use numeric loopback HTTP with a port and a valid token.")?,
        )
    }
    pub fn input(&mut self, e: Event) -> Decision {
        let k = match e {
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == Char('u') {
                    if self.field == 0 {
                        self.token.clear();
                        self.endpoint.clear()
                    } else {
                        self.token.clear()
                    }
                    return Decision::Stay;
                }
                k.code
            }
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => match self
                .hits
                .iter()
                .find(|(r, _)| r.contains((m.column, m.row).into()))
            {
                Some((_, k)) => *k,
                None => return Decision::Stay,
            },
            Event::Paste(s) => {
                if self.field == 0 {
                    if Client::local_address(&s).is_ok() {
                        self.endpoint = s;
                        self.token.clear()
                    } else {
                        self.error =
                            Some("Paste a loopback HTTP address here. Tab selects Credential.")
                    }
                } else {
                    self.append(&s)
                }
                return Decision::Stay;
            }
            _ => return Decision::Stay,
        };
        match k {
            Esc => return Decision::Cancel,
            Enter => return Decision::Submit,
            Tab | BackTab | Up | Down => self.field = 1 - self.field,
            F(7) => {
                self.auth = !self.auth;
                self.token.clear()
            }
            F(8) => self.field = 0,
            F(9) => self.field = 1,
            Backspace => {
                if self.field == 0 {
                    self.token.clear();
                    self.endpoint.pop();
                } else {
                    self.token.pop();
                }
            }
            Char(c) => self.append(&c.to_string()),
            _ => {}
        }
        Decision::Stay
    }
    fn append(&mut self, s: &str) {
        if !s.bytes().all(|c| c.is_ascii_graphic()) {
            return;
        }
        if self.field == 0 && self.endpoint.len() + s.len() <= 128 {
            self.token.clear();
            self.endpoint.push_str(s)
        }
        if self.field == 1 && self.token.len() + s.len() <= 8192 {
            self.token.push_str(s);
            self.auth = true
        }
    }
    pub fn draw(&mut self, f: &mut Frame, o: &Options) {
        let r = f.area();
        self.hits.clear();
        if r.width < 80 || r.height < 24 {
            return;
        }
        f.render_widget(Clear, r);
        f.buffer_mut().set_style(r, Style::new().bg(BG).fg(INK));
        let rect = Rect::new((r.width - 74) / 2, (r.height - 18) / 2, 74, 18);
        let area = pane(f, rect, " SL  /  Connect to Service Lasso ".into());
        let line = |y| Rect::new(area.x + 2, area.y + y, area.width - 4, 1);
        f.render_widget("Local Core  ·  HTTP loopback only".fg(CYAN).bold(), line(1));
        let token = if !self.token.is_empty() {
            "••••••••".into()
        } else if !self.auth {
            "Local access · no token".into()
        } else if self.endpoint == o.api {
            format!("Environment · {}", o.token_env)
        } else {
            "Enter token for new target".into()
        };
        for (i, (label, value)) in [("Endpoint", safe(&self.endpoint)), ("Credential", token)]
            .into_iter()
            .enumerate()
        {
            let y = 3 + i as u16 * 3;
            f.render_widget(label.fg(DIM), line(y));
            let a = line(y + 1);
            f.render_widget(
                format!(" {value}{}", if self.field == i { "▏" } else { "" })
                    .fg(INK)
                    .bg(if self.field == i { FOCUS } else { BG }),
                a,
            );
            self.hits.push((a, F(8 + i as u8)));
        }
        f.render_widget(
            "Tab field · Ctrl+U clear · Paste a token only into Credential".fg(DIM),
            line(9),
        );
        f.render_widget(Paragraph::new(self.error.unwrap_or("Credentials stay in memory. Changing endpoint requires fresh credentials or local access.")).wrap(Wrap{trim:true}).fg(if self.error.is_some(){AMBER}else{DIM}),Rect::new(area.x+2,area.y+11,68,2));
        buttons(
            f,
            &mut self.hits,
            line(14),
            &[
                (" Enter Connect ", Enter),
                (" F7 Local / token ", F(7)),
                (" Esc Back ", Esc),
            ],
            Some(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEvent;
    #[test]
    fn endpoint_changes_clear_typed_credentials_and_reject_forwarding() {
        let o = Options {
            api: "http://127.0.0.1:17883".into(),
            token_env: "FIXTURE_TOKEN".into(),
            demo: false,
            mouse: false,
            view: '1',
            focus: false,
            still: false,
            require_token: true,
            connect: true,
        };
        let mut s = Setup::new(&o);
        let tab = Event::Key(KeyEvent::new(Tab, KeyModifiers::NONE));
        s.input(tab.clone());
        s.input(Event::Paste("private-value".into()));
        assert!(!s.token.is_empty());
        s.input(tab);
        s.input(Event::Paste("http://127.0.0.1:17884".into()));
        assert!(s.token.is_empty());
        assert!(s.open(&o).is_err());
        s.input(Event::Paste("private-value".into()));
        assert_eq!(s.endpoint, "http://127.0.0.1:17884");
    }
}
