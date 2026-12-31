//! Dormant, once-only replacement composition. No production store admission.
use super::*;
impl WindowsPreparedRecord {
    /// Completes a pristine replacement through positive settlement and release.
    /// A failure retains the original custody/effect; this method never rolls back.
    pub fn publish_replacement(&mut self) -> Result<WindowsPublicationEffect, WindowsOwnerError> {
        if self.clearing {
            return Err(private_report(unresolved(), None));
        }
        if let Some(result) = &self.driver_result {
            return result.clone();
        }
        if self.result.is_some()
            || self.publication.is_some()
            || self.capture.is_some()
            || self.rollback.is_some()
        {
            return Err(private_report(unresolved(), None));
        }
        let result = (|| {
            if self.original.is_some() {
                self.capture_existing_record()?;
                self.apply_captured_replacement()?;
                self.dispose_replaced_original()?;
            } else {
                self.apply_absent_replacement()?;
            }
            self.settle_applied_replacement()?;
            Ok(WindowsPublicationEffect::ReplacementApplied)
        })();
        self.driver_result = Some(result.clone());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn fixture() -> std::path::PathBuf {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "tui374-windows-driver-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::create_dir(&root).unwrap();
        fs::write(root.join(".owned-driver"), b"generated-driver-v1").unwrap();
        root
    }
    fn replacement() -> Vec<u8> {
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../.governance/project/evidence/374/retained-cases.json"
        ))
        .unwrap();
        cases[0]["raw"].as_str().unwrap().as_bytes().to_vec()
    }
    fn legacy() -> Vec<u8> {
        br#"{ "version":2,"operationId":"legacy-root","connectionName":"profile","reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" }"#.to_vec()
    }
    #[test]
    fn native_driver_publishes_absent_v2_and_v3_once_and_reopens_current_record() {
        let replacement = replacement();
        for original in [None, Some(legacy()), Some(replacement.clone())] {
            let root = fixture();
            let directory = root.join("service-lasso-tui");
            private_fixture::create_dir(&directory);
            if let Some(raw) = &original {
                private_fixture::write(directory.join(RECORD), raw);
            }
            let mut intent =
                WindowsPreparedRecord::prepare(&directory, original.as_deref(), &replacement)
                    .unwrap();
            assert_eq!(
                intent.publish_replacement().unwrap(),
                WindowsPublicationEffect::ReplacementApplied
            );
            assert!(!directory.join(MARKER).exists());
            let journal = fs::read(directory.join(CUSTODY)).unwrap();
            let settled = SavedCustody::decode(&journal).unwrap();
            assert!(settled.current_record_matches(Some(&replacement)));
            assert_eq!(
                intent.publish_replacement().unwrap(),
                WindowsPublicationEffect::ReplacementApplied
            );
            assert_eq!(fs::read(directory.join(CUSTODY)).unwrap(), journal);
            let mut reader = WindowsSavedRecord::open(&directory).unwrap();
            assert_eq!(
                reader.record().unwrap().original_record_bytes(),
                replacement
            );
            reader.close().unwrap();
            drop(intent);
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn native_driver_refuses_clear_and_previously_settled_manual_intent() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let original = legacy();
        private_fixture::write(directory.join(RECORD), &original);
        let mut clear = WindowsPreparedRecord::prepare_clear(&directory, &original).unwrap();
        assert!(clear.publish_replacement().is_err());
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), original);
        clear.settle_without_applying().unwrap();
        drop(clear);
        let mut manual =
            WindowsPreparedRecord::prepare(&directory, Some(&original), &replacement()).unwrap();
        manual.settle_without_applying().unwrap();
        assert!(manual.publish_replacement().is_err());
        assert!(manual.driver_result.is_none());
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), original);
        assert!(!directory.join(MARKER).exists());
        drop(manual);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_driver_refuses_manual_capture_without_reusing_its_success() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let original = legacy();
        private_fixture::write(directory.join(RECORD), &original);
        let mut manual =
            WindowsPreparedRecord::prepare(&directory, Some(&original), &replacement()).unwrap();
        manual.capture_existing_record().unwrap();
        let renames = manual.owner().unwrap().renames.len();
        assert!(manual.publish_replacement().is_err());
        assert!(manual.driver_result.is_none());
        assert_eq!(manual.owner().unwrap().renames.len(), renames);
        assert!(!directory.join(RECORD).exists());
        manual.restore_unapplied_capture().unwrap();
        manual.settle_without_applying().unwrap();
        assert_eq!(fs::read(directory.join(RECORD)).unwrap(), original);
        drop(manual);
        fs::remove_dir_all(root).unwrap();
    }
    const CHILD: &str = "custody::windows_native::preparation::driver::tests::reported_error_child";
    #[test]
    fn reported_error_child() {
        use std::io::Write;
        let Some(root) = std::env::var_os("TUI374_WINDOWS_DRIVER_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        assert_eq!(
            fs::read(root.join(".owned-driver")).unwrap(),
            b"generated-driver-v1"
        );
        let mode = std::env::var("TUI374_WINDOWS_DRIVER_MODE").unwrap();
        assert!(matches!(mode.as_str(), "absent" | "existing" | "release"));
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let original = (mode == "existing").then(legacy);
        if let Some(raw) = &original {
            private_fixture::write(directory.join(RECORD), raw);
        }
        let mut intent =
            WindowsPreparedRecord::prepare(&directory, original.as_deref(), &replacement())
                .unwrap();
        let owner_address = &**intent.reader.owner.inner.as_ref().unwrap() as *const Owner as usize;
        if mode == "release" {
            intent.owner().unwrap().close_hook = Some(|handle, custody| {
                close_native(handle)?;
                if custody {
                    Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "controlled driver release ambiguity",
                    ))
                } else {
                    Ok(())
                }
            });
        } else {
            intent.owner().unwrap().rename_after_hook = Some(|| Err(unresolved()));
        }
        let first = intent.publish_replacement().unwrap_err();
        let second = intent.publish_replacement().unwrap_err();
        assert!(Arc::ptr_eq(&first.0, &second.0));
        assert_eq!(
            first.publication_effect(),
            if mode == "release" {
                WindowsPublicationEffect::ReplacementApplied
            } else {
                WindowsPublicationEffect::Unresolved
            }
        );
        assert!(intent.reader.owner.inner.is_none());
        assert_eq!(first.0._renames.len(), 1);
        assert_eq!(first.0._renames[0]._status, Some(0));
        assert_eq!(directory.join(MARKER).is_dir(), mode != "release");
        if mode == "release" {
            assert_eq!(fs::read(directory.join(RECORD)).unwrap(), replacement());
        }
        assert!(WindowsSavedRecord::open(&directory).is_err());
        drop(intent);
        let retained = RETAINED.get().unwrap().lock().unwrap();
        let owner = retained
            .iter()
            .find(|owner| &***owner as *const Owner as usize == owner_address)
            .unwrap();
        assert_eq!(owner.renames.len(), 1);
        drop(retained);
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join(".driver-complete"))
            .unwrap()
            .write_all(b"observed-original-uncertainty-and-retention")
            .unwrap();
    }
    fn child_completed(root: &Path, status: std::process::ExitStatus) -> bool {
        status.success()
            && fs::read(root.join(".driver-complete"))
                .is_ok_and(|raw| raw == b"observed-original-uncertainty-and-retention")
    }
    #[test]
    fn zero_selection_and_wrong_role_cannot_supply_native_driver_completion() {
        for wrong_role in [false, true] {
            let root = fixture();
            let mut command = std::process::Command::new(std::env::current_exe().unwrap());
            command.args([
                "--exact",
                if wrong_role {
                    CHILD
                } else {
                    "no-driver-test-selected"
                },
            ]);
            command.env("PATH", "");
            command.env("TUI374_WINDOWS_DRIVER_MODE", "absent");
            if wrong_role {
                command.env_remove("TUI374_WINDOWS_DRIVER_ROOT");
            } else {
                command.env("TUI374_WINDOWS_DRIVER_ROOT", &root);
            }
            let status = command.status().unwrap();
            assert!(status.success());
            assert!(!child_completed(&root, status));
            assert!(!root.join("service-lasso-tui").exists());
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn native_driver_caches_actual_success_reported_error_without_retry_or_release() {
        for mode in ["absent", "existing", "release"] {
            let root = fixture();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CHILD, "--nocapture"])
                .env("TUI374_WINDOWS_DRIVER_ROOT", &root)
                .env("TUI374_WINDOWS_DRIVER_MODE", mode)
                .env("PATH", "")
                .status()
                .unwrap();
            assert!(
                child_completed(&root, status),
                "generated driver child incomplete"
            );
            fs::remove_dir_all(root).unwrap();
        }
    }
}
