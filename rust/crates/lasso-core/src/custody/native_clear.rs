//! Explicit exact-byte removal, without semantic cleanup authority.
use super::*;
impl NativePreparedRecord {
    fn check_cleanup_permit(&mut self) -> Result<(), SavedCustodyError> {
        let expected =
            crate::SavedOperation::decode(self.original.as_deref().ok_or_else(unresolved)?)
                .map_err(cause)?;
        let owner = self.owner()?;
        let Some(permit) = owner.cleanup_permit.as_ref() else {
            return Ok(());
        };
        let current = permit.metadata_if_fresh();
        let fresh = current.is_some();
        let same = current.map(|m| m.same_owner(&expected));
        owner.cleanup_checks.push(CleanupCheck {
            _fresh: fresh,
            _same_owner: same,
            _checked: std::time::Instant::now(),
        });
        if !fresh || same != Some(true) {
            return Err(unresolved());
        }
        Ok(())
    }
    /// Consumes the actual semantic permit and checks it again at the final
    /// guarded namespace mutation. A refusal retains ownership and evidence.
    pub fn clear_record_with_permit(
        &mut self,
        permit: crate::SavedCleanup,
    ) -> Result<NativePublicationEffect, NativeOwnerError> {
        if self.result.is_some() {
            return self.clear_record();
        }
        if let Some(owner) = self.reader.owner.inner.as_mut() {
            if owner.cleanup_permit.is_some() {
                return Err(self.fail(unresolved()));
            }
            owner.cleanup_permit = Some(Box::new(permit));
        } else {
            return Err(report(unresolved(), None));
        }
        if let Err(primary) = self.check_cleanup_permit() {
            return Err(self.fail(primary));
        }
        self.clear_record()
    }
    fn stage_clear(&mut self) -> Result<(), SavedCustodyError> {
        if !self.clearing || self.publication.is_some() || self.effect != "unchanged" {
            return Err(unresolved());
        }
        self.original_matches()?;
        self.marker_matches()?;
        let original = self.original.clone().ok_or_else(unresolved)?;
        let backup = self.temporary(random_name()?, original)?;
        let removed = Temporary {
            index: self.target.ok_or_else(unresolved)?,
            name: random_name()?,
            raw: self.original.clone().ok_or_else(unresolved)?,
        };
        let raw=serde_json::to_vec(&json!({"version":1,"kind":"clear","original":self.original.as_deref().map(|b|STANDARD.encode(b)),"replacement":null,"backupName":backup.name,"preparedName":removed.name})).map_err(cause)?;
        if raw.len() > 16384 {
            return Err(unresolved());
        }
        let recovery = self.temporary(
            "operation-reconciliation.json.publication-recovery.json".to_owned(),
            raw,
        )?;
        native(unsafe { libc::fsync(parent(self.owner()?)?) })?;
        self.publication = Some(Publication {
            backup: Some(backup),
            new: None,
            old: Some(removed),
            recovery,
        });
        Ok(())
    }
    fn restore_clear(&mut self) -> Result<(), SavedCustodyError> {
        let backup = self
            .publication
            .as_ref()
            .and_then(|p| p.old.clone())
            .ok_or_else(unresolved)?;
        self.verify(&backup)?;
        self.original_matches()?;
        self.marker_matches()?;
        self.point("before-clear-restore")?;
        swap(parent(self.owner()?)?, &backup.name, RECORD, false)?;
        let restored = Temporary {
            index: backup.index,
            name: RECORD.to_owned(),
            raw: backup.raw.clone(),
        };
        self.verify(&restored)?;
        self.current = Some(backup.raw);
        self.target = Some(backup.index);
        self.publication.as_mut().ok_or_else(unresolved)?.old = None;
        native(unsafe { libc::fsync(parent(self.owner()?)?) })?;
        self.original_matches()?;
        self.effect = "unchanged";
        self.owner()?.publication_effect = NativePublicationEffect::Unchanged;
        self.point("after-clear-restore")?;
        Ok(())
    }
    fn apply_clear(&mut self) -> Result<(), SavedCustodyError> {
        self.stage_clear()?;
        self.original_matches()?;
        self.marker_matches()?;
        let target = self.target.ok_or_else(unresolved)?;
        strict_file(self.owner()?, target, RECORD)?;
        self.point("before-clear")?;
        self.check_cleanup_permit()?;
        self.owner()?.publication_effect = NativePublicationEffect::Unresolved;
        let removed = self
            .publication
            .as_ref()
            .and_then(|p| p.old.clone())
            .ok_or_else(unresolved)?;
        swap(parent(self.owner()?)?, RECORD, &removed.name, false)?;
        self.current = None;
        self.target = None;
        self.point("after-clear")?;
        self.verify(&removed)?;
        self.original_matches()?;
        let synced = self
            .point("clear-sync")
            .and_then(|()| native(unsafe { libc::fsync(parent(self.owner()?)?) }));
        if let Err(primary) = synced {
            if let Err(rollback) = self.restore_clear() {
                return Err(combined(primary, rollback));
            }
            return Err(primary);
        }
        self.original_matches()?;
        self.effect = "clear_applied";
        self.owner()?.publication_effect = NativePublicationEffect::ClearApplied;
        self.point("after-clear-sync")?;
        Ok(())
    }
    /// Explicitly removes the exact prepared record once. The caller must prove
    /// operation-specific postconditions; terminal metadata alone is insufficient.
    pub fn clear_record(&mut self) -> Result<NativePublicationEffect, NativeOwnerError> {
        if !self.clearing {
            return Err(report(unresolved(), None));
        }
        if let Some(result) = &self.result {
            return match result {
                Err(e) => Err(e.clone()),
                Ok(()) if self.effect == "clear_applied" => {
                    Ok(NativePublicationEffect::ClearApplied)
                }
                _ => Err(report(unresolved(), None)),
            };
        }
        match self.apply_clear() {
            Ok(()) => self
                .finish_settlement()
                .map(|()| NativePublicationEffect::ClearApplied),
            Err(primary) => Err(self.fail(primary)),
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
    static RETIRE_AT_CAPTURE: Mutex<Option<crate::SessionRetirement>> = Mutex::new(None);
    fn retire_at_capture(phase: &str) -> Result<(), SavedCustodyError> {
        if phase == "before-clear" {
            RETIRE_AT_CAPTURE.lock().unwrap().as_ref().unwrap().retire()
        }
        Ok(())
    }
    #[test]
    fn guarded_clear_consumes_original_permit_and_rechecks_session_at_actual_capture() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        for mode in [
            "fresh",
            "wrong-owner",
            "already-retired",
            "retire-before-capture",
        ] {
            let (dir, _legacy) = fixture();
            let cases: Value = serde_json::from_str(include_str!(
                "../../../../../.governance/project/evidence/374/retained-cases.json"
            ))
            .unwrap();
            let raw = cases[0]["raw"].as_str().unwrap().as_bytes().to_vec();
            fs::write(dir.join(RECORD), &raw).unwrap();
            let mut metadata: Value = serde_json::from_slice(&raw).unwrap();
            if mode == "wrong-owner" {
                metadata["context"]["actorBinding"] = json!(format!("slrc_{}", "0".repeat(64)))
            }
            let metadata =
                crate::SavedOperation::decode(&serde_json::to_vec(&metadata).unwrap()).unwrap();
            let client = crate::Client::new("http://127.0.0.1:1", "PRIVATE-CREDENTIAL").unwrap();
            let permit = crate::SavedCleanup::issue(
                metadata.clone(),
                crate::CleanupBasis::ScalarPostcondition,
                client.retirement(),
            );
            let original_bytes_pointer = permit
                .metadata_if_fresh()
                .unwrap()
                .original_record_bytes()
                .as_ptr() as usize;
            let mut prepared = NativePreparedRecord::prepare_clear(&dir, &raw).unwrap();
            if mode == "already-retired" {
                client.retirement().retire()
            }
            if mode == "retire-before-capture" {
                *RETIRE_AT_CAPTURE.lock().unwrap() = Some(client.retirement());
                prepared.publication_hook = Some(retire_at_capture)
            }
            let result = prepared.clear_record_with_permit(permit);
            if mode == "fresh" {
                assert_eq!(result.unwrap(), NativePublicationEffect::ClearApplied);
                assert!(!dir.join(RECORD).exists());
                let mut reader = NativeSavedRecord::open(&dir).unwrap();
                assert!(reader.record().is_none());
                reader.close().unwrap();
                fs::remove_dir_all(dir).unwrap();
                continue;
            }
            let error = result.unwrap_err();
            assert_eq!(
                error.publication_effect(),
                NativePublicationEffect::Unchanged
            );
            assert_eq!(fs::read(dir.join(RECORD)).unwrap(), raw);
            assert!(dir.join(PUBLICATION).exists());
            let checks = &error.0._cleanup_checks;
            match mode {
                "wrong-owner" => {
                    assert_eq!(checks.len(), 1);
                    assert!(checks[0]._fresh);
                    assert_eq!(checks[0]._same_owner, Some(false))
                }
                "already-retired" => {
                    assert_eq!(checks.len(), 1);
                    assert!(!checks[0]._fresh);
                    assert_eq!(checks[0]._same_owner, None)
                }
                _ => {
                    assert_eq!(checks.len(), 2);
                    assert!(checks[0]._fresh && checks[0]._same_owner == Some(true));
                    assert!(!checks[1]._fresh);
                    assert_eq!(checks[1]._same_owner, None)
                }
            }
            let same = prepared
                .clear_record_with_permit(crate::SavedCleanup::issue(
                    metadata,
                    crate::CleanupBasis::ScalarPostcondition,
                    client.retirement(),
                ))
                .unwrap_err();
            assert!(Arc::ptr_eq(&error.0, &same.0));
            assert_eq!(same.0._cleanup_checks.len(), checks.len());
            let retained = RETAINED.get().unwrap().lock().unwrap();
            let owner = retained
                .iter()
                .find(|o| {
                    o.failure
                        .as_ref()
                        .is_some_and(|f| Arc::ptr_eq(&f.0, &error.0))
                })
                .unwrap();
            let original = owner.cleanup_permit.as_ref().unwrap();
            if mode == "wrong-owner" {
                assert_eq!(
                    original
                        .metadata_if_fresh()
                        .unwrap()
                        .original_record_bytes()
                        .as_ptr() as usize,
                    original_bytes_pointer
                )
            } else {
                assert!(original.metadata_if_fresh().is_none())
            }
            println!("Retained owned guarded-clear fixture {}", dir.display());
            *RETIRE_AT_CAPTURE.lock().unwrap() = None;
        }
    }
    #[test]
    fn guarded_clear_never_relabels_successful_no_apply_settlement_as_clear_applied() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let (dir, raw) = fixture();
        let metadata = crate::SavedOperation::decode(&raw).unwrap();
        let client = crate::Client::new("http://127.0.0.1:1", "PRIVATE-CREDENTIAL").unwrap();
        let mut prepared = NativePreparedRecord::prepare_clear(&dir, &raw).unwrap();
        prepared.settle_without_applying().unwrap();
        let custody = fs::read(dir.join(NAME)).unwrap();
        let permit = crate::SavedCleanup::issue(
            metadata,
            crate::CleanupBasis::ReviewedLocalRetirement,
            client.retirement(),
        );
        let error = prepared.clear_record_with_permit(permit).unwrap_err();
        assert_eq!(
            error.publication_effect(),
            NativePublicationEffect::Unchanged
        );
        assert_eq!(fs::read(dir.join(RECORD)).unwrap(), raw);
        assert_eq!(fs::read(dir.join(NAME)).unwrap(), custody);
        assert!(!dir.join(PUBLICATION).exists());
        fs::remove_dir_all(dir).unwrap();
    }
    static PHASE: Mutex<Option<&'static str>> = Mutex::new(None);
    fn fault(phase: &str) -> Result<(), SavedCustodyError> {
        if PHASE.lock().unwrap().is_some_and(|p| p == phase) {
            Err(native_cause(io::Error::other(
                "PRIVATE-CLEAR-FAULT-SENTINEL",
            )))
        } else {
            Ok(())
        }
    }
    fn fixture() -> (PathBuf, Vec<u8>) {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "tui374-clear-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let dir = fs::canonicalize(dir).unwrap();
        fs::write(
            dir.join(".owned-custody-fixture"),
            b"generated-tui374-native-owner-v1",
        )
        .unwrap();
        let raw=br#"{"version":2,"operationId":"old","connectionName":"local","reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#.to_vec();
        fs::write(dir.join(RECORD), &raw).unwrap();
        fs::set_permissions(dir.join(RECORD), fs::Permissions::from_mode(0o600)).unwrap();
        (dir, raw)
    }
    #[test]
    fn explicit_clear_caches_applied_result_and_previous_metadata_stays_in_custody_preimage() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let (dir, raw) = fixture();
        let mut p = NativePreparedRecord::prepare_clear(&dir, &raw).unwrap();
        assert_eq!(
            p.clear_record().unwrap(),
            NativePublicationEffect::ClearApplied
        );
        let snapshot = fs::read(dir.join(NAME)).unwrap();
        assert_eq!(
            p.clear_record().unwrap(),
            NativePublicationEffect::ClearApplied
        );
        assert_eq!(fs::read(dir.join(NAME)).unwrap(), snapshot);
        assert_eq!(
            p.settle_without_applying()
                .unwrap_err()
                .publication_effect(),
            NativePublicationEffect::ClearApplied
        );
        assert!(!dir.join(RECORD).exists());
        assert!(!dir.join(PUBLICATION).exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        let mut reader = NativeSavedRecord::open(&dir).unwrap();
        assert!(reader.record().is_none());
        reader.close().unwrap();
        let decoded = SavedCustody::decode(&snapshot).unwrap();
        assert_eq!(decoded.record.unwrap().decoded_original, Some(raw));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn explicit_clear_faults_preserve_applied_unknown_or_restored_effect_and_never_retry() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        for phase in [
            "before-clear",
            "after-clear",
            "clear-sync",
            "after-clear-sync",
            "settled",
            "marker-unlinked",
            "ready_to_release",
        ] {
            let (dir, raw) = fixture();
            let mut p = NativePreparedRecord::prepare_clear(&dir, &raw).unwrap();
            p.publication_hook = Some(fault);
            *PHASE.lock().unwrap() = Some(phase);
            let first = p.clear_record().unwrap_err();
            let snapshot = fs::read(dir.join(NAME)).unwrap();
            let second = p.clear_record().unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert_eq!(fs::read(dir.join(NAME)).unwrap(), snapshot);
            let expected = match phase {
                "before-clear" | "clear-sync" => NativePublicationEffect::Unchanged,
                "after-clear" => NativePublicationEffect::Unresolved,
                _ => NativePublicationEffect::ClearApplied,
            };
            assert_eq!(first.publication_effect(), expected);
            if matches!(phase, "before-clear" | "clear-sync") {
                assert_eq!(fs::read(dir.join(RECORD)).unwrap(), raw)
            } else {
                assert!(!dir.join(RECORD).exists())
            }
            if matches!(phase, "marker-unlinked" | "ready_to_release") {
                assert!(!dir.join(PUBLICATION).exists());
                assert!(SavedCustody::decode(&snapshot).is_err())
            } else {
                assert!(dir.join(PUBLICATION).exists())
            }
            assert!(!first.to_string().contains("SENTINEL"));
            println!("Retained owned clear boundary fixture {}", dir.display());
            *PHASE.lock().unwrap() = None;
        }
    }
    fn pause_clear(phase: &str) -> Result<(), SavedCustodyError> {
        if phase == "after-clear" {
            use std::io::Write;
            println!("SL_CAPTURED_CLEAR_BEFORE_READBACK");
            std::io::stdout().flush().unwrap();
            loop {
                std::thread::park()
            }
        }
        Ok(())
    }
    #[test]
    fn clear_child_driver() {
        let Some(dir) = std::env::var_os("SL_TUI374_CLEAR_CHILD") else {
            return;
        };
        let dir = PathBuf::from(dir);
        assert_eq!(
            fs::read(dir.join(".owned-custody-fixture")).unwrap(),
            b"generated-tui374-native-owner-v1"
        );
        let raw = fs::read(dir.join(RECORD)).unwrap();
        let mut p = NativePreparedRecord::prepare_clear(&dir, &raw).unwrap();
        p.publication_hook = Some(pause_clear);
        p.clear_record().unwrap();
        panic!("owned interruption unavailable")
    }
    #[test]
    fn actual_owner_death_after_capture_preserves_original_and_refuses_automatic_clear_completion()
    {
        use std::{
            io::{BufRead, BufReader},
            process::{Command, Stdio},
            time::Duration,
        };
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let (dir, raw) = fixture();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "custody::native::prepare::publication::clear::tests::clear_child_driver",
                "--nocapture",
            ])
            .env("SL_TUI374_CLEAR_CHILD", &dir)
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
                        if line.contains("SL_CAPTURED_CLEAR_BEFORE_READBACK") {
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
                "owned clear child did not reach gate: {}",
                String::from_utf8_lossy(&output.stderr)
            )
        }
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        assert!(!dir.join(RECORD).exists());
        assert!(NativeSavedRecord::open(&dir).is_err());
        let recovery: Value = serde_json::from_slice(
            &fs::read(dir.join("operation-reconciliation.json.publication-recovery.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            fs::read(dir.join(recovery["backupName"].as_str().unwrap())).unwrap(),
            raw
        );
        assert_eq!(
            fs::read(dir.join(recovery["preparedName"].as_str().unwrap())).unwrap(),
            raw
        );
        assert!(dir.join(PUBLICATION).exists());
        println!("Retained owned killed clear fixture {}", dir.display());
    }
    static RACE_ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);
    fn race(phase: &str) -> Result<(), SavedCustodyError> {
        let root = RACE_ROOT.lock().unwrap();
        let root = root.as_ref().unwrap();
        if phase == "before-clear" {
            fs::rename(root.join(RECORD), root.join("retained-original")).unwrap();
            fs::write(root.join(RECORD), b"FOREIGN-CLEAR-SENTINEL").unwrap();
            fs::set_permissions(root.join(RECORD), fs::Permissions::from_mode(0o600)).unwrap()
        }
        Ok(())
    }
    fn restore_collision(phase: &str) -> Result<(), SavedCustodyError> {
        if phase == "clear-sync" {
            return Err(native_cause(io::Error::other(
                "PRIVATE-CLEAR-PRIMARY-SENTINEL",
            )));
        }
        if phase == "before-clear-restore" {
            let root = RACE_ROOT.lock().unwrap();
            let root = root.as_ref().unwrap();
            fs::write(root.join(RECORD), b"FOREIGN-RESTORE-SENTINEL").unwrap();
            fs::set_permissions(root.join(RECORD), fs::Permissions::from_mode(0o600)).unwrap()
        }
        Ok(())
    }
    #[test]
    fn failed_restore_preserves_both_original_failures_and_never_overwrites_appeared_record() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let (dir, raw) = fixture();
        let mut p = NativePreparedRecord::prepare_clear(&dir, &raw).unwrap();
        *RACE_ROOT.lock().unwrap() = Some(dir.clone());
        p.publication_hook = Some(restore_collision);
        let error = p.clear_record().unwrap_err();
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
        assert_eq!(
            pair._rollback
                .cause
                .as_ref()
                .unwrap()
                ._original
                .downcast_ref::<io::Error>()
                .unwrap()
                .raw_os_error(),
            Some(libc::EEXIST)
        );
        assert!(!error.to_string().contains("SENTINEL"));
        assert_eq!(
            fs::read(dir.join(RECORD)).unwrap(),
            b"FOREIGN-RESTORE-SENTINEL"
        );
        let recovery: Value = serde_json::from_slice(
            &fs::read(dir.join("operation-reconciliation.json.publication-recovery.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            fs::read(dir.join(recovery["backupName"].as_str().unwrap())).unwrap(),
            raw
        );
        assert_eq!(
            fs::read(dir.join(recovery["preparedName"].as_str().unwrap())).unwrap(),
            raw
        );
        println!(
            "Retained owned clear restore-collision fixture {}",
            dir.display()
        );
        *RACE_ROOT.lock().unwrap() = None;
    }
    #[test]
    fn observed_substitution_is_captured_and_preserved_without_atomic_identity_cas_claim() {
        let _isolation = NATIVE_TESTS.lock().unwrap();
        let (dir, raw) = fixture();
        let mut p = NativePreparedRecord::prepare_clear(&dir, &raw).unwrap();
        *RACE_ROOT.lock().unwrap() = Some(dir.clone());
        p.publication_hook = Some(race);
        let error = p.clear_record().unwrap_err();
        assert_eq!(
            error.publication_effect(),
            NativePublicationEffect::Unresolved
        );
        assert!(!dir.join(RECORD).exists());
        let recovery: Value = serde_json::from_slice(
            &fs::read(dir.join("operation-reconciliation.json.publication-recovery.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            fs::read(dir.join(recovery["preparedName"].as_str().unwrap())).unwrap(),
            b"FOREIGN-CLEAR-SENTINEL"
        );
        assert_eq!(
            fs::read(dir.join(recovery["backupName"].as_str().unwrap())).unwrap(),
            raw
        );
        assert!(NativeSavedRecord::open(&dir).is_err());
        println!(
            "Retained owned clear substitution fixture {}",
            dir.display()
        );
        *RACE_ROOT.lock().unwrap() = None;
    }
}
