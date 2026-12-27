//! One metadata-only owner shared across connection epochs. Native errors remain private.
use lasso_core::{SavedCleanup, SavedOperation};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
pub struct Shared(Arc<Mutex<Store>>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum ClearOutcome {
    Confirmed,
    Unconfirmed,
}
struct Store {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    directory: Option<PathBuf>,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    bootstrap: bool,
    pending: Option<SavedOperation>,
    fault: bool,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    native_error: Option<lasso_core::NativeOwnerError>,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    held: Option<lasso_core::NativeSavedRecord>,
    // Preserve the accepted metadata even when another writer prevents publication.
    accepted: Vec<SavedOperation>,
    metadata_errors: Vec<lasso_core::SavedRecordError>,
}
impl Shared {
    pub fn open() -> Self {
        Self::at(config_directory())
    }
    fn at(directory: Option<PathBuf>) -> Self {
        let mut store = Store {
            fault: directory.is_none(),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            directory,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            bootstrap: true,
            pending: None,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            native_error: None,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            held: None,
            accepted: vec![],
            metadata_errors: vec![],
        };
        store.refresh();
        Self(Arc::new(Mutex::new(store)))
    }
    #[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
    pub fn owned_fixture(directory: PathBuf) -> Self {
        Self::at(Some(directory))
    }
    pub fn unconfirmed(&self, error: lasso_core::SavedRecordError) {
        if let Ok(mut s) = self.0.lock() {
            s.metadata_errors.push(error);
            s.fault = true;
        }
    }
    pub fn pending(&self) -> Option<SavedOperation> {
        self.0.lock().ok().and_then(|s| s.pending.clone())
    }
    pub fn blocked(&self) -> bool {
        self.0
            .lock()
            .map_or(true, |s| s.fault || s.pending.is_some())
    }
    pub fn notice(&self) -> Option<&'static str> {
        self.0.lock().map_or(
            Some("Local custody unavailable; preserve recovery evidence"),
            |s| {
                if s.fault {
                    Some(
                        "Local custody unconfirmed; preserve recovery evidence. Mutations blocked.",
                    )
                } else if s.pending.is_some() {
                    Some("Saved operation retained. F5 reads original root; new mutations blocked.")
                } else {
                    None
                }
            },
        )
    }
    /// Read local custody again before consuming any backend execution grant.
    pub fn admit(&self) -> Result<(), ()> {
        let mut s = self.0.lock().map_err(|_| ())?;
        if s.fault || s.pending.is_some() {
            return Err(());
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            if s.held.is_some() {
                return Err(());
            }
            let Some(directory) = &s.directory else {
                return Err(());
            };
            match lasso_core::NativeSavedRecord::open(directory) {
                Ok(mut reader) => {
                    s.pending = reader.record().cloned();
                    if s.pending.is_some() {
                        if let Err(e) = reader.close() {
                            s.fail(e);
                        }
                        return Err(());
                    }
                    if let Err(e) = reader.admit_absent_write() {
                        s.held = Some(reader);
                        s.fail(e);
                        return Err(());
                    }
                    s.held = Some(reader);
                    Ok(())
                }
                Err(e) => {
                    s.fail(e);
                    Err(())
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            s.fault = true;
            Err(())
        }
    }
    /// No root can be invented for a lost acknowledgement. Keep live exclusions.
    pub fn finish_without_root(&self, uncertain: bool) {
        let Ok(mut s) = self.0.lock() else {
            return;
        };
        if uncertain {
            s.fault = true;
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if !uncertain
            && let Some(mut held) = s.held.take()
            && let Err(e) = held.close()
        {
            s.fail(e);
        }
    }
    /// Current reducer only: compare exact V2 bytes and publish the typed V3 proposal.
    pub fn migrate(
        &self,
        original: &SavedOperation,
        trusted: &lasso_core::SavedLegacyObservation,
    ) -> bool {
        let proposal = trusted.migration_proposal();
        let Ok(mut s) = self.0.lock() else {
            return false;
        };
        if s.fault || !original.is_legacy() || proposal.is_legacy() {
            return false;
        }
        s.refresh();
        if s.fault
            || !s
                .pending
                .as_ref()
                .is_some_and(|v| v.original_record_bytes() == original.original_record_bytes())
        {
            return false;
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let Some(directory) = &s.directory else {
                return false;
            };
            let result = lasso_core::NativePreparedRecord::prepare(
                directory,
                Some(original.original_record_bytes()),
                proposal.original_record_bytes(),
            )
            .and_then(|mut p| p.publish_replacement());
            match result {
                Ok(lasso_core::NativePublicationEffect::ReplacementApplied) => {
                    s.pending = Some(proposal.clone());
                    true
                }
                Ok(_) => {
                    s.fault = true;
                    false
                }
                Err(e) => {
                    if e.publication_effect()
                        == lasso_core::NativePublicationEffect::ReplacementApplied
                    {
                        s.pending = Some(proposal.clone());
                    }
                    s.fail(e);
                    false
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            false
        }
    }
    pub fn accepted(&self, metadata: SavedOperation) {
        let Ok(mut s) = self.0.lock() else { return };
        s.accepted.push(metadata.clone());
        if s.fault {
            return;
        }
        if let Some(current) = &s.pending {
            if current.same_owner(&metadata) {
                return;
            }
            s.fault = true;
            return;
        }
        s.publish(metadata);
    }
    /// Never resurrect a root whose local record was already retired.
    pub fn clear_live(&self, permit: SavedCleanup) -> ClearOutcome {
        let Ok(mut s) = self.0.lock() else {
            return ClearOutcome::Unconfirmed;
        };
        if s.fault {
            return ClearOutcome::Unconfirmed;
        }
        s.refresh();
        if s.fault {
            return ClearOutcome::Unconfirmed;
        }
        let Some(current) = &s.pending else {
            return ClearOutcome::Unconfirmed;
        };
        let Some(metadata) = permit.metadata_if_fresh() else {
            return ClearOutcome::Unconfirmed;
        };
        if !current.same_owner(metadata) {
            s.fault = true;
            return ClearOutcome::Unconfirmed;
        }
        s.clear(permit)
    }
}
fn config_directory() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")));
    #[cfg(target_os = "macos")]
    let base =
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let base: Option<PathBuf> = None;
    base.filter(|p| p.is_absolute())
        .map(|p| p.join("service-lasso-tui"))
}
impl Store {
    fn refresh(&mut self) {
        if self.fault {
            return;
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let Some(directory) = &self.directory else {
                self.fault = true;
                return;
            };
            let bootstrap = std::mem::replace(&mut self.bootstrap, false);
            let result = if bootstrap {
                lasso_core::NativeSavedRecord::open_config_directory(directory)
            } else {
                lasso_core::NativeSavedRecord::open(directory)
            };
            match result {
                Ok(mut reader) => {
                    self.pending = reader.record().cloned();
                    if let Err(e) = reader.close() {
                        self.fail(e);
                    }
                }
                Err(e) => self.fail(e),
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            self.fault = true;
        }
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn fail(&mut self, error: lasso_core::NativeOwnerError) {
        self.fault = true;
        self.native_error = Some(error);
    }
    fn publish(&mut self, metadata: SavedOperation) {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let Some(held) = self.held.take() else {
                self.fault = true;
                return;
            };
            let result = lasso_core::NativePreparedRecord::prepare_held(
                held,
                metadata.original_record_bytes(),
            )
            .and_then(|mut prepared| prepared.publish_replacement());
            match result {
                Ok(lasso_core::NativePublicationEffect::ReplacementApplied) => {
                    self.pending = Some(metadata)
                }
                Ok(_) => self.fault = true,
                Err(e) => {
                    if e.publication_effect()
                        == lasso_core::NativePublicationEffect::ReplacementApplied
                    {
                        self.pending = Some(metadata);
                    }
                    self.fail(e);
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = metadata;
            self.fault = true;
        }
    }
    fn clear(&mut self, permit: SavedCleanup) -> ClearOutcome {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let Some(directory) = &self.directory else {
                self.fault = true;
                return ClearOutcome::Unconfirmed;
            };
            let Some(original) = &self.pending else {
                return ClearOutcome::Unconfirmed;
            };
            let result = lasso_core::NativePreparedRecord::prepare_clear(
                directory,
                original.original_record_bytes(),
            )
            .and_then(|mut prepared| prepared.clear_record_with_permit(permit));
            match result {
                Ok(lasso_core::NativePublicationEffect::ClearApplied) => {
                    self.accepted.retain(|saved| !saved.same_owner(original));
                    self.pending = None;
                    ClearOutcome::Confirmed
                }
                Ok(_) => {
                    self.fault = true;
                    ClearOutcome::Unconfirmed
                }
                Err(e) => {
                    if e.publication_effect() == lasso_core::NativePublicationEffect::ClearApplied {
                        self.pending = None;
                    }
                    self.fail(e);
                    ClearOutcome::Unconfirmed
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = permit;
            self.fault = true;
            ClearOutcome::Unconfirmed
        }
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
#[test]
fn first_run_bootstraps_once_and_refresh_preserves_later_ancestor_absence() {
    use std::{fs, os::unix::fs::DirBuilderExt};
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let outer = std::env::temp_dir().join(format!(
        "tui374-config-base-{}",
        nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ));
    fs::DirBuilder::new().mode(0o700).create(&outer).unwrap();
    let outer = fs::canonicalize(outer).unwrap();
    let directory = outer.join("missing/base/service-lasso-tui");
    let shared = Shared::owned_fixture(directory.clone());
    assert!(!shared.blocked());
    assert!(directory.exists());
    fs::remove_dir_all(outer.join("missing")).unwrap();
    shared.0.lock().unwrap().refresh();
    assert!(shared.blocked());
    assert!(
        !outer.join("missing").exists(),
        "refresh recreated vanished ancestor"
    );
    drop(shared);
    fs::remove_dir_all(outer).unwrap();
}
