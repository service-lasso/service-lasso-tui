//! Explicit serial input authority, never a durable operation.
use super::{Result, TerminalCleanup, TerminalError, TerminalSize, TerminalViewer, wire};
use crate::Error;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use std::time::{Instant, SystemTime};
pub(super) struct Controller {
    token: wire::Secret,
    expires: DateTime<Utc>,
    until: Instant,
}
impl TerminalViewer {
    pub(super) fn clear_control(&mut self) {
        self.preview = None;
        self.controller = None;
    }
    pub fn input_enabled(&self) -> bool {
        self.active()
            && !self.closed
            && self.controller.as_ref().is_some_and(|c| {
                Instant::now() < c.until && DateTime::<Utc>::from(SystemTime::now()) < c.expires
            })
    }
    fn control_path(&self, suffix: &str) -> String {
        format!("/services/{}/terminal/{suffix}", self.session.service)
    }
    /// A separate explicit action consumes the approval before any request.
    pub fn enable_input(&mut self) -> Result<()> {
        let preview = self.preview.take();
        if !self.active() || self.closed || self.input_enabled() {
            return Err(TerminalError::Stale);
        }
        let (preview, until) = preview.ok_or(TerminalError::Confirmation)?;
        if Instant::now() >= until {
            return Err(TerminalError::Confirmation);
        }
        let (expires, _) =
            wire::deadline(&preview.expires_at, 60).map_err(|_| TerminalError::Confirmation)?;
        if expires > self.expires {
            return Err(TerminalError::Confirmation);
        }
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            plan_id: &'a str,
            confirmation_id: &'a str,
            confirmation_response: &'a str,
        }
        let body = Body {
            plan_id: preview.plan_id.as_str(),
            confirmation_id: preview.confirmation.id.as_str(),
            confirmation_response: preview.confirmation.phrase_key.as_str(),
        };
        let result = (|| {
            let value: wire::Enabled = self.session.transport.control(
                &self.control_path("input/enable"),
                &self.token,
                None,
                &body,
                false,
            )?;
            let (expires, until) = wire::deadline(&value.expires_at, 300)?;
            if value.service_id != self.session.service
                || value.session_id != self.session_id
                || value.generation != self.generation
                || value.read_only
                || !wire::opaque(value.controller_token.as_str(), 32)
                || value.controller_token.as_str() == self.token.as_str()
                || expires > self.expires
            {
                return Err(Error::InvalidResponse.into());
            }
            if !self.active() {
                return Err(TerminalError::Stale);
            }
            self.controller = Some(Controller {
                token: value.controller_token,
                expires,
                until,
            });
            Ok(())
        })();
        if result.is_err() {
            let _ = self.disable_input();
        }
        result.map_err(unconfirmed)
    }
    /// Local authority is cleared first; retired actors never send old credentials.
    pub fn disable_input(&mut self) -> Result<TerminalCleanup> {
        self.clear_control();
        if self.token.is_empty() || !self.session.transport.actor_active() {
            return Ok(TerminalCleanup::LocalOnly);
        }
        #[derive(serde::Serialize)]
        struct Empty {}
        let value: wire::Disabled = self.session.transport.control(
            &self.control_path("input/disable"),
            &self.token,
            None,
            &Empty {},
            true,
        )?;
        if value.service_id != self.session.service || !value.read_only {
            return Err(Error::InvalidResponse.into());
        }
        Ok(TerminalCleanup::Confirmed)
    }
    pub fn input(&mut self, data: &[u8]) -> Result<()> {
        if !self.input_enabled() {
            self.clear_control();
            return Err(TerminalError::Denied("permission_denied"));
        }
        if data.is_empty() || data.len() > 48000 {
            return Err(TerminalError::Denied("invalid_request"));
        }
        let encoded = zeroize::Zeroizing::new(STANDARD.encode(data));
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            data_base64: &'a str,
        }
        let result = (|| {
            let value: wire::InputResult = self.session.transport.control(
                &self.control_path("input"),
                &self.token,
                Some(&self.controller.as_ref().expect("admitted controller").token),
                &Body {
                    data_base64: &encoded,
                },
                false,
            )?;
            if value.service_id != self.session.service
                || !value.accepted
                || value.byte_length != data.len()
            {
                return Err(Error::InvalidResponse.into());
            }
            if !self.input_enabled() {
                return Err(TerminalError::Stale);
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = self.disable_input();
        }
        result.map_err(unconfirmed)
    }
    pub fn resize(&mut self, size: TerminalSize) -> Result<()> {
        if !self.input_enabled() {
            self.clear_control();
            return Err(TerminalError::Denied("permission_denied"));
        }
        if TerminalSize::new(size.rows, size.cols).is_none() {
            return Err(TerminalError::Denied("invalid_request"));
        }
        let result = (|| {
            let value: wire::Resized = self.session.transport.control(
                &self.control_path("resize"),
                &self.token,
                Some(&self.controller.as_ref().expect("admitted controller").token),
                &size,
                false,
            )?;
            if value.service_id != self.session.service
                || !value.resized
                || value.rows != size.rows
                || value.cols != size.cols
            {
                return Err(Error::InvalidResponse.into());
            }
            if !self.input_enabled() {
                return Err(TerminalError::Stale);
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = self.disable_input();
        }
        result.map_err(unconfirmed)
    }
}

fn unconfirmed(error: TerminalError) -> TerminalError {
    match error {
        TerminalError::Core(Error::Unavailable | Error::Timeout | Error::InvalidResponse) => {
            TerminalError::Uncertain
        }
        other => other,
    }
}
