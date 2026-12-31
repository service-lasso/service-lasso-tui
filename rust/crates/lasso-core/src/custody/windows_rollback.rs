//! Dormant explicit rollback restoration, disposal and explicit settlement.
use super::*;
impl WindowsPreparedRecord {
    /// Restores only the pinned preimage after positive rollback capture.
    /// The displaced replacement and marker remain held; this never settles.
    pub fn restore_original_after_rollback_capture(&mut self) -> Result<(), WindowsOwnerError> {
        if self.clearing
            || self.original.is_none()
            || self.rollback.as_ref().is_some_and(|r| r.cleanup.is_some())
        {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = self.rollback.as_ref().and_then(|r| r.restoration.as_ref()) {
            return result.clone();
        }
        if let Some(Err(error)) = &self.result {
            return Err(error.clone());
        }
        let admitted = self
            .rollback
            .as_ref()
            .is_some_and(|r| r.target.is_some() && matches!(r.result, Some(Ok(()))))
            && self.capture.as_ref().is_some_and(|c| {
                c.target.is_some()
                    && matches!(c.result, Some(Ok(())))
                    && c.cleanup.is_none()
                    && c.restoration.is_none()
            })
            && self.current.is_none()
            && self.target.is_none()
            && self.dirty
            && self.result.is_none();
        if !admitted {
            return Err(private_report(unresolved(), None));
        }
        let outcome = (|| {
            self.original_matches()?;
            self.captured_matches()?;
            self.rollback_matches()?;
            let original = self
                .capture
                .as_ref()
                .and_then(|c| c.target.as_ref())
                .ok_or_else(unresolved)?;
            let (index, name, identity) =
                (original.index, original.name.clone(), original.identity);
            let actual = self.rename_no_replace(index, &name, identity, RECORD)?;
            self.target = Some(index);
            self.current_identity = Some(actual);
            self.current = Some(self.original.clone().ok_or_else(unresolved)?);
            self.capture
                .as_mut()
                .expect("current original capture")
                .target = None;
            self.effect = "unchanged";
            self.original_matches()?;
            self.rollback_matches()?;
            self.owner()?.publication_effect = WindowsPublicationEffect::Unchanged;
            Ok(())
        })();
        let result = outcome.map_err(|e| self.fail(e));
        self.rollback
            .as_mut()
            .expect("current rollback capture")
            .restoration = Some(result.clone());
        result
    }
    /// Settles only a positively restored and disposed explicit rollback.
    /// This grants no service-operation or automatic-retirement authority.
    pub fn settle_rolled_back_replacement(&mut self) -> Result<(), WindowsOwnerError> {
        if self.clearing || self.original.is_none() {
            return Err(private_report(unresolved(), None));
        }
        if self.rollback.as_ref().is_some_and(|r| r.settlement_started) {
            return self
                .result
                .clone()
                .unwrap_or_else(|| Err(private_report(unresolved(), None)));
        }
        if let Some(Err(error)) = &self.result {
            return Err(error.clone());
        }
        let admitted = self.rollback.as_ref().is_some_and(|r| {
            r.target.is_none()
                && matches!(r.result, Some(Ok(())))
                && matches!(r.restoration, Some(Ok(())))
                && matches!(r.cleanup, Some(Ok(())))
        }) && self
            .capture
            .as_ref()
            .is_some_and(|c| c.target.is_none() && matches!(c.result, Some(Ok(()))))
            && self
                .publication
                .as_ref()
                .is_some_and(|p| p.applied && matches!(p.result, Some(Ok(()))))
            && self.effect == "unchanged"
            && self.current == self.original
            && self.target.is_some()
            && self.dirty
            && self.result.is_none();
        if !admitted {
            return Err(private_report(unresolved(), None));
        }
        self.rollback
            .as_mut()
            .expect("current rollback")
            .settlement_started = true;
        let outcome = (|| {
            self.original_matches()?;
            self.write_guard()?;
            // Inspect only names created by this intent, never sweep a directory.
            // Each native rename allocation retains its exact destination name.
            let owner = self.owner()?;
            let parent = owner.parent.ok_or_else(unresolved)?;
            let mut names = owner
                .renames
                .iter()
                .map(|r| String::from_utf16(&r._name).map_err(cause))
                .collect::<Result<Vec<_>, _>>()?;
            names.extend(owner.temporaries.iter().map(|t| t._name.clone()));
            names.sort();
            names.dedup();
            for name in names.into_iter().filter(|n| n != RECORD) {
                if owner.named(parent, OsStr::new(&name), false)?.is_some() {
                    return Err(unresolved());
                }
            }
            Ok(())
        })();
        if let Err(error) = outcome {
            return Err(self.fail(error));
        }
        self.finish_settlement()
    }
    /// Deletes only the displaced replacement after positive original restoration.
    /// Canonical metadata, marker and exclusions remain held; never settles.
    pub fn dispose_rolled_back_replacement(&mut self) -> Result<(), WindowsOwnerError> {
        if self.clearing
            || self.original.is_none()
            || self.rollback.as_ref().is_some_and(|r| r.settlement_started)
        {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = self.rollback.as_ref().and_then(|r| r.cleanup.as_ref()) {
            return result.clone();
        }
        if let Some(Err(error)) = &self.result {
            return Err(error.clone());
        }
        let admitted = self.rollback.as_ref().is_some_and(|r| {
            r.target.is_some()
                && matches!(r.result, Some(Ok(())))
                && matches!(r.restoration, Some(Ok(())))
        }) && self.effect == "unchanged"
            && self.current == self.original
            && self.target.is_some()
            && self.dirty
            && self.result.is_none();
        if !admitted {
            return Err(private_report(unresolved(), None));
        }
        let outcome = (|| {
            self.original_matches()?;
            self.rollback_matches()?;
            self.write_guard()?;
            let displaced = self
                .rollback
                .as_ref()
                .and_then(|r| r.target.as_ref())
                .ok_or_else(unresolved)?;
            let (index, name) = (displaced.index, displaced.name.clone());
            self.dispose_pinned_file(index, &name)?;
            self.original_matches()?;
            self.write_guard()?;
            self.rollback
                .as_mut()
                .expect("current rollback capture")
                .target = None;
            Ok(())
        })();
        let result = outcome.map_err(|e| self.fail(e));
        self.rollback
            .as_mut()
            .expect("current rollback capture")
            .cleanup = Some(result.clone());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{collision, fixture, legacy, replacement};
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::{fs, process::Command};
    const CHILD: &str =
        "custody::windows_native::preparation::publication::rollback::tests::child_restore";
    #[test]
    fn child_restore() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_ROLLBACK_RESTORE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_ROLLBACK_RESTORE_MODE").unwrap();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let original = legacy();
        private_fixture::write(directory.join(RECORD), &original);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&original), &replacement()).unwrap();
        assert!(intent.restore_original_after_rollback_capture().is_err());
        intent.capture_existing_record().unwrap();
        intent.apply_captured_replacement().unwrap();
        assert!(intent.restore_original_after_rollback_capture().is_err());
        intent.capture_inserted_for_rollback().unwrap();
        let before_restore = intent.owner().unwrap().renames.len();
        intent.capture_inserted_for_rollback().unwrap();
        assert_eq!(intent.owner().unwrap().renames.len(), before_restore);
        let owner_address = intent.owner().unwrap() as *const Owner as usize;
        if mode == "collision" {
            intent.owner().unwrap().rename_before_hook = Some(collision);
        } else if mode == "reported-error" {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        if mode == "success" {
            intent.restore_original_after_rollback_capture().unwrap();
            intent.original_matches().unwrap();
            intent.rollback_matches().unwrap();
            assert_eq!(intent.current.as_deref(), Some(original.as_slice()));
            assert_eq!(intent.effect, "unchanged");
            assert!(intent.capture.as_ref().unwrap().target.is_none());
            let before = intent.owner().unwrap().renames.len();
            intent.restore_original_after_rollback_capture().unwrap();
            assert!(intent.capture_inserted_for_rollback().is_err());
            assert_eq!(intent.owner().unwrap().renames.len(), before);
        } else {
            let first = intent
                .restore_original_after_rollback_capture()
                .unwrap_err();
            let second = intent
                .restore_original_after_rollback_capture()
                .unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert_eq!(first.0._renames.len(), 4);
            assert_eq!(
                first.publication_effect(),
                WindowsPublicationEffect::Unresolved
            );
            if mode == "reported-error" {
                assert_eq!(first.0._renames.last().unwrap()._status, Some(0));
            }
        }
        let rename_count = |intent: &WindowsPreparedRecord| {
            if let Some(owner) = intent.reader.owner.inner.as_ref() {
                owner.renames.len()
            } else {
                let retained = RETAINED.get().unwrap().lock().unwrap();
                retained
                    .iter()
                    .find(|o| &***o as *const Owner as usize == owner_address)
                    .unwrap()
                    .renames
                    .len()
            }
        };
        let before_recapture = rename_count(&intent);
        assert_eq!(before_recapture, 4);
        assert!(intent.capture_inserted_for_rollback().is_err());
        assert_eq!(rename_count(&intent), before_recapture);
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
        assert_eq!(owner.renames.len(), 4);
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
    fn rollback_restoration_preserves_displaced_replacement_and_refuses_cleanup_on_unknown() {
        for mode in ["success", "collision", "reported-error"] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_ROLLBACK_RESTORE_ROOT", &root)
                .env("TUI374_WINDOWS_ROLLBACK_RESTORE_MODE", mode)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned rollback restoration child failed ({mode}): {}",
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
                assert_eq!(
                    fs::read(directory.join(RECORD)).unwrap(),
                    b"foreign-collision-preserved"
                );
                vec![legacy(), replacement()]
            } else {
                assert_eq!(fs::read(directory.join(RECORD)).unwrap(), legacy());
                vec![replacement()]
            };
            expected.sort();
            assert_eq!(private, expected);
            fs::remove_dir_all(root).unwrap();
        }
    }
    static DISPLACED_CLOSE_TARGET: AtomicUsize = AtomicUsize::new(0);
    static DISPLACED_CLOSES: AtomicUsize = AtomicUsize::new(0);
    fn ambiguous_displaced_close(handle: HANDLE, custody: bool) -> io::Result<()> {
        close_native(handle)?;
        if handle as usize != DISPLACED_CLOSE_TARGET.load(Ordering::SeqCst) {
            return Ok(());
        }
        assert!(!custody);
        DISPLACED_CLOSES.fetch_add(1, Ordering::SeqCst);
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "controlled displaced close ambiguity",
        ))
    }
    const DISPOSE_CHILD: &str =
        "custody::windows_native::preparation::publication::rollback::tests::child_dispose";
    #[test]
    fn child_dispose() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_ROLLBACK_DISPOSE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let kind = std::env::var("TUI374_WINDOWS_ROLLBACK_ORIGINAL_KIND").unwrap();
        let mode = std::env::var("TUI374_WINDOWS_ROLLBACK_DISPOSE_MODE").unwrap();
        assert!(matches!(kind.as_str(), "v2" | "v3"));
        let original = if kind == "v2" {
            legacy()
        } else {
            replacement()
        };
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        private_fixture::write(directory.join(RECORD), &original);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&original), &replacement()).unwrap();
        let original_index = intent.target.unwrap();
        let original_identity = intent.current_identity.unwrap();
        assert!(intent.dispose_rolled_back_replacement().is_err());
        intent.capture_existing_record().unwrap();
        intent.apply_captured_replacement().unwrap();
        intent.capture_inserted_for_rollback().unwrap();
        assert!(intent.dispose_rolled_back_replacement().is_err());
        intent.restore_original_after_rollback_capture().unwrap();
        let displaced_index = intent
            .rollback
            .as_ref()
            .unwrap()
            .target
            .as_ref()
            .unwrap()
            .index;
        assert_ne!(displaced_index, original_index);
        let owner = intent.owner().unwrap();
        let owner_address = owner as *const Owner as usize;
        if mode == "close-unknown" {
            DISPLACED_CLOSE_TARGET.store(
                owner.handle(displaced_index).unwrap() as usize,
                Ordering::SeqCst,
            );
            owner.close_hook = Some(ambiguous_displaced_close);
        }
        if mode == "success" {
            intent.dispose_rolled_back_replacement().unwrap();
            intent.dispose_rolled_back_replacement().unwrap();
            intent.original_matches().unwrap();
            assert_eq!(intent.current.as_deref(), Some(original.as_slice()));
            assert_eq!(intent.target, Some(original_index));
            assert!(intent.current_identity.unwrap().frozen(original_identity));
            assert!(intent.rollback.as_ref().unwrap().target.is_none());
        } else {
            let first = intent.dispose_rolled_back_replacement().unwrap_err();
            let second = intent.dispose_rolled_back_replacement().unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert_eq!(DISPLACED_CLOSES.load(Ordering::SeqCst), 1);
            assert_eq!(first.0._deletes.len(), 1);
            assert!(first.0._deletes[0]._returned.is_some_and(|v| v != 0));
        }
        assert!(intent.restore_original_after_rollback_capture().is_err());
        assert!(intent.capture_inserted_for_rollback().is_err());
        assert!(intent.dispose_replaced_original().is_err());
        assert!(intent.settle_without_applying().is_err());
        assert!(intent.settle_applied_replacement().is_err());
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), original);
        assert!(directory.join(MARKER).is_dir());
        assert!(WindowsSavedRecord::open(&directory).is_err());
        drop(intent);
        let retained = RETAINED.get().unwrap().lock().unwrap();
        let owner = retained
            .iter()
            .find(|o| &***o as *const Owner as usize == owner_address)
            .unwrap();
        assert_eq!(owner.deletes.len(), 1);
        assert_eq!(owner.deletes[0]._file, displaced_index);
        assert!(matches!(owner.handles[original_index].closed, Closed::Open));
        assert!(matches!(
            owner.handles[owner.parent.unwrap()].closed,
            Closed::Open
        ));
        assert_eq!(owner.renames.len(), 4);
        if mode == "close-unknown" {
            assert!(matches!(
                owner.handles[displaced_index].closed,
                Closed::Unknown
            ));
        } else {
            assert!(matches!(
                owner.handles[displaced_index].closed,
                Closed::Positive
            ));
        }
    }

    #[test]
    fn rollback_disposal_keeps_exact_v2_v3_preimage_and_retains_actual_close_ambiguity() {
        for (kind, mode) in [
            ("v2", "success"),
            ("v3", "success"),
            ("v3", "close-unknown"),
        ] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", DISPOSE_CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_ROLLBACK_DISPOSE_ROOT", &root)
                .env("TUI374_WINDOWS_ROLLBACK_DISPOSE_MODE", mode)
                .env("TUI374_WINDOWS_ROLLBACK_ORIGINAL_KIND", kind)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned rollback disposal child failed ({kind}/{mode}): {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            let original = if kind == "v2" {
                legacy()
            } else {
                replacement()
            };
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), original);
            assert!(directory.join(MARKER).is_dir());
            assert!(WindowsSavedRecord::open(&directory).is_err());
            assert!(!fs::read_dir(&directory).unwrap().any(|entry| {
                entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".operation-reconciliation-")
            }));
            fs::remove_dir_all(root).unwrap();
        }
    }
    static RELEASE_CLOSES: AtomicUsize = AtomicUsize::new(0);
    fn ambiguous_release(handle: HANDLE, custody: bool) -> io::Result<()> {
        close_native(handle)?;
        if custody {
            RELEASE_CLOSES.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "controlled rollback release ambiguity",
            ))
        } else {
            Ok(())
        }
    }
    const SETTLE_CHILD: &str =
        "custody::windows_native::preparation::publication::rollback::tests::child_settle";
    #[test]
    fn child_settle() {
        let Some(root) = std::env::var_os("TUI374_WINDOWS_ROLLBACK_SETTLE_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-publication")).unwrap(),
            b"generated-publication-v1"
        );
        let kind = std::env::var("TUI374_WINDOWS_ROLLBACK_ORIGINAL_KIND").unwrap();
        let mode = std::env::var("TUI374_WINDOWS_ROLLBACK_SETTLE_MODE").unwrap();
        let original = if kind == "v2" {
            legacy()
        } else {
            replacement()
        };
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        private_fixture::write(directory.join(RECORD), &original);
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, Some(&original), &replacement()).unwrap();
        assert!(intent.settle_rolled_back_replacement().is_err());
        intent.capture_existing_record().unwrap();
        intent.apply_captured_replacement().unwrap();
        assert_eq!(
            intent.owner().unwrap().publication_effect,
            WindowsPublicationEffect::ReplacementApplied
        );
        intent.capture_inserted_for_rollback().unwrap();
        assert_eq!(
            intent.owner().unwrap().publication_effect,
            WindowsPublicationEffect::Unresolved
        );
        intent.restore_original_after_rollback_capture().unwrap();
        assert_eq!(
            intent.owner().unwrap().publication_effect,
            WindowsPublicationEffect::Unchanged
        );
        assert!(intent.settle_rolled_back_replacement().is_err());
        intent.dispose_rolled_back_replacement().unwrap();
        if mode == "reappeared" {
            let name = String::from_utf16(&intent.owner().unwrap().renames[0]._name).unwrap();
            assert_ne!(name, RECORD);
            fs::write(directory.join(&name), b"foreign-reappeared-preserved").unwrap();
            let first = intent.settle_rolled_back_replacement().unwrap_err();
            let second = intent.settle_rolled_back_replacement().unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert_eq!(first.0._deletes.len(), 1);
            assert_eq!(
                first.publication_effect(),
                WindowsPublicationEffect::Unchanged
            );
            assert_eq!(
                fs::read(directory.join(name)).unwrap(),
                b"foreign-reappeared-preserved"
            );
            assert!(directory.join(MARKER).is_dir());
            assert!(WindowsSavedRecord::open(&directory).is_err());
        } else if mode == "release-unknown" {
            let owner_address = intent.owner().unwrap() as *const Owner as usize;
            intent.owner().unwrap().close_hook = Some(ambiguous_release);
            let first = intent.settle_rolled_back_replacement().unwrap_err();
            let second = intent.settle_rolled_back_replacement().unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            assert_eq!(RELEASE_CLOSES.load(Ordering::SeqCst), 1);
            assert_eq!(
                first.publication_effect(),
                WindowsPublicationEffect::Unchanged
            );
            let retained = RETAINED.get().unwrap().lock().unwrap();
            let owner = retained
                .iter()
                .find(|o| &***o as *const Owner as usize == owner_address)
                .unwrap();
            assert!(owner.handles[owner.custody.unwrap()].closed == Closed::Unknown);
            assert!(owner.handles[owner.parent.unwrap()].closed == Closed::Open);
            assert_eq!(owner.renames.len(), 4);
            assert_eq!(owner.deletes.len(), 2);
            assert!(
                owner
                    .writes
                    .iter()
                    .all(|w| w._synced && w._raw == w._readback)
            );
            assert!(WindowsSavedRecord::open(&directory).is_err());
            assert!(!directory.join(MARKER).exists());
        } else {
            intent.settle_rolled_back_replacement().unwrap();
            intent.settle_rolled_back_replacement().unwrap();
            assert!(!intent.dirty);
            assert!(intent.reader.owner.inner.is_none());
            assert!(!directory.join(MARKER).exists());
            let mut reader = WindowsSavedRecord::open(&directory).unwrap();
            assert_eq!(reader.record().unwrap().original_record_bytes(), original);
            reader.close().unwrap();
        }
        assert!(intent.dispose_rolled_back_replacement().is_err());
        assert!(intent.restore_original_after_rollback_capture().is_err());
        assert!(intent.capture_inserted_for_rollback().is_err());
        assert!(intent.apply_captured_replacement().is_err());
        assert!(intent.settle_applied_replacement().is_err());
        assert!(intent.settle_without_applying().is_err());
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), original);
    }
    #[test]
    fn explicit_rollback_settlement_releases_only_restored_v2_v3_and_preserves_reappeared_name() {
        for (kind, mode) in [
            ("v2", "success"),
            ("v3", "success"),
            ("v3", "reappeared"),
            ("v3", "release-unknown"),
        ] {
            let root = fixture();
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", SETTLE_CHILD, "--nocapture", "--test-threads=1"])
                .env("TUI374_WINDOWS_ROLLBACK_SETTLE_ROOT", &root)
                .env("TUI374_WINDOWS_ROLLBACK_SETTLE_MODE", mode)
                .env("TUI374_WINDOWS_ROLLBACK_ORIGINAL_KIND", kind)
                .env("PATH", "")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "owned rollback settlement child failed ({kind}/{mode}): {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let directory = root.join("service-lasso-tui");
            assert_eq!(
                fs::read(directory.join(RECORD)).unwrap(),
                if kind == "v2" {
                    legacy()
                } else {
                    replacement()
                }
            );
            assert_eq!(directory.join(MARKER).is_dir(), mode == "reappeared");
            fs::remove_dir_all(root).unwrap();
        }
    }
}
