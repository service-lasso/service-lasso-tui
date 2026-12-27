use crate::{options::Options, panels::*, source::Reader};
use crossterm::event::{
    Event, KeyCode::*, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use lasso_core::{AuthMode, Client, ConnectionProfiles};
use ratatui::{
    prelude::*,
    widgets::{Clear, Paragraph, Wrap},
};

pub struct Setup {
    pub store: Option<crate::durable::Shared>,
    pub endpoint: String,
    token: String,
    auth: bool,
    oauth: bool,
    allow_env: bool,
    bound_endpoint: String,
    token_env: String,
    pub profiles: Option<ConnectionProfiles>,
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
        let p = o.profiles.as_ref().map(|p| p.current());
        let endpoint = p.map_or_else(|| o.api.clone(), |p| p.url.clone());
        Self {
            store: None,
            endpoint: endpoint.clone(),
            bound_endpoint: endpoint,
            token_env: p.map_or_else(|| o.token_env.clone(), |p| p.token_env.clone()),
            profiles: o.profiles.clone(),
            oauth: p.is_some_and(|p| p.auth_mode == AuthMode::OauthBearer),
            token: String::new(),
            auth: !o.demo && (o.require_token || std::env::var_os(&o.token_env).is_some()),
            allow_env: true,
            field: 0,
            hits: vec![],
            error: None,
        }
    }
    /// Copy connection metadata only; the credential buffer is never cloned.
    pub fn metadata(&self) -> Self {
        Self {
            store: self.store.clone(),
            endpoint: self.endpoint.clone(),
            bound_endpoint: self.bound_endpoint.clone(),
            token_env: self.token_env.clone(),
            profiles: self.profiles.clone(),
            oauth: self.oauth,
            auth: self.auth,
            allow_env: self.allow_env,
            token: String::new(),
            error: None,
            field: 0,
            hits: vec![],
        }
    }
    pub fn connected(&mut self) {
        if !self.token.is_empty() {
            self.allow_env = false;
        }
        self.token.clear();
        self.error = None;
        self.field = 0;
    }
    fn mode(&self) -> AuthMode {
        if self.oauth {
            AuthMode::OauthBearer
        } else {
            AuthMode::LocalAdmin
        }
    }
    fn scopes(&self) -> Vec<String> {
        if self.oauth {
            vec!["service-lasso:read".into()]
        } else {
            vec![]
        }
    }
    pub fn retire(&mut self) {
        self.token.clear();
        self.allow_env = false;
        self.error = Some("Session retired locally. Enter fresh credentials to sign in.");
    }
    pub fn next_profile(&mut self) {
        let Some(profiles) = &mut self.profiles else {
            self.error = Some("No configured profiles.");
            return;
        };
        if profiles.next_profile().is_err() {
            self.error = Some("Profile target or credential reference is invalid.");
            return;
        }
        let p = profiles.current();
        self.endpoint = p.url.clone();
        self.bound_endpoint = p.url.clone();
        self.token_env = p.token_env.clone();
        self.oauth = p.auth_mode == AuthMode::OauthBearer;
        self.auth = true;
        self.allow_env = true;
        self.token.clear();
        self.error = None;
    }
    pub fn open(&self, _o: &Options) -> Result<Reader, &'static str> {
        Client::validate_target(&self.endpoint, self.mode(), &self.scopes())
            .map_err(|_| "Use loopback for local access or verified HTTPS with explicit OAuth.")?;
        let client = if !self.token.is_empty() {
            Client::authenticated(&self.endpoint, &self.token, self.mode(), &self.scopes())
        } else if self.auth {
            if !self.allow_env || self.endpoint != self.bound_endpoint {
                return Err("Enter a fresh credential for this endpoint.");
            }
            let t = std::env::var(&self.token_env)
                .map_err(|_| "Token variable missing. Enter a token or select local access.")?;
            Client::authenticated(&self.endpoint, &t, self.mode(), &self.scopes())
        } else {
            Client::local(&self.endpoint)
        };
        let client = client.map_err(lasso_core::connection_hint)?;
        match &self.store {
            Some(store) => {
                let name = if !self.token.is_empty()
                    || !self.allow_env
                    || self.endpoint != self.bound_endpoint
                {
                    "interactive".to_owned()
                } else {
                    self.profiles
                        .as_ref()
                        .map_or("default", |p| p.current_name())
                        .to_owned()
                };
                Reader::live_with_store(client, Some(store.clone()), Some(name))
            }
            None => Reader::live(client),
        }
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
                    if Client::validate_target(&s, self.mode(), &self.scopes()).is_ok() {
                        self.endpoint = s;
                        self.token.clear()
                    } else {
                        self.error =
                            Some("Paste an admitted address. F4 selects OAuth for remote HTTPS.")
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
                if self.oauth {
                    self.allow_env = false;
                }
                self.oauth = false;
                self.token.clear()
            }
            F(4) => {
                self.oauth = true;
                self.auth = true;
                self.allow_env = false;
                self.token.clear();
            }
            F(2) => self.next_profile(),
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
        if self.field == 0 && self.endpoint.len() + s.len() <= 4096 {
            self.token.clear();
            self.endpoint.push_str(s)
        }
        if self.field == 1 && self.token.len() + s.len() <= 8192 {
            self.token.push_str(s);
            self.auth = true
        }
    }
    pub fn draw(&mut self, f: &mut Frame, _o: &Options) {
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
        let name = self
            .profiles
            .as_ref()
            .map_or("interactive", |p| p.current_name());
        let mode = if self.oauth {
            "OAuth bearer · verified TLS"
        } else {
            "Local Core"
        };
        f.render_widget(format!("{mode} · {}", safe(name)).fg(CYAN).bold(), line(1));
        let token = if !self.token.is_empty() {
            "••••••••".into()
        } else if !self.auth {
            "Local access · no token".into()
        } else if self.allow_env && self.endpoint == self.bound_endpoint {
            format!("Environment · {}", safe(&self.token_env))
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
            "Tab field · Ctrl+U clear · F2 profile · F4 OAuth · F7 local/token".fg(DIM),
            line(9),
        );
        f.render_widget(Paragraph::new(self.error.unwrap_or("Credentials stay in memory. Target changes require fresh credentials. F10 logs out locally.")).wrap(Wrap{trim:true}).fg(if self.error.is_some(){AMBER}else{DIM}),Rect::new(area.x+2,area.y+11,68,2));
        buttons(
            f,
            &mut self.hits,
            line(14),
            &[
                (" Enter Connect ", Enter),
                (" F7 Local / token ", F(7)),
                (" F4 OAuth ", F(4)),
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
    fn local_logout_clears_memory_and_requires_explicit_reauthentication() {
        let o = Options::parse(
            ["--token-env", "ABSENT_PROFILE_TEST"]
                .into_iter()
                .map(std::ffi::OsString::from),
        )
        .unwrap();
        let mut setup = Setup::new(&o);
        setup.token = "private-retired-credential".into();
        setup.retire();
        assert!(setup.token.is_empty() && !setup.allow_env);
        assert_eq!(
            setup.open(&o).err(),
            Some("Enter a fresh credential for this endpoint.")
        );
        setup.input(Event::Key(KeyEvent::new(F(4), KeyModifiers::NONE)));
        assert!(setup.oauth && setup.auth);
        setup.endpoint = "http://remote.example".into();
        assert!(setup.open(&o).is_err());
    }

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
            profiles: None,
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
