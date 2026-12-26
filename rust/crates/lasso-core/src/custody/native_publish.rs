//! Original-owner replacement publication; cooperative namespace boundary.
use super::*;
#[derive(Clone)]
struct Temporary {
    index: usize,
    name: String,
    raw: Vec<u8>,
}
pub(super) struct Publication {
    backup: Option<Temporary>,
    new: Option<Temporary>,
    old: Option<Temporary>,
    recovery: Temporary,
}
fn parent(owner: &Owner) -> Result<i32, SavedCustodyError> {
    owner.fd(owner.primary.ok_or_else(unresolved)?)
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
impl StdError for RandomFailure {}
fn random_name() -> Result<String, SavedCustodyError> {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|e| cause(RandomFailure { _original: e }))?;
    Ok(format!(
        ".operation-reconciliation-{}",
        nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
fn swap(parent: i32, from: &str, to: &str, present: bool) -> Result<(), SavedCustodyError> {
    let from = CString::new(from).map_err(cause)?;
    let to = CString::new(to).map_err(cause)?;
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::renameat2(
            parent,
            from.as_ptr(),
            parent,
            to.as_ptr(),
            if present {
                libc::RENAME_EXCHANGE
            } else {
                libc::RENAME_NOREPLACE
            },
        )
    };
    #[cfg(target_os = "macos")]
    let result = unsafe {
        libc::renameatx_np(
            parent,
            from.as_ptr(),
            parent,
            to.as_ptr(),
            if present {
                libc::RENAME_SWAP
            } else {
                libc::RENAME_EXCL
            },
        )
    };
    native(result).map(|_| ())
}
fn created(owner: &mut Owner, name: &str) -> Result<usize, SavedCustodyError> {
    let parent = owner.primary.ok_or_else(unresolved)?;
    let name = CString::new(name).map_err(cause)?;
    let fd = native(unsafe {
        libc::openat(
            owner.fd(parent)?,
            name.as_ptr(),
            libc::O_RDWR | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600,
        )
    })?;
    let index = owner.handles.len();
    let mut held = Box::new(unsafe { Held::opened(fd) });
    held._named_in = Some((parent, name));
    owner.handles.push(held);
    owner.handles[index].identify()?;
    Ok(index)
}
impl NativePreparedRecord {
    fn temporary(&mut self, name: String, raw: Vec<u8>) -> Result<Temporary, SavedCustodyError> {
        self.marker_matches()?;
        self.original_matches()?;
        let marker = self.marker;
        let owner = self.owner()?;
        write_guard(owner, marker)?;
        let index = created(owner, &name)?;
        strict_file(owner, index, &name)?;
        owner.journal_attempts.push(Arc::new(JournalAttempt {
            _slot: None,
            _kind: "private-file-write",
            _name: name.clone(),
            _file: index,
            _raw: raw.clone(),
            _written: 0,
            _readback: vec![],
            _read: 0,
            _initialized: false,
            _synced: false,
        }));
        let attempt = owner.journal_attempts.len() - 1;
        loop {
            write_guard(owner, marker)?;
            strict_file(owner, index, &name)?;
            let observation = &owner.journal_attempts[attempt];
            if observation._written == raw.len() {
                break;
            }
            let count = owner.handles[index]
                .file
                .write_at(
                    &observation._raw[observation._written..],
                    observation._written as u64,
                )
                .map_err(native_cause)?;
            if count == 0 {
                return Err(unresolved());
            }
            Arc::get_mut(&mut owner.journal_attempts[attempt])
                .ok_or_else(unresolved)?
                ._written += count;
        }
        write_guard(owner, marker)?;
        strict_file(owner, index, &name)?;
        owner.handles[index].file.sync_all().map_err(native_cause)?;
        Arc::get_mut(&mut owner.journal_attempts[attempt])
            .ok_or_else(unresolved)?
            ._synced = true;
        let temporary = Temporary { index, name, raw };
        self.verify(&temporary)?;
        Ok(temporary)
    }
    fn verify(&mut self, temporary: &Temporary) -> Result<(), SavedCustodyError> {
        let marker = self.marker;
        let owner = self.owner()?;
        write_guard(owner, marker)?;
        strict_file(owner, temporary.index, &temporary.name)?;
        let before = Identity::metadata(
            &owner.handles[temporary.index]
                .file
                .metadata()
                .map_err(native_cause)?,
        );
        if before.size != temporary.raw.len() as u64 {
            return Err(unresolved());
        }
        owner.journal_attempts.push(Arc::new(JournalAttempt {
            _slot: None,
            _kind: "private-file-readback",
            _name: temporary.name.clone(),
            _file: temporary.index,
            _raw: temporary.raw.clone(),
            _written: 0,
            _readback: vec![0; temporary.raw.len() + 1],
            _read: 0,
            _initialized: false,
            _synced: false,
        }));
        let attempt = owner.journal_attempts.len() - 1;
        loop {
            write_guard(owner, marker)?;
            strict_file(owner, temporary.index, &temporary.name)?;
            let observation =
                Arc::get_mut(&mut owner.journal_attempts[attempt]).ok_or_else(unresolved)?;
            if observation._read == observation._readback.len() {
                return Err(unresolved());
            }
            let count = owner.handles[temporary.index]
                .file
                .read_at(
                    &mut observation._readback[observation._read..],
                    observation._read as u64,
                )
                .map_err(native_cause)?;
            if count == 0 {
                break;
            }
            observation._read += count;
        }
        let after = Identity::metadata(
            &owner.handles[temporary.index]
                .file
                .metadata()
                .map_err(native_cause)?,
        );
        let observation = &owner.journal_attempts[attempt];
        if !before.frozen(&after)
            || observation._read != temporary.raw.len()
            || observation._readback[..observation._read] != temporary.raw
        {
            return Err(unresolved());
        }
        strict_file(owner, temporary.index, &temporary.name)
    }
    fn discard(&mut self, temporary: &Temporary) -> Result<(), SavedCustodyError> {
        self.verify(temporary)?;
        self.original_matches()?;
        self.marker_matches()?;
        let owner = self.owner()?;
        let identity = owner.handles[temporary.index].identity()?;
        owner.close_one(temporary.index)?;
        owner.validate()?;
        let name = CString::new(temporary.name.as_str()).map_err(cause)?;
        let mut observed = std::mem::MaybeUninit::<libc::stat>::uninit();
        native(unsafe {
            libc::fstatat(
                parent(owner)?,
                name.as_ptr(),
                observed.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        })?;
        let observed = unsafe { observed.assume_init() };
        #[cfg(target_os = "linux")]
        let (dev, mode) = (observed.st_dev, observed.st_mode);
        #[cfg(target_os = "macos")]
        let (dev, mode) = (observed.st_dev as u64, u32::from(observed.st_mode));
        if dev != identity.dev
            || observed.st_ino != identity.ino
            || mode != identity.mode
            || observed.st_uid != identity.uid
            || observed.st_nlink != 1
            || mode & 0o7777 != 0o600
        {
            return Err(unresolved());
        }
        native(unsafe { libc::unlinkat(parent(owner)?, name.as_ptr(), 0) })?;
        native(unsafe { libc::fsync(parent(owner)?) })?;
        Ok(())
    }
    pub(super) fn clean_publication_files(&mut self) -> Result<(), SavedCustodyError> {
        if let Some(publication) = &self.publication {
            let garbage = [
                publication.old.clone(),
                publication.backup.clone(),
                Some(publication.recovery.clone()),
            ];
            for file in garbage.into_iter().flatten() {
                self.discard(&file)?
            }
            self.publication = None;
        }
        Ok(())
    }
    fn stage_publication(&mut self) -> Result<(), SavedCustodyError> {
        if self.clearing || self.publication.is_some() || self.effect != "unchanged" {
            return Err(unresolved());
        }
        self.original_matches()?;
        self.marker_matches()?;
        let backup = match self.original.clone() {
            Some(raw) => Some(self.temporary(random_name()?, raw)?),
            None => None,
        };
        let new = self.temporary(random_name()?, self.replacement.clone())?;
        let raw=serde_json::to_vec(&json!({"version":1,"kind":"replace","original":self.original.as_deref().map(|b|STANDARD.encode(b)),"replacement":STANDARD.encode(&self.replacement),"backupName":backup.as_ref().map_or("",|b|b.name.as_str()),"preparedName":new.name})).map_err(cause)?;
        if raw.len() > 16384 {
            return Err(unresolved());
        }
        let recovery = self.temporary(
            "operation-reconciliation.json.publication-recovery.json".to_owned(),
            raw,
        )?;
        let parent = parent(self.owner()?)?;
        native(unsafe { libc::fsync(parent) })?;
        self.publication = Some(Publication {
            backup,
            new: Some(new),
            old: None,
            recovery,
        });
        Ok(())
    }
    fn apply_replacement(&mut self) -> Result<(), SavedCustodyError> {
        self.stage_publication()?;
        let new = self
            .publication
            .as_ref()
            .ok_or_else(unresolved)?
            .new
            .clone()
            .ok_or_else(unresolved)?;
        self.verify(&new)?;
        self.original_matches()?;
        self.marker_matches()?;
        let previous = self.target;
        let original = self.original.clone();
        self.point("before-publication")?;
        self.owner()?.publication_effect = NativePublicationEffect::Unresolved;
        swap(
            parent(self.owner()?)?,
            &new.name,
            RECORD,
            previous.is_some(),
        )?;
        if let Some(index) = previous {
            self.publication.as_mut().ok_or_else(unresolved)?.old = Some(Temporary {
                index,
                name: new.name.clone(),
                raw: original.ok_or_else(unresolved)?,
            });
        }
        let named_new = Temporary {
            index: new.index,
            name: RECORD.to_owned(),
            raw: new.raw,
        };
        self.publication.as_mut().ok_or_else(unresolved)?.new = Some(named_new.clone());
        self.point("after-publication")?;
        if let Some(old) = self.publication.as_ref().and_then(|p| p.old.clone()) {
            self.verify(&old)?
        }
        self.verify(&named_new)?;
        self.current = Some(self.replacement.clone());
        self.target = Some(new.index);
        let synced = self
            .point("publication-sync")
            .and_then(|()| native(unsafe { libc::fsync(parent(self.owner()?)?) }));
        if let Err(primary) = synced {
            // Only exact held/read-back identities can authorize rollback. A
            // failed rollback preserves both versions and the recovery marker.
            if let Err(rollback) = self.rollback() {
                return Err(combined(primary, rollback));
            }
            return Err(primary);
        }
        self.effect = "replacement_applied";
        self.owner()?.publication_effect = NativePublicationEffect::ReplacementApplied;
        self.point("after-publication-sync")?;
        Ok(())
    }
    fn rollback(&mut self) -> Result<(), SavedCustodyError> {
        let publication = self.publication.as_ref().ok_or_else(unresolved)?;
        let new = publication.new.clone().ok_or_else(unresolved)?;
        let old = publication.old.clone();
        self.verify(&new)?;
        if let Some(old) = &old {
            self.verify(old)?
        }
        self.original_matches()?;
        self.marker_matches()?;
        self.point("before-rollback")?;
        if let Some(old) = old {
            swap(parent(self.owner()?)?, &old.name, RECORD, true)?;
            let restored = Temporary {
                index: old.index,
                name: RECORD.to_owned(),
                raw: old.raw.clone(),
            };
            self.verify(&restored)?;
            let displaced = Temporary {
                index: new.index,
                name: old.name,
                raw: new.raw,
            };
            self.publication.as_mut().ok_or_else(unresolved)?.old = Some(displaced.clone());
            self.verify(&displaced)?;
            self.current = Some(old.raw);
            self.target = Some(old.index);
        } else {
            strict_file(self.owner()?, new.index, RECORD)?;
            let name = CString::new(RECORD).map_err(cause)?;
            native(unsafe { libc::unlinkat(parent(self.owner()?)?, name.as_ptr(), 0) })?;
            self.current = None;
            self.target = None;
        }
        native(unsafe { libc::fsync(parent(self.owner()?)?) })?;
        self.original_matches()?;
        self.effect = "unchanged";
        self.owner()?.publication_effect = NativePublicationEffect::Unchanged;
        self.point("after-rollback")?;
        Ok(())
    }
    /// Publishes this prepared replacement once, then verifies and settles its
    /// local effect. Any failure retains the original accepted-root metadata.
    pub fn publish_replacement(&mut self) -> Result<NativePublicationEffect, NativeOwnerError> {
        if self.clearing {
            return Err(report(unresolved(), None));
        }
        if let Some(result) = &self.result {
            return match result {
                Err(e) => Err(e.clone()),
                Ok(()) if self.effect == "replacement_applied" => {
                    Ok(NativePublicationEffect::ReplacementApplied)
                }
                _ => Err(report(unresolved(), None)),
            };
        }
        match self.apply_replacement() {
            Ok(()) => self
                .finish_settlement()
                .map(|()| NativePublicationEffect::ReplacementApplied),
            Err(primary) => Err(self.fail(primary)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{BufRead, BufReader, Write},
        os::unix::fs::{DirBuilderExt, PermissionsExt},
        process::{Command, Stdio},
        time::Duration,
    };
    static PHASE: Mutex<Option<&'static str>> = Mutex::new(None);
    fn fault(phase: &str) -> Result<(), SavedCustodyError> {
        if PHASE.lock().unwrap().is_some_and(|p| p == phase) {
            Err(native_cause(io::Error::other(
                "PRIVATE-PUBLISH-FAULT-SENTINEL",
            )))
        } else {
            Ok(())
        }
    }
    fn fixture() -> PathBuf {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "tui374-publication-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let dir = fs::canonicalize(dir).unwrap();
        fs::write(
            dir.join(".owned-custody-fixture"),
            b"generated-tui374-native-owner-v1",
        )
        .unwrap();
        dir
    }
    fn replacement() -> Vec<u8> {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../../.governance/project/evidence/374/retained-cases.json"
        ))
        .unwrap();
        cases[0]["raw"].as_str().unwrap().as_bytes().to_vec()
    }
    fn initial(dir: &Path, present: bool) -> Option<Vec<u8>> {
        if !present {
            return None;
        }
        let raw=br#"{"version":2,"operationId":"old","connectionName":"local","reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#.to_vec();
        fs::write(dir.join(RECORD), &raw).unwrap();
        fs::set_permissions(dir.join(RECORD), fs::Permissions::from_mode(0o600)).unwrap();
        Some(raw)
    }
    #[test]
    fn actual_replace_from_present_and_absent_settles_once_without_orphans() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        for present in [false, true] {
            let dir = fixture();
            let original = initial(&dir, present);
            let replacement = replacement();
            let mut p =
                NativePreparedRecord::prepare(&dir, original.as_deref(), &replacement).unwrap();
            assert_eq!(
                p.publish_replacement().unwrap(),
                NativePublicationEffect::ReplacementApplied
            );
            let journal = fs::read(dir.join(NAME)).unwrap();
            assert_eq!(
                p.publish_replacement().unwrap(),
                NativePublicationEffect::ReplacementApplied
            );
            assert_eq!(fs::read(dir.join(NAME)).unwrap(), journal);
            assert_eq!(
                p.settle_without_applying()
                    .unwrap_err()
                    .publication_effect(),
                NativePublicationEffect::ReplacementApplied
            );
            assert_eq!(fs::read(dir.join(RECORD)).unwrap(), replacement);
            assert!(!dir.join(PUBLICATION).exists());
            assert!(
                !dir.join("operation-reconciliation.json.publication-recovery.json")
                    .exists()
            );
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
            let mut reader = NativeSavedRecord::open(&dir).unwrap();
            assert_eq!(
                reader.record().unwrap().original_record_bytes(),
                replacement
            );
            reader.close().unwrap();
            fs::remove_dir_all(dir).unwrap();
        }
    }
    #[test]
    fn injected_boundaries_preserve_effects_evidence_original_objects_and_no_retries() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        for present in [false, true] {
            for phase in [
                "before-publication",
                "after-publication",
                "publication-sync",
                "after-publication-sync",
                "settled",
                "marker-unlinked",
                "ready_to_release",
            ] {
                let dir = fixture();
                let original = initial(&dir, present);
                let replacement = replacement();
                let mut p =
                    NativePreparedRecord::prepare(&dir, original.as_deref(), &replacement).unwrap();
                p.publication_hook = Some(fault);
                *PHASE.lock().unwrap() = Some(phase);
                let first = p.publish_replacement().unwrap_err();
                let snapshot = fs::read(dir.join(NAME)).unwrap();
                let second = p.publish_replacement().unwrap_err();
                assert!(Arc::ptr_eq(&first.0, &second.0));
                assert_eq!(fs::read(dir.join(NAME)).unwrap(), snapshot);
                let effect = first.publication_effect();
                let expected = match phase {
                    "before-publication" | "publication-sync" => NativePublicationEffect::Unchanged,
                    "after-publication" => NativePublicationEffect::Unresolved,
                    _ => NativePublicationEffect::ReplacementApplied,
                };
                assert_eq!(effect, expected);
                if matches!(phase, "before-publication" | "publication-sync") {
                    assert_eq!(fs::read(dir.join(RECORD)).ok(), original)
                } else {
                    assert_eq!(fs::read(dir.join(RECORD)).unwrap(), replacement)
                }
                if matches!(phase, "marker-unlinked" | "ready_to_release") {
                    assert!(!dir.join(PUBLICATION).exists());
                    assert!(SavedCustody::decode(&snapshot).is_err())
                } else {
                    assert!(dir.join(PUBLICATION).exists())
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
                assert!(!first.0._journal_attempts.is_empty());
                *PHASE.lock().unwrap() = None;
                println!(
                    "Retained owned publication boundary fixture {}",
                    dir.display()
                );
            }
        }
    }
    #[test]
    fn no_replace_primitive_preserves_unexpected_target() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let dir = fixture();
        fs::write(dir.join("from"), b"prepared").unwrap();
        fs::write(dir.join("to"), b"foreign").unwrap();
        let directory = File::open(&dir).unwrap();
        assert!(swap(directory.as_raw_fd(), "from", "to", false).is_err());
        assert_eq!(fs::read(dir.join("to")).unwrap(), b"foreign");
        assert_eq!(fs::read(dir.join("from")).unwrap(), b"prepared");
        fs::remove_dir_all(dir).unwrap();
    }
    static RACE_ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);
    fn injected_namespace_change(phase: &str) -> Result<(), SavedCustodyError> {
        if phase == "before-publication" {
            let root = RACE_ROOT.lock().unwrap();
            let root = root.as_ref().unwrap();
            let target = root.join(RECORD);
            if target.exists() {
                fs::rename(&target, root.join("retained-original")).unwrap()
            }
            fs::write(&target, b"FOREIGN-NAMESPACE-SENTINEL").unwrap();
            fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        }
        Ok(())
    }
    #[test]
    fn observed_namespace_race_preserves_foreign_bytes_without_general_cas_claim() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        for present in [false, true] {
            let dir = fixture();
            let original = initial(&dir, present);
            let mut p =
                NativePreparedRecord::prepare(&dir, original.as_deref(), &replacement()).unwrap();
            *RACE_ROOT.lock().unwrap() = Some(dir.clone());
            p.publication_hook = Some(injected_namespace_change);
            let error = p.publish_replacement().unwrap_err();
            assert_eq!(
                error.publication_effect(),
                NativePublicationEffect::Unresolved
            );
            if present {
                assert_eq!(fs::read(dir.join(RECORD)).unwrap(), replacement());
                let recovery: Value = serde_json::from_slice(
                    &fs::read(dir.join("operation-reconciliation.json.publication-recovery.json"))
                        .unwrap(),
                )
                .unwrap();
                assert_eq!(
                    fs::read(dir.join(recovery["preparedName"].as_str().unwrap())).unwrap(),
                    b"FOREIGN-NAMESPACE-SENTINEL"
                );
                assert_eq!(
                    fs::read(dir.join(recovery["backupName"].as_str().unwrap())).unwrap(),
                    original.unwrap()
                );
                assert!(!error.0._mismatches.is_empty());
            } else {
                assert_eq!(
                    fs::read(dir.join(RECORD)).unwrap(),
                    b"FOREIGN-NAMESPACE-SENTINEL"
                );
                assert_eq!(
                    error
                        .0
                        .primary
                        .cause
                        .as_ref()
                        .unwrap()
                        ._original
                        .downcast_ref::<io::Error>()
                        .unwrap()
                        .raw_os_error(),
                    Some(libc::EEXIST)
                )
            }
            assert!(dir.join(PUBLICATION).exists());
            assert!(NativeSavedRecord::open(&dir).is_err());
            println!("Retained owned namespace-race fixture {}", dir.display());
            *RACE_ROOT.lock().unwrap() = None;
        }
    }
    fn replacement_restore_collision(phase: &str) -> Result<(), SavedCustodyError> {
        if phase == "publication-sync" {
            return Err(native_cause(io::Error::other(
                "PRIVATE-REPLACEMENT-PRIMARY-SENTINEL",
            )));
        }
        if phase == "before-rollback" {
            let root = RACE_ROOT.lock().unwrap();
            let root = root.as_ref().unwrap();
            fs::rename(root.join(RECORD), root.join("retained-new")).unwrap();
            fs::write(root.join(RECORD), b"FOREIGN-ROLLBACK-SENTINEL").unwrap();
            fs::set_permissions(root.join(RECORD), fs::Permissions::from_mode(0o600)).unwrap()
        }
        Ok(())
    }
    #[test]
    fn failed_replacement_rollback_retains_primary_and_displaced_identity_failure() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let dir = fixture();
        let original = initial(&dir, true).unwrap();
        let mut p = NativePreparedRecord::prepare(&dir, Some(&original), &replacement()).unwrap();
        *RACE_ROOT.lock().unwrap() = Some(dir.clone());
        p.publication_hook = Some(replacement_restore_collision);
        let error = p.publish_replacement().unwrap_err();
        assert_eq!(
            error.publication_effect(),
            NativePublicationEffect::Unresolved
        );
        let pair = error
            .0
            .primary
            .cause
            .as_ref()
            .unwrap()
            ._original
            .downcast_ref::<RollbackFailure>()
            .unwrap();
        assert!(
            pair._primary
                .cause
                .as_ref()
                .unwrap()
                ._original
                .downcast_ref::<io::Error>()
                .unwrap()
                .to_string()
                .contains("PRIMARY-SENTINEL")
        );
        assert!(pair._rollback.unresolved());
        assert!(!error.0._mismatches.is_empty());
        let recovery: Value = serde_json::from_slice(
            &fs::read(dir.join("operation-reconciliation.json.publication-recovery.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            fs::read(dir.join(recovery["preparedName"].as_str().unwrap())).unwrap(),
            b"FOREIGN-ROLLBACK-SENTINEL"
        );
        assert_eq!(fs::read(dir.join(RECORD)).unwrap(), original);
        assert!(NativeSavedRecord::open(&dir).is_err());
        println!(
            "Retained owned replacement restore-collision fixture {}",
            dir.display()
        );
        *RACE_ROOT.lock().unwrap() = None;
    }
    fn park_after_swap(phase: &str) -> Result<(), SavedCustodyError> {
        if phase == "after-publication" {
            println!("SL_PUBLISHED_BEFORE_READBACK");
            std::io::stdout().flush().unwrap();
            loop {
                std::thread::park()
            }
        }
        Ok(())
    }
    #[test]
    fn publication_child_driver() {
        let Some(dir) = std::env::var_os("SL_TUI374_PUBLICATION_CHILD") else {
            return;
        };
        let dir = PathBuf::from(dir);
        assert_eq!(
            fs::read(dir.join(".owned-custody-fixture")).unwrap(),
            b"generated-tui374-native-owner-v1"
        );
        let original = fs::read(dir.join(RECORD)).ok();
        let mut p =
            NativePreparedRecord::prepare(&dir, original.as_deref(), &replacement()).unwrap();
        p.publication_hook = Some(park_after_swap);
        p.publish_replacement().unwrap();
        panic!("owned interruption unavailable")
    }
    #[test]
    fn actual_process_death_after_swap_preserves_both_versions_and_refuses_new_owner() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        for present in [false, true] {
            let dir = fixture();
            let original = initial(&dir, present);
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "custody::native::prepare::publication::tests::publication_child_driver",
                    "--nocapture",
                ])
                .env("SL_TUI374_PUBLICATION_CHILD", &dir)
                .env("PATH", "")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let stdout = child.stdout.take().unwrap();
            let (send, receive) = std::sync::mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stdout);
                let mut line = String::new();
                let reached = loop {
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break false,
                        Ok(_) => {
                            if line.contains("SL_PUBLISHED_BEFORE_READBACK") {
                                break true;
                            }
                            line.clear()
                        }
                    }
                };
                let _ = send.send(reached);
            });
            if receive.recv_timeout(Duration::from_secs(15)) != Ok(true) {
                let _ = child.kill();
                let output = child.wait_with_output().unwrap();
                panic!(
                    "owned publication child did not reach gate: {}",
                    String::from_utf8_lossy(&output.stderr)
                )
            }
            child.kill().unwrap();
            assert!(!child.wait().unwrap().success());
            assert_eq!(fs::read(dir.join(RECORD)).unwrap(), replacement());
            assert!(NativeSavedRecord::open(&dir).is_err());
            let recovery: Value = serde_json::from_slice(
                &fs::read(dir.join("operation-reconciliation.json.publication-recovery.json"))
                    .unwrap(),
            )
            .unwrap();
            if let Some(original) = original {
                assert_eq!(
                    fs::read(dir.join(recovery["backupName"].as_str().unwrap())).unwrap(),
                    original
                );
                assert_eq!(
                    fs::read(dir.join(recovery["preparedName"].as_str().unwrap())).unwrap(),
                    original
                )
            }
            println!(
                "Retained owned killed publication fixture {}",
                dir.display()
            );
        }
    }
}

#[path = "native_clear.rs"]
mod clear;
