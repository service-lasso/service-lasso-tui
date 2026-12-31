//! Dormant Windows intent preparation and explicit no-apply settlement.
use super::super::{HEADER, LIMIT, Record, SLOT, slot};
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
const RECORD: &str = "operation-reconciliation.json";
const MARKER: &str = "operation-reconciliation.json.publication";
#[path = "windows_driver.rs"]
mod driver;
#[path = "windows_publish.rs"]
mod publication;
fn replacement_valid(raw: &[u8]) -> Result<(), SavedCustodyError> {
    let decoded = crate::SavedOperation::decode(raw).map_err(cause)?;
    if decoded.is_legacy() {
        return Err(unresolved());
    }
    Ok(())
}
fn private_report(
    primary: SavedCustodyError,
    cleanup: Option<SavedCustodyError>,
) -> WindowsOwnerError {
    WindowsOwnerError(Arc::new(Report {
        primary,
        publication_effect: WindowsPublicationEffect::Unresolved,
        _cleanup: cleanup,
        _calls: vec![],
        _infos: vec![],
        _facts: vec![],
        _read: None,
        _record_read: None,
        _writes: vec![],
        _deletes: vec![],
        _temporaries: vec![],
        _renames: vec![],
    }))
}
pub(super) struct JournalAttempt {
    _file: usize,
    _slot: usize,
    _raw: Vec<u8>,
    _written: usize,
    _initialized: bool,
    _synced: bool,
    _readback: Vec<u8>,
    _read: usize,
}
pub(super) struct DeleteAttempt {
    _file: usize,
    _flags: Box<u32>,
    _returned: Option<i32>,
    _cause: Option<SavedCustodyError>,
}
fn strict(owner: &mut Owner, index: usize, name: &str) -> Result<Info, SavedCustodyError> {
    owner.validate()?;
    security_check::private(owner.handle(index)?)?;
    let actual = owner.info(index)?;
    let original = owner.handles[index].identity.ok_or_else(unresolved)?;
    let parent = owner.parent.ok_or_else(unresolved)?;
    if !original.same(actual)
        || actual.0.nNumberOfLinks != 1
        || actual.0.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_READONLY) != 0
        || !actual.frozen(
            owner
                .named(parent, OsStr::new(name), false)?
                .ok_or_else(unresolved)?,
        )
    {
        return Err(unresolved());
    }
    Ok(actual)
}
fn identity(owner: &mut Owner, index: usize, kind: &str) -> Result<Value, SavedCustodyError> {
    let info = owner.info(index)?.0;
    Ok(
        json!({"Platform":"windows","Kind":kind,"IdentityKnown":true,
        "Handle":owner.handle(index)? as usize as u64,"Device":0,"Inode":0,
        "Volume":info.dwVolumeSerialNumber,"FileIndexHigh":info.nFileIndexHigh,"FileIndexLow":info.nFileIndexLow,
        "Mode":0,"Attributes":info.dwFileAttributes,"FileSizeHigh":info.nFileSizeHigh,"FileSizeLow":info.nFileSizeLow,
        "LastWriteHigh":info.ftLastWriteTime.dwHighDateTime,"LastWriteLow":info.ftLastWriteTime.dwLowDateTime,
        "Size":0,"ModifiedSeconds":0,"ModifiedNanoseconds":0,"ChangedSeconds":0,"ChangedNanoseconds":0}),
    )
}
/// Dormant native metadata transaction. No backend or semantic cleanup authority.
pub struct WindowsPreparedRecord {
    reader: WindowsSavedRecord,
    original: Option<Vec<u8>>,
    current: Option<Vec<u8>>,
    current_identity: Option<Info>,
    effect: &'static str,
    replacement: Vec<u8>,
    clearing: bool,
    target: Option<usize>,
    marker: Option<usize>,
    generation: u64,
    slot: usize,
    dirty: bool,
    result: Option<Result<(), WindowsOwnerError>>,
    driver_result: Option<Result<WindowsPublicationEffect, WindowsOwnerError>>,
    publication: Option<publication::Publication>,
    capture: Option<publication::Capture>,
    rollback: Option<publication::RollbackCapture>,
}
impl fmt::Debug for WindowsPreparedRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private prepared Windows record]")
    }
}
impl WindowsPreparedRecord {
    pub fn prepare(
        directory: &Path,
        expected: Option<&[u8]>,
        replacement: &[u8],
    ) -> Result<Self, WindowsOwnerError> {
        replacement_valid(replacement).map_err(|error| private_report(error, None))?;
        let reader = WindowsSavedRecord::open(directory)?;
        Self::from_reader(reader, expected, replacement, false)
    }
    /// Prepares exact-byte removal only; it does not remove or capture metadata.
    pub fn prepare_clear(directory: &Path, expected: &[u8]) -> Result<Self, WindowsOwnerError> {
        crate::SavedOperation::decode(expected).map_err(|e| private_report(cause(e), None))?;
        let reader = WindowsSavedRecord::open(directory)?;
        Self::from_reader(reader, Some(expected), &[], true)
    }
    pub fn prepare_held(
        reader: WindowsSavedRecord,
        replacement: &[u8],
    ) -> Result<Self, WindowsOwnerError> {
        let original = reader.record().map(|v| v.original_record_bytes().to_vec());
        Self::from_reader(reader, original.as_deref(), replacement, false)
    }
    fn from_reader(
        reader: WindowsSavedRecord,
        expected: Option<&[u8]>,
        replacement: &[u8],
        clearing: bool,
    ) -> Result<Self, WindowsOwnerError> {
        let original = reader.record().map(|v| v.original_record_bytes().to_vec());
        let target = reader.owner.inner.as_ref().and_then(|v| v.record_index);
        let current_identity = reader
            .owner
            .inner
            .as_ref()
            .and_then(|o| target.and_then(|i| o.handles[i].identity));
        let valid = if clearing {
            if replacement.is_empty() && original.is_some() {
                Ok(())
            } else {
                Err(unresolved())
            }
        } else {
            replacement_valid(replacement)
        };
        let mut this = Self {
            reader,
            current: original.clone(),
            current_identity,
            effect: "unchanged",
            original,
            replacement: if valid.is_ok() {
                replacement.to_vec()
            } else {
                vec![]
            },
            clearing,
            target,
            marker: None,
            generation: 0,
            slot: 1,
            dirty: false,
            result: None,
            driver_result: None,
            publication: None,
            capture: None,
            rollback: None,
        };
        let result = (|| {
            valid?;
            if this.original.as_deref() != expected
                || this.original.is_some() != this.target.is_some()
            {
                return Err(unresolved());
            }
            this.start()
        })();
        match result {
            Ok(()) => Ok(this),
            Err(error) => Err(this.fail(error)),
        }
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
        let owner = self.owner()?;
        owner.validate()?;
        security_check::private(owner.handle(index)?)?;
        let actual = owner.info(index)?;
        let original = owner.handles[index].identity.ok_or_else(unresolved)?;
        let parent = owner.parent.ok_or_else(unresolved)?;
        if actual.0.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0
            || !original.same(actual)
            || !actual.same(
                owner
                    .named(parent, OsStr::new(MARKER), true)?
                    .ok_or_else(unresolved)?,
            )
        {
            return Err(unresolved());
        }
        Ok(())
    }
    fn write_guard(&mut self) -> Result<(), SavedCustodyError> {
        let custody = self.owner()?.custody.ok_or_else(unresolved)?;
        let info = strict(self.owner()?, custody, CUSTODY)?;
        if info.0.nFileSizeHigh != 0 || !matches!(info.0.nFileSizeLow, 0 | 131072) {
            return Err(unresolved());
        }
        if self.marker.is_some() {
            self.marker_matches()
        } else {
            self.owner()?.no_markers()
        }
    }
    fn sized_write_guard(&mut self) -> Result<(), SavedCustodyError> {
        self.write_guard()?;
        let custody = self.owner()?.custody.ok_or_else(unresolved)?;
        if self.owner()?.info(custody)?.0.nFileSizeLow != (2 * SLOT) as u32 {
            return Err(unresolved());
        }
        Ok(())
    }
    fn original_matches(&mut self) -> Result<(), SavedCustodyError> {
        let target = self.target;
        let original = self.current.clone();
        let expected_identity = self.current_identity;
        let owner = self.owner()?;
        owner.validate()?;
        let parent = owner.parent.ok_or_else(unresolved)?;
        let Some(target) = target else {
            return if owner.named(parent, OsStr::new(RECORD), false)?.is_none() {
                Ok(())
            } else {
                Err(unresolved())
            };
        };
        let before = strict(owner, target, RECORD)?;
        if !expected_identity.ok_or_else(unresolved)?.frozen(before) {
            return Err(unresolved());
        }
        let expected = original.ok_or_else(unresolved)?;
        let mut raw = vec![0; expected.len() + 1];
        let mut prefix = 0;
        let outcome = loop {
            match owner.handles[target]
                .file
                .seek_read(&mut raw[prefix..], prefix as u64)
            {
                Ok(0) => break Ok(()),
                Ok(n) => {
                    prefix += n;
                    if prefix == raw.len() {
                        break Err(unresolved());
                    }
                }
                Err(e) => break Err(cause(e)),
            }
        };
        let after = owner.info(target);
        let agrees = prefix == expected.len()
            && raw[..prefix] == expected
            && after.as_ref().is_ok_and(|v| before.frozen(*v));
        owner.record_read = Some(Arc::new(ReadObservation {
            _before: before,
            _after: after.as_ref().ok().copied(),
            _raw: raw,
            _prefix: prefix,
        }));
        outcome?;
        after?;
        if !agrees {
            return Err(unresolved());
        }
        strict(owner, target, RECORD).map(|_| ())
    }
    fn start(&mut self) -> Result<(), SavedCustodyError> {
        self.original_matches()?;
        let snapshot = self.owner()?.snapshot()?;
        if snapshot.original_custody_bytes() != self.reader.snapshot.original_custody_bytes() {
            return Err(unresolved());
        }
        self.generation = snapshot.generation().unwrap_or(0);
        if self.generation > LIMIT - 6 {
            return Err(unresolved());
        }
        if !snapshot.original.is_empty()
            && slot(&snapshot.original[..SLOT])?
                .as_ref()
                .is_some_and(|r| r.generation_value == self.generation)
        {
            self.slot = 0;
        }
        self.write_guard()?;
        let parent = self.owner()?.parent.ok_or_else(unresolved)?;
        // An attempted native create can have produced evidence before a later
        // identity observation fails. Retain the original owner on every failure.
        self.dirty = true;
        self.marker = Some(self.owner()?.child(
            parent,
            OsStr::new(MARKER),
            true,
            true,
            FILE_READ_ATTRIBUTES | DELETE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
        )?);
        self.marker_matches()?;
        self.write_phase("prepared")
    }
    fn write_phase(&mut self, phase: &str) -> Result<(), SavedCustodyError> {
        self.original_matches()?;
        self.write_guard()?;
        let generation = self.generation + 1;
        let next = 1 - self.slot;
        let original = self.original.as_deref().map(|b| STANDARD.encode(b));
        let replacement = (!self.clearing).then(|| STANDARD.encode(&self.replacement));
        let effect = self.effect;
        let owner = self.owner()?;
        let custody = owner.custody.ok_or_else(unresolved)?;
        let native = identity(owner, custody, "custody")?;
        let body=serde_json::to_vec(&json!({"version":1,"generation":generation,"phase":phase,"identity":native,"exclusionIdentity":native,"originalKnown":true,"original":original,"replacement":replacement,"effect":effect,"cleanup":"released","causes":[],"identityMismatches":null,"bodyMismatches":null,"writes":null,"presence":null})).map_err(cause)?;
        let mut decoded: Record = serde_json::from_slice(&body).map_err(cause)?;
        decoded.validate()?;
        if body.len() > SLOT - HEADER {
            return Err(unresolved());
        }
        let mut raw = vec![0; SLOT];
        raw[..8].copy_from_slice(b"SLARC001");
        raw[8..12].copy_from_slice(&(body.len() as u32).to_le_bytes());
        raw[16..48].copy_from_slice(&Sha256::digest(&body));
        raw[48..48 + body.len()].copy_from_slice(&body);
        owner.writes.push(Arc::new(JournalAttempt {
            _file: custody,
            _slot: next,
            _raw: raw,
            _written: 0,
            _initialized: false,
            _synced: false,
            _readback: vec![0; SLOT],
            _read: 0,
        }));
        let attempt = owner.writes.len() - 1;
        if owner.info(custody)?.0.nFileSizeLow == 0 {
            self.write_guard()?;
            let owner = self.owner()?;
            owner.handles[custody]
                .file
                .set_len((2 * SLOT) as u64)
                .map_err(cause)?;
            Arc::get_mut(&mut owner.writes[attempt])
                .ok_or_else(unresolved)?
                ._initialized = true;
            owner.handles[custody].file.sync_all().map_err(cause)?;
        }
        loop {
            self.sized_write_guard()?;
            let owner = self.owner()?;
            let a = &owner.writes[attempt];
            if a._written == SLOT {
                break;
            }
            let file = &owner.handles[custody].file;
            let raw = &a._raw[a._written..];
            let offset = (next * SLOT + a._written) as u64;
            #[cfg(test)]
            let outcome = match owner.write_hook {
                Some(hook) => hook(file, raw, offset),
                None => file.seek_write(raw, offset),
            };
            #[cfg(not(test))]
            let outcome = file.seek_write(raw, offset);
            let n = outcome.map_err(cause)?;
            if n == 0 {
                return Err(unresolved());
            }
            Arc::get_mut(&mut owner.writes[attempt])
                .ok_or_else(unresolved)?
                ._written += n;
        }
        self.sized_write_guard()?;
        let owner = self.owner()?;
        owner.handles[custody].file.sync_all().map_err(cause)?;
        Arc::get_mut(&mut owner.writes[attempt])
            .ok_or_else(unresolved)?
            ._synced = true;
        loop {
            self.sized_write_guard()?;
            let owner = self.owner()?;
            let a = Arc::get_mut(&mut owner.writes[attempt]).ok_or_else(unresolved)?;
            if a._read == SLOT {
                break;
            }
            let n = owner.handles[custody]
                .file
                .seek_read(&mut a._readback[a._read..], (next * SLOT + a._read) as u64)
                .map_err(cause)?;
            if n == 0 {
                return Err(unresolved());
            }
            a._read += n;
        }
        let a = &self.owner()?.writes[attempt];
        if a._raw != a._readback {
            return Err(unresolved());
        }
        self.sized_write_guard()?;
        self.generation = generation;
        self.slot = next;
        Ok(())
    }
    fn fail(&mut self, primary: SavedCustodyError) -> WindowsOwnerError {
        let Some(owner) = self.reader.owner.inner.as_ref() else {
            let error = self
                .result
                .as_ref()
                .and_then(|r| r.as_ref().err())
                .cloned()
                .unwrap_or_else(|| {
                    private_report(
                        primary,
                        self.reader
                            .owner
                            .result
                            .as_ref()
                            .and_then(|r| r.as_ref().err())
                            .cloned()
                            .map(cause),
                    )
                });
            self.result = Some(Err(error.clone()));
            return error;
        };
        let error = owner.report(primary, None);
        if self.dirty {
            let mut owner = self.reader.owner.inner.take().expect("live original owner");
            owner.failure = Some(error.clone());
            retain(owner);
            self.reader.owner.result = Some(Err(error.clone()));
        } else if let Err(cleanup) = self.reader.close() {
            let combined = private_report(cause(error), Some(cause(cleanup)));
            self.result = Some(Err(combined.clone()));
            return combined;
        }
        self.result = Some(Err(error.clone()));
        error
    }
    /// Explicit settlement only. Dropping a dirty intent never performs it.
    pub fn settle_without_applying(&mut self) -> Result<(), WindowsOwnerError> {
        if self.rollback.is_some() {
            return Err(private_report(unresolved(), None));
        }
        if let Some(Err(error)) = &self.result {
            return Err(error.clone());
        }
        if self.publication.as_ref().is_some_and(|p| p.applied)
            || self.capture.as_ref().is_some_and(|c| c.target.is_some())
        {
            return Err(private_report(unresolved(), None));
        }
        self.finish_settlement()
    }
    /// Settles only a positively observed replacement; no semantic cleanup grant.
    pub fn settle_applied_replacement(&mut self) -> Result<(), WindowsOwnerError> {
        if self.rollback.is_some() {
            return Err(private_report(unresolved(), None));
        }
        if let Some(Err(error)) = &self.result {
            return Err(error.clone());
        }
        if !self.publication.as_ref().is_some_and(|p| p.applied)
            || self.effect != "replacement_applied"
            || self.capture.as_ref().is_some_and(|c| c.target.is_some())
        {
            return Err(private_report(unresolved(), None));
        }
        self.finish_settlement()
    }
    fn finish_settlement(&mut self) -> Result<(), WindowsOwnerError> {
        if let Some(result) = &self.result {
            return result.clone();
        }
        let outcome = (|| {
            self.write_phase("settled")?;
            self.original_matches()?;
            self.marker_matches()?;
            let index = self.marker.ok_or_else(unresolved)?;
            let owner = self.owner()?;
            owner.deletes.push(Arc::new(DeleteAttempt {
                _file: index,
                _flags: Box::new(
                    FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
                ),
                _returned: None,
                _cause: None,
            }));
            let attempt = owner.deletes.len() - 1;
            let handle = owner.handle(index)?;
            let actual = Arc::get_mut(&mut owner.deletes[attempt]).ok_or_else(unresolved)?;
            let returned = unsafe {
                SetFileInformationByHandle(
                    handle,
                    FileDispositionInfoEx,
                    (&*actual._flags as *const u32).cast(),
                    4,
                )
            };
            actual._returned = Some(returned);
            if returned == 0 {
                let error = cause(io::Error::last_os_error());
                actual._cause = Some(error.clone());
                return Err(error);
            }
            owner.close_one(index)?;
            let parent = owner.parent.ok_or_else(unresolved)?;
            if owner.named(parent, OsStr::new(MARKER), true)?.is_some() {
                return Err(unresolved());
            }
            self.marker = None;
            self.original_matches()?;
            self.write_phase("ready_to_release")?;
            Ok(())
        })();
        if let Err(error) = outcome {
            return Err(self.fail(error));
        }
        self.dirty = false;
        let result = self.reader.close();
        self.result = Some(result.clone());
        result
    }
}
impl Drop for WindowsPreparedRecord {
    fn drop(&mut self) {
        if self.dirty && self.result.is_none() {
            let _ = self.fail(unresolved());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};
    fn replacement() -> Vec<u8> {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../../.governance/project/evidence/374/retained-cases.json"
        ))
        .unwrap();
        cases[0]["raw"].as_str().unwrap().as_bytes().to_vec()
    }
    fn fixture() -> std::path::PathBuf {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "tui374-windows-prepare-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::create_dir(&root).unwrap();
        fs::write(root.join(".owned-preparation"), b"generated-prepare-v1").unwrap();
        root
    }
    #[test]
    fn native_no_apply_settlement_preserves_absent_v2_and_v3_originals() {
        let v3 = replacement();
        let v2=br#"{ "version":2,"operationId":"legacy-root","connectionName":"profile","reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" }"#.to_vec();
        for original in [None, Some(v2), Some(v3.clone())] {
            let root = fixture();
            let directory = root.join("service-lasso-tui");
            private_fixture::create_dir(&directory);
            let metadata = directory.join(RECORD);
            if let Some(raw) = &original {
                private_fixture::write(&metadata, raw);
            }
            let reader = WindowsSavedRecord::open(&directory).unwrap();
            let mut intent = WindowsPreparedRecord::prepare_held(reader, &v3).unwrap();
            assert!(directory.join(MARKER).is_dir());
            let owner = intent.reader.owner.inner.as_ref().unwrap();
            let custody = owner.custody.unwrap();
            let mut journal = vec![0; 2 * SLOT];
            assert_eq!(
                owner.handles[custody]
                    .file
                    .seek_read(&mut journal, 0)
                    .unwrap(),
                journal.len()
            );
            assert!(SavedCustody::decode(&journal).is_err());
            assert_eq!(fs::read(&metadata).ok(), original);
            intent.settle_without_applying().unwrap();
            intent.settle_without_applying().unwrap();
            assert!(!directory.join(MARKER).exists());
            assert_eq!(fs::read(&metadata).ok(), original);
            let journal =
                SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
            assert_eq!(journal.generation(), Some(3));
            assert!(journal.current_record_matches(original.as_deref()));
            let mut reread = WindowsSavedRecord::open(&directory).unwrap();
            assert_eq!(
                reread.record().map(|v| v.original_record_bytes()),
                original.as_deref()
            );
            reread.close().unwrap();
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn stale_precondition_and_closed_reader_cannot_start_a_preparation() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        assert!(
            WindowsPreparedRecord::prepare(&directory, Some(b"stale"), &replacement()).is_err()
        );
        assert_eq!(fs::read(directory.join(CUSTODY)).unwrap(), b"");
        assert!(!directory.join(MARKER).exists());
        let mut reader = WindowsSavedRecord::open(&directory).unwrap();
        reader.close().unwrap();
        assert!(WindowsPreparedRecord::prepare_held(reader, &replacement()).is_err());
        assert_eq!(fs::read(directory.join(CUSTODY)).unwrap(), b"");
        assert!(!directory.join(MARKER).exists());
        fs::remove_dir_all(root).unwrap();
    }
    const CHILD: &str = "custody::windows_native::preparation::tests::dirty_preparation_child";
    #[test]
    fn dirty_preparation_child() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_PREPARE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-preparation")).unwrap(),
            b"generated-prepare-v1"
        );
        let directory = root.join("service-lasso-tui");
        if std::env::var("TUI374_WINDOWS_PREPARE_PARTIAL").as_deref() == Ok("1") {
            let mut reader = WindowsSavedRecord::open(&directory).unwrap();
            reader.owner.inner.as_mut().unwrap().write_hook = Some(|file, raw, offset| {
                assert_eq!(file.seek_write(&raw[..17], offset)?, 17);
                Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "controlled failure after actual native partial write",
                ))
            });
            let error = WindowsPreparedRecord::prepare_held(reader, &replacement()).unwrap_err();
            assert!(
                error
                    .0
                    ._writes
                    .iter()
                    .any(|w| w._initialized && w._written == 0 && w._raw.len() == SLOT)
            );
            let retained = RETAINED.get().unwrap().lock().unwrap();
            assert!(retained.iter().any(|owner| {
                owner
                    .failure
                    .as_ref()
                    .is_some_and(|v| Arc::ptr_eq(&v.0, &error.0))
            }));
            return;
        }
        let intent = WindowsPreparedRecord::prepare(&directory, None, &replacement()).unwrap();
        let original = &**intent.reader.owner.inner.as_ref().unwrap() as *const Owner as usize;
        let buffers = intent
            .reader
            .owner
            .inner
            .as_ref()
            .unwrap()
            .writes
            .iter()
            .map(|w| w._raw.as_ptr() as usize)
            .collect::<Vec<_>>();
        drop(intent);
        let retained = RETAINED.get().unwrap().lock().unwrap();
        let owner = retained
            .iter()
            .find(|o| &***o as *const Owner as usize == original)
            .unwrap();
        assert_eq!(
            owner
                .writes
                .iter()
                .map(|w| w._raw.as_ptr() as usize)
                .collect::<Vec<_>>(),
            buffers
        );
        assert!(
            owner.writes.iter().all(|w| w._written == SLOT
                && w._synced
                && w._read == SLOT
                && w._raw == w._readback)
        );
        assert!(owner.handles.iter().any(|h| h.closed == Closed::Open));
        drop(retained);
        assert!(WindowsSavedRecord::open(&directory).is_err());
        assert!(directory.join(MARKER).is_dir());
        assert!(!directory.join(RECORD).exists());
    }
    #[test]
    fn dropped_dirty_intent_keeps_actual_owner_buffers_and_evidence() {
        let root = fixture();
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD, "--nocapture", "--test-threads=1"])
            .env("TUI374_WINDOWS_PREPARE_ROOT", &root)
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "owned preparation child failed: {}",
            String::from_utf8_lossy(&child.stderr)
        );
        let directory = root.join("service-lasso-tui");
        assert!(directory.join(MARKER).is_dir());
        assert!(!directory.join(RECORD).exists());
        assert!(WindowsSavedRecord::open(&directory).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn actual_partial_journal_failure_stays_unresolved_with_original_buffers() {
        let root = fixture();
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD, "--nocapture", "--test-threads=1"])
            .env("TUI374_WINDOWS_PREPARE_ROOT", &root)
            .env("TUI374_WINDOWS_PREPARE_PARTIAL", "1")
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "owned partial-write child failed: {}",
            String::from_utf8_lossy(&child.stderr)
        );
        let directory = root.join("service-lasso-tui");
        let raw = fs::read(directory.join(CUSTODY)).unwrap();
        assert_eq!(raw.len(), 2 * SLOT);
        assert_eq!(&raw[..8], b"SLARC001");
        assert!(SavedCustody::decode(&raw).is_err());
        assert!(directory.join(MARKER).is_dir());
        assert!(!directory.join(RECORD).exists());
        assert!(WindowsSavedRecord::open(&directory).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
