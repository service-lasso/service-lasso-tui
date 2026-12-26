//! Original private preparation and explicit local metadata transactions.
use super::*;
use crate::SavedOperation;
use crate::custody::{HEADER, LIMIT, Record, SLOT, slot};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
#[cfg(test)]
type PublicationHook = fn(&str) -> Result<(), SavedCustodyError>;
struct RollbackFailure {
    _primary: SavedCustodyError,
    _rollback: SavedCustodyError,
}
impl fmt::Display for RollbackFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Private publication and rollback failed")
    }
}
impl fmt::Debug for RollbackFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateRollbackFailure")
    }
}
impl StdError for RollbackFailure {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&self._primary)
    }
}
fn combined(primary: SavedCustodyError, rollback: SavedCustodyError) -> SavedCustodyError {
    SavedCustodyError {
        failure: Failure::Unresolved,
        cause: Some(Arc::new(PrivateCause {
            _original: Box::new(RollbackFailure {
                _primary: primary,
                _rollback: rollback,
            }),
        })),
    }
}
const PUBLICATION: &str = "operation-reconciliation.json.publication";
const RECORD: &str = "operation-reconciliation.json";
pub(super) struct JournalAttempt {
    _slot: Option<usize>,
    _kind: &'static str,
    _name: String,
    _file: usize,
    _raw: Vec<u8>,
    _written: usize,
    _readback: Vec<u8>,
    _read: usize,
    _initialized: bool,
    _synced: bool,
}
fn identity(file: &Held, kind: &str) -> Result<Value, SavedCustodyError> {
    let actual = Identity::metadata(&file.file.metadata().map_err(native_cause)?);
    if !file.identity()?.same_object(&actual) {
        return Err(unresolved());
    }
    Ok(json!({"Platform":"linux","Kind":kind,"IdentityKnown":true,
        "Handle":file.fd()? as u64,"Device":actual.dev,"Inode":actual.ino,
        "Volume":0,"FileIndexHigh":0,"FileIndexLow":0,"Mode":actual.mode,
        "Attributes":0,"FileSizeHigh":0,"FileSizeLow":0,"LastWriteHigh":0,"LastWriteLow":0,
        "Size":i64::try_from(actual.size).map_err(cause)?,"ModifiedSeconds":actual.modified.0,"ModifiedNanoseconds":actual.modified.1,
        "ChangedSeconds":actual.changed.0,"ChangedNanoseconds":actual.changed.1}))
}
fn strict_file(owner: &mut Owner, index: usize, name: &str) -> Result<(), SavedCustodyError> {
    owner.validate()?;
    let held = &owner.handles[index];
    held.fd()?;
    let actual = Identity::metadata(&held.file.metadata().map_err(native_cause)?);
    if !held.identity()?.same_object(&actual)
        || !actual.regular
        || actual.nlink != 1
        || actual.uid != unsafe { libc::geteuid() }
        || actual.mode & 0o7777 != 0o600
    {
        return Err(unresolved());
    }
    let observed = named(
        owner.fd(owner.primary.ok_or_else(unresolved)?)?,
        &CString::new(name).map_err(cause)?,
    )?;
    if !actual.same_named(&observed) {
        owner.mismatches.push((actual.object(), observed));
        return Err(unresolved());
    }
    Ok(())
}
fn marker_identity(owner: &mut Owner, index: usize) -> Result<(), SavedCustodyError> {
    owner.validate()?;
    let held = &owner.handles[index];
    held.fd()?;
    let actual = Identity::metadata(&held.file.metadata().map_err(native_cause)?);
    if actual.regular
        || actual.uid != unsafe { libc::geteuid() }
        || actual.mode & 0o7777 != 0o700
        || !held.identity()?.same_object(&actual)
    {
        return Err(unresolved());
    }
    let observed = named(
        owner.fd(owner.primary.ok_or_else(unresolved)?)?,
        &CString::new(PUBLICATION).map_err(cause)?,
    )?;
    if !actual.same_named(&observed) {
        owner.mismatches.push((actual.object(), observed));
        return Err(unresolved());
    }
    Ok(())
}
fn sized_write_guard(owner: &mut Owner, marker: Option<usize>) -> Result<(), SavedCustodyError> {
    write_guard(owner, marker)?;
    let custody = owner.custody.ok_or_else(unresolved)?;
    if owner.handles[custody]
        .file
        .metadata()
        .map_err(native_cause)?
        .len()
        != (SLOT * 2) as u64
    {
        return Err(unresolved());
    }
    Ok(())
}
fn write_guard(owner: &mut Owner, marker: Option<usize>) -> Result<(), SavedCustodyError> {
    owner.writable_file()?;
    match marker {
        Some(index) => marker_identity(owner, index),
        None => owner.no_existing_markers(),
    }
}

