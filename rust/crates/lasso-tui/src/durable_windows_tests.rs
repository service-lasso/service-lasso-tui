//! Generated native Windows reducer and configuration selection proof.
use super::*;
use std::fs;
#[path = "../../../tests/windows_private_fixture.rs"]
mod private_fixture;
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
fn windows_config_environment_child() {
    let Ok(expected) = std::env::var("TUI374_CONFIG_CHILD") else {
        return;
    };
    match expected.as_str() {
        "present" => assert_eq!(
            config_directory(),
            Some(std::env::temp_dir().join("service-lasso-tui"))
        ),
        "blocked" => assert_eq!(config_directory(), None),
        _ => panic!("unsupported generated configuration case"),
    }
}
#[test]
fn windows_config_selection_matches_go_and_rejects_nonabsolute() {
    assert_eq!(
        config_directory_from(Some(PathBuf::from(r"C:\operator"))),
        Some(PathBuf::from(r"C:\operator\service-lasso-tui"))
    );
    assert_eq!(config_directory_from(Some(PathBuf::from("relative"))), None);
    assert_eq!(
        config_directory_from(Some(PathBuf::from(r"C:relative"))),
        None
    );
    assert_eq!(config_directory_from(Some(PathBuf::new())), None);
    assert_eq!(config_directory_from(None), None);
    for (base, expected) in [
        (Some(std::env::temp_dir()), "present"),
        (Some(PathBuf::from("relative")), "blocked"),
        (Some(PathBuf::new()), "blocked"),
        (None, "blocked"),
    ] {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "durable::windows_tests::windows_config_environment_child",
                "--nocapture",
            ])
            .env("TUI374_CONFIG_CHILD", expected);
        if let Some(base) = base {
            command.env("APPDATA", base);
        } else {
            command.env_remove("APPDATA");
        }
        let output = command.output().unwrap();
        assert!(output.status.success());
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .contains("test result: ok. 1 passed; 0 failed; 0 ignored;")
        );
    }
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
    private_fixture::write(
        directory.join("operation-reconciliation.json"),
        foreign.original_record_bytes(),
    );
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
    private_fixture::write(
        directory.join("operation-reconciliation.json"),
        foreign.original_record_bytes(),
    );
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
    private_fixture::create_dir(&directory);
    let raw = b"{\"PRIVATE_GENERATED_METADATA_KEY\":true}";
    private_fixture::write(directory.join("operation-reconciliation.json"), raw);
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

fn generated_context() -> serde_json::Value {
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/legacy-context-cases.json"
    ))
    .unwrap();
    cases[0]["context"].clone()
}
fn generated_server(
    status: &'static str,
    phase: &'static str,
    requests: usize,
) -> (lasso_core::Client, std::thread::JoinHandle<()>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let worker = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        for _ in 0..requests {
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && std::time::Instant::now() < deadline =>
                    {
                        std::thread::sleep(std::time::Duration::from_millis(5))
                    }
                    Err(_) => panic!("generated retained request missing"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") {
                assert!(request.len() < 8192);
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let request = String::from_utf8(request).unwrap();
            let value = if request.starts_with("GET /api/operator/v2/reconciliation-context ") {
                serde_json::json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":generated_context()})
            } else {
                assert!(request.starts_with("GET /api/operator/v2/operations/mutation-op "));
                serde_json::json!({"contractVersion":"service-lasso-operator.v2","requestId":"owned",
                    "generatedAt":"2026-01-01T00:00:00.000Z","data":{"operation":{"operationId":"mutation-op",
                    "serviceId":"mutator","actionId":"service_configure","targets":["mutator"],"status":status,
                    "phase":phase,"outcome":status,"correlationId":"owned","createdAt":"2026-01-01T00:00:00.000Z",
                    "updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z",
                    "cancellationSupported":false}}})
            };
            let body = serde_json::to_vec(&value).unwrap();
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    (lasso_core::Client::local(&endpoint).unwrap(), worker)
}
fn generated_v3() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"version":3,"operationId":"mutation-op",
        "serviceId":"mutator","actionId":"service_configure","context":generated_context()}))
    .unwrap()
}

