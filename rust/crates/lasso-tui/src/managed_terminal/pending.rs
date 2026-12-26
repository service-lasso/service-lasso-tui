//! Private start handoff. Attachments never enter completion messages.
use super::{
    owner::{Action, Owner, Phase, Snapshot},
    screen::Cell,
};
use crossterm::event::Event;
use lasso_core::{Client, Connection, TerminalError, TerminalSize};
use std::sync::{Arc, Mutex, MutexGuard};
struct State {
    retired: bool,
    started: bool,
    owner: Option<Owner>,
    last: Snapshot,
}
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    match state.lock() {
        Ok(state) => state,
        Err(error) => {
            let mut state = error.into_inner();
            state.retired = true;
            state.last.phase = Phase::Failed;
            state.last.error = Some(TerminalError::Stale);
            if let Some(owner) = &state.owner {
                owner.retire();
            }
            state
        }
    }
}
#[derive(Clone)]
pub(crate) struct Pending {
    state: Arc<Mutex<State>>,
    service: String,
    epoch: u64,
}
impl Pending {
    pub(crate) fn new(service: &str, epoch: u64) -> Self {
        Self {
            service: service.into(),
            epoch,
            state: Arc::new(Mutex::new(State {
                retired: false,
                started: false,
                owner: None,
                last: Snapshot {
                    epoch,
                    version: 0,
                    issued: 0,
                    completed: 0,
                    phase: Phase::Opening,
                    input_allowed: false,
                    attached: false,
                    gap: false,
                    catching_up: false,
                    preview_expires: None,
                    cleanup: None,
                    error: None,
                },
            })),
        }
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn service(&self) -> &str {
        &self.service
    }
    /// Reader alone supplies its original admitted context and actor Client.
    pub fn start(&self, client: &Client, binding: &Connection) -> bool {
        let mut state = lock(&self.state);
        if state.retired || state.started {
            return false;
        }
        state.started = true;
        let owner = client.terminal_session(&self.service).and_then(|session| {
            Owner::spawn_bound(session, binding.clone(), self.epoch)
                .map_err(|_| TerminalError::Core(lasso_core::Error::Unavailable))
        });
        match owner {
            Ok(owner) => {
                state.owner = Some(owner);
                true
            }
            Err(error) => {
                state.retired = true;
                state.last.phase = Phase::Failed;
                state.last.error = Some(error);
                false
            }
        }
    }
    pub fn refuse(&self, error: TerminalError) {
        let mut state = lock(&self.state);
        if !state.retired {
            state.retired = true;
            state.started = true;
            state.last.phase = Phase::Failed;
            state.last.error = Some(error);
            if let Some(owner) = &state.owner {
                owner.retire();
            }
        }
    }
    pub(super) fn snapshot(&self) -> Snapshot {
        let state = lock(&self.state);
        if state.retired {
            state.last
        } else {
            state.owner.as_ref().map_or(state.last, Owner::snapshot)
        }
    }
    pub(super) fn command(&self, action: Action) -> bool {
        let state = lock(&self.state);
        !state.retired && state.owner.as_ref().is_some_and(|o| o.command(action))
    }
    pub(super) fn input(&self, event: &Event) -> bool {
        let state = lock(&self.state);
        !state.retired && state.owner.as_ref().is_some_and(|o| o.input(event))
    }
    pub(super) fn resize(&self, size: TerminalSize) -> bool {
        let state = lock(&self.state);
        !state.retired && state.owner.as_ref().is_some_and(|o| o.resize(size))
    }
    pub(super) fn visit(
        &self,
        width: usize,
        height: usize,
        consume: impl FnMut(usize, usize, &Cell),
    ) {
        let state = lock(&self.state);
        if !state.retired
            && let Some(owner) = &state.owner
        {
            owner.visit(width, height, consume);
        }
    }
    pub(super) fn retire(&self) {
        let mut state = lock(&self.state);
        state.retired = true;
        state.last.phase = Phase::Detached;
        if let Some(owner) = &state.owner {
            owner.retire();
        }
    }
    pub(super) fn close(&self) -> Snapshot {
        let owner = {
            let mut state = lock(&self.state);
            state.retired = true;
            state.last.phase = Phase::Detached;
            if let Some(owner) = &state.owner {
                owner.retire();
            }
            state.owner.take()
        };
        if let Some(mut owner) = owner {
            let joined = owner.join();
            let mut last = owner.snapshot();
            if !joined {
                last.phase = Phase::Failed;
                last.error = Some(TerminalError::Stale);
            }
            lock(&self.state).last = last;
        }
        lock(&self.state).last
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        if Arc::strong_count(&self.state) == 1 {
            self.close();
        }
    }
}
