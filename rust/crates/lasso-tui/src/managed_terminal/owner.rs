//! One serial network thread and one private locked screen/input lifetime.
use super::{
    keys,
    screen::{Cell, Screen},
};
use chrono::{DateTime, Utc};
use crossterm::event::Event;
use lasso_core::{
    TerminalCleanup, TerminalError, TerminalRetirement, TerminalSession, TerminalSize,
    TerminalViewer,
};
use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{self, RecvTimeoutError, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Opening,
    ReadOnly,
    Preview,
    Control,
    Closed,
    Failed,
    Detached,
}
/// The only outcome visible outside this owner is metadata, never private I/O.
#[derive(Clone, Copy)]
pub(super) struct Snapshot {
    pub epoch: u64,
    pub version: u64,
    pub issued: u64,
    pub completed: u64,
    pub phase: Phase,
    pub input_allowed: bool,
    pub attached: bool,
    pub gap: bool,
    pub catching_up: bool,
    pub preview_expires: Option<DateTime<Utc>>,
    pub cleanup: Option<TerminalCleanup>,
    pub error: Option<TerminalError>,
}
struct State {
    disable_requested: Option<u64>,
    retired: bool,
    screen: Option<Screen>,
    input: keys::Queue,
    size: TerminalSize,
    snapshot: Snapshot,
}
impl State {
    fn discard(&mut self) {
        self.input.clear();
        self.screen = None;
        self.snapshot.preview_expires = None;
    }
    fn changed(&mut self) {
        self.snapshot.version = self.snapshot.version.saturating_add(1);
    }
}
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    match state.lock() {
        Ok(s) => s,
        Err(e) => {
            let mut s = e.into_inner();
            s.retired = true;
            s.discard();
            s.snapshot.phase = Phase::Failed;
            s.snapshot.error = Some(TerminalError::Stale);
            s.changed();
            s
        }
    }
}
#[derive(Clone, Copy)]
pub(super) enum Action {
    Preview,
    Enable,
    Disable,
    Input,
    Resize,
}
#[derive(Clone, Copy)]
struct Command {
    id: u64,
    action: Action,
}
pub(super) struct Owner {
    state: Arc<Mutex<State>>,
    retirement: TerminalRetirement,
    commands: SyncSender<Command>,
    worker: Option<JoinHandle<()>>,
}
impl Owner {
    /// Call only after the current admitted Reader context/selection check.
    #[cfg(test)]
    pub fn spawn(session: TerminalSession, epoch: u64) -> std::io::Result<Self> {
        Self::spawn_inner(session, None, epoch)
    }
    pub fn spawn_bound(
        session: TerminalSession,
        binding: lasso_core::Connection,
        epoch: u64,
    ) -> std::io::Result<Self> {
        Self::spawn_inner(session, Some(binding), epoch)
    }
    fn spawn_inner(
        session: TerminalSession,
        binding: Option<lasso_core::Connection>,
        epoch: u64,
    ) -> std::io::Result<Self> {
        let retirement = session.retirement();
        let (commands, receiver) = mpsc::sync_channel(1);
        let state = Arc::new(Mutex::new(State {
            disable_requested: None,
            retired: false,
            screen: None,
            input: keys::Queue::default(),
            size: TerminalSize::new(24, 80).unwrap(),
            snapshot: Snapshot {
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
        }));
        let shared = state.clone();
        let worker = thread::Builder::new()
            .name("private-terminal".into())
            .spawn(move || {
                let result = (|| {
                    if let Some(binding) = &binding {
                        session.check_connection(binding)?;
                    }
                    let metadata = session.metadata()?;
                    let input_allowed = metadata.input_allowed();
                    let mut viewer = session.attach(metadata)?;
                    lock(&shared).snapshot.attached = true;
                    if let Some(binding) = &binding
                        && let Err(error) = viewer.check_connection(binding)
                    {
                        let cleanup = viewer.detach();
                        lock(&shared).snapshot.cleanup = cleanup.ok();
                        return Err(error);
                    }

                    {
                        let mut s = lock(&shared);
                        if !s.retired {
                            s.screen = Some(Screen::new(
                                viewer.size().rows as usize,
                                viewer.size().cols as usize,
                            ));
                            s.snapshot.input_allowed = input_allowed;
                            s.snapshot.phase = Phase::ReadOnly;
                            s.changed();
                        }
                    }
                    let mut cursor = 0;
                    let mut catching_up = false;
                    loop {
                        if lock(&shared).retired {
                            break;
                        }
                        let timeout = if catching_up {
                            Duration::ZERO
                        } else {
                            Duration::from_millis(200)
                        };
                        let requested_disable = lock(&shared).disable_requested;
                        let action = if let Some(id) = requested_disable {
                            Some(Command {
                                id,
                                action: Action::Disable,
                            })
                        } else {
                            match receiver.recv_timeout(timeout) {
                                Ok(a) => Some(a),
                                Err(RecvTimeoutError::Timeout) => None,
                                Err(RecvTimeoutError::Disconnected) => break,
                            }
                        };
                        if lock(&shared).retired {
                            break;
                        }
                        let mut completed = action.map_or(0, |c| c.id);
                        let result = match action.map(|c| c.action) {
                            Some(Action::Preview) => viewer.preview_input().map(|expires| {
                                let mut s = lock(&shared);
                                if !s.retired {
                                    s.snapshot.preview_expires = Some(expires);
                                    s.snapshot.phase = Phase::Preview;
                                }
                            }),
                            Some(Action::Enable) => viewer.enable_input(),
                            Some(Action::Disable) => {
                                let mut s = lock(&shared);
                                s.input.clear();
                                s.snapshot.preview_expires = None;
                                s.snapshot.phase = Phase::ReadOnly;
                                drop(s);
                                while receiver.try_recv().is_ok() {}
                                let result = viewer.disable_input().map(|_| ());
                                lock(&shared).disable_requested = None;
                                result
                            }
                            Some(Action::Resize) => {
                                let size = lock(&shared).size;
                                viewer.resize(size).map(|_| {
                                    let mut s = lock(&shared);
                                    if !s.retired
                                        && let Some(screen) = &mut s.screen
                                    {
                                        screen.resize(size.rows as usize, size.cols as usize);
                                    }
                                })
                            }
                            Some(Action::Input) => Self::flush(&mut viewer, &shared),
                            None => {
                                if lock(&shared).input.pending() {
                                    Self::flush(&mut viewer, &shared)
                                } else {
                                    viewer
                                        .read_output(cursor, |gap, raw| {
                                            let mut s = lock(&shared);
                                            if s.retired {
                                                return;
                                            }
                                            if gap {
                                                if let Some(screen) = &mut s.screen {
                                                    screen.reset();
                                                }
                                                s.snapshot.gap = true;
                                            }
                                            if let Some(screen) = &mut s.screen {
                                                screen.feed(raw);
                                            }
                                        })
                                        .map(|output| {
                                            cursor = output.sequence;
                                            catching_up = output.sequence < output.latest_sequence;
                                            let mut s = lock(&shared);
                                            if !s.retired {
                                                if let Some(screen) = &mut s.screen {
                                                    screen.resize(
                                                        output.size.rows as usize,
                                                        output.size.cols as usize,
                                                    );
                                                }
                                                s.snapshot.catching_up = catching_up;
                                                if output.closed {
                                                    s.input.clear();
                                                    s.snapshot.phase = Phase::Closed;
                                                }
                                            }
                                        })
                                }
                            }
                        };
                        let requested_disable = lock(&shared).disable_requested;
                        let result = if let Some(id) = requested_disable {
                            completed = completed.max(id);
                            {
                                let mut s = lock(&shared);
                                s.input.clear();
                                s.snapshot.preview_expires = None;
                                s.snapshot.phase = Phase::ReadOnly;
                            }
                            while receiver.try_recv().is_ok() {}
                            let disabled = viewer.disable_input().map(|_| ());
                            lock(&shared).disable_requested = None;
                            result.and(disabled)
                        } else {
                            result
                        };
                        {
                            let mut s = lock(&shared);
                            if !s.retired {
                                s.snapshot.completed = s.snapshot.completed.max(completed);
                                if let Err(e) = result {
                                    s.input.clear();
                                    s.snapshot.preview_expires = None;
                                    s.snapshot.phase = Phase::Failed;
                                    s.snapshot.error = Some(e);
                                    s.screen = None;
                                    s.retired = true;
                                } else if viewer.input_enabled() {
                                    s.snapshot.phase = Phase::Control;
                                    s.snapshot.preview_expires = None;
                                } else if !matches!(
                                    s.snapshot.phase,
                                    Phase::Preview | Phase::Closed
                                ) {
                                    s.snapshot.phase = Phase::ReadOnly;
                                    s.snapshot.preview_expires = None;
                                }
                                s.changed();
                            }
                        }
                        if lock(&shared).retired || viewer.closed() && !catching_up {
                            break;
                        }
                    }
                    let cleanup = viewer.detach();
                    let mut s = lock(&shared);
                    s.snapshot.cleanup = cleanup.ok();
                    if s.snapshot.error.is_none() {
                        s.snapshot.error = cleanup.err();
                    }
                    if !s.retired && cleanup != Ok(TerminalCleanup::Confirmed) {
                        // A closed page precedes detach. Source/actor retirement or
                        // uncertain cleanup cannot leave its private cells active.
                        s.retired = true;
                        s.discard();
                        s.snapshot.phase = Phase::Failed;
                        s.snapshot.error.get_or_insert(TerminalError::Stale);
                    }
                    s.changed();
                    Ok::<(), TerminalError>(())
                })();
                if let Err(error) = result {
                    let mut s = lock(&shared);
                    if !s.retired {
                        s.retired = true;
                        s.discard();
                        s.snapshot.phase = Phase::Failed;
                        s.snapshot.error = Some(error);
                        s.changed();
                    }
                }
            })?;
        Ok(Self {
            state,
            retirement,
            commands,
            worker: Some(worker),
        })
    }
    fn flush(viewer: &mut TerminalViewer, state: &Mutex<State>) -> Result<(), TerminalError> {
        let raw = {
            let mut s = lock(state);
            if s.retired {
                return Err(TerminalError::Stale);
            }
            s.input.take()
        };
        if raw.is_empty() {
            Ok(())
        } else {
            viewer.input(&raw)
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        lock(&self.state).snapshot
    }
    pub fn command(&self, action: Action) -> bool {
        let mut s = lock(&self.state);
        if s.retired {
            return false;
        }
        if s.disable_requested.is_some() {
            return matches!(action, Action::Disable);
        }
        if s.snapshot.issued > s.snapshot.completed && !matches!(action, Action::Disable) {
            return false;
        }
        let allowed = match action {
            Action::Preview => s.snapshot.input_allowed && s.snapshot.phase == Phase::ReadOnly,
            Action::Enable => s.snapshot.phase == Phase::Preview,
            Action::Disable => matches!(
                s.snapshot.phase,
                Phase::ReadOnly | Phase::Preview | Phase::Control
            ),
            Action::Input | Action::Resize => s.snapshot.phase == Phase::Control,
        };
        if !allowed {
            return false;
        }
        let Some(id) = s.snapshot.issued.checked_add(1) else {
            return false;
        };
        let sent = self.commands.try_send(Command { id, action }).is_ok();
        if !sent && !matches!(action, Action::Disable) {
            return false;
        }
        s.snapshot.issued = id;
        if matches!(action, Action::Disable) {
            s.input.clear();
            s.snapshot.preview_expires = None;
            s.snapshot.phase = Phase::ReadOnly;
            s.disable_requested = Some(id);
        }
        s.changed();
        true
    }
    pub fn input(&self, event: &Event) -> bool {
        let mut s = lock(&self.state);
        if s.retired || s.snapshot.phase != Phase::Control || !s.input.push(event) {
            return false;
        }
        let _ = self.commands.try_send(Command {
            id: 0,
            action: Action::Input,
        });
        true
    }
    pub fn resize(&self, size: TerminalSize) -> bool {
        let mut s = lock(&self.state);
        if s.retired {
            return false;
        }
        s.size = size;
        drop(s);
        self.command(Action::Resize)
    }
    pub fn visit(&self, width: usize, height: usize, consume: impl FnMut(usize, usize, &Cell)) {
        let s = lock(&self.state);
        if !s.retired
            && let Some(screen) = &s.screen
        {
            screen.visit(width, height, consume);
        }
    }
    pub fn retire(&self) {
        self.retirement.retire();
        let mut s = lock(&self.state);
        s.retired = true;
        s.discard();
        s.snapshot.phase = Phase::Detached;
        s.changed();
    }
    pub fn join(&mut self) -> bool {
        self.retire();
        self.worker
            .take()
            .is_none_or(|worker| worker.join().is_ok())
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        self.join();
    }
}

#[cfg(test)]
#[path = "owner_tests.rs"]
mod tests;
