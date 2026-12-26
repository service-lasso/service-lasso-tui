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
    value.len() == (bytes * 8).div_ceil(6)
        && URL_SAFE_NO_PAD
            .decode(value)
            .is_ok_and(|raw| raw.len() == bytes && URL_SAFE_NO_PAD.encode(raw) == value)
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