#[test]
fn native_shared_store_migrates_only_exact_legacy_root() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    private_fixture::create_dir(&directory);
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/legacy-context-cases.json"
    ))
    .unwrap();
    let raw = serde_json::to_vec(&serde_json::json!({"version":2,"operationId":"mutation-op",
        "connectionName":"default","reconciliationContext":cases[0]["digest"]}))
    .unwrap();
    let path = directory.join("operation-reconciliation.json");
    private_fixture::write(&path, &raw);
    let original = SavedOperation::decode(&raw).unwrap();
    let store = Shared::owned_fixture(directory.clone());
    assert!(store.pending().unwrap().is_legacy());
    let (client, server) = generated_server("succeeded", "completed", 3);
    let observation = client.saved_legacy_operation(&original, "default").unwrap();
    let mut foreign: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    foreign["operationId"] = "other-root".into();
    let foreign = SavedOperation::decode(&serde_json::to_vec(&foreign).unwrap()).unwrap();
    assert!(!store.migrate(&foreign, &observation));
    assert_eq!(fs::read(&path).unwrap(), raw);
    assert!(store.migrate(&original, &observation));
    let migrated = store.pending().unwrap();
    assert!(!migrated.is_legacy());
    assert_eq!(migrated.operation_id(), "mutation-op");
    assert_eq!(fs::read(&path).unwrap(), migrated.original_record_bytes());
    assert!(
        !directory
            .join("operation-reconciliation.json.publication")
            .exists()
    );
    server.join().unwrap();
    drop((store, client));
    let reopened = Shared::owned_fixture(directory.clone());
    assert!(reopened.pending().unwrap().same_owner(&migrated));
    assert!(reopened.blocked());
    drop(reopened);
    fixture.finish();
}

#[test]
fn native_shared_store_clear_consumes_fresh_exact_root_permit() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    private_fixture::create_dir(&directory);
    let raw = generated_v3();
    let path = directory.join("operation-reconciliation.json");
    private_fixture::write(&path, &raw);
    let saved = SavedOperation::decode(&raw).unwrap();
    let store = Shared::owned_fixture(directory.clone());
    assert!(store.pending().unwrap().same_owner(&saved));
    let (client, server) = generated_server("succeeded", "completed", 9);
    let observed = client.saved_operation(&saved).unwrap();
    let review = client.saved_retirement_review(&saved, &observed).unwrap();
    let phrase = review.phrase().to_owned();
    assert_eq!(phrase, "retire local record mutation-op");
    let permit = client.confirm_saved_retirement(review, &phrase).unwrap();
    assert_eq!(store.clear_live(permit), ClearOutcome::Confirmed);
    assert!(!path.exists());
    assert!(
        !directory
            .join("operation-reconciliation.json.publication")
            .exists()
    );
    assert!(store.pending().is_none());
    server.join().unwrap();
    drop((store, client));
    let reopened = Shared::owned_fixture(directory.clone());
    assert!(!reopened.blocked());
    assert!(reopened.pending().is_none());
    drop(reopened);
    fixture.finish();
}

#[test]
fn child_refuses_crashed_publication() {
    let Ok(root) = std::env::var("TUI374_CRASH_ROOT") else {
        return;
    };
    let directory = PathBuf::from(root);
    assert!(directory.starts_with(std::env::temp_dir()));
    assert_eq!(
        fs::read(directory.join(".owned-custody-fixture")).unwrap(),
        b"generated-tui374-native-owner-v1"
    );
    assert!(
        directory
            .join("operation-reconciliation.json.publication")
            .is_dir()
    );
    let store = Shared::owned_fixture(directory);
    assert!(store.blocked());
    assert!(store.pending().is_none());
    assert!(store.admit().is_err());
    println!("CRASHED_PUBLICATION_BLOCKED");
}

#[test]
fn native_shared_store_never_clears_unknown_root() {
    let fixture = Fixture::new();
    let directory = fixture.directory();
    private_fixture::create_dir(&directory);
    let raw = generated_v3();
    let path = directory.join("operation-reconciliation.json");
    private_fixture::write(&path, &raw);
    let saved = SavedOperation::decode(&raw).unwrap();
    let store = Shared::owned_fixture(directory.clone());
    let (client, server) = generated_server("unknown_after_crash", "unknown_after_crash", 3);
    let observed = client.saved_operation(&saved).unwrap();
    assert!(!observed.settled());
    assert!(client.saved_retirement_review(&saved, &observed).is_err());
    assert_eq!(fs::read(&path).unwrap(), raw);
    assert!(store.blocked());
    server.join().unwrap();
    drop((store, client));
    fixture.finish();
}
