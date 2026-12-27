//! Current Service Details selection is the only managed-terminal entrypoint.
use super::*;
use crate::managed_terminal::{
    pending::Pending,
    view::{Decision, View as TerminalView},
};
impl App {
    pub(super) fn begin_terminal(&mut self) {
        if self.view != Detail
            || self.details.tab_label() != "Terminal"
            || !self.loaded
            || self.pending
            || self.busy
            || self.error.is_some()
            || self.ops.open
            || self.ops.locked()
            || !self
                .details
                .data
                .as_ref()
                .is_some_and(|d| d.summary.service_id == self.anchor)
        {
            return;
        }
        self.terminal_notice = None;
        self.terminal = Some(TerminalView::new(&self.anchor, self.epoch, self.demo));
    }
    pub fn terminal_active(&self) -> bool {
        self.terminal.is_some()
    }
    pub fn terminal_request(&self) -> Option<Pending> {
        if self.view != Detail
            || !self.loaded
            || self.pending
            || self.busy
            || self.error.is_some()
            || self.ops.open
            || self.ops.locked()
            || !self
                .details
                .data
                .as_ref()
                .is_some_and(|d| d.summary.service_id == self.anchor)
        {
            return None;
        }
        self.terminal.as_ref().and_then(TerminalView::request)
    }
    pub fn terminal_requested(&mut self) {
        if let Some(view) = &mut self.terminal {
            view.requested();
        }
    }
    pub fn poll_terminal(&mut self) -> (bool, bool) {
        if self.terminal.as_ref().is_some_and(|v| {
            !v.current(&self.anchor, self.epoch)
                || self.view != Detail
                || !self.loaded
                || self.error.is_some()
                || self.ops.open
                || self.ops.locked()
                || !self
                    .details
                    .data
                    .as_ref()
                    .is_some_and(|d| d.summary.service_id == self.anchor)
        }) {
            self.close_terminal();
            return (true, false);
        }
        self.terminal
            .as_mut()
            .map_or((false, false), TerminalView::poll)
    }
    pub fn close_terminal(&mut self) {
        if let Some(mut view) = self.terminal.take() {
            self.terminal_notice = view.close();
        }
    }
    pub(super) fn terminal_input(&mut self, event: Event) -> bool {
        let decision = self
            .terminal
            .as_mut()
            .map_or(Decision::Stay, |v| v.input(event));
        match decision {
            Decision::Stay => false,
            Decision::Detach => {
                self.close_terminal();
                self.pending = true;
                false
            }
            Decision::Quit => {
                self.close_terminal();
                true
            }
        }
    }
    pub(super) fn draw_terminal(&mut self, f: &mut Frame) -> bool {
        if let Some(view) = &mut self.terminal {
            view.draw(f, &self.endpoint);
            true
        } else {
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn selected(demo: bool) -> App {
        let mut app = App::new("http://127.0.0.1:1", demo);
        app.view = Detail;
        app.anchor = "api".into();
        app.epoch = 100;
        app.loaded = true;
        app.pending = false;
        app.busy = false;
        let Ok(Data::Detail(detail)) = crate::fixture::load(Query::Detail("api".into())) else {
            panic!("owned detail fixture")
        };
        app.details.data = Some(detail);
        app.details.key(Char('P'));
        app.details.key(Char('t'));
        app
    }
    #[test]
    fn entry_requires_current_loaded_terminal_detail_and_no_draft_or_operation() {
        for case in 0..10 {
            let mut app = selected(false);
            match case {
                0 => app.loaded = false,
                1 => app.pending = true,
                2 => app.busy = true,
                3 => app.error = Some("owned source failure".into()),
                4 => app.details.data = None,
                5 => app.details.data.as_mut().unwrap().summary.service_id = "other".into(),
                6 => app.ops.open = true,
                7 => {
                    app.ops.start("api", LifecycleAction::Start, false);
                    app.ops.open = false;
                }
                8 => app.details.key(Char('l')),
                9 => app.view = List,
                _ => unreachable!(),
            };
            app.begin_terminal();
            assert!(!app.terminal_active());
            assert!(app.terminal_request().is_none());
        }
        let mut app = selected(false);
        assert!(!app.input(Event::Key(crossterm::event::KeyEvent::new(
            Enter,
            KeyModifiers::NONE
        ))));
        assert!(app.terminal_active());
        assert!(app.terminal_request().is_some());
        app.close_terminal();
        assert!(!app.terminal_active());
    }
    #[test]
    fn demo_terminal_keyboard_never_produces_live_reader_work() {
        let mut app = selected(true);
        app.begin_terminal();
        assert!(app.terminal_active());
        for event in [
            Event::Key(crossterm::event::KeyEvent::new(F(2), KeyModifiers::NONE)),
            Event::Key(crossterm::event::KeyEvent::new(Enter, KeyModifiers::NONE)),
            Event::Paste("DO NOT SEND".into()),
        ] {
            assert!(!app.input(event));
            assert!(app.terminal_request().is_none());
        }
        app.small = true;
        assert!(!app.input(Event::Key(crossterm::event::KeyEvent::new(
            Esc,
            KeyModifiers::NONE
        ))));
        assert!(!app.terminal_active());
    }
    #[test]
    fn source_epoch_or_selected_detail_loss_retires_pending_before_dispatch() {
        use crate::terminal_fixtures::*;
        for foreign in [false, true] {
            serve(admitted(), |client| {
                let binding = client.connect().unwrap();
                let mut app = selected(false);
                app.begin_terminal();
                let pending = app.terminal_request().unwrap();
                if foreign {
                    app.details.data.as_mut().unwrap().summary.service_id = "other".into();
                } else {
                    app.epoch += 1;
                }
                assert!(app.poll_terminal().0);
                assert!(!app.terminal_active());
                assert!(!pending.start(client, &binding));
            });
        }
    }
}
