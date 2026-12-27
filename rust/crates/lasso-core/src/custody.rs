//! Existing private Go custody format. Decoding never proves native exclusion.
use base64::{
    Engine,
    engine::{GeneralPurpose, GeneralPurposeConfig},
};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::{error::Error as StdError, fmt, sync::Arc};
const SLOT: usize = 65_536;
const HEADER: usize = 48;
const LIMIT: u64 = 9_007_199_254_740_991;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Failure {
    Invalid,
    Unresolved,
}
struct PrivateCause {
    _original: Box<dyn StdError + Send + Sync>,
}
impl fmt::Display for PrivateCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Private custody decoding failed")
    }
}
impl fmt::Debug for PrivateCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateCustodyCause")
    }
}
impl StdError for PrivateCause {}
#[derive(Clone)]
pub struct SavedCustodyError {
    failure: Failure,
    cause: Option<Arc<PrivateCause>>,
}
impl fmt::Display for SavedCustodyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.failure == Failure::Unresolved {
            "Local operation custody is unresolved; preserve recovery evidence"
        } else {
            "Local operation custody is incompatible; preserve recovery evidence"
        })
    }
}
impl fmt::Debug for SavedCustodyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateCustodyError")
    }
}
impl StdError for SavedCustodyError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.cause.as_ref().map(|c| c as &dyn StdError)
    }
}
impl SavedCustodyError {
    pub fn unresolved(&self) -> bool {
        self.failure == Failure::Unresolved
    }
}
fn bad() -> SavedCustodyError {
    SavedCustodyError {
        failure: Failure::Invalid,
        cause: None,
    }
}
fn cause(e: impl StdError + Send + Sync + 'static) -> SavedCustodyError {
    SavedCustodyError {
        failure: Failure::Invalid,
        cause: Some(Arc::new(PrivateCause {
            _original: Box::new(e),
        })),
    }
}
#[derive(Deserialize, Serialize)]
struct Unsigned(Box<serde_json::value::RawValue>);
impl Unsigned {
    fn value(&self) -> Result<u64, SavedCustodyError> {
        self.0.get().parse().map_err(cause)
    }
}
#[derive(Deserialize, Serialize)]
struct Signed(Box<serde_json::value::RawValue>);
impl Signed {
    fn value(&self) -> Result<i64, SavedCustodyError> {
        self.0.get().parse().map_err(cause)
    }
}
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct NativeIdentity {
    platform: String,
    kind: String,
    identity_known: bool,
    handle: Unsigned,
    device: Unsigned,
    inode: Unsigned,
    volume: Unsigned,
    file_index_high: Unsigned,
    file_index_low: Unsigned,
    mode: Unsigned,
    attributes: Unsigned,
    file_size_high: Unsigned,
    file_size_low: Unsigned,
    last_write_high: Unsigned,
    last_write_low: Unsigned,
    size: Signed,
    modified_seconds: Signed,
    modified_nanoseconds: Signed,
    changed_seconds: Signed,
    changed_nanoseconds: Signed,
}
impl NativeIdentity {
    fn validate(&self) -> Result<(), SavedCustodyError> {
        if self.platform.len() > 16384 || self.kind.len() > 16384 {
            return Err(bad());
        };
        for value in [
            &self.handle,
            &self.device,
            &self.inode,
            &self.volume,
            &self.file_index_high,
            &self.file_index_low,
            &self.mode,
            &self.attributes,
            &self.file_size_high,
            &self.file_size_low,
            &self.last_write_high,
            &self.last_write_low,
        ] {
            value.value()?;
        }
        for value in [
            &self.size,
            &self.modified_seconds,
            &self.modified_nanoseconds,
            &self.changed_seconds,
            &self.changed_nanoseconds,
        ] {
            value.value()?;
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Cause {
    kind: String,
    owner: NativeIdentity,
    message: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct IdentityMismatch {
    owner: NativeIdentity,
    observed: NativeIdentity,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct BodyMismatch {
    owner: NativeIdentity,
    #[serde(deserialize_with = "nullable")]
    expected: Option<String>,
    #[serde(deserialize_with = "nullable")]
    observed: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Write {
    owner: NativeIdentity,
    requested_bytes: Signed,
    written_bytes: Signed,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Presence {
    owner: NativeIdentity,
    observed: NativeIdentity,
    expected_present: bool,
    observed_present: bool,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Prepared,
    Settled,
    Poisoned,
    ReadyToRelease,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Effect {
    Unchanged,
    ReplacementApplied,
    ClearApplied,
    Unresolved,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Cleanup {
    Released,
    Unresolved,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    version: Unsigned,
    generation: Unsigned,
    phase: Phase,
    identity: NativeIdentity,
    exclusion_identity: NativeIdentity,
    original_known: bool,
    #[serde(deserialize_with = "nullable")]
    original: Option<String>,
    #[serde(deserialize_with = "nullable")]
    replacement: Option<String>,
    effect: Effect,
    cleanup: Cleanup,
    causes: Vec<Cause>,
    #[serde(deserialize_with = "nullable")]
    identity_mismatches: Option<Vec<IdentityMismatch>>,
    #[serde(deserialize_with = "nullable")]
    body_mismatches: Option<Vec<BodyMismatch>>,
    #[serde(deserialize_with = "nullable")]
    writes: Option<Vec<Write>>,
    #[serde(deserialize_with = "nullable")]
    presence: Option<Vec<Presence>>,
    #[serde(skip)]
    decoded_original: Option<Vec<u8>>,
    #[serde(skip)]
    generation_value: u64,
    #[serde(skip)]
    decoded_replacement: Option<Vec<u8>>,
}
fn bytes(value: Option<&str>, maximum: usize) -> Result<Option<Vec<u8>>, SavedCustodyError> {
    let Some(value) = value else { return Ok(None) };
    if value.len() > 16384 {
        return Err(bad());
    }
    let filtered: Vec<_> = value
        .bytes()
        .filter(|b| !matches!(b, b'\r' | b'\n'))
        .collect();
    let engine = GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true),
    );
    let decoded = engine.decode(filtered).map_err(cause)?;
    if decoded.len() > maximum {
        return Err(bad());
    }
    Ok(Some(decoded))
}
impl Record {
    fn validate(&mut self) -> Result<(), SavedCustodyError> {
        self.decoded_original = bytes(self.original.as_deref(), 4096)?;
        self.decoded_replacement = bytes(self.replacement.as_deref(), 4096)?;
        self.generation_value = self.generation.value()?;
        self.identity.validate()?;
        self.exclusion_identity.validate()?;
        if self.version.value()? != 1
            || self.generation_value == 0
            || self.generation_value > LIMIT
            || !self.identity.identity_known
            || !self.exclusion_identity.identity_known
            || !self.original_known && self.original.is_some()
            || self.causes.len() > 128
            || self.phase == Phase::ReadyToRelease
                && (self.effect == Effect::Unresolved || self.cleanup != Cleanup::Released)
        {
            return Err(bad());
        }
        for c in &self.causes {
            c.owner.validate()?;
            if c.kind.len() > 128 || c.message.len() > 4096 {
                return Err(bad());
            }
        }
        let count = self.identity_mismatches.as_ref().map_or(0, Vec::len)
            + self.body_mismatches.as_ref().map_or(0, Vec::len)
            + self.writes.as_ref().map_or(0, Vec::len)
            + self.presence.as_ref().map_or(0, Vec::len);
        if count > 128 {
            return Err(bad());
        }
        for m in self.identity_mismatches.iter().flatten() {
            m.owner.validate()?;
            m.observed.validate()?;
        }
        for m in self.body_mismatches.iter().flatten() {
            m.owner.validate()?;
            bytes(m.expected.as_deref(), 4096)?;
            bytes(m.observed.as_deref(), 4097)?;
        }
        for w in self.writes.iter().flatten() {
            w.owner.validate()?;
            w.requested_bytes.value()?;
            w.written_bytes.value()?;
        }
        for p in self.presence.iter().flatten() {
            p.owner.validate()?;
            p.observed.validate()?;
            let _ = (p.expected_present, p.observed_present);
        }
        Ok(())
    }
}
fn slot(raw: &[u8]) -> Result<Option<Record>, SavedCustodyError> {
    if raw.len() != SLOT {
        return Err(bad());
    }
    if raw.iter().all(|b| *b == 0) {
        return Ok(None);
    }
    if &raw[..8] != b"SLARC001" || raw[12..16] != [0; 4] {
        return Err(bad());
    }
    let length = u32::from_le_bytes(raw[8..12].try_into().map_err(|_| bad())?) as usize;
    if length == 0 || length > SLOT - HEADER {
        return Err(bad());
    }
    let body = &raw[HEADER..HEADER + length];
    if Sha256::digest(body)[..] != raw[16..48] || raw[HEADER + length..].iter().any(|b| *b != 0) {
        return Err(bad());
    }
    let mut record: Record = serde_json::from_slice(body).map_err(cause)?;
    record.validate()?;
    Ok(Some(record))
}
/// A decoded format snapshot, not a file owner or publication/cleanup grant.
/// A later native layer must prove original handle identity and last exclusion release.
pub struct SavedCustody {
    original: Vec<u8>,
    record: Option<Record>,
}
impl fmt::Debug for SavedCustody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private retained custody]")
    }
}
impl SavedCustody {
    pub fn decode(raw: &[u8]) -> Result<Self, SavedCustodyError> {
        if raw.is_empty() {
            return Ok(Self {
                original: vec![],
                record: None,
            });
        }
        if raw.len() != 2 * SLOT {
            return Err(bad());
        }
        // Never fall back around an invalid/torn nonempty slot.
        let first = slot(&raw[..SLOT])?;
        let second = slot(&raw[SLOT..])?;
        let selected = match (first, second) {
            (Some(a), Some(b)) => {
                if a.generation_value.abs_diff(b.generation_value) != 1 {
                    return Err(bad());
                }
                Some(if a.generation_value > b.generation_value {
                    a
                } else {
                    b
                })
            }
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        };
        if selected
            .as_ref()
            .is_some_and(|r| r.phase != Phase::ReadyToRelease)
        {
            return Err(SavedCustodyError {
                failure: Failure::Unresolved,
                cause: None,
            });
        }
        Ok(Self {
            original: raw.to_vec(),
            record: selected,
        })
    }
    pub fn original_custody_bytes(&self) -> &[u8] {
        &self.original
    }
    pub fn generation(&self) -> Option<u64> {
        self.record.as_ref().map(|r| r.generation_value)
    }
    /// Journal/preimage agreement only; never substitutes for native admission.
    pub fn current_record_matches(&self, current: Option<&[u8]>) -> bool {
        let Some(r) = &self.record else { return true };
        if !r.original_known {
            return false;
        }
        let expected = match r.effect {
            Effect::Unchanged => r.decoded_original.as_deref(),
            Effect::ReplacementApplied => r.decoded_replacement.as_deref(),
            Effect::ClearApplied => None,
            Effect::Unresolved => return false,
        };
        current.unwrap_or_default() == expected.unwrap_or_default()
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod native;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use native::{
    NativeCustodyOwner, NativeOwnerError, NativePreparedRecord, NativePublicationEffect,
    NativeSavedRecord,
};

#[cfg(windows)]
#[path = "custody/windows_native.rs"]
mod windows_native;
#[cfg(windows)]
pub use windows_native::{
    WindowsCustodyOwner, WindowsOwnerError, WindowsPreparedRecord, WindowsPublicationEffect,
    WindowsSavedRecord,
};
