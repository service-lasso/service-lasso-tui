//! Read-only record inspection. No marker creation/journal update or mutation grant.
use super::*;
use crate::SavedOperation;
const RECORD: &str = "operation-reconciliation.json";
pub(super) fn owner_report(owner: &Owner, primary: SavedCustodyError) -> Report {
    Report {
        primary,
        _cleanup: None,
        _observation: owner.raw_observation.clone(),
        _record_observation: owner.record_observation.clone(),
        _record_absence: owner.record_absence.clone(),
        _journal_attempts: owner.journal_attempts.clone(),
        publication_effect: owner.publication_effect,
        _cleanup_checks: owner.cleanup_checks.clone(),
        _markers: owner.marker_observations.clone(),
        _mismatches: owner.mismatches.clone(),
        _opened_facts: owner.handles.iter().map(|h| h.identity).collect(),
    }
}
pub(super) fn absent(error: &SavedCustodyError) -> bool {
    error
        .cause
        .as_ref()
        .and_then(|e| e._original.downcast_ref::<io::Error>())
        .is_some_and(|e| e.raw_os_error() == Some(libc::ENOENT))
}
impl Owner {
    pub(super) fn no_existing_markers(&mut self) -> Result<(), SavedCustodyError> {
        self.validate()?;
        let parent = self.primary.ok_or_else(unresolved)?;
        for label in [
            "operation-reconciliation.json.publication",
            "operation-reconciliation.json.publication-recovery.json",
        ] {
            let name = CString::new(label).map_err(cause)?;
            match named(self.fd(parent)?, &name) {
                Ok(object) => {
                    self.marker_observations.push(MarkerObservation {
                        _name: label,
                        _present: Some(object),
                        _absence: None,
                    });
                    return Err(unresolved());
                }
                Err(error) if absent(&error) => self.marker_observations.push(MarkerObservation {
                    _name: label,
                    _present: None,
                    _absence: Some(error),
                }),
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
    pub(super) fn read_record(
        &mut self,
        snapshot: &SavedCustody,
    ) -> Result<Option<SavedOperation>, SavedCustodyError> {
        self.record_observation = None;
        self.record_absence = None;
        self.no_existing_markers()?;
        let parent = self.primary.ok_or_else(unresolved)?;
        let name = CString::new(RECORD).map_err(cause)?;
        let fd = unsafe {
            libc::openat(
                self.fd(parent)?,
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
            )
        };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ENOENT) {
                return Err(native_cause(error));
            }
            self.record_absence = Some(native_cause(error));
            if !snapshot.current_record_matches(None) {
                return Err(unresolved());
            }
            self.no_existing_markers()?;
            return Ok(None);
        }
        let index = self.add(fd)?;
        let file = &self.handles[index];
        file.fd()?;
        let before = Identity::metadata(&file.file.metadata().map_err(native_cause)?);
        self.record_observation = Some(Arc::new(ReadObservation {
            _before: before,
            _after: None,
            _buffer: vec![],
            _confirmed_prefix: 0,
            _attempted: false,
        }));
        if !file.identity()?.same_object(&before)
            || !before.regular
            || before.size == 0
            || before.size > 4096
        {
            return Err(unresolved());
        }
        let mut raw = vec![0; before.size as usize];
        let mut offset = 0;
        while offset < raw.len() {
            match file.file.read_at(&mut raw[offset..], offset as u64) {
                Ok(0) => {
                    self.record_observation = Some(Arc::new(ReadObservation {
                        _before: before,
                        _after: None,
                        _buffer: raw,
                        _confirmed_prefix: offset,
                        _attempted: true,
                    }));
                    return Err(unresolved());
                }
                Ok(n) => offset += n,
                Err(e) => {
                    self.record_observation = Some(Arc::new(ReadObservation {
                        _before: before,
                        _after: None,
                        _buffer: raw,
                        _confirmed_prefix: offset,
                        _attempted: true,
                    }));
                    return Err(native_cause(e));
                }
            }
        }
        let after = match file.file.metadata() {
            Ok(m) => Identity::metadata(&m),
            Err(e) => {
                self.record_observation = Some(Arc::new(ReadObservation {
                    _before: before,
                    _after: None,
                    _buffer: raw,
                    _confirmed_prefix: offset,
                    _attempted: true,
                }));
                return Err(native_cause(e));
            }
        };
        let frozen = before.frozen(&after);
        let agreed = snapshot.current_record_matches(Some(&raw));
        let decoded = if frozen && agreed {
            SavedOperation::decode(&raw).map_err(cause)
        } else {
            Err(unresolved())
        };
        self.record_observation = Some(Arc::new(ReadObservation {
            _before: before,
            _after: Some(after),
            _buffer: raw,
            _confirmed_prefix: offset,
            _attempted: true,
        }));
        let decoded = decoded?;
        self.validate()?;
        let observed = named(self.fd(parent)?, &name)?;
        if !before.same_named(&observed) {
            self.mismatches.push((before.object(), observed));
            return Err(unresolved());
        }
        self.no_existing_markers()?;
        Ok(Some(decoded))
    }
}
/// Frozen, byte-preserving V2/V3 metadata inspection under original exclusions.
/// It performs no publication, journal advancement, migration or clearing.
pub struct NativeSavedRecord {
    pub(super) owner: NativeCustodyOwner,
    record: Option<SavedOperation>,
}
impl fmt::Debug for NativeSavedRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private native saved record]")
    }
}
impl NativeSavedRecord {
    pub fn open(directory: &Path) -> Result<Self, NativeOwnerError> {
        Self::from_owner(NativeCustodyOwner::acquire(directory)?)
    }
    /// Explicit first-run metadata directory initialization through original no-follow handles.
    /// May leave owned empty directories on failure; never repairs existing components.
    pub fn open_config_directory(directory: &Path) -> Result<Self, NativeOwnerError> {
        Self::from_owner(NativeCustodyOwner::acquire_config_directory(directory)?)
    }
    fn from_owner(mut owner: NativeCustodyOwner) -> Result<Self, NativeOwnerError> {
        let snapshot = match owner.snapshot() {
            Ok(snapshot) => snapshot,
            Err(primary) => {
                return match owner.close() {
                    Ok(()) => Err(primary),
                    Err(cleanup) => Err(report(cause(primary), Some(cause(cleanup)))),
                };
            }
        };
        let result = owner
            .inner
            .as_mut()
            .ok_or_else(|| report(unresolved(), None))?
            .read_record(&snapshot);
        match result {
            Ok(record) => Ok(Self { owner, record }),
            Err(primary) => {
                let mut failure = owner_report(
                    owner
                        .inner
                        .as_ref()
                        .ok_or_else(|| report(unresolved(), None))?,
                    primary,
                );
                if let Err(cleanup) = owner.close() {
                    failure._cleanup = Some(SavedCustodyError {
                        failure: Failure::Unresolved,
                        cause: Some(Arc::new(PrivateCause {
                            _original: Box::new(cleanup),
                        })),
                    })
                }
                Err(NativeOwnerError(Arc::new(failure)))
            }
        }
    }
    /// Validates an absent write slot while keeping both original exclusions held.
    pub fn admit_absent_write(&mut self) -> Result<(), NativeOwnerError> {
        let owner = self
            .owner
            .inner
            .as_deref_mut()
            .ok_or_else(|| report(unresolved(), None))?;
        let check = (|| {
            if self.record.is_some() {
                return Err(unresolved());
            }
            owner.validate()?;
            owner.writable_file()?;
            owner.no_existing_markers()?;
            let parent = owner.primary.ok_or_else(unresolved)?;
            let name = CString::new(RECORD).map_err(cause)?;
            match named(owner.fd(parent)?, &name) {
                Err(e) if absent(&e) => {
                    owner.record_absence = Some(e);
                    Ok(())
                }
                Err(e) => Err(e),
                Ok(found) => {
                    owner.marker_observations.push(MarkerObservation {
                        _name: RECORD,
                        _present: Some(found),
                        _absence: None,
                    });
                    Err(unresolved())
                }
            }
        })();
        check.map_err(|e| NativeOwnerError(Arc::new(owner_report(owner, e))))
    }
    pub fn record(&self) -> Option<&SavedOperation> {
        self.record.as_ref()
    }
    pub fn close(&mut self) -> Result<(), NativeOwnerError> {
        self.owner.close()
    }
}
