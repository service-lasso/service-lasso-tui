//! Generated native Windows reducer proof. Public configuration stays unavailable.
use super::*;
use std::fs;
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "tui374-windows-store-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::create_dir(&root).unwrap();
        fs::write(root.join(".owned-store"), b"generated-store-v1").unwrap();
        Self(root)
    }
    fn directory(&self) -> PathBuf {
        self.0.join("service-lasso-tui")
    }
    fn finish(self) {
        assert_eq!(
            fs::read(self.0.join(".owned-store")).unwrap(),
            b"generated-store-v1"
        );
        fs::remove_dir_all(self.0).unwrap();
    }
}
fn metadata() -> SavedOperation {
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/retained-cases.json"
    ))
    .unwrap();
    SavedOperation::decode(cases[0]["raw"].as_str().unwrap().as_bytes()).unwrap()
}
fn foreign() -> SavedOperation {
    let mut value: serde_json::Value =
        serde_json::from_slice(metadata().original_record_bytes()).unwrap();
    value["operationId"] = "different-root".into();
    SavedOperation::decode(&serde_json::to_vec(&value).unwrap()).unwrap()
}
#[test]
fn public_windows_configuration_never_admits_a_store_in_this_stage() {
    assert!(config_directory().is_none());
    assert!(Shared::open().blocked());
}
#[test]
fn native_shared_store_first_absence_publication_exclusion_and_reopen() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    let first = Shared::owned_fixture(directory.clone());
    assert!(directory.is_dir());
    assert!(!first.blocked());
    first.admit().unwrap();
    let second = Shared::owned_fixture(directory.clone());
    assert!(second.blocked());
    let metadata = metadata();
    first.accepted(metadata.clone());
    assert!(first.pending().unwrap().same_owner(&metadata));
    assert_eq!(
        fs::read(directory.join("operation-reconciliation.json")).unwrap(),
        metadata.original_record_bytes()
    );
    assert!(
        !directory
            .join("operation-reconciliation.json.publication")
            .exists()
    );
    let third = Shared::owned_fixture(directory.clone());
    assert!(third.pending().unwrap().same_owner(&metadata));
    assert!(third.blocked());
    assert!(second.blocked(), "a previous refusal must not auto-retry");
    drop((first, second, third));
    fixture.finish();
}
#[test]
fn acknowledged_metadata_requires_the_original_held_admission() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    let store = Shared::owned_fixture(directory.clone());
    store.accepted(metadata());
    assert!(store.blocked());
    assert!(store.pending().is_none());
    assert_eq!(store.0.lock().unwrap().accepted.len(), 1);
    assert!(!directory.join("operation-reconciliation.json").exists());
    drop(store);
    fixture.finish();
}
#[test]
fn lost_acknowledgement_retains_exclusion_without_inventing_a_root() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    let store = Shared::owned_fixture(directory.clone());
    store.admit().unwrap();
    store.finish_without_root(true);
    assert!(store.blocked());
    assert!(store.pending().is_none());
    assert!(store.0.lock().unwrap().held.is_some());
    assert!(!directory.join("operation-reconciliation.json").exists());
    assert!(backend::Record::open(&directory).is_err());
    drop(store);
    fixture.finish();
}
#[test]
fn new_saved_metadata_is_observed_before_admission_and_never_overwritten() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    let store = Shared::owned_fixture(directory.clone());
    let foreign = foreign();
    fs::write(
        directory.join("operation-reconciliation.json"),
        foreign.original_record_bytes(),
    )
    .unwrap();
    assert!(store.admit().is_err());
    assert!(store.pending().unwrap().same_owner(&foreign));
    store.accepted(metadata());
    assert!(store.blocked());
    assert_eq!(
        fs::read(directory.join("operation-reconciliation.json")).unwrap(),
        foreign.original_record_bytes()
    );
    drop(store);
    fixture.finish();
}
#[test]
fn actual_stale_preimage_failure_retains_acknowledged_root_and_foreign_bytes() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    let store = Shared::owned_fixture(directory.clone());
    store.admit().unwrap();
    let foreign = foreign();
    // Deliberate generated namespace drift, not a cooperative writer claim.
    fs::write(
        directory.join("operation-reconciliation.json"),
        foreign.original_record_bytes(),
    )
    .unwrap();
    store.accepted(metadata());
    assert!(store.blocked());
    let state = store.0.lock().unwrap();
    assert_eq!(state.accepted.len(), 1);
    assert!(state.pending.is_none());
    assert!(state.native_error.is_some());
    drop(state);
    assert_eq!(
        fs::read(directory.join("operation-reconciliation.json")).unwrap(),
        foreign.original_record_bytes()
    );
    assert!(
        !directory
            .join("operation-reconciliation.json.publication")
            .exists()
    );
    drop(store);
    fixture.finish();
}
#[test]
fn malformed_saved_bytes_remain_private_and_untouched() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    fs::create_dir(&directory).unwrap();
    let raw = b"{\"PRIVATE_GENERATED_METADATA_KEY\":true}";
    fs::write(directory.join("operation-reconciliation.json"), raw).unwrap();
    let store = Shared::owned_fixture(directory.clone());
    assert!(store.blocked());
    assert!(
        !store
            .notice()
            .unwrap()
            .contains("PRIVATE_GENERATED_METADATA_KEY")
    );
    assert_eq!(
        fs::read(directory.join("operation-reconciliation.json")).unwrap(),
        raw
    );
    drop(store);
    fixture.finish();
}
