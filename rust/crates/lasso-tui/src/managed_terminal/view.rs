//! Managed-terminal UI owns only its private handle and public status metadata.
use super::{
    keys,
    owner::{Action, Phase},
    pending::Pending,
};
use crate::panels::{AMBER, BG, CYAN, DIM, GREEN, INK, PANEL, safe};
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use lasso_core::{Error, TerminalCleanup, TerminalError, TerminalSize};
use ratatui::{prelude::*, widgets::Paragraph};
use zeroize::Zeroize;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    Stay,
    Detach,
    Quit,
}
pub(crate) struct View {
    pending: Option<Pending>,
    service: String,
    epoch: u64,
    requested: bool,
    demo: bool,
    seen: u64,
    waiting: Option<(Action, u64)>,
    size: Option<TerminalSize>,
    sent_size: Option<TerminalSize>,
    warning: Option<&'static str>,
    small: bool,
}
impl View {
    pub fn new(service: &str, epoch: u64, demo: bool) -> Self {
        Self {
            pending: (!demo).then(|| Pending::new(service, epoch)),
            service: service.into(),
            epoch,
            requested: false,
            demo,
            seen: u64::MAX,
            waiting: None,
            size: None,
            sent_size: None,
            warning: None,
            small: false,
        }
    }
    pub fn current(&self, service: &str, epoch: u64) -> bool {
        self.service == service && self.epoch == epoch
    }
    pub fn request(&self) -> Option<Pending> {
        self.pending
            .as_ref()
            .filter(|p| !self.requested && p.snapshot().phase == Phase::Opening)
            .cloned()
    }
    pub fn requested(&mut self) {
        self.requested = true;
    }
    fn command(&mut self, action: Action) -> bool {
        let Some(pending) = &self.pending else {
            return false;
        };
        if !pending.command(action) {
            return false;
        }
        self.waiting = Some((action, pending.snapshot().issued));
        true
    }
    pub fn resize(&mut self, width: u16, height: u16) {
        self.small = width < 80 || height < 24;
        self.size = TerminalSize::new(
            height.saturating_sub(6).clamp(1, 80),
            width.saturating_sub(2).clamp(1, 240),
        );
        if self.small
            && self
                .pending
                .as_ref()
                .is_some_and(|p| matches!(p.snapshot().phase, Phase::Control | Phase::Preview))
        {
            self.command(Action::Disable);
            self.warning = Some("Input disabled · enlarge the terminal and confirm again");
        }
    }
    /// Metadata only; private cells never become a UI completion value.
    pub fn poll(&mut self) -> (bool, bool) {
        let Some(pending) = &self.pending else {
            return (false, false);
        };
        let snapshot = pending.snapshot();
        if snapshot.epoch != self.epoch {
            pending.retire();
            return (true, false);
        }
        if snapshot.phase != Phase::Control {
            self.sent_size = None;
        }
        let changed = self.seen != snapshot.version;
        self.seen = snapshot.version;
        if self.waiting.is_some_and(|(_, id)| snapshot.completed >= id)
            || matches!(
                snapshot.phase,
                Phase::Failed | Phase::Closed | Phase::Detached
            )
        {
            self.waiting = None;
        }
        if snapshot.phase == Phase::Control
            && !self.small
            && self.waiting.is_none()
            && self.sent_size != self.size
            && let Some(size) = self.size
            && pending.resize(size)
        {
            self.waiting = Some((Action::Resize, pending.snapshot().issued));
            self.sent_size = Some(size);
        }
        (
            changed,
            matches!(
                snapshot.error,
                Some(TerminalError::Core(Error::Authentication))
            ),
        )
    }
    pub fn input(&mut self, mut event: Event) -> Decision {
        if let Event::Resize(width, height) = event {
            self.resize(width, height);
            return Decision::Stay;
        }
        let decision = self.key(&event);
        if let Event::Paste(text) = &mut event {
            text.zeroize();
        }
        decision
    }
    fn key(&mut self, event: &Event) -> Decision {
        if let Event::Key(key) = event
            && key.kind != KeyEventKind::Release
        {
            if key.modifiers.contains(KeyModifiers::CONTROL)
                && matches!(key.code, KeyCode::Char('c' | 'C'))
            {
                return Decision::Quit;
            }
            if key.code == KeyCode::Esc && key.modifiers == KeyModifiers::NONE
                // Legacy Unix byte 0x1d is Ctrl+5 in crossterm; enhanced
                // keyboard protocols report Ctrl+]. Both are the host detach.
                || matches!(key.code, KeyCode::Char(']' | '5'))
                    && key.modifiers == KeyModifiers::CONTROL
            {
                return Decision::Detach;
            }
            if self.small {
                return Decision::Stay;
            }
            if key.modifiers == KeyModifiers::NONE && key.code == KeyCode::F(2) {
                let Some(pending) = &self.pending else {
                    return Decision::Stay;
                };
                let snapshot = pending.snapshot();
                if matches!(self.waiting, Some((Action::Disable, _))) {
                    return Decision::Stay;
                }
                if matches!(snapshot.phase, Phase::Control | Phase::Preview)
                    || matches!(self.waiting, Some((Action::Preview | Action::Enable, _)))
                {
                    self.command(Action::Disable);
                } else if self.waiting.is_none()
                    && snapshot.phase == Phase::ReadOnly
                    && snapshot.input_allowed
                    && self.command(Action::Preview)
                {
                    self.warning = None;
                }
                return Decision::Stay;
            }
            if key.modifiers == KeyModifiers::NONE
                && key.code == KeyCode::Enter
                && self.waiting.is_none()
                && let Some(pending) = &self.pending
                && pending.snapshot().phase == Phase::Preview
            {
                if pending
                    .snapshot()
                    .preview_expires
                    .is_some_and(|expires| expires > std::time::SystemTime::now().into())
                {
                    self.command(Action::Enable);
                } else {
                    self.command(Action::Disable);
                    self.warning =
                        Some("Input confirmation expired · request a fresh confirmation");
                }
                return Decision::Stay;
            }
        }
        if !self.small
            && let Some(pending) = &self.pending
            && pending.snapshot().phase == Phase::Control
            && keys::bytes(event).is_some()
        {
            self.warning = if pending.input(event) {
                None
            } else {
                Some("Terminal input is busy · wait before typing again")
            };
        }
        Decision::Stay
    }
    pub fn close(&mut self) -> Option<&'static str> {
        self.waiting = None;
        let pending = self.pending.take()?;
        pending.retire();
        let result = pending.close();
        (result.attached && result.cleanup != Some(TerminalCleanup::Confirmed))
            .then_some("Local terminal closed · Core did not confirm detach")
    }
    pub fn draw(&mut self, f: &mut Frame, endpoint: &str) {
        let r = f.area();
        self.resize(r.width, r.height);
        f.buffer_mut().set_style(r, Style::default().fg(INK).bg(BG));
        if self.small {
            f.render_widget(
                Paragraph::new("Resize to 80 × 24 · Esc detaches · Ctrl+C exits")
                    .fg(AMBER)
                    .centered(),
                Rect::new(0, r.height / 2, r.width, 1),
            );
            return;
        }
        let snapshot = self.pending.as_ref().map(Pending::snapshot);
        let mode = match snapshot.map(|s| s.phase) {
            None => {
                if self.demo {
                    "SIMULATION · Live Core required · no attachment"
                } else {
                    "Local terminal closed"
                }
            }
            Some(Phase::Opening) => "Opening read-only attachment…",
            Some(Phase::ReadOnly) => "Read-only",
            Some(Phase::Preview) => "Confirm terminal input and process resize",
            Some(Phase::Control) => "Input enabled",
            Some(Phase::Closed) => {
                if snapshot.is_some_and(|s| s.catching_up) {
                    "Closed · reading final output"
                } else {
                    "Closed · final output"
                }
            }
            Some(Phase::Failed) => "Unavailable",
            Some(Phase::Detached) => "Local terminal closed",
        };
        f.render_widget(
            Line::from(format!(
                " ◆ {} · {}",
                safe(endpoint),
                if self.demo { "SIMULATION" } else { "LIVE" }
            ))
            .fg(CYAN)
            .bg(PANEL),
            Rect::new(0, 0, r.width, 1),
        );
        f.render_widget(
            Line::from(format!(" {} · Terminal", safe(&self.service))).fg(DIM),
            Rect::new(0, 1, r.width, 1),
        );
        f.render_widget(
            Line::from(format!(" {mode}"))
                .fg(if snapshot.is_some_and(|s| s.phase == Phase::Control) {
                    GREEN
                } else {
                    INK
                })
                .bold(),
            Rect::new(0, 2, r.width, 1),
        );
        let warning = snapshot
            .and_then(|s| s.error)
            .map(|e| e.to_string())
            .or_else(|| self.warning.map(str::to_owned))
            .or_else(|| {
                snapshot
                    .filter(|s| s.gap)
                    .map(|_| "Some earlier output was discarded by Core".into())
            });
        if let Some(warning) = warning {
            f.render_widget(
                Line::from(format!(" {}", safe(&warning))).fg(AMBER),
                Rect::new(0, 3, r.width, 1),
            );
        }
        if let Some(pending) = &self.pending {
            pending.visit(
                r.width.saturating_sub(2) as usize,
                r.height.saturating_sub(6) as usize,
                |row, col, cell| {
                    if cell.width <= 0
                        || col + cell.width as usize > r.width.saturating_sub(2) as usize
                    {
                        return;
                    }
                    let mut style = Style::default().fg(INK).bg(BG);
                    if cell.style.foreground > 0 {
                        style = style.fg(Color::Indexed(cell.style.foreground - 1));
                    }
                    if cell.style.background > 0 {
                        style = style.bg(Color::Indexed(cell.style.background - 1));
                    }
                    if cell.style.bold {
                        style = style.add_modifier(Modifier::BOLD);
                    }
                    if cell.style.inverse {
                        style = style.add_modifier(Modifier::REVERSED);
                    }
                    f.render_widget(
                        Span::styled(cell.text.as_str(), style),
                        Rect::new(col as u16 + 1, row as u16 + 4, cell.width as u16, 1),
                    );
                },
            );
        }
        let hints = if self.waiting.is_some() {
            " Working… · F2 cancels input access"
        } else {
            match snapshot.map(|s| s.phase) {
                Some(Phase::Preview) => " Enter enable input and resize · F2 cancel",
                Some(Phase::Control) => " Typing/paste reaches the service · F2 disable input",
                Some(Phase::ReadOnly) if snapshot.is_some_and(|s| s.input_allowed) => {
                    " F2 request input and resize confirmation"
                }
                _ => " Read-only output",
            }
        };
        f.render_widget(
            Line::from(hints).fg(CYAN),
            Rect::new(0, r.height - 2, r.width, 1),
        );
        f.render_widget(
            Line::from(" Esc or Ctrl+] detach · service keeps running · Ctrl+C quit").fg(DIM),
            Rect::new(0, r.height - 1, r.width, 1),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal_fixtures::*;
    use crossterm::event::KeyEvent;
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};
    use std::{
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };
    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }
    fn frame(view: &mut View, w: u16, h: u16) -> Buffer {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| view.draw(f, "http://127.0.0.1:1")).unwrap();
        term.backend().buffer().clone()
    }
    fn text(buffer: &Buffer) -> String {
        buffer.content.iter().map(|c| c.symbol()).collect()
    }
    fn until(mut ready: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(3);
        while !ready() {
            assert!(Instant::now() < end, "private view deadline");
            thread::sleep(Duration::from_millis(2));
        }
    }
    #[test]
    fn demo_keys_never_create_a_live_start_and_small_escape_still_detaches() {
        for (w, h) in [(80, 24), (120, 36)] {
            let mut view = View::new("demo", 90, true);
            assert!(view.current("demo", 90));
            assert!(!view.current("other", 90));
            assert!(!view.current("demo", 91));
            let screen = text(&frame(&mut view, w, h));
            assert!(screen.contains("SIMULATION") && screen.contains("Live Core required"));
            for event in [
                key(KeyCode::F(2)),
                key(KeyCode::Enter),
                Event::Paste("NEVER SEND".into()),
            ] {
                assert!(view.input(event) == Decision::Stay);
                assert!(view.request().is_none());
            }
            view.input(Event::Resize(20, 5));
            assert!(view.input(key(KeyCode::Esc)) == Decision::Detach);
            assert!(
                view.input(Event::Key(KeyEvent::new(
                    KeyCode::Char(']'),
                    KeyModifiers::CONTROL
                ))) == Decision::Detach
            );
            assert!(
                view.input(Event::Key(KeyEvent::new(
                    KeyCode::Char('c'),
                    KeyModifiers::CONTROL
                ))) == Decision::Quit
            );
            assert!(view.close().is_none());
        }
    }
    #[test]
    fn typed_output_renders_owned_cells_and_never_renders_host_effects_or_leases() {
        for (w, h) in [(80, 24), (120, 36)] {
            let (seen, wait) = mpsc::sync_channel(1);
            let mut steps = admitted();
            steps.extend([
                raw_get("/reconciliation-context", context()),
                get(),
                open(attach()),
                raw_get("/reconciliation-context", context()),
                delayed(
                    page(
                        0,
                        output(
                            0,
                            b"\x1b[32;1mPRIVATE FRAME\x1b[0m\x1b]52;c;DO-NOT-DISPLAY\x07",
                        ),
                    ),
                    move || {
                        seen.send(()).unwrap();
                    },
                ),
                close(),
            ]);
            serve(steps, |client| {
                let binding = client.connect().unwrap();
                let mut view = View::new("demo", 91, false);
                let pending = view.request().unwrap();
                assert!(pending.start(client, &binding));
                view.requested();
                wait.recv_timeout(Duration::from_secs(3)).unwrap();
                until(|| {
                    view.poll();
                    text(&frame(&mut view, w, h)).contains("PRIVATE FRAME")
                });
                let buffer = frame(&mut view, w, h);
                let screen = text(&buffer);
                assert!(!screen.contains("DO-NOT-DISPLAY") && !screen.contains(&key_string()));
                assert_eq!(buffer[(1, 4)].fg, Color::Indexed(2));
                assert!(buffer[(1, 4)].modifier.contains(Modifier::BOLD));
                assert!(view.input(key(KeyCode::Esc)) == Decision::Detach);
                assert!(view.close().is_none());
                let after = text(&frame(&mut view, w, h));
                assert!(!after.contains("PRIVATE FRAME") && !after.contains("SIMULATION"));
            });
        }
    }
    fn key_string() -> String {
        crate::terminal_fixtures::key(8, 32)
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.close();
    }
}
#[cfg(test)]
mod drop_tests {
    use super::*;
    #[test]
    fn both_legacy_and_enhanced_control_bracket_detach_even_when_small() {
        for code in [KeyCode::Char(']'), KeyCode::Char('5')] {
            let mut view = View::new("demo", 103, false);
            view.resize(40, 10);
            assert!(matches!(
                view.input(Event::Key(crossterm::event::KeyEvent::new(
                    code,
                    KeyModifiers::CONTROL
                ))),
                Decision::Detach
            ));
        }
    }
    use crate::terminal_fixtures::*;
    use std::{sync::mpsc, time::Duration};
    #[test]
    fn dropping_ui_joins_and_closes_even_with_a_stale_start_handle() {
        let (seen, wait) = mpsc::sync_channel(1);
        let mut steps = admitted();
        steps.extend([
            raw_get("/reconciliation-context", context()),
            get(),
            open(attach()),
            raw_get("/reconciliation-context", context()),
            delayed(page(0, output(0, b"PRIVATE DROP CELLS")), move || {
                seen.send(()).unwrap();
            }),
            close(),
        ]);
        serve(steps, |client| {
            let binding = client.connect().unwrap();
            let mut view = View::new("demo", 102, false);
            let pending = view.request().unwrap();
            assert!(pending.start(client, &binding));
            view.requested();
            wait.recv_timeout(Duration::from_secs(3)).unwrap();
            drop(view);
            assert_eq!(pending.snapshot().cleanup, Some(TerminalCleanup::Confirmed));
            assert!(!pending.start(client, &binding));
        });
    }
}
