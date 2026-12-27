use super::{Result, TerminalSize};
use crate::{Availability, Error};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Metadata {
    pub(super) service_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub(super) session_id: Option<String>,
    pub(super) generation: String,
    pub(super) availability: Availability,
    pub(super) rows: u16,
    pub(super) cols: u16,
    pub(super) sequence: i64,
    pub(super) closed: bool,
    read_only: bool,
    pub(super) input_allowed: bool,
}
pub(super) fn opaque(value: &str, bytes: usize) -> bool {
    if value.len() != (bytes * 8).div_ceil(6) {
        return false;
    }
    let Ok(raw) = URL_SAFE_NO_PAD.decode(value) else {
        return false;
    };
    let raw = zeroize::Zeroizing::new(raw);
    let canonical = zeroize::Zeroizing::new(URL_SAFE_NO_PAD.encode(raw.as_slice()));
    raw.len() == bytes && canonical.as_str() == value
}

impl Metadata {
    pub(super) fn validate(&self, service: &str) -> Result<()> {
        if self.service_id != service
            || !crate::wire::id(&self.generation)
            || TerminalSize::new(self.rows, self.cols).is_none()
            || !self.read_only
            || self.sequence < 0
            || self.session_id.as_deref().is_some_and(|id| !opaque(id, 24))
            || self.availability.available && (self.session_id.is_none() || self.closed)
            || self.input_allowed && !self.availability.available
        {
            return Err(Error::InvalidResponse.into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Secret(String);
impl Secret {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d).map(Self)
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.0);
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Attach {
    pub(super) service_id: String,
    pub(super) session_id: String,
    pub(super) generation: String,
    pub(super) lease_token: Secret,
    read_only: bool,
    pub(super) expires_at: String,
    pub(super) rows: u16,
    pub(super) cols: u16,
}
impl Attach {
    pub(super) fn validate(&self, service: &str) -> Result<TerminalSize> {
        if self.service_id != service
            || !opaque(&self.session_id, 24)
            || !crate::wire::id(&self.generation)
            || !opaque(self.lease_token.as_str(), 32)
            || !self.read_only
        {
            return Err(Error::InvalidResponse.into());
        }
        TerminalSize::new(self.rows, self.cols).ok_or_else(|| Error::InvalidResponse.into())
    }
}
pub(super) fn deadline(
    raw: &str,
    seconds: u64,
) -> Result<(chrono::DateTime<chrono::Utc>, std::time::Instant)> {
    let now: chrono::DateTime<chrono::Utc> = std::time::SystemTime::now().into();
    deadline_at(raw, seconds, now)
}
fn deadline_at(
    raw: &str,
    seconds: u64,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<(chrono::DateTime<chrono::Utc>, std::time::Instant)> {
    let expires = crate::wire::timestamp(raw)?;
    let remaining = (expires - now)
        .to_std()
        .map_err(|_| Error::InvalidResponse)?;
    if remaining.is_zero() || remaining > std::time::Duration::from_secs(seconds) {
        return Err(Error::InvalidResponse.into());
    }
    let until = std::time::Instant::now()
        .checked_add(remaining)
        .ok_or(Error::InvalidResponse)?;
    Ok((expires, until))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Detached {
    pub(super) service_id: String,
    pub(super) detached: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Frame {
    sequence: i64,
    data_base64_parts: Vec<Secret>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Output {
    service_id: String,
    session_id: String,
    generation: String,
    #[serde(deserialize_with = "crate::wire::rows")]
    frames: Vec<Frame>,
    pub(super) sequence: i64,
    pub(super) latest_sequence: i64,
    retained_start: i64,
    pub(super) gap: bool,
    pub(super) closed: bool,
    pub(super) rows: u16,
    pub(super) cols: u16,
}
impl Output {
    pub(super) fn decode(
        &self,
        service: &str,
        session: &str,
        generation: &str,
        after: i64,
    ) -> Result<Vec<zeroize::Zeroizing<Vec<u8>>>> {
        use base64::engine::general_purpose::STANDARD;
        use zeroize::Zeroizing;
        if self.service_id != service
            || self.session_id != session
            || self.generation != generation
            || TerminalSize::new(self.rows, self.cols).is_none()
            || self.frames.len() > 16
            || self.latest_sequence < after
            || self.retained_start < 1
            || self.retained_start - 1 > self.latest_sequence
            || self.gap != (after < self.retained_start - 1)
            || self.sequence < after
            || self.sequence > self.latest_sequence
        {
            return Err(Error::InvalidResponse.into());
        }
        let mut expected = after.max(self.retained_start - 1);
        let mut total = 0;
        let mut frames = Vec::new();
        for frame in &self.frames {
            expected = expected.checked_add(1).ok_or(Error::InvalidResponse)?;
            if frame.sequence != expected
                || frame.data_base64_parts.is_empty()
                || frame.data_base64_parts.len() > 22
            {
                return Err(Error::InvalidResponse.into());
            }
            let mut decoded = Zeroizing::new(Vec::new());
            for (index, part) in frame.data_base64_parts.iter().enumerate() {
                let part = part.as_str();
                if part.is_empty()
                    || part.len() > 4096
                    || !part.len().is_multiple_of(4)
                    || part.contains(['\r', '\n'])
                    || index + 1 < frame.data_base64_parts.len()
                        && (part.len() != 4096 || part.contains('='))
                {
                    return Err(Error::InvalidResponse.into());
                }
                let raw =
                    Zeroizing::new(STANDARD.decode(part).map_err(|_| Error::InvalidResponse)?);
                let canonical = Zeroizing::new(STANDARD.encode(raw.as_slice()));
                if canonical.as_str() != part || raw.len() > 65536 - total - decoded.len() {
                    return Err(Error::InvalidResponse.into());
                }
                decoded.extend_from_slice(&raw);
            }
            if decoded.is_empty() {
                return Err(Error::InvalidResponse.into());
            }
            total += decoded.len();
            frames.push(decoded);
        }
        if expected != self.sequence
            || self.frames.is_empty() && self.sequence != self.latest_sequence
        {
            return Err(Error::InvalidResponse.into());
        }
        Ok(frames)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct InputPreview {
    service_id: String,
    session_id: String,
    generation: String,
    action_id: String,
    pub(super) plan_id: Secret,
    effects: Vec<String>,
    pub(super) expires_at: String,
    pub(super) confirmation: InputConfirmation,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct InputConfirmation {
    required: bool,
    pub(super) id: Secret,
    pub(super) phrase_key: Secret,
    expires_at: String,
}
impl InputPreview {
    pub(super) fn validate(&self, service: &str, session: &str, generation: &str) -> Result<()> {
        let scoped =
            |value: &str, prefix: &str| value.strip_prefix(prefix).is_some_and(|s| opaque(s, 32));
        let phrase = self
            .confirmation
            .phrase_key
            .as_str()
            .strip_prefix("ENABLE TERMINAL INPUT ");
        if self.service_id != service
            || self.session_id != session
            || self.generation != generation
            || self.action_id != "terminal_input_enable"
            || self.effects != ["enable_terminal_input"]
            || !scoped(self.plan_id.as_str(), "terminal-plan-")
            || !scoped(self.confirmation.id.as_str(), "terminal-confirm-")
            || !self.confirmation.required
            || self.confirmation.expires_at != self.expires_at
            || !phrase.is_some_and(|p| {
                p.len() == 16
                    && p.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
        {
            return Err(Error::InvalidResponse.into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Enabled {
    pub(super) service_id: String,
    pub(super) session_id: String,
    pub(super) generation: String,
    pub(super) controller_token: Secret,
    pub(super) read_only: bool,
    pub(super) expires_at: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Disabled {
    pub(super) service_id: String,
    pub(super) read_only: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct InputResult {
    pub(super) service_id: String,
    pub(super) accepted: bool,
    pub(super) byte_length: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Resized {
    pub(super) service_id: String,
    pub(super) resized: bool,
    pub(super) rows: u16,
    pub(super) cols: u16,
}

#[cfg(test)]
mod deadline_tests {
    #[test]
    fn controller_deadline_exact_bounds_do_not_depend_on_fixture_scheduling() {
        let now = crate::wire::timestamp("2026-12-27T00:00:00.000Z").unwrap();
        for (raw, accepted) in [
            ("2026-12-26T23:59:59.000Z", false),
            ("2026-12-27T00:00:00.000Z", false),
            ("2026-12-27T00:04:59.999Z", true),
            ("2026-12-27T00:05:00.000Z", true),
            ("2026-12-27T00:05:00.001Z", false),
            ("2026-12-27T00:05:01.000Z", false),
        ] {
            assert_eq!(super::deadline_at(raw, 300, now).is_ok(), accepted);
        }
    }
    #[test]
    fn preview_deadline_exact_bounds_do_not_depend_on_fixture_scheduling() {
        let now = crate::wire::timestamp("2026-12-27T00:00:00.000Z").unwrap();
        for (raw, accepted) in [
            ("2026-12-26T23:59:59.000Z", false),
            ("2026-12-27T00:00:00.000Z", false),
            ("2026-12-27T00:00:59.999Z", true),
            ("2026-12-27T00:01:00.000Z", true),
            ("2026-12-27T00:01:00.001Z", false),
            ("2026-12-27T00:01:01.000Z", false),
        ] {
            assert_eq!(super::deadline_at(raw, 60, now).is_ok(), accepted);
        }
    }
}
