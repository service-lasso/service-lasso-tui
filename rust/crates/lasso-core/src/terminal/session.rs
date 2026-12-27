use super::{
    Result, TerminalError, TerminalMetadata, TerminalRetirement, TerminalSize,
    transport::Transport, wire,
};
use crate::Error;
use chrono::{DateTime, Utc};
use std::{
    fmt,
    time::{Instant, SystemTime},
};

/// One private serial network owner, including cancellable metadata/attach.
pub struct TerminalSession {
    pub(super) transport: Transport,
    pub(super) service: String,
}
impl fmt::Debug for TerminalSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private terminal session]")
    }
}
impl TerminalSession {
    pub fn retirement(&self) -> TerminalRetirement {
        self.transport.retirement()
    }
    pub fn check_connection(&self, expected: &crate::Connection) -> Result<()> {
        self.transport.check_connection(expected)
    }
    pub fn metadata(&self) -> Result<TerminalMetadata> {
        let value: wire::Metadata = self
            .transport
            .get(&format!("/services/{}/terminal", self.service))?;
        value.validate(&self.service)?;
        if !self.transport.current() {
            return Err(TerminalError::Stale);
        }
        Ok(TerminalMetadata {
            value,
            actor: self.transport.actor(),
        })
    }
    pub fn attach(self, metadata: TerminalMetadata) -> Result<TerminalViewer> {
        if self.service != metadata.value.service_id
            || !self.transport.actor().0.same_channel(&metadata.actor.0)
            || !metadata.locally_current()
            || !self.transport.current()
        {
            return Err(TerminalError::Stale);
        }
        if !metadata.value.availability.available {
            let code = [
                "authentication_required",
                "permission_denied",
                "confirmation_required",
                "binding_stale",
                "revision_conflict",
                "source_unavailable",
                "source_corrupt",
                "dependency_blocked",
                "ownership_unknown",
                "storage_unavailable",
                "no_mutation_required",
                "not_configured",
                "service_running",
                "service_protected",
                "service_has_dependents",
                "platform_unsupported",
                "unsupported_capability",
            ]
            .into_iter()
            .find(|code| Some(*code) == metadata.value.availability.reason_code.as_deref())
            .ok_or(Error::InvalidResponse)?;
            return Err(TerminalError::Denied(code));
        }
        if metadata.value.closed || metadata.value.session_id.is_none() {
            return Err(TerminalError::Denied("dependency_blocked"));
        }
        let value: wire::Attach = self
            .transport
            .post(&format!("/services/{}/terminal/attach", self.service))?;
        let size = value.validate(&self.service)?;
        let (expires, until) = wire::deadline(&value.expires_at, 900)?;
        let mut viewer = TerminalViewer {
            session: self,
            session_id: value.session_id,
            generation: value.generation,
            token: value.lease_token,
            expires,
            until,
            size,
            closed: false,
            detached: None,
            preview: None,
            controller: None,
        };
        if viewer.session_id
            != metadata
                .value
                .session_id
                .as_deref()
                .expect("available session")
            || viewer.generation != metadata.value.generation
            || !viewer.active()
        {
            let _ = viewer.detach();
            return Err(TerminalError::Stale);
        }
        Ok(viewer)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalCleanup {
    Confirmed,
    LocalOnly,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalOutput {
    pub size: TerminalSize,
    pub sequence: i64,
    pub latest_sequence: i64,
    pub closed: bool,
    pub gap: bool,
}
/// No Clone, serialization or public credential/frame fields. Methods are serial.
pub struct TerminalViewer {
    pub(super) session: TerminalSession,
    pub(super) session_id: String,
    pub(super) generation: String,
    pub(super) token: wire::Secret,
    pub(super) expires: DateTime<Utc>,
    pub(super) until: Instant,
    size: TerminalSize,
    pub(super) closed: bool,
    detached: Option<Result<TerminalCleanup>>,
    pub(super) preview: Option<(wire::InputPreview, Instant)>,
    pub(super) controller: Option<super::control::Controller>,
}
impl fmt::Debug for TerminalViewer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private terminal viewer]")
    }
}
impl TerminalViewer {
    pub(super) fn active(&self) -> bool {
        self.session.transport.current()
            && !self.token.is_empty()
            && Instant::now() < self.until
            && DateTime::<Utc>::from(SystemTime::now()) < self.expires
    }
    pub fn retirement(&self) -> TerminalRetirement {
        self.session.retirement()
    }
    pub fn check_connection(&self, expected: &crate::Connection) -> Result<()> {
        if !self.active() {
            return Err(TerminalError::Stale);
        }
        self.session.transport.check_connection(expected)
    }
    pub fn size(&self) -> TerminalSize {
        self.size
    }
    pub fn closed(&self) -> bool {
        self.closed
    }
    /// Retains the private challenge; this request alone grants no input authority.
    pub fn preview_input(&mut self) -> Result<DateTime<Utc>> {
        self.preview = None;
        if !self.active() || self.closed || self.input_enabled() {
            return Err(TerminalError::Stale);
        }
        let value: wire::InputPreview = self.session.transport.preview(
            &format!("/services/{}/terminal/input/preview", self.session.service),
            &self.token,
        )?;
        value.validate(&self.session.service, &self.session_id, &self.generation)?;
        let (expires, until) = wire::deadline(&value.expires_at, 60)?;
        if expires > self.expires {
            return Err(Error::InvalidResponse.into());
        }
        if !self.active() {
            return Err(TerminalError::Stale);
        }
        self.preview = Some((value, until));
        Ok(expires)
    }
    pub fn read_output(
        &mut self,
        after: i64,
        mut consume: impl FnMut(bool, &[u8]),
    ) -> Result<TerminalOutput> {
        if !self.active() {
            return Err(TerminalError::Stale);
        }
        if !(0..=9007199254740991).contains(&after) {
            return Err(TerminalError::Denied("invalid_request"));
        }
        let value: wire::Output = self.session.transport.get_viewer(
            &format!(
                "/services/{}/terminal/output?after={after}",
                self.session.service
            ),
            &self.token,
        )?;
        let frames = value.decode(
            &self.session.service,
            &self.session_id,
            &self.generation,
            after,
        )?;
        if !self.active() {
            return Err(TerminalError::Stale);
        }
        self.closed = value.closed;
        if self.closed {
            self.clear_control();
        }
        self.size = TerminalSize::new(value.rows, value.cols).expect("admitted geometry");
        if value.gap {
            consume(true, &[]);
        }
        for frame in frames {
            consume(false, &frame);
        }
        Ok(TerminalOutput {
            size: self.size,
            sequence: value.sequence,
            latest_sequence: value.latest_sequence,
            closed: value.closed,
            gap: value.gap,
        })
    }
    /// Immediately closes local authority. Confirmation requires actual Core ACK;
    /// a retired actor never sends its previous credential for cleanup.
    pub fn detach(&mut self) -> Result<TerminalCleanup> {
        if let Some(result) = self.detached {
            return result;
        }
        self.clear_control();
        let token = std::mem::take(&mut self.token);
        self.retirement().retire();
        let result = if token.is_empty() || !self.session.transport.actor_active() {
            Ok(TerminalCleanup::LocalOnly)
        } else {
            self.session
                .transport
                .detach::<wire::Detached>(
                    &format!("/services/{}/terminal", self.session.service),
                    &token,
                )
                .and_then(|value| {
                    if value.service_id == self.session.service && value.detached {
                        Ok(TerminalCleanup::Confirmed)
                    } else {
                        Err(Error::InvalidResponse.into())
                    }
                })
        };
        self.detached = Some(result);
        result
    }
}
impl Drop for TerminalViewer {
    fn drop(&mut self) {
        self.retirement().retire();
    }
}
