//! Original-handle, no-replace application to an absent metadata name only.
use super::*;
#[path = "windows_rollback.rs"]
mod rollback;
pub(super) struct Publication {
    pub(super) applied: bool,
    result: Option<Result<(), WindowsOwnerError>>,
}
pub(super) struct Captured {
    index: usize,
    name: String,
    identity: Info,
}
pub(super) struct RollbackCapture {
    target: Option<Captured>,
    result: Option<Result<(), WindowsOwnerError>>,
    restoration: Option<Result<(), WindowsOwnerError>>,
    cleanup: Option<Result<(), WindowsOwnerError>>,
    settlement_started: bool,
}
pub(super) struct Capture {
    pub(super) target: Option<Captured>,
    result: Option<Result<(), WindowsOwnerError>>,
    cleanup: Option<Result<(), WindowsOwnerError>>,
    restoration: Option<Result<(), WindowsOwnerError>>,
}
#[repr(C)]
struct RenameHeader {
    flags: u32,
    root: HANDLE,
    name_bytes: u32,
    name: [u16; 1],
}
#[derive(Debug)]
struct RandomFailure {
    _original: getrandom::Error,
}
impl fmt::Display for RandomFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Private local record randomness failed")
    }
}
impl Error for RandomFailure {}
fn random_name() -> Result<String, SavedCustodyError> {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|e| cause(RandomFailure { _original: e }))?;
    Ok(format!(
        ".operation-reconciliation-{}",
        nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
impl WindowsPreparedRecord {
    fn temporary(&mut self) -> Result<(usize, String, Info), SavedCustodyError> {
        self.original_matches()?;
        self.write_guard()?;
        let name = random_name()?;
        let parent = self.owner()?.parent.ok_or_else(unresolved)?;
        // No delete sharing: another opener cannot relocate this original file
        // between the parent rejoin and our native same-directory rename.
        let index = self.owner()?.child(
            parent,
            OsStr::new(&name),
            false,
            true,
            GENERIC_READ | GENERIC_WRITE | DELETE,
            FILE_SHARE_READ,
        )?;
        let before = strict(self.owner()?, index, &name)?;
        if before.0.nFileSizeHigh != 0 || before.0.nFileSizeLow != 0 {
            return Err(unresolved());
        }
        let raw = self.replacement.clone();
        let length = raw.len();
        let owner = self.owner()?;
        owner.temporaries.push(Arc::new(TemporaryAttempt {
            _file: index,
            _parent: parent,
            _name: name.clone(),
            _raw: raw,
            _written: 0,
            _synced: false,
            _before: before,
            _after: None,
            _readback: vec![0; length + 1],
            _read: 0,
        }));
        let attempt = owner.temporaries.len() - 1;
        loop {
            self.write_guard()?;
            strict(self.owner()?, index, &name)?;
            let owner = self.owner()?;
            let actual = &owner.temporaries[attempt];
            if actual._written == length {
                break;
            }
            let n = owner.handles[index]
                .file
                .seek_write(&actual._raw[actual._written..], actual._written as u64)
                .map_err(cause)?;
            if n == 0 {
                return Err(unresolved());
            }
            Arc::get_mut(&mut owner.temporaries[attempt])
                .ok_or_else(unresolved)?
                ._written += n;
        }
        self.write_guard()?;
        strict(self.owner()?, index, &name)?;
        let owner = self.owner()?;
        owner.handles[index].file.sync_all().map_err(cause)?;
        Arc::get_mut(&mut owner.temporaries[attempt])
            .ok_or_else(unresolved)?
            ._synced = true;
        let before = strict(self.owner()?, index, &name)?;
        if before.0.nFileSizeHigh != 0 || before.0.nFileSizeLow as usize != length {
            return Err(unresolved());
        }
        loop {
            self.write_guard()?;
            strict(self.owner()?, index, &name)?;
            let owner = self.owner()?;
            let actual = Arc::get_mut(&mut owner.temporaries[attempt]).ok_or_else(unresolved)?;
            if actual._read == actual._readback.len() {
                return Err(unresolved());
            }
            let n = owner.handles[index]
                .file
                .seek_read(&mut actual._readback[actual._read..], actual._read as u64)
                .map_err(cause)?;
            if n == 0 {
                break;
            }
            actual._read += n;
        }
        let after = strict(self.owner()?, index, &name)?;
        let actual =
            Arc::get_mut(&mut self.owner()?.temporaries[attempt]).ok_or_else(unresolved)?;
        actual._after = Some(after);
        if !before.frozen(after)
            || actual._read != length
            || actual._raw != actual._readback[..length]
        {
            return Err(unresolved());
        }
        Ok((index, name, after))
    }
    fn rename_no_replace(
        &mut self,
        index: usize,
        name: &str,
        identity: Info,
        target: &str,
    ) -> Result<Info, SavedCustodyError> {
        if target.is_empty()
            || matches!(target, "." | "..")
            || target.chars().any(|c| matches!(c, '\0' | '/' | '\\' | ':'))
        {
            return Err(unresolved());
        }
        self.original_matches()?;
        self.write_guard()?;
        let parent = self.owner()?.parent.ok_or_else(unresolved)?;
        if !identity.frozen(strict(self.owner()?, index, name)?) {
            return Err(unresolved());
        }
        let units = OsStr::new(target)
            .encode_wide()
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let offset = std::mem::offset_of!(RenameHeader, name);
        let requested = offset.checked_add(units.len() * 2).ok_or_else(unresolved)?;
        let mut buffer = vec![
            0usize;
            (std::mem::size_of::<RenameHeader>() + units.len() * 2)
                .div_ceil(std::mem::size_of::<usize>())
        ]
        .into_boxed_slice();
        // The aligned original allocation remains retained for the native call.
        unsafe {
            let header = buffer.as_mut_ptr().cast::<RenameHeader>();
            (*header).flags = 0;
            (*header).root = std::ptr::null_mut();
            (*header).name_bytes = u32::try_from(units.len() * 2).map_err(cause)?;
            std::ptr::copy_nonoverlapping(
                units.as_ptr(),
                buffer.as_mut_ptr().cast::<u8>().add(offset).cast::<u16>(),
                units.len(),
            );
        }
        let owner = self.owner()?;
        owner.publication_effect = WindowsPublicationEffect::Unresolved;
        owner.renames.push(Arc::new(RenameAttempt {
            _source: index,
            _parent: parent,
            _name: units,
            _buffer: buffer,
            _requested: u32::try_from(requested).map_err(cause)?,
            _status: None,
            _io: IO_STATUS_BLOCK::default(),
        }));
        let attempt = owner.renames.len() - 1;
        #[cfg(test)]
        if let Some(hook) = owner.rename_before_hook {
            hook(owner)?;
        }
        if self.clearing && name == RECORD {
            self.check_clear_permit()?;
        }
        let owner = self.owner()?;
        let handle = owner.handle(index)?;
        let actual = Arc::get_mut(&mut owner.renames[attempt]).ok_or_else(unresolved)?;
        let status = unsafe {
            NtSetInformationFile(
                handle,
                &mut actual._io,
                actual._buffer.as_mut_ptr().cast(),
                actual._requested,
                FileRenameInformationEx,
            )
        };
        actual._status = Some(status);
        if status != 0 {
            if status > 0 {
                owner.uncertain_native = true;
            }
            return Err(cause(NtFailure(status)));
        }
        #[cfg(test)]
        if let Some(hook) = owner.rename_after_hook {
            hook()?;
        }
        owner.validate()?;
        let after = strict(owner, index, target)?;
        if !identity.frozen(after) || owner.named(parent, OsStr::new(name), false)?.is_some() {
            return Err(unresolved());
        }
        Ok(after)
    }
    /// Applies only to original absence. Marker/journal settlement remains held;
    /// this primitive does not close exclusions or enable UI publication.
    pub fn apply_absent_replacement(&mut self) -> Result<(), WindowsOwnerError> {
        if self.clearing || self.rollback.is_some() || self.original.is_some() {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = self.publication.as_ref().and_then(|p| p.result.as_ref()) {
            return result.clone();
        }
        self.publication = Some(Publication {
            applied: false,
            result: None,
        });
        let result = if let Some(Err(error)) = &self.result {
            Err(error.clone())
        } else if self.original.is_some() || !self.dirty || self.result.is_some() {
            Err(private_report(unresolved(), None))
        } else {
            let applied = (|| {
                let (index, name, identity) = self.temporary()?;
                let actual = self.rename_no_replace(index, &name, identity, RECORD)?;
                self.target = Some(index);
                self.current_identity = Some(actual);
                self.current = Some(self.replacement.clone());
                self.original_matches()?;
                self.effect = "replacement_applied";
                self.owner()?.publication_effect = WindowsPublicationEffect::ReplacementApplied;
                self.publication
                    .as_mut()
                    .expect("current publication")
                    .applied = true;
                Ok(())
            })();
            applied.map_err(|error| self.fail(error))
        };
        self.publication
            .as_mut()
            .expect("current publication")
            .result = Some(result.clone());
        result
    }
    /// Inserts only after positive original capture. The pinned original remains
    /// held; cleanup, rollback and final settlement are separate operations.
    pub fn apply_captured_replacement(&mut self) -> Result<(), WindowsOwnerError> {
        if self.clearing || self.rollback.is_some() || self.original.is_none() {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = self.publication.as_ref().and_then(|p| p.result.as_ref()) {
            return result.clone();
        }
        self.publication = Some(Publication {
            applied: false,
            result: None,
        });
        let captured = self
            .capture
            .as_ref()
            .is_some_and(|c| c.target.is_some() && matches!(c.result, Some(Ok(()))));
        let result = if let Some(Err(error)) = &self.result {
            Err(error.clone())
        } else if self.original.is_none() || !captured || !self.dirty || self.result.is_some() {
            Err(private_report(unresolved(), None))
        } else {
            let outcome = (|| {
                self.captured_matches()?;
                let (index, name, identity) = self.temporary()?;
                self.captured_matches()?;
                let actual = self.rename_no_replace(index, &name, identity, RECORD)?;
                self.target = Some(index);
                self.current_identity = Some(actual);
                self.current = Some(self.replacement.clone());
                self.original_matches()?;
                self.captured_matches()?;
                self.effect = "replacement_applied";
                self.owner()?.publication_effect = WindowsPublicationEffect::ReplacementApplied;
                self.publication
                    .as_mut()
                    .expect("current publication")
                    .applied = true;
                Ok(())
            })();
            outcome.map_err(|e| self.fail(e))
        };
        self.publication
            .as_mut()
            .expect("current publication")
            .result = Some(result.clone());
        result
    }
    /// Disposes only the positively captured original after positive insertion.
    /// Keeps the marker/journal held until separately requested settlement.
    pub fn dispose_replaced_original(&mut self) -> Result<(), WindowsOwnerError> {
        if self.clearing || self.rollback.is_some() {
            return Err(private_report(unresolved(), None));
        }
        self.dispose_applied_original()
    }
    fn dispose_applied_original(&mut self) -> Result<(), WindowsOwnerError> {
        if let Some(result) = self.capture.as_ref().and_then(|c| c.cleanup.as_ref()) {
            return result.clone();
        }
        let admitted = self
            .capture
            .as_ref()
            .is_some_and(|c| c.target.is_some() && matches!(c.result, Some(Ok(()))))
            && self
                .publication
                .as_ref()
                .is_some_and(|p| p.applied && matches!(p.result, Some(Ok(()))))
            && self.effect
                == if self.clearing {
                    "clear_applied"
                } else {
                    "replacement_applied"
                };
        if !admitted {
            return Err(private_report(unresolved(), None));
        }
        let result = if let Some(Err(error)) = &self.result {
            Err(error.clone())
        } else if !self.dirty || self.result.is_some() {
            Err(private_report(unresolved(), None))
        } else {
            let outcome = (|| {
                self.original_matches()?;
                self.captured_matches()?;
                self.write_guard()?;
                let captured = self
                    .capture
                    .as_ref()
                    .and_then(|c| c.target.as_ref())
                    .ok_or_else(unresolved)?;
                let (index, name) = (captured.index, captured.name.clone());
                self.dispose_pinned_file(index, &name)?;
                self.original_matches()?;
                self.write_guard()?;
                self.capture.as_mut().expect("current capture").target = None;
                Ok(())
            })();
            outcome.map_err(|e| self.fail(e))
        };
        if let Some(capture) = self.capture.as_mut() {
            capture.cleanup = Some(result.clone());
        }
        result
    }
    fn dispose_pinned_file(&mut self, index: usize, name: &str) -> Result<(), SavedCustodyError> {
        let current = self.target;
        let current_identity = self.current_identity;
        let current_present = self.current.is_some();
        let clearing = self.clearing;
        let owner = self.owner()?;
        owner.deletes.push(Arc::new(DeleteAttempt {
            _file: index,
            _flags: Box::new(FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS),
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
        if owner.named(parent, OsStr::new(name), false)?.is_some() {
            return Err(unresolved());
        }
        // The original record index must remain live until its exact retained
        // object has positively closed and its captured name is absent. Only
        // then replace it with the verified current original handle, or clear
        // it for an explicitly admitted clear. A failed close never reaches here.
        if owner.record_index == Some(index) {
            if !matches!(owner.handles[index].closed, Closed::Positive) {
                return Err(unresolved());
            }
            match current {
                Some(replacement) if replacement != index && current_present && !clearing => {
                    owner.private_object(replacement, "held-replacement")?;
                    let actual = owner.info(replacement)?;
                    let expected = current_identity.ok_or_else(unresolved)?;
                    if !expected.frozen(actual)
                        || actual.0.nNumberOfLinks != 1
                        || actual.0.dwFileAttributes
                            & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_READONLY)
                            != 0
                        || !actual.frozen(
                            owner
                                .named(parent, OsStr::new(RECORD), false)?
                                .ok_or_else(unresolved)?,
                        )
                    {
                        return Err(unresolved());
                    }
                    owner.record_index = Some(replacement);
                }
                None if clearing && !current_present && current_identity.is_none() => {
                    owner.record_index = None;
                }
                _ => return Err(unresolved()),
            }
        } else if owner.record_index != current {
            return Err(unresolved());
        }
        Ok(())
    }
    /// Restores only before any insertion attempt, without replacement/release.
    pub fn restore_unapplied_capture(&mut self) -> Result<(), WindowsOwnerError> {
        if self.rollback.is_some() {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = self.capture.as_ref().and_then(|c| c.restoration.as_ref()) {
            return result.clone();
        }
        let admitted = self
            .capture
            .as_ref()
            .is_some_and(|c| c.target.is_some() && matches!(c.result, Some(Ok(()))))
            && self.publication.is_none()
            && self.current.is_none();
        if !admitted {
            return Err(private_report(unresolved(), None));
        }
        let result = if let Some(Err(error)) = &self.result {
            Err(error.clone())
        } else if !self.dirty || self.result.is_some() {
            Err(private_report(unresolved(), None))
        } else {
            let outcome = (|| {
                self.captured_matches()?;
                let captured = self
                    .capture
                    .as_ref()
                    .and_then(|c| c.target.as_ref())
                    .ok_or_else(unresolved)?;
                let (index, name, identity) =
                    (captured.index, captured.name.clone(), captured.identity);
                let actual = self.rename_no_replace(index, &name, identity, RECORD)?;
                self.target = Some(index);
                self.current_identity = Some(actual);
                self.current = Some(self.original.clone().ok_or_else(unresolved)?);
                self.original_matches()?;
                self.capture.as_mut().expect("current capture").target = None;
                self.owner()?.publication_effect = WindowsPublicationEffect::Unchanged;
                Ok(())
            })();
            outcome.map_err(|e| self.fail(e))
        };
        self.capture.as_mut().expect("current capture").restoration = Some(result.clone());
        result
    }
    fn check_clear_permit(&mut self) -> Result<(), SavedCustodyError> {
        let expected =
            crate::SavedOperation::decode(self.original.as_deref().ok_or_else(unresolved)?)
                .map_err(cause)?;
        let owner = self.owner()?;
        let permit = owner.cleanup_permit.as_ref().ok_or_else(unresolved)?;
        let current = permit.metadata_if_fresh();
        let fresh = current.is_some();
        let same = current.map(|m| m.same_owner(&expected));
        owner
            .cleanup_checks
            .push((fresh, same, std::time::Instant::now()));
        if !fresh || same != Some(true) {
            return Err(unresolved());
        }
        Ok(())
    }
    /// Consumes semantic authority; checks it at actual namespace capture and
    /// reports success only after disposal, journal settlement and final release.
    pub fn clear_record_with_permit(
        &mut self,
        permit: crate::SavedCleanup,
    ) -> Result<(), WindowsOwnerError> {
        if !self.clearing {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = &self.result {
            return match result {
                Err(e) => Err(e.clone()),
                Ok(()) if self.effect == "clear_applied" => Ok(()),
                _ => Err(private_report(unresolved(), None)),
            };
        }
        let owner = self.owner().map_err(|e| private_report(e, None))?;
        if owner.cleanup_permit.is_some() {
            return Err(private_report(unresolved(), None));
        }
        owner.cleanup_permit = Some(Box::new(permit));
        if let Err(e) = self.check_clear_permit() {
            return Err(self.fail(e));
        }
        self.capture_existing_record()?;
        if let Err(e) = self
            .original_matches()
            .and_then(|()| self.captured_matches())
        {
            return Err(self.fail(e));
        }
        self.effect = "clear_applied";
        self.owner()
            .map_err(|e| private_report(e, None))?
            .publication_effect = WindowsPublicationEffect::ClearApplied;
        self.publication = Some(Publication {
            applied: true,
            result: Some(Ok(())),
        });
        self.dispose_applied_original()?;
        self.finish_settlement()
    }
    /// Captures only a positively inserted replacement for a later rollback.
    /// Both objects and the marker stay held; this neither restores nor settles.
    pub fn capture_inserted_for_rollback(&mut self) -> Result<(), WindowsOwnerError> {
        if self.clearing
            || self.original.is_none()
            || self
                .rollback
                .as_ref()
                .is_some_and(|r| r.restoration.is_some())
        {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = self.rollback.as_ref().and_then(|r| r.result.as_ref()) {
            return result.clone();
        }
        if let Some(Err(error)) = &self.result {
            return Err(error.clone());
        }
        let admitted = self.capture.as_ref().is_some_and(|c| {
            c.target.is_some()
                && matches!(c.result, Some(Ok(())))
                && c.cleanup.is_none()
                && c.restoration.is_none()
        }) && self
            .publication
            .as_ref()
            .is_some_and(|p| p.applied && matches!(p.result, Some(Ok(()))))
            && self.effect == "replacement_applied"
            && self.dirty
            && self.result.is_none();
        if !admitted {
            return Err(private_report(unresolved(), None));
        }
        self.rollback = Some(RollbackCapture {
            target: None,
            result: None,
            restoration: None,
            cleanup: None,
            settlement_started: false,
        });
        let outcome = (|| {
            self.original_matches()?;
            self.captured_matches()?;
            let index = self.target.ok_or_else(unresolved)?;
            let identity = self.current_identity.ok_or_else(unresolved)?;
            let name = random_name()?;
            let actual = self.rename_no_replace(index, RECORD, identity, &name)?;
            self.rollback
                .as_mut()
                .expect("current rollback capture")
                .target = Some(Captured {
                index,
                name,
                identity: actual,
            });
            self.target = None;
            self.current = None;
            self.current_identity = None;
            self.original_matches()?;
            self.captured_matches()?;
            self.rollback_matches()?;
            Ok(())
        })();
        let result = outcome.map_err(|e| self.fail(e));
        self.rollback
            .as_mut()
            .expect("current rollback capture")
            .result = Some(result.clone());
        result
    }
    fn rollback_matches(&mut self) -> Result<(), SavedCustodyError> {
        let captured = self
            .rollback
            .as_ref()
            .and_then(|r| r.target.as_ref())
            .ok_or_else(unresolved)?;
        let (index, name, identity) = (captured.index, captured.name.clone(), captured.identity);
        let expected = self.replacement.clone();
        self.pinned_bytes_match(index, &name, identity, &expected)
    }
    fn captured_matches(&mut self) -> Result<(), SavedCustodyError> {
        let captured = self
            .capture
            .as_ref()
            .and_then(|c| c.target.as_ref())
            .ok_or_else(unresolved)?;
        let (index, name, expected_identity) =
            (captured.index, captured.name.clone(), captured.identity);
        let expected = self.original.clone().ok_or_else(unresolved)?;
        self.pinned_bytes_match(index, &name, expected_identity, &expected)
    }
    fn pinned_bytes_match(
        &mut self,
        index: usize,
        name: &str,
        expected_identity: Info,
        expected: &[u8],
    ) -> Result<(), SavedCustodyError> {
        self.write_guard()?;
        let owner = self.owner()?;
        let before = strict(owner, index, name)?;
        if !expected_identity.frozen(before) {
            return Err(unresolved());
        }
        let mut raw = vec![0; expected.len() + 1];
        let mut prefix = 0;
        let outcome = loop {
            match owner.handles[index]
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
        let after = owner.info(index);
        let agrees = prefix == expected.len()
            && &raw[..prefix] == expected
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
        strict(owner, index, name).map(|_| ())
    }
    /// Pins only the original existing object. No replacement/deletion/release.
    pub fn capture_existing_record(&mut self) -> Result<(), WindowsOwnerError> {
        if self.rollback.is_some() {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = self.capture.as_ref().and_then(|c| c.result.as_ref()) {
            return result.clone();
        }
        self.capture = Some(Capture {
            target: None,
            result: None,
            cleanup: None,
            restoration: None,
        });
        let result = if let Some(Err(error)) = &self.result {
            Err(error.clone())
        } else if self.original.is_none()
            || !self.dirty
            || self.result.is_some()
            || self.publication.as_ref().is_some_and(|p| p.applied)
        {
            Err(private_report(unresolved(), None))
        } else {
            let outcome = (|| {
                self.original_matches()?;
                let index = self.target.ok_or_else(unresolved)?;
                let identity = self.current_identity.ok_or_else(unresolved)?;
                let name = random_name()?;
                let actual = self.rename_no_replace(index, RECORD, identity, &name)?;
                self.capture.as_mut().expect("current capture").target = Some(Captured {
                    index,
                    name,
                    identity: actual,
                });
                self.current = None;
                self.current_identity = None;
                self.target = None;
                self.original_matches()?;
                self.captured_matches()?;
                Ok(())
            })();
            outcome.map_err(|e| self.fail(e))
        };
        self.capture.as_mut().expect("current capture").result = Some(result.clone());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::{fs, process::Command};
    pub(super) fn replacement() -> Vec<u8> {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../../.governance/project/evidence/374/retained-cases.json"
        ))
        .unwrap();
        cases[0]["raw"].as_str().unwrap().as_bytes().to_vec()
    }
    pub(super) fn fixture() -> std::path::PathBuf {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "tui374-windows-publication-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::create_dir(&root).unwrap();
        fs::write(root.join(".owned-publication"), b"generated-publication-v1").unwrap();
        root
    }
    pub(super) fn collision(owner: &mut Owner) -> Result<(), SavedCustodyError> {
        let parent = owner.parent.ok_or_else(unresolved)?;
        let index = owner.child(
            parent,
            OsStr::new(RECORD),
            false,
            true,
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )?;
        let raw = b"foreign-collision-preserved";
        assert_eq!(
            owner.handles[index]
                .file
                .seek_write(raw, 0)
                .map_err(cause)?,
            raw.len()
        );
        owner.handles[index].file.sync_all().map_err(cause)
    }
    const CHILD: &str = "custody::windows_native::preparation::publication::tests::child_apply";
    #[test]
    fn child_apply() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_PUBLICATION_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_PUBLICATION_MODE").unwrap();
        let directory = root.join("service-lasso-tui");
        let replacement = replacement();
        let mut intent = WindowsPreparedRecord::prepare(&directory, None, &replacement).unwrap();
        let original = &**intent.reader.owner.inner.as_ref().unwrap() as *const Owner as usize;
        if mode == "collision" {
            intent.owner().unwrap().rename_before_hook = Some(collision);
        }
        if mode == "reported-error" {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        if mode == "success" {
            intent.apply_absent_replacement().unwrap();
            assert!(intent.apply_captured_replacement().is_err());
            intent.apply_absent_replacement().unwrap();
            let owner = intent.reader.owner.inner.as_ref().unwrap();
            assert_eq!(owner.renames.len(), 1);
            assert_eq!(owner.temporaries.len(), 1);
            let source = &owner.temporaries[0];
            assert_eq!(source._raw, replacement);
            assert!(
                source._synced
                    && source._written == replacement.len()
                    && source._read == replacement.len()
            );
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), replacement);
            assert!(intent.settle_without_applying().is_err());
            assert!(intent.reader.owner.inner.is_some());
            drop(intent);
        } else {
            assert!(matches!(mode.as_str(), "collision" | "reported-error"));
            let first = intent.apply_absent_replacement().unwrap_err();
            let second = intent.apply_absent_replacement().unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert_eq!(first.0._renames.len(), 1);
            assert_eq!(first.0._temporaries.len(), 1);
            let call = &first.0._renames[0];
            if mode == "reported-error" {
                assert_eq!(call._status, Some(0));
            } else {
                assert!(call._status.is_some_and(|s| s < 0));
            }
            assert_eq!(
                unsafe { (*call._buffer.as_ptr().cast::<RenameHeader>()).flags },
                0
            );
            let address = call._buffer.as_ptr() as usize;
            drop(intent);
            let retained = RETAINED.get().unwrap().lock().unwrap();
            let owner = retained
                .iter()
                .find(|o| &***o as *const Owner as usize == original)
                .unwrap();
            assert_eq!(owner.renames.len(), 1);
            assert_eq!(owner.renames[0]._buffer.as_ptr() as usize, address);
        }
        assert!(directory.join(MARKER).is_dir());
        assert!(WindowsSavedRecord::open(&directory).is_err());
    }
    #[test]
    fn native_absent_apply_is_once_only_and_collision_or_ambiguity_preserves_evidence() {
        for mode in ["success", "collision", "reported-error"] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_PUBLICATION_ROOT", &root)
                .env("TUI374_WINDOWS_PUBLICATION_MODE", mode)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned publication child failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            let expected = if mode == "collision" {
                b"foreign-collision-preserved".to_vec()
            } else {
                replacement()
            };
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), expected);
            assert!(directory.join(MARKER).is_dir());
            assert!(SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).is_err());
            assert!(WindowsSavedRecord::open(&directory).is_err());
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn existing_metadata_refuses_absent_apply_and_can_settle_unchanged() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let raw = replacement();
        private_fixture::write(directory.join(RECORD), &raw);
        let mut intent = WindowsPreparedRecord::prepare(&directory, Some(&raw), &raw).unwrap();
        assert!(intent.apply_absent_replacement().is_err());
        assert!(intent.owner().unwrap().renames.is_empty());
        assert!(intent.owner().unwrap().temporaries.is_empty());
        intent.settle_without_applying().unwrap();
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
        assert!(!directory.join(MARKER).exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_applied_settlement_reopens_exact_metadata_and_caches_release() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        let raw = replacement();
        let mut intent = WindowsPreparedRecord::prepare(&directory, None, &raw).unwrap();
        assert!(intent.settle_applied_replacement().is_err());
        intent.apply_absent_replacement().unwrap();
        intent.settle_applied_replacement().unwrap();
        assert!(intent.apply_captured_replacement().is_err());
        intent.settle_applied_replacement().unwrap();
        assert!(intent.settle_without_applying().is_err());
        intent.apply_absent_replacement().unwrap();
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
        assert!(!directory.join(MARKER).exists());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
        let journal = SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
        assert_eq!(journal.generation(), Some(3));
        assert!(journal.current_record_matches(Some(&raw)));
        assert!(!journal.current_record_matches(None));
        let mut reader = WindowsSavedRecord::open(&directory).unwrap();
        assert_eq!(reader.record().unwrap().original_record_bytes(), raw);
        reader.close().unwrap();
        fs::remove_dir_all(root).unwrap();
    }
    static CUSTODY_CLOSES: AtomicUsize = AtomicUsize::new(0);
    fn ambiguous_custody_close(handle: HANDLE, custody: bool) -> io::Result<()> {
        close_native(handle)?;
        if custody {
            CUSTODY_CLOSES.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "controlled final release ambiguity",
            ))
        } else {
            Ok(())
        }
    }
    const SETTLE_CHILD: &str =
        "custody::windows_native::preparation::publication::tests::child_settlement_release";
    #[test]
    fn child_settlement_release() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_SETTLEMENT_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let directory = root.join("service-lasso-tui");
        let raw = replacement();
        let mut intent = WindowsPreparedRecord::prepare(&directory, None, &raw).unwrap();
        intent.apply_absent_replacement().unwrap();
        let original = &**intent.reader.owner.inner.as_ref().unwrap() as *const Owner as usize;
        intent.owner().unwrap().close_hook = Some(ambiguous_custody_close);
        let first = intent.settle_applied_replacement().unwrap_err();
        let second = intent.settle_applied_replacement().unwrap_err();
        assert!(Arc::ptr_eq(&first.0, &second.0));
        let third = intent.settle_without_applying().unwrap_err();
        assert!(Arc::ptr_eq(&first.0, &third.0));
        assert_eq!(CUSTODY_CLOSES.load(Ordering::SeqCst), 1);
        assert_eq!(
            first.publication_effect(),
            WindowsPublicationEffect::ReplacementApplied
        );
        assert_eq!(first.0._writes.len(), 3);
        assert!(
            first
                .0
                ._writes
                .iter()
                .all(|w| w._synced && w._raw == w._readback)
        );
        assert_eq!(first.0._renames.len(), 1);
        assert_eq!(first.0._deletes.len(), 1);
        drop(intent);
        let retained = RETAINED.get().unwrap().lock().unwrap();
        let owner = retained
            .iter()
            .find(|o| &***o as *const Owner as usize == original)
            .unwrap();
        assert!(owner.handles[owner.parent.unwrap()].closed == Closed::Open);
        assert!(owner.handles[owner.custody.unwrap()].closed == Closed::Unknown);
        drop(retained);
        assert!(WindowsSavedRecord::open(&directory).is_err());
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
    }
    #[test]
    fn applied_release_ambiguity_retains_owner_once_and_reopens_only_after_child_exit() {
        let root = fixture();
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", SETTLE_CHILD, "--nocapture", "--test-threads=1"])
            .env("TUI374_WINDOWS_SETTLEMENT_ROOT", &root)
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "owned settlement child failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let directory = root.join("service-lasso-tui");
        assert!(!directory.join(MARKER).exists());
        let raw = replacement();
        let journal = SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
        assert!(journal.current_record_matches(Some(&raw)));
        let mut reader = WindowsSavedRecord::open(&directory).unwrap();
        assert_eq!(reader.record().unwrap().original_record_bytes(), raw);
        reader.close().unwrap();
        fs::remove_dir_all(root).unwrap();
    }
    fn capture_collision(owner: &mut Owner) -> Result<(), SavedCustodyError> {
        let call = owner.renames.last().ok_or_else(unresolved)?;
        let parent = call._parent;
        let name = String::from_utf16(&call._name).map_err(cause)?;
        let index = owner.child(
            parent,
            OsStr::new(&name),
            false,
            true,
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )?;
        let raw = b"foreign-capture-preserved";
        assert_eq!(
            owner.handles[index]
                .file
                .seek_write(raw, 0)
                .map_err(cause)?,
            raw.len()
        );
        owner.handles[index].file.sync_all().map_err(cause)
    }
    pub(super) fn legacy() -> Vec<u8> {
        br#"{ "version":2,"operationId":"legacy-root","connectionName":"profile","reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" }"#.to_vec()
    }
    const CAPTURE_CHILD: &str =
        "custody::windows_native::preparation::publication::tests::child_capture";
    #[test]
    fn child_capture() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_CAPTURE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_CAPTURE_MODE").unwrap();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let raw = legacy();
        let metadata = directory.join(RECORD);
        private_fixture::write(&metadata, &raw);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&raw), &replacement()).unwrap();
        assert!(fs::rename(&metadata, directory.join("other-name")).is_err());
        assert!(fs::write(&metadata, b"external-write-refused").is_err());
        assert_eq!(fs::read(&metadata).unwrap(), raw);
        if mode == "collision" {
            intent.owner().unwrap().rename_before_hook = Some(capture_collision);
        }
        if mode == "reported-error" {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        if mode == "success" {
            intent.capture_existing_record().unwrap();
            intent.capture_existing_record().unwrap();
            let capture = intent.capture.as_ref().unwrap().target.as_ref().unwrap();
            assert_eq!(fs::read(directory.join(&capture.name)).unwrap(), raw);
            assert!(!metadata.exists());
            assert_eq!(intent.owner().unwrap().renames.len(), 1);
            assert!(intent.settle_without_applying().is_err());
            assert!(intent.settle_applied_replacement().is_err());
            assert!(intent.apply_absent_replacement().is_err());
        } else {
            assert!(matches!(mode.as_str(), "collision" | "reported-error"));
            let a = intent.capture_existing_record().unwrap_err();
            let b = intent.capture_existing_record().unwrap_err();
            assert!(Arc::ptr_eq(&a.0, &b.0));
            assert_eq!(a.0._renames.len(), 1);
            if mode == "collision" {
                assert!(a.0._renames[0]._status.is_some_and(|v| v < 0));
                assert_eq!(fs::read(&metadata).unwrap(), raw);
            } else {
                assert_eq!(a.0._renames[0]._status, Some(0));
                assert!(!metadata.exists());
            }
        }
        drop(intent);
        assert!(directory.join(MARKER).is_dir());
        assert!(WindowsSavedRecord::open(&directory).is_err());
    }
    #[test]
    fn existing_capture_pins_exact_bytes_and_collision_or_unknown_never_deletes_them() {
        for mode in ["success", "collision", "reported-error"] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CAPTURE_CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_CAPTURE_ROOT", &root)
                .env("TUI374_WINDOWS_CAPTURE_MODE", mode)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned capture child failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            assert!(directory.join(MARKER).is_dir());
            let pinned = fs::read_dir(&directory)
                .unwrap()
                .map(|e| e.unwrap().path())
                .find(|p| {
                    p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(".operation-reconciliation-")
                })
                .unwrap();
            if mode == "collision" {
                assert_eq!(fs::read(&pinned).unwrap(), b"foreign-capture-preserved");
                assert_eq!(fs::read(directory.join(RECORD)).unwrap(), legacy());
            } else {
                assert_eq!(fs::read(&pinned).unwrap(), legacy());
                assert!(!directory.join(RECORD).exists());
            }
            assert!(SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).is_err());
            assert!(WindowsSavedRecord::open(&directory).is_err());
            fs::remove_dir_all(root).unwrap();
        }
    }
    const REPLACE_CHILD: &str =
        "custody::windows_native::preparation::publication::tests::child_captured_replace";
    #[test]
    fn child_captured_replace() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_REPLACE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_REPLACE_MODE").unwrap();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let raw = legacy();
        private_fixture::write(directory.join(RECORD), &raw);
        let replacement = replacement();
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&raw), &replacement).unwrap();
        intent.capture_existing_record().unwrap();
        let name = intent
            .capture
            .as_ref()
            .unwrap()
            .target
            .as_ref()
            .unwrap()
            .name
            .clone();
        if mode == "collision" {
            intent.owner().unwrap().rename_before_hook = Some(collision);
        }
        if mode == "reported-error" {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        if mode == "success" {
            intent.apply_captured_replacement().unwrap();
            assert!(intent.apply_absent_replacement().is_err());
            intent.apply_captured_replacement().unwrap();
            intent.captured_matches().unwrap();
            assert_eq!(intent.effect, "replacement_applied");
            assert_eq!(intent.owner().unwrap().renames.len(), 2);
            assert_eq!(intent.owner().unwrap().temporaries.len(), 1);
            assert!(intent.settle_without_applying().is_err());
            assert!(intent.settle_applied_replacement().is_err());
            assert!(intent.owner().unwrap().deletes.is_empty());
        } else {
            assert!(matches!(mode.as_str(), "collision" | "reported-error"));
            let a = intent.apply_captured_replacement().unwrap_err();
            let b = intent.apply_captured_replacement().unwrap_err();
            assert!(Arc::ptr_eq(&a.0, &b.0));
            assert_eq!(a.0._renames.len(), 2);
            assert_eq!(a.0._temporaries.len(), 1);
            if mode == "collision" {
                assert!(a.0._renames[1]._status.is_some_and(|s| s < 0));
            } else {
                assert_eq!(a.0._renames[1]._status, Some(0));
            }
            assert!(a.0._deletes.is_empty());
        }
        assert_eq!(fs::read(directory.join(&name)).unwrap(), raw);
        let expected = if mode == "collision" {
            b"foreign-collision-preserved".to_vec()
        } else {
            replacement
        };
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), expected);
        drop(intent);
        assert!(directory.join(MARKER).is_dir());
        assert!(WindowsSavedRecord::open(&directory).is_err());
    }
    #[test]
    fn captured_replacement_preserves_original_and_refuses_settlement_until_cleanup() {
        for mode in ["success", "collision", "reported-error"] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", REPLACE_CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_REPLACE_ROOT", &root)
                .env("TUI374_WINDOWS_REPLACE_MODE", mode)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned replacement child failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            assert!(directory.join(MARKER).is_dir());
            assert!(fs::read_dir(&directory).unwrap().any(|e| {
                let path = e.unwrap().path();
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".operation-reconciliation-")
                    && fs::read(path).is_ok_and(|b| b == legacy())
            }));
            assert!(SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).is_err());
            assert!(WindowsSavedRecord::open(&directory).is_err());
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn uncaptured_existing_or_absent_refuses_captured_application_without_mutation() {
        for existing in [false, true] {
            let root = fixture();
            let directory = root.join("service-lasso-tui");
            private_fixture::create_dir(&directory);
            let raw = legacy();
            if existing {
                private_fixture::write(directory.join(RECORD), &raw);
            }
            let mut intent = WindowsPreparedRecord::prepare(
                &directory,
                existing.then_some(raw.as_slice()),
                &replacement(),
            )
            .unwrap();
            assert!(intent.apply_captured_replacement().is_err());
            assert!(intent.owner().unwrap().renames.is_empty());
            assert!(intent.owner().unwrap().temporaries.is_empty());
            intent.settle_without_applying().unwrap();
            assert!(!directory.join(MARKER).exists());
            if existing {
                assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
            } else {
                assert!(!directory.join(RECORD).exists());
            }
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn native_existing_replacement_disposal_then_settlement_reopens_exact_v3() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let original = legacy();
        let replacement = replacement();
        private_fixture::write(directory.join(RECORD), &original);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&original), &replacement).unwrap();
        assert!(intent.dispose_replaced_original().is_err());
        intent.capture_existing_record().unwrap();
        assert!(intent.dispose_replaced_original().is_err());
        assert!(intent.owner().unwrap().deletes.is_empty());
        let pinned = intent
            .capture
            .as_ref()
            .unwrap()
            .target
            .as_ref()
            .unwrap()
            .name
            .clone();
        let original_index = intent
            .capture
            .as_ref()
            .unwrap()
            .target
            .as_ref()
            .unwrap()
            .index;
        intent.apply_captured_replacement().unwrap();
        let replacement_index = intent.target.unwrap();
        assert_eq!(intent.owner().unwrap().record_index, Some(original_index));
        assert!(intent.restore_unapplied_capture().is_err());
        assert!(intent.settle_applied_replacement().is_err());
        intent.dispose_replaced_original().unwrap();
        assert_eq!(
            intent.owner().unwrap().record_index,
            Some(replacement_index)
        );
        assert!(matches!(
            intent.owner().unwrap().handles[original_index].closed,
            Closed::Positive
        ));
        intent.dispose_replaced_original().unwrap();
        assert_eq!(intent.owner().unwrap().deletes.len(), 1);
        assert!(intent.capture.as_ref().unwrap().target.is_none());
        assert!(!directory.join(&pinned).exists());
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), replacement);
        assert!(intent.settle_without_applying().is_err());
        intent.settle_applied_replacement().unwrap();
        intent.dispose_replaced_original().unwrap();
        intent.settle_applied_replacement().unwrap();
        assert!(!directory.join(MARKER).exists());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
        let journal = SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
        assert_eq!(journal.generation(), Some(3));
        assert!(journal.current_record_matches(Some(&replacement)));
        let mut reader = WindowsSavedRecord::open(&directory).unwrap();
        assert_eq!(
            reader.record().unwrap().original_record_bytes(),
            replacement
        );
        reader.close().unwrap();
        fs::remove_dir_all(root).unwrap();
    }
    static ORIGINAL_CLOSES: AtomicUsize = AtomicUsize::new(0);
    static ORIGINAL_CLOSE_TARGET: AtomicUsize = AtomicUsize::new(0);
    fn ambiguous_original_close(handle: HANDLE, custody: bool) -> io::Result<()> {
        close_native(handle)?;
        // Validation opens and positively closes temporary inspection handles.
        // Inject ambiguity only at the actual retained original's disposal.
        if handle as usize != ORIGINAL_CLOSE_TARGET.load(Ordering::SeqCst) {
            return Ok(());
        }
        assert!(!custody);
        ORIGINAL_CLOSES.fetch_add(1, Ordering::SeqCst);
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "controlled original close ambiguity",
        ))
    }
    const DISPOSE_CHILD: &str =
        "custody::windows_native::preparation::publication::tests::child_disposal_close";
    #[test]
    fn child_disposal_close() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_DISPOSAL_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let raw = legacy();
        private_fixture::write(directory.join(RECORD), &raw);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&raw), &replacement()).unwrap();
        intent.capture_existing_record().unwrap();
        intent.apply_captured_replacement().unwrap();
        let target = intent
            .capture
            .as_ref()
            .unwrap()
            .target
            .as_ref()
            .unwrap()
            .index;
        let owner = intent.owner().unwrap();
        ORIGINAL_CLOSE_TARGET.store(owner.handle(target).unwrap() as usize, Ordering::SeqCst);
        let address = owner as *const Owner as usize;
        owner.close_hook = Some(ambiguous_original_close);
        let a = intent.dispose_replaced_original().unwrap_err();
        let b = intent.dispose_replaced_original().unwrap_err();
        assert!(Arc::ptr_eq(&a.0, &b.0));
        assert_eq!(ORIGINAL_CLOSES.load(Ordering::SeqCst), 1);
        assert_eq!(a.0._deletes.len(), 1);
        assert!(a.0._deletes[0]._returned.is_some_and(|v| v != 0));
        assert!(intent.settle_applied_replacement().is_err());
        drop(intent);
        let retained = RETAINED.get().unwrap().lock().unwrap();
        let owner = retained
            .iter()
            .find(|o| &***o as *const Owner as usize == address)
            .unwrap();
        assert_eq!(owner.deletes.len(), 1);
        assert!(Arc::ptr_eq(&owner.deletes[0], &a.0._deletes[0]));
        assert_eq!(owner.record_index, Some(target));
        assert!(matches!(
            owner.handles[owner.deletes[0]._file].closed,
            Closed::Unknown
        ));
        assert!(matches!(
            owner.handles[owner.parent.unwrap()].closed,
            Closed::Open
        ));
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), replacement());
        assert!(directory.join(MARKER).is_dir());
    }
    #[test]
    fn original_disposal_actual_close_ambiguity_retains_evidence_and_never_retries() {
        let root = fixture();
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", DISPOSE_CHILD, "--nocapture", "--test-threads=1"])
            .env("TUI374_WINDOWS_DISPOSAL_ROOT", &root)
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "owned disposal child failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let directory = root.join("service-lasso-tui");
        assert!(directory.join(MARKER).is_dir());
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), replacement());
        assert!(SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).is_err());
        assert!(WindowsSavedRecord::open(&directory).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    const RESTORE_CHILD: &str =
        "custody::windows_native::preparation::publication::tests::child_capture_restore";
    #[test]
    fn child_capture_restore() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_RESTORE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_RESTORE_MODE").unwrap();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let raw = legacy();
        private_fixture::write(directory.join(RECORD), &raw);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&raw), &replacement()).unwrap();
        assert!(intent.restore_unapplied_capture().is_err());
        intent.capture_existing_record().unwrap();
        let name = intent
            .capture
            .as_ref()
            .unwrap()
            .target
            .as_ref()
            .unwrap()
            .name
            .clone();
        if mode == "collision" {
            intent.owner().unwrap().rename_before_hook = Some(collision);
        }
        if mode == "reported-error" {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        if mode == "success" {
            intent.restore_unapplied_capture().unwrap();
            intent.restore_unapplied_capture().unwrap();
            assert_eq!(intent.owner().unwrap().renames.len(), 2);
            assert!(intent.owner().unwrap().temporaries.is_empty());
            assert!(intent.owner().unwrap().deletes.is_empty());
            assert!(!directory.join(&name).exists());
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
            assert!(intent.apply_captured_replacement().is_err());
            assert!(intent.settle_applied_replacement().is_err());
            intent.settle_without_applying().unwrap();
            intent.restore_unapplied_capture().unwrap();
            intent.settle_without_applying().unwrap();
            assert!(!directory.join(MARKER).exists());
            let journal =
                SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
            assert_eq!(journal.generation(), Some(3));
            assert!(journal.current_record_matches(Some(&raw)));
            let mut reader = WindowsSavedRecord::open(&directory).unwrap();
            assert_eq!(reader.record().unwrap().original_record_bytes(), raw);
            reader.close().unwrap();
        } else {
            assert!(matches!(mode.as_str(), "collision" | "reported-error"));
            let a = intent.restore_unapplied_capture().unwrap_err();
            let b = intent.restore_unapplied_capture().unwrap_err();
            assert!(Arc::ptr_eq(&a.0, &b.0));
            assert_eq!(a.0._renames.len(), 2);
            assert!(a.0._temporaries.is_empty());
            assert!(a.0._deletes.is_empty());
            if mode == "collision" {
                assert!(a.0._renames[1]._status.is_some_and(|s| s < 0));
                assert_eq!(fs::read(directory.join(&name)).unwrap(), raw);
            } else {
                assert_eq!(a.0._renames[1]._status, Some(0));
            }
            assert!(intent.settle_without_applying().is_err());
            drop(intent);
            assert!(directory.join(MARKER).is_dir());
        }
    }
    #[test]
    fn captured_original_restore_is_no_replace_and_caches_uncertainty_without_cleanup() {
        for mode in ["success", "collision", "reported-error"] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", RESTORE_CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_RESTORE_ROOT", &root)
                .env("TUI374_WINDOWS_RESTORE_MODE", mode)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned restore child failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            let expected = if mode == "collision" {
                b"foreign-collision-preserved".to_vec()
            } else {
                legacy()
            };
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), expected);
            if mode == "success" {
                assert!(!directory.join(MARKER).exists());
            } else {
                assert!(directory.join(MARKER).is_dir());
                assert!(SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).is_err());
                assert!(WindowsSavedRecord::open(&directory).is_err());
            }
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn native_clear_preparation_is_distinct_and_preserves_v2_v3_bytes() {
        for raw in [legacy(), replacement()] {
            let root = fixture();
            let directory = root.join("service-lasso-tui");
            private_fixture::create_dir(&directory);
            private_fixture::write(directory.join(RECORD), &raw);
            assert!(WindowsPreparedRecord::prepare_clear(&directory, b"malformed").is_err());
            let mut intent = WindowsPreparedRecord::prepare_clear(&directory, &raw).unwrap();
            assert!(intent.clearing && intent.replacement.is_empty());
            assert_eq!(intent.effect, "unchanged");
            assert!(intent.apply_absent_replacement().is_err());
            assert!(intent.apply_captured_replacement().is_err());
            assert!(intent.publication.is_none());
            assert!(intent.owner().unwrap().renames.is_empty());
            assert!(intent.owner().unwrap().deletes.is_empty());
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
            intent.settle_without_applying().unwrap();
            assert!(intent.apply_absent_replacement().is_err());
            assert!(intent.apply_captured_replacement().is_err());
            let journal =
                SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
            assert!(journal.current_record_matches(Some(&raw)));
            assert!(!directory.join(MARKER).exists());
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
            let mut reader = WindowsSavedRecord::open(&directory).unwrap();
            assert_eq!(reader.record().unwrap().original_record_bytes(), raw);
            reader.close().unwrap();
            fs::remove_dir_all(root).unwrap();
        }
    }
    static RETIRE_CLEAR: Mutex<Option<crate::SessionRetirement>> = Mutex::new(None);
    fn retire_clear_before_capture(_owner: &mut Owner) -> Result<(), SavedCustodyError> {
        RETIRE_CLEAR.lock().unwrap().as_ref().unwrap().retire();
        Ok(())
    }
    const CLEAR_CHILD: &str =
        "custody::windows_native::preparation::publication::tests::child_guarded_clear";
    #[test]
    fn child_guarded_clear() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_CLEAR_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_CLEAR_MODE").unwrap();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let raw = replacement();
        private_fixture::write(directory.join(RECORD), &raw);
        let client =
            crate::Client::new("http://127.0.0.1:1", "PRIVATE-GENERATED-CREDENTIAL").unwrap();
        let mut metadata: Value = serde_json::from_slice(&raw).unwrap();
        if mode == "wrong-owner" {
            metadata["context"]["actorBinding"] = json!(format!("slrc_{}", "0".repeat(64)));
        }
        let metadata =
            crate::SavedOperation::decode(&serde_json::to_vec(&metadata).unwrap()).unwrap();
        let permit = crate::SavedCleanup::issue(
            metadata.clone(),
            crate::CleanupBasis::ScalarPostcondition,
            client.retirement(),
        );
        let pointer = permit
            .metadata_if_fresh()
            .unwrap()
            .original_record_bytes()
            .as_ptr() as usize;
        let mut intent = WindowsPreparedRecord::prepare_clear(&directory, &raw).unwrap();
        if mode == "already-retired" {
            client.retirement().retire();
        }
        if mode == "retire-before-capture" {
            *RETIRE_CLEAR.lock().unwrap() = Some(client.retirement());
            intent.owner().unwrap().rename_before_hook = Some(retire_clear_before_capture);
        }
        if mode == "reported-capture" {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        if mode == "original-close" {
            let target = intent.target.unwrap();
            ORIGINAL_CLOSE_TARGET.store(
                intent.owner().unwrap().handle(target).unwrap() as usize,
                Ordering::SeqCst,
            );
            intent.owner().unwrap().close_hook = Some(ambiguous_original_close);
        }
        if mode == "final-release" {
            intent.owner().unwrap().close_hook = Some(ambiguous_custody_close);
        }
        let result = intent.clear_record_with_permit(permit);
        if mode == "fresh" {
            result.unwrap();
            assert!(intent.apply_absent_replacement().is_err());
            assert!(intent.apply_captured_replacement().is_err());
            assert!(intent.dispose_replaced_original().is_err());
            intent
                .clear_record_with_permit(crate::SavedCleanup::issue(
                    metadata,
                    crate::CleanupBasis::ScalarPostcondition,
                    client.retirement(),
                ))
                .unwrap();
            assert_eq!(intent.effect, "clear_applied");
            assert!(!directory.join(RECORD).exists());
            assert!(!directory.join(MARKER).exists());
            let journal =
                SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
            assert_eq!(journal.generation(), Some(3));
            assert!(journal.current_record_matches(None));
            let mut reader = WindowsSavedRecord::open(&directory).unwrap();
            assert!(reader.record().is_none());
            reader.close().unwrap();
        } else {
            let first = result.unwrap_err();
            let second = intent
                .clear_record_with_permit(crate::SavedCleanup::issue(
                    metadata,
                    crate::CleanupBasis::ScalarPostcondition,
                    client.retirement(),
                ))
                .unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert!(WindowsSavedRecord::open(&directory).is_err());
            let retained = RETAINED.get().unwrap().lock().unwrap();
            let owner = retained
                .iter()
                .find(|o| {
                    o.cleanup_permit.as_ref().is_some_and(|p| {
                        p.metadata_if_fresh()
                            .is_some_and(|m| m.original_record_bytes().as_ptr() as usize == pointer)
                    }) || o.cleanup_checks.iter().any(|(fresh, _, _)| !fresh)
                })
                .unwrap();
            assert!(owner.cleanup_permit.is_some());
            if matches!(
                mode.as_str(),
                "wrong-owner" | "already-retired" | "retire-before-capture"
            ) {
                assert_eq!(fs::read(directory.join(RECORD)).unwrap(), raw);
                assert!(owner.renames.iter().all(|r| r._status.is_none()));
                assert!(owner.deletes.is_empty());
                assert!(directory.join(MARKER).is_dir());
            } else {
                assert!(!directory.join(RECORD).exists());
                assert_eq!(owner.renames.len(), 1);
                assert_eq!(owner.renames[0]._status, Some(0));
                if mode == "reported-capture" {
                    assert_eq!(
                        first.publication_effect(),
                        WindowsPublicationEffect::Unresolved
                    );
                    assert!(owner.deletes.is_empty());
                } else {
                    assert_eq!(
                        first.publication_effect(),
                        WindowsPublicationEffect::ClearApplied
                    );
                }
                if mode == "original-close" {
                    assert_eq!(ORIGINAL_CLOSES.load(Ordering::SeqCst), 1);
                }
                if mode == "final-release" {
                    assert_eq!(CUSTODY_CLOSES.load(Ordering::SeqCst), 1);
                }
            }
        }
    }
    #[test]
    fn guarded_clear_rechecks_actual_sdk_session_at_capture_and_retains_ambiguities() {
        for mode in [
            "fresh",
            "wrong-owner",
            "already-retired",
            "retire-before-capture",
            "reported-capture",
            "original-close",
            "final-release",
        ] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CLEAR_CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_CLEAR_ROOT", &root)
                .env("TUI374_WINDOWS_CLEAR_MODE", mode)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned guarded clear child failed ({mode}): {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            if matches!(
                mode,
                "wrong-owner" | "already-retired" | "retire-before-capture"
            ) {
                assert_eq!(fs::read(directory.join(RECORD)).unwrap(), replacement());
            } else {
                assert!(!directory.join(RECORD).exists());
            }
            if matches!(mode, "fresh" | "final-release") {
                assert!(!directory.join(MARKER).exists());
                let journal =
                    SavedCustody::decode(&fs::read(directory.join(CUSTODY)).unwrap()).unwrap();
                assert!(journal.current_record_matches(None));
            } else {
                assert!(directory.join(MARKER).is_dir());
            }
            fs::remove_dir_all(root).unwrap();
        }
    }
    fn rollback_destination_collision(owner: &mut Owner) -> Result<(), SavedCustodyError> {
        let name = String::from_utf16(&owner.renames.last().ok_or_else(unresolved)?._name)
            .map_err(cause)?;
        let parent = owner.parent.ok_or_else(unresolved)?;
        let index = owner.child(
            parent,
            OsStr::new(&name),
            false,
            true,
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )?;
        let raw = b"controlled-rollback-collision";
        assert_eq!(
            owner.handles[index]
                .file
                .seek_write(raw, 0)
                .map_err(cause)?,
            raw.len()
        );
        owner.handles[index].file.sync_all().map_err(cause)
    }
    const ROLLBACK_CAPTURE_CHILD: &str =
        "custody::windows_native::preparation::publication::tests::child_rollback_capture";
    #[test]
    fn child_rollback_capture() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_ROLLBACK_CAPTURE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_ROLLBACK_CAPTURE_MODE").unwrap();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let original = legacy();
        let replacement = replacement();
        private_fixture::write(directory.join(RECORD), &original);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&original), &replacement).unwrap();
        assert!(intent.capture_inserted_for_rollback().is_err());
        intent.capture_existing_record().unwrap();
        assert!(intent.capture_inserted_for_rollback().is_err());
        intent.apply_captured_replacement().unwrap();
        let owner_address = intent.owner().unwrap() as *const Owner as usize;
        if mode == "collision" {
            intent.owner().unwrap().rename_before_hook = Some(rollback_destination_collision);
        } else if mode == "reported-error" {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        if mode == "success" {
            intent.capture_inserted_for_rollback().unwrap();
            intent.original_matches().unwrap();
            intent.captured_matches().unwrap();
            intent.rollback_matches().unwrap();
            assert!(intent.current.is_none() && intent.target.is_none());
            let before = intent.owner().unwrap().renames.len();
            intent.capture_inserted_for_rollback().unwrap();
            assert_eq!(intent.owner().unwrap().renames.len(), before);
        } else {
            let first = intent.capture_inserted_for_rollback().unwrap_err();
            let second = intent.capture_inserted_for_rollback().unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert_eq!(first.0._renames.len(), 3);
            let expected = if mode == "reported-error" {
                Some(0)
            } else {
                None
            };
            if let Some(status) = expected {
                assert_eq!(first.0._renames.last().unwrap()._status, Some(status));
            }
        }
        // Prior successful insertion/capture caches cannot authorize another path.
        assert!(intent.apply_absent_replacement().is_err());
        assert!(intent.apply_captured_replacement().is_err());
        assert!(intent.capture_existing_record().is_err());
        assert!(intent.dispose_replaced_original().is_err());
        assert!(intent.restore_unapplied_capture().is_err());
        assert!(intent.settle_without_applying().is_err());
        assert!(intent.settle_applied_replacement().is_err());
        assert!(directory.join(MARKER).is_dir());
        assert!(WindowsSavedRecord::open(&directory).is_err());
        drop(intent);
        let retained = RETAINED.get().unwrap().lock().unwrap();
        let owner = retained
            .iter()
            .find(|o| &***o as *const Owner as usize == owner_address)
            .unwrap();
        assert_eq!(owner.renames.len(), 3);
        assert!(owner.deletes.is_empty());
        assert!(matches!(
            owner.handles[owner.parent.unwrap()].closed,
            Closed::Open
        ));
        assert!(
            owner
                .renames
                .iter()
                .all(|r| !r._buffer.is_empty() && !r._name.is_empty())
        );
    }
    #[test]
    fn inserted_rollback_capture_preserves_both_objects_and_caches_unknown_without_cleanup() {
        for mode in ["success", "collision", "reported-error"] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    ROLLBACK_CAPTURE_CHILD,
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env("TUI374_WINDOWS_ROLLBACK_CAPTURE_ROOT", &root)
                .env("TUI374_WINDOWS_ROLLBACK_CAPTURE_MODE", mode)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned rollback capture child failed ({mode}): {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            assert!(directory.join(MARKER).is_dir());
            assert!(WindowsSavedRecord::open(&directory).is_err());
            let mut private = fs::read_dir(&directory)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| {
                    p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(".operation-reconciliation-")
                })
                .map(|p| fs::read(p).unwrap())
                .collect::<Vec<_>>();
            private.sort();
            let mut expected = if mode == "collision" {
                assert_eq!(fs::read(directory.join(RECORD)).unwrap(), replacement());
                vec![legacy(), b"controlled-rollback-collision".to_vec()]
            } else {
                assert!(!directory.join(RECORD).exists());
                vec![legacy(), replacement()]
            };
            expected.sort();
            assert_eq!(private, expected);
            fs::remove_dir_all(root).unwrap();
        }
    }
}
