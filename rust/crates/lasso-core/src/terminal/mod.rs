//! Transient managed-terminal ownership. No frames or credentials enter generic
//! observation or durable-operation lifetimes.
mod control;
mod session;
mod transport;
mod wire;
use crate::{Availability, Client, Error, SessionRetirement};
pub use session::{TerminalCleanup, TerminalOutput, TerminalSession, TerminalViewer};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct TerminalSize {
    pub rows: u16,
    pub cols: u16,
}
impl TerminalSize {
    pub fn new(rows: u16, cols: u16) -> Option<Self> {
        ((1..=1000).contains(&rows) && (1..=1000).contains(&cols)).then_some(Self { rows, cols })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalError {
    Core(Error),
    Denied(&'static str),
    Stale,
    Confirmation,
    Uncertain,
}
impl From<Error> for TerminalError {
    fn from(value: Error) -> Self {
        Self::Core(value)
    }
}
impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core(error) => f.write_str(&error.to_string().replace("inventory", "terminal")),
            Self::Denied(code) => write!(f, "Terminal request refused · {code}"),
            Self::Stale => f.write_str("Terminal attachment changed or expired · reopen Terminal"),
            Self::Confirmation => f.write_str("Request a fresh terminal input confirmation"),
            Self::Uncertain => {
                f.write_str("Terminal request outcome unconfirmed · do not resend input")
            }
        }
    }
}
impl std::error::Error for TerminalError {}
type Result<T> = std::result::Result<T, TerminalError>;

/// Metadata only. Admission belongs to its original actor session; callers
/// cannot manufacture or retarget this value into attachment authority.
pub struct TerminalMetadata {
    value: wire::Metadata,
    actor: SessionRetirement,
}
impl fmt::Debug for TerminalMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[managed terminal metadata]")
    }
}
impl TerminalMetadata {
    pub fn service_id(&self) -> &str {
        &self.value.service_id
    }
    pub fn session_id(&self) -> Option<&str> {
        self.value.session_id.as_deref()
    }
    pub fn generation(&self) -> &str {
        &self.value.generation
    }
    pub fn availability(&self) -> &Availability {
        &self.value.availability
    }
    pub fn size(&self) -> TerminalSize {
        TerminalSize::new(self.value.rows, self.value.cols).expect("admitted geometry")
    }
    pub fn sequence(&self) -> i64 {
        self.value.sequence
    }
    pub fn closed(&self) -> bool {
        self.value.closed
    }
    pub fn input_allowed(&self) -> bool {
        self.value.input_allowed
    }
    pub fn locally_current(&self) -> bool {
        !*self.actor.0.borrow()
    }
}
/// Attachment-local cancellation. It never retires the shared actor or grants
/// remote revocation; private cleanup still obeys the original actor retirement.
#[derive(Clone)]
pub struct TerminalRetirement(tokio::sync::watch::Sender<bool>);
impl TerminalRetirement {
    pub fn retire(&self) {
        self.0.send_replace(true);
    }
    pub fn retired(&self) -> bool {
        *self.0.borrow()
    }
}
impl fmt::Debug for TerminalRetirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[terminal local retirement]")
    }
}
impl Client {
    pub fn terminal_session(&self, service: &str) -> Result<TerminalSession> {
        if !crate::wire::service_id(service) {
            return Err(Error::Configuration.into());
        }
        Ok(TerminalSession {
            transport: transport::Transport::new(self)?,
            service: service.to_owned(),
        })
    }
    pub fn terminal_metadata(&self, service: &str) -> Result<TerminalMetadata> {
        self.terminal_session(service)?.metadata()
    }
}