/// An explicit local metadata intent, without accepted-root cleanup authority.
/// Drop before successful settlement preserves exclusion and recovery evidence.
pub struct NativePreparedRecord {
    reader: NativeSavedRecord,
    original: Option<Vec<u8>>,
    current: Option<Vec<u8>>,
    effect: &'static str,
    publication: Option<publication::Publication>,
    #[cfg(test)]
    publication_hook: Option<PublicationHook>,
    replacement: Vec<u8>,
    clearing: bool,
    target: Option<usize>,
    marker: Option<usize>,
    generation: u64,
    slot: usize,
    dirty: bool,
    result: Option<Result<(), NativeOwnerError>>,
}
impl fmt::Debug for NativePreparedRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private prepared native record]")
    }
}
impl NativePreparedRecord {
    pub fn prepare(
        directory: &Path,
        expected: Option<&[u8]>,
        replacement: &[u8],
    ) -> Result<Self, NativeOwnerError> {
        let replacement_value =
            SavedOperation::decode(replacement).map_err(|e| report(cause(e), None))?;
        if replacement_value.is_legacy() {
            return Err(report(unresolved(), None));
        }
        Self::inspect_intent(directory, expected, replacement, false)
    }
    /// Prepares exact-byte removal only; semantic postconditions belong to the caller.
    pub fn prepare_clear(directory: &Path, expected: &[u8]) -> Result<Self, NativeOwnerError> {
        SavedOperation::decode(expected).map_err(|e| report(cause(e), None))?;
        Self::inspect_intent(directory, Some(expected), &[], true)
    }
    fn inspect_intent(
        directory: &Path,
        expected: Option<&[u8]>,
        replacement: &[u8],
        clearing: bool,
    ) -> Result<Self, NativeOwnerError> {
        let reader = NativeSavedRecord::open(directory)?;
        Self::from_reader(reader, expected, replacement, clearing)
    }
    /// Continues under the exact original exclusions held across a backend call.
    pub fn prepare_held(
        mut reader: NativeSavedRecord,
        replacement: &[u8],
    ) -> Result<Self, NativeOwnerError> {
        let invalid = match SavedOperation::decode(replacement) {
            Ok(value) if !value.is_legacy() => None,
            Ok(_) => Some(unresolved()),
            Err(e) => Some(cause(e)),
        };
        if let Some(primary) = invalid {
            let cleanup = reader.close().err().map(cause);
            return Err(report(primary, cleanup));
        }
        let original = reader.record().map(|r| r.original_record_bytes().to_vec());
        Self::from_reader(reader, original.as_deref(), replacement, false)
    }
    fn from_reader(
        reader: NativeSavedRecord,
        expected: Option<&[u8]>,
        replacement: &[u8],
        clearing: bool,
    ) -> Result<Self, NativeOwnerError> {
        let original = reader.record().map(|r| r.original_record_bytes().to_vec());
        let target = original.as_ref().map(|_| {
            reader
                .owner
                .inner
                .as_ref()
                .expect("live original owner")
                .handles
                .len()
                - 1
        });
        let mut this = Self {
            reader,
            current: original.clone(),
            original,
            effect: "unchanged",
            publication: None,
            #[cfg(test)]
            publication_hook: None,
            replacement: replacement.to_vec(),
            clearing,
            target,
            marker: None,
            generation: 0,
            slot: 1,
            dirty: false,
            result: None,
        };
        if this.original.as_deref() != expected {
            return Err(this.fail(unresolved()));
        }
        let result = this.start();
        match result {
            Ok(()) => Ok(this),
            Err(error) => Err(this.fail(error)),
        }
    }
    fn point(&mut self, _phase: &str) -> Result<(), SavedCustodyError> {
        #[cfg(test)]
        if let Some(hook) = self.publication_hook {
            return hook(_phase);
        }
        Ok(())
    }
    fn owner(&mut self) -> Result<&mut Owner, SavedCustodyError> {
        self.reader
            .owner
            .inner
            .as_deref_mut()
            .ok_or_else(unresolved)
    }
    fn marker_matches(&mut self) -> Result<(), SavedCustodyError> {
        let index = self.marker.ok_or_else(unresolved)?;
        marker_identity(self.owner()?, index)
    }
    fn original_matches(&mut self) -> Result<(), SavedCustodyError> {
        let target = self.target;
        let expected = self.current.clone();
        let owner = self.owner()?;
        owner.record_observation = None;
        owner.record_absence = None;
        owner.validate()?;
        let parent = owner.primary.ok_or_else(unresolved)?;
        let name = CString::new(RECORD).map_err(cause)?;
        match target {
            None => match named(owner.fd(parent)?, &name) {
                Err(e) if super::record::absent(&e) => {
                    owner.record_absence = Some(e);
                    Ok(())
                }
                Err(e) => Err(e),
                Ok(object) => {
                    owner.marker_observations.push(MarkerObservation {
                        _name: RECORD,
                        _present: Some(object),
                        _absence: None,
                    });
                    Err(unresolved())
                }
            },
            Some(index) => {
                strict_file(owner, index, RECORD)?;
                let before = Identity::metadata(
                    &owner.handles[index].file.metadata().map_err(native_cause)?,
                );
                let expected = expected.ok_or_else(unresolved)?;
                let mut raw = vec![0; expected.len() + 1];
                let mut read = 0;
                let outcome = loop {
                    match owner.handles[index]
                        .file
                        .read_at(&mut raw[read..], read as u64)
                    {
                        Ok(0) => break Ok(()),
                        Ok(n) => {
                            read += n;
                            if read == raw.len() {
                                break Err(unresolved());
                            }
                        }
                        Err(e) => break Err(native_cause(e)),
                    }
                };
                let after = owner.handles[index]
                    .file
                    .metadata()
                    .map(|m| Identity::metadata(&m))
                    .map_err(native_cause);
                let agrees = read == expected.len() && raw[..read] == expected;
                let frozen = after.as_ref().is_ok_and(|a| before.frozen(a));
                owner.record_observation = Some(Arc::new(ReadObservation {
                    _before: before,
                    _after: after.as_ref().ok().copied(),
                    _buffer: raw,
                    _confirmed_prefix: read,
                    _attempted: true,
                }));
                outcome?;
                after?;
                if !agrees || !frozen {
                    return Err(unresolved());
                }
                strict_file(owner, index, RECORD)
            }
        }
    }
    fn start(&mut self) -> Result<(), SavedCustodyError> {
        self.original_matches()?;
        let snapshot = self.owner()?.snapshot()?;
        self.generation = snapshot.generation().unwrap_or(0);
        if self.generation > LIMIT - 3 {
            return Err(unresolved());
        }
        if !snapshot.original.is_empty() {
            let first = slot(&snapshot.original[..SLOT])?;
            self.slot = if first
                .as_ref()
                .is_some_and(|r| r.generation_value == self.generation)
            {
                0
            } else {
                1
            }
        }
        self.owner()?.writable_file()?;
        self.owner()?.no_existing_markers()?;
        let parent = self.owner()?.primary.ok_or_else(unresolved)?;
        let name = CString::new(PUBLICATION).map_err(cause)?;
        native(unsafe { libc::mkdirat(self.owner()?.fd(parent)?, name.as_ptr(), 0o700) })?;
        self.dirty = true;
        let fd = native(unsafe {
            libc::openat(
                self.owner()?.fd(parent)?,
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        })?;
        self.marker = Some(self.owner()?.add(fd)?);
        self.marker_matches()?;
        native(unsafe { libc::fsync(self.owner()?.fd(parent)?) })?;
        self.original_matches()?;
        self.write_phase("prepared")
    }
    fn write_phase(&mut self, phase: &str) -> Result<(), SavedCustodyError> {
        self.point(phase)?;
        self.original_matches()?;
        if self.marker.is_some() {
            self.marker_matches()?
        }
        let original = self.original.as_deref().map(|b| STANDARD.encode(b));
        let replacement = (!self.clearing).then(|| STANDARD.encode(&self.replacement));
        let effect = self.effect;
        let generation = self.generation + 1;
        let next = 1 - self.slot;
        let marker = self.marker;
        let owner = self.owner()?;
        write_guard(owner, marker)?;
        let custody = owner.custody.ok_or_else(unresolved)?;
        let parent = owner.primary.ok_or_else(unresolved)?;
        let body=serde_json::to_vec(&json!({"version":1,"generation":generation,"phase":phase,
            "identity":identity(&owner.handles[custody],"custody")?,"exclusionIdentity":identity(&owner.handles[parent],"parent")?,
            "originalKnown":true,"original":original,"replacement":replacement,"effect":effect,"cleanup":"released",
            "causes":[],"identityMismatches":null,"bodyMismatches":null,"writes":null,"presence":null})).map_err(cause)?;
        let mut record: Record = serde_json::from_slice(&body).map_err(cause)?;
        record.validate()?;
        if body.len() > SLOT - HEADER {
            return Err(unresolved());
        }
        let mut raw = vec![0; SLOT];
        raw[..8].copy_from_slice(b"SLARC001");
        raw[8..12].copy_from_slice(&(body.len() as u32).to_le_bytes());
        raw[16..48].copy_from_slice(&Sha256::digest(&body));
        raw[48..48 + body.len()].copy_from_slice(&body);
        owner.journal_attempts.push(Arc::new(JournalAttempt {
            _slot: Some(next),
            _kind: "journal-slot",
            _name: NAME.to_owned(),
            _file: custody,
            _raw: raw,
            _written: 0,
            _readback: vec![0; SLOT],
            _read: 0,
            _initialized: false,
            _synced: false,
        }));
        let attempt = owner.journal_attempts.len() - 1;
        if owner.handles[custody]
            .file
            .metadata()
            .map_err(native_cause)?
            .len()
            == 0
        {
            write_guard(owner, marker)?;
            owner.handles[custody]
                .file
                .set_len((SLOT * 2) as u64)
                .map_err(native_cause)?;
            Arc::get_mut(&mut owner.journal_attempts[attempt])
                .ok_or_else(unresolved)?
                ._initialized = true;
            write_guard(owner, marker)?;
            owner.handles[custody]
                .file
                .sync_all()
                .map_err(native_cause)?;
        }
        loop {
            sized_write_guard(owner, marker)?;
            let observation = &owner.journal_attempts[attempt];
            let offset = observation._written;
            if offset == SLOT {
                break;
            }
            let written = owner.handles[custody]
                .file
                .write_at(&observation._raw[offset..], (next * SLOT + offset) as u64)
                .map_err(native_cause)?;
            if written == 0 {
                return Err(unresolved());
            }
            Arc::get_mut(&mut owner.journal_attempts[attempt])
                .ok_or_else(unresolved)?
                ._written += written;
        }
        sized_write_guard(owner, marker)?;
        owner.handles[custody]
            .file
            .sync_all()
            .map_err(native_cause)?;
        Arc::get_mut(&mut owner.journal_attempts[attempt])
            .ok_or_else(unresolved)?
            ._synced = true;
        loop {
            sized_write_guard(owner, marker)?;
            let observation =
                Arc::get_mut(&mut owner.journal_attempts[attempt]).ok_or_else(unresolved)?;
            if observation._read == SLOT {
                break;
            }
            let read = owner.handles[custody]
                .file
                .read_at(
                    &mut observation._readback[observation._read..],
                    (next * SLOT + observation._read) as u64,
                )
                .map_err(native_cause)?;
            if read == 0 {
                return Err(unresolved());
            }
            observation._read += read;
        }
        let observed = &owner.journal_attempts[attempt];
        if observed._raw != observed._readback {
            return Err(unresolved());
        }
        sized_write_guard(owner, marker)?;
        self.generation = generation;
        self.slot = next;
        Ok(())
    }
    fn fail(&mut self, primary: SavedCustodyError) -> NativeOwnerError {
        let Some(owner) = self.reader.owner.inner.as_ref() else {
            return report(primary, None);
        };
        let mut result = super::record::owner_report(owner, primary);
        if self.dirty {
            let failure = NativeOwnerError(Arc::new(result));
            if let Some(mut owner) = self.reader.owner.inner.take() {
                owner.failure = Some(failure.clone());
                retained(owner)
            }
            self.reader.owner.result = Some(Err(failure.clone()));
            self.result = Some(Err(failure.clone()));
            failure
        } else {
            if let Err(cleanup) = self.reader.close() {
                result._cleanup = Some(cause(cleanup))
            }
            let failure = NativeOwnerError(Arc::new(result));
            self.result = Some(Err(failure.clone()));
            failure
        }
    }
    /// Settles the prepared intent without applying its proposed replacement.
    /// A failed settlement preserves all evidence and never retries cleanup.
    pub fn settle_without_applying(&mut self) -> Result<(), NativeOwnerError> {
        if let Some(Err(error)) = &self.result {
            return Err(error.clone());
        }
        if self.effect != "unchanged" {
            return Err(
                report(unresolved(), None).effect(if self.effect == "clear_applied" {
                    NativePublicationEffect::ClearApplied
                } else {
                    NativePublicationEffect::ReplacementApplied
                }),
            );
        }
        self.finish_settlement()
    }
    fn finish_settlement(&mut self) -> Result<(), NativeOwnerError> {
        if let Some(result) = &self.result {
            return result.clone();
        }
        match self.settle() {
            Ok(()) => {
                self.dirty = false;
                let result = self.reader.close();
                self.result = Some(result.clone());
                result
            }
            Err(primary) => Err(self.fail(primary)),
        }
    }
    fn settle(&mut self) -> Result<(), SavedCustodyError> {
        self.write_phase("settled")?;
        self.clean_publication_files()?;
        self.marker_matches()?;
        self.original_matches()?;
        let index = self.marker.ok_or_else(unresolved)?;
        // Keep historical marker identity for named validation after its one close.
        let identity = self.owner()?.handles[index].identity()?;
        self.owner()?.close_one(index)?;
        let parent = self.owner()?.primary.ok_or_else(unresolved)?;
        self.owner()?.validate()?;
        let name = CString::new(PUBLICATION).map_err(cause)?;
        let observed = named(self.owner()?.fd(parent)?, &name)?;
        if !identity.same_named(&observed) {
            self.owner()?.mismatches.push((identity.object(), observed));
            return Err(unresolved());
        }
        native(unsafe {
            libc::unlinkat(self.owner()?.fd(parent)?, name.as_ptr(), libc::AT_REMOVEDIR)
        })?;
        self.marker = None;
        self.point("marker-unlinked")?;
        native(unsafe { libc::fsync(self.owner()?.fd(parent)?) })?;
        self.owner()?.no_existing_markers()?;
        self.write_phase("ready_to_release")?;
        Ok(())
    }
}
impl Drop for NativePreparedRecord {
    fn drop(&mut self) {
        if self.result.is_none() {
            let _ = self.fail(unresolved());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, PermissionsExt},
    };
    fn fixture() -> PathBuf {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let name: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("tui374-preparation-{name}"));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        fs::canonicalize(dir).unwrap()
    }
    fn replacement() -> Vec<u8> {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../../.governance/project/evidence/374/retained-cases.json"
        ))
        .unwrap();
        cases[0]["raw"].as_str().unwrap().as_bytes().to_vec()
    }
    #[test]
    fn stale_expectation_and_private_file_refusals_have_no_preparation_effect() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        for mode in ["stale-absence", "stale-bytes", "alias", "special"] {
            let dir = fixture();
            let replacement = replacement();
            fs::write(dir.join(RECORD), &replacement).unwrap();
            fs::set_permissions(dir.join(RECORD), fs::Permissions::from_mode(0o600)).unwrap();
            if mode == "alias" {
                fs::hard_link(dir.join(RECORD), dir.join("alias")).unwrap()
            }
            if mode == "special" {
                fs::set_permissions(dir.join(RECORD), fs::Permissions::from_mode(0o4600)).unwrap()
            }
            let expected = if mode == "stale-absence" {
                None
            } else if mode == "stale-bytes" {
                Some(&b"stale"[..])
            } else {
                Some(replacement.as_slice())
            };
            assert!(NativePreparedRecord::prepare(&dir, expected, &replacement).is_err());
            assert_eq!(fs::read(dir.join(RECORD)).unwrap(), replacement);
            assert!(!dir.join(PUBLICATION).exists());
            assert_eq!(fs::metadata(dir.join(NAME)).unwrap().len(), 0);
            fs::remove_dir_all(dir).unwrap();
        }
    }
    static CLOSE_MARKER: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
    static CLOSE_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    fn marker_close_failure(fd: i32, _custody: bool) -> io::Result<()> {
        if fd == CLOSE_MARKER.load(std::sync::atomic::Ordering::SeqCst) {
            CLOSE_CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err(io::Error::other("PRIVATE-PREPARATION-CLOSE-SENTINEL"))
        } else {
            native_close(fd)
        }
    }
    #[test]
    fn failed_marker_close_retains_same_native_objects_attempts_and_once_only_result() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let dir = fixture();
        let mut prep = NativePreparedRecord::prepare(&dir, None, &replacement()).unwrap();
        let marker = prep.marker.unwrap();
        let owner = prep.owner().unwrap();
        let owner_address = owner as *const Owner as usize;
        let marker_address = &*owner.handles[marker] as *const Held as usize;
        CLOSE_MARKER.store(
            owner.fd(marker).unwrap(),
            std::sync::atomic::Ordering::SeqCst,
        );
        CLOSE_CALLS.store(0, std::sync::atomic::Ordering::SeqCst);
        owner.close_hook = Some(marker_close_failure);
        let first = prep.settle_without_applying().unwrap_err();
        let second = prep.settle_without_applying().unwrap_err();
        assert!(Arc::ptr_eq(&first.0, &second.0));
        assert_eq!(CLOSE_CALLS.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(first.0._journal_attempts.len(), 2);
        for attempt in &first.0._journal_attempts {
            assert_eq!(attempt._written, SLOT);
            assert_eq!(attempt._read, SLOT);
            assert!(attempt._synced);
            assert_eq!(attempt._raw, attempt._readback)
        }
        assert!(!first.to_string().contains("SENTINEL"));
        assert!(
            first
                .0
                .primary
                .cause
                .as_ref()
                .unwrap()
                ._original
                .downcast_ref::<io::Error>()
                .unwrap()
                .to_string()
                .contains("SENTINEL")
        );
        let retained = RETAINED.get().unwrap().lock().unwrap();
        let actual = retained
            .iter()
            .find(|o| &***o as *const Owner as usize == owner_address)
            .unwrap();
        assert_eq!(
            &*actual.handles[marker] as *const Held as usize,
            marker_address
        );
        assert!(actual.handles[marker].closed == Closed::Failed);
        assert!(dir.join(PUBLICATION).exists());
        assert!(!dir.join(RECORD).exists());
        println!(
            "Retained owned native preparation fixture {}",
            dir.display()
        );
    }
    #[test]
    fn generation_exhaustion_preserves_existing_ready_journal() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let dir = fixture();
        let mut prep = NativePreparedRecord::prepare(&dir, None, &replacement()).unwrap();
        prep.settle_without_applying().unwrap();
        let raw = fs::read(dir.join(NAME)).unwrap();
        let decoded = SavedCustody::decode(&raw).unwrap();
        let chosen = if slot(&raw[..SLOT])
            .unwrap()
            .is_some_and(|r| Some(r.generation_value) == decoded.generation())
        {
            &raw[..SLOT]
        } else {
            &raw[SLOT..]
        };
        let length = u32::from_le_bytes(chosen[8..12].try_into().unwrap()) as usize;
        let mut body: Value = serde_json::from_slice(&chosen[48..48 + length]).unwrap();
        body["generation"] = json!(LIMIT - 2);
        let body = serde_json::to_vec(&body).unwrap();
        let mut journal = vec![0; SLOT * 2];
        journal[..8].copy_from_slice(b"SLARC001");
        journal[8..12].copy_from_slice(&(body.len() as u32).to_le_bytes());
        journal[16..48].copy_from_slice(&Sha256::digest(&body));
        journal[48..48 + body.len()].copy_from_slice(&body);
        fs::write(dir.join(NAME), &journal).unwrap();
        assert!(NativePreparedRecord::prepare(&dir, None, &replacement()).is_err());
        assert_eq!(fs::read(dir.join(NAME)).unwrap(), journal);
        assert!(!dir.join(PUBLICATION).exists());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[path = "native_publish.rs"]
mod publication;
