use super::*;
use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    os::unix::fs::{DirBuilderExt, FileTypeExt, OpenOptionsExt, symlink},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
const CHILD: &str = "custody::native::tests::native_owner_child";
const MARKER: &[u8] = b"generated-tui374-native-owner-v1";
fn fixture(label: &str) -> PathBuf {
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).unwrap();
    let suffix: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
    let dir = std::env::temp_dir().join(format!("tui374-native-{label}-{suffix}"));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let dir = fs::canonicalize(dir).unwrap();
    fs::write(dir.join(".owned-custody-fixture"), MARKER).unwrap();
    dir
}
fn child(dir: &Path, mode: &str) -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", CHILD, "--nocapture", "--test-threads=1"])
        .env("PATH", "")
        .env("SL_TUI374_OWNER_CHILD", mode)
        .env("SL_TUI374_OWNER_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}
fn completed(mut process: std::process::Child) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while process.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            process.kill().unwrap();
            panic!("owned native child timeout")
        };
        std::thread::sleep(Duration::from_millis(5))
    }
    let output = process.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn probe(dir: &Path, busy: bool) {
    completed(child(dir, if busy { "busy" } else { "free" }));
}
fn gate(process: &mut std::process::Child) -> BufReader<std::process::ChildStdout> {
    let mut reader = BufReader::new(process.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        assert!(
            reader.read_line(&mut line).unwrap() > 0,
            "owned child missing ready"
        );
        if line.contains("SL_NATIVE_OWNER_HELD") {
            break;
        }
        line.clear()
    }
    reader
}
fn original_io(error: &NativeOwnerError) -> Option<&io::Error> {
    error
        .0
        .primary
        .cause
        .as_ref()?
        ._original
        .downcast_ref::<io::Error>()
}
static CLOSE_TARGET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static REUSED: OnceLock<Mutex<Option<File>>> = OnceLock::new();
#[derive(Debug)]
struct InjectedClose;
impl fmt::Display for InjectedClose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PRIVATE_NATIVE_CLOSE_SENTINEL")
    }
}
impl StdError for InjectedClose {}
fn no_close(fd: i32, custody: bool) -> io::Result<()> {
    if custody {
        Err(io::Error::other(InjectedClose))
    } else {
        native_close(fd)
    }
}
fn reuse(fd: i32, custody: bool) -> io::Result<()> {
    if !custody {
        return native_close(fd);
    }
    native_close(fd)?;
    let dir = PathBuf::from(std::env::var_os("SL_TUI374_OWNER_DIR").unwrap());
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join("replacement-owner"))
        .unwrap();
    let replacement = if file.as_raw_fd() == fd {
        file
    } else {
        assert_eq!(unsafe { libc::dup2(file.as_raw_fd(), fd) }, fd);
        unsafe { File::from_raw_fd(fd) }
    };
    *REUSED.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(replacement);
    Err(io::Error::other(InjectedClose))
}
fn parent_no_close(fd: i32, _custody: bool) -> io::Result<()> {
    if fd == CLOSE_TARGET.load(std::sync::atomic::Ordering::SeqCst) {
        Err(io::Error::other(InjectedClose))
    } else {
        native_close(fd)
    }
}
fn parent_reuse(fd: i32, _custody: bool) -> io::Result<()> {
    reuse(
        fd,
        fd == CLOSE_TARGET.load(std::sync::atomic::Ordering::SeqCst),
    )
}
#[test]
fn native_owner_child() {
    let Ok(mode) = std::env::var("SL_TUI374_OWNER_CHILD") else {
        return;
    };
    let dir = PathBuf::from(std::env::var_os("SL_TUI374_OWNER_DIR").unwrap());
    assert_eq!(
        fs::read(dir.join(".owned-custody-fixture")).unwrap(),
        MARKER
    );
    if mode == "busy" {
        let error = NativeCustodyOwner::acquire(&dir).unwrap_err();
        assert_eq!(
            original_io(&error).unwrap().raw_os_error(),
            Some(libc::EWOULDBLOCK)
        );
        return;
    }
    let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
    if mode == "free" {
        owner.snapshot().unwrap();
        owner.close().unwrap();
        owner.close().unwrap();
        return;
    }
    let custody = owner.inner.as_ref().unwrap().custody.unwrap();
    let original = &*owner.inner.as_ref().unwrap().handles[custody].file as *const File;
    match mode.as_str() {
        "no-close" => owner.inner.as_mut().unwrap().close_hook = Some(no_close),
        "reuse" => owner.inner.as_mut().unwrap().close_hook = Some(reuse),
        "parent-no-close" | "parent-reuse" => {
            let inner = owner.inner.as_mut().unwrap();
            let parent = inner.primary.unwrap();
            CLOSE_TARGET.store(
                inner.fd(parent).unwrap(),
                std::sync::atomic::Ordering::SeqCst,
            );
            inner.close_hook = Some(if mode == "parent-reuse" {
                parent_reuse
            } else {
                parent_no_close
            });
        }
        "retarget" => {
            fs::rename(dir.join(NAME), dir.join("original-custody")).unwrap();
            OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(dir.join(NAME))
                .unwrap();
        }
        _ => panic!("unknown child fixture"),
    }
    let first = owner.close().unwrap_err();
    let second = owner.close().unwrap_err();
    assert!(Arc::ptr_eq(&first.0, &second.0));
    {
        let mut retained = RETAINED.get().unwrap().lock().unwrap();
        let actual = retained.last_mut().unwrap();
        assert!(std::ptr::eq(original, &*actual.handles[custody].file));
        assert!(actual.parent_exclusive_acquired && actual.file_exclusive_acquired);
        if mode != "retarget" {
            let failed = if mode.starts_with("parent-") {
                actual.primary.unwrap()
            } else {
                custody
            };
            assert!(actual.handles[failed].fd().is_err());
            assert_eq!(actual.handles[failed].closed as u8, Closed::Failed as u8);
            assert!(
                original_io(&first)
                    .unwrap()
                    .get_ref()
                    .unwrap()
                    .is::<InjectedClose>()
            );
            let again = actual.close_one(failed).unwrap_err();
            assert!(Arc::ptr_eq(
                first.0.primary.cause.as_ref().unwrap(),
                again.cause.as_ref().unwrap()
            ));
        } else {
            assert!(!first.0._mismatches.is_empty());
            let (expected, observed) = first.0._mismatches.last().unwrap();
            assert_eq!(
                expected.ino,
                fs::metadata(dir.join("original-custody")).unwrap().ino()
            );
            assert_eq!(observed.ino, fs::metadata(dir.join(NAME)).unwrap().ino());
        }
    }
    let mut chain: Option<&dyn StdError> = Some(&first);
    while let Some(error) = chain {
        for text in [format!("{error}"), format!("{error:?}")] {
            assert!(!text.contains("PRIVATE_NATIVE_CLOSE_SENTINEL"));
        }
        chain = error.source();
    }
    if mode == "reuse" || mode == "parent-reuse" {
        let mut slot = REUSED.get().unwrap().lock().unwrap();
        let f = slot.as_mut().unwrap();
        f.write_all(b"replacement-live").unwrap();
        f.sync_all().unwrap();
    }
    println!("SL_NATIVE_OWNER_HELD");
    io::stdout().flush().unwrap();
    let mut stop = [0];
    io::stdin().read_exact(&mut stop).unwrap();
}
#[test]
fn original_parent_and_file_exclusion_releases_only_after_observed_close() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    let dir = fixture("exclusion");
    let record = dir.join("operation-reconciliation.json");
    fs::write(&record, b"untouched metadata").unwrap();
    let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
    assert!(owner.snapshot().unwrap().generation().is_none());
    probe(&dir, true);
    owner.close().unwrap();
    owner.close().unwrap();
    assert!(owner.snapshot().is_err());
    probe(&dir, false);
    assert_eq!(fs::read(record).unwrap(), b"untouched metadata");
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn unknown_close_keeps_original_objects_and_reused_descriptor_is_never_closed_again() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    for mode in [
        "no-close",
        "reuse",
        "retarget",
        "parent-no-close",
        "parent-reuse",
    ] {
        let dir = fixture(mode);
        let mut process = child(&dir, mode);
        let _output_guard = gate(&mut process);
        probe(&dir, mode != "parent-reuse");
        if mode == "reuse" || mode == "parent-reuse" {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(dir.join(NAME))
                .unwrap();
            assert_eq!(
                unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
                0
            );
            assert_eq!(
                fs::read(dir.join("replacement-owner")).unwrap(),
                b"replacement-live"
            );
        }
        process.stdin.take().unwrap().write_all(b"x").unwrap();
        completed(process);
        probe(&dir, false);
        println!("Retained owned native fixture {}", dir.display());
    }
}
#[test]
fn nofollow_and_nonregular_refusal_leave_named_objects_unchanged() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    let dir = fixture("nofollow");
    let foreign = dir.join("foreign");
    fs::write(&foreign, b"foreign fixture").unwrap();
    symlink(&foreign, dir.join(NAME)).unwrap();
    assert!(NativeCustodyOwner::acquire(&dir).is_err());
    assert_eq!(fs::read(&foreign).unwrap(), b"foreign fixture");
    fs::remove_file(dir.join(NAME)).unwrap();
    let fifo = CString::new(dir.join(NAME).as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let start = Instant::now();
    assert!(NativeCustodyOwner::acquire(&dir).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(
        fs::symlink_metadata(dir.join(NAME))
            .unwrap()
            .file_type()
            .is_fifo()
    );
    fs::remove_file(dir.join(NAME)).unwrap();
    let real = dir.join("real");
    fs::create_dir(&real).unwrap();
    symlink(&real, dir.join("linked")).unwrap();
    assert!(NativeCustodyOwner::acquire(&dir.join("linked")).is_err());
    assert!(!real.join(NAME).exists());
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn ready_bytes_without_real_native_identity_never_admit_and_read_diagnostics_stay_private() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    let dir = fixture("identity");
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../.governance/project/evidence/374/custody-cases.json"
    ))
    .unwrap();
    let body = cases
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "single-ready")
        .unwrap()["first"]
        .as_str()
        .unwrap();
    use sha2::{Digest, Sha256};
    let mut raw = vec![0; 131072];
    raw[..8].copy_from_slice(b"SLARC001");
    raw[8..12].copy_from_slice(&(body.len() as u32).to_le_bytes());
    raw[16..48].copy_from_slice(&Sha256::digest(body));
    raw[48..48 + body.len()].copy_from_slice(body.as_bytes());
    assert!(SavedCustody::decode(&raw).is_ok());
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(dir.join(NAME))
        .unwrap();
    file.write_all(&raw).unwrap();
    drop(file);
    let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
    let error = owner.snapshot().unwrap_err();
    let observation = error.0._observation.as_ref().unwrap();
    assert_eq!(observation._buffer, raw);
    assert_eq!(observation._confirmed_prefix, raw.len());
    assert!(observation._attempted && observation._after.is_some());
    assert!(!error.0._opened_facts.is_empty());
    owner.close().unwrap();
    assert_eq!(fs::read(dir.join(NAME)).unwrap(), raw);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_new_snapshot_never_reuses_the_previous_read_observation() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    let dir = fixture("read-epoch");
    let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
    owner.snapshot().unwrap();
    fs::rename(dir.join(NAME), dir.join("held-original-custody")).unwrap();
    let error = owner.snapshot().unwrap_err();
    assert!(error.0._observation.is_none());
    assert!(original_io(&error).is_some());
    assert!(owner.close().is_err());
    println!("Retained owned native fixture {}", dir.display());
}

#[test]
fn write_fact_rejects_aliases_and_special_bits_and_rechecks_after_acquire() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    use std::os::unix::fs::PermissionsExt;
    for special in [0o4000, 0o2000, 0o1000] {
        let dir = fixture("special-bits");
        let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
        owner.check_write_file().unwrap();
        owner.close().unwrap();
        fs::set_permissions(dir.join(NAME), fs::Permissions::from_mode(0o600 | special)).unwrap();
        let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
        assert!(owner.check_write_file().is_err());
        owner.close().unwrap();
        assert_eq!(
            fs::metadata(dir.join(NAME)).unwrap().mode() & 0o7777,
            0o600 | special
        );
        assert_eq!(fs::read(dir.join(NAME)).unwrap(), b"");
        fs::remove_dir_all(dir).unwrap();
    }
    let dir = fixture("hardlink");
    let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
    owner.check_write_file().unwrap();
    fs::hard_link(dir.join(NAME), dir.join("other-name")).unwrap();
    assert!(owner.check_write_file().is_err());
    owner.close().unwrap();
    assert_eq!(fs::read(dir.join("other-name")).unwrap(), b"");
    assert_eq!(fs::metadata(dir.join(NAME)).unwrap().nlink(), 2);
    let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
    owner.snapshot().unwrap();
    assert!(owner.check_write_file().is_err());
    owner.close().unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_record_inspection_preserves_v2_v3_and_absence_under_both_locks() {
    // Exercise the maintained closed V2/V3 metadata corpus through real file reads.
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../.governance/project/evidence/374/retained-cases.json"
    ))
    .unwrap();
    let mut admitted = 0;
    for case in cases.as_array().unwrap() {
        let Some(raw) = case.get("raw").and_then(|v| v.as_str()) else {
            continue;
        };
        if crate::SavedOperation::decode(raw.as_bytes()).is_err() {
            continue;
        }
        let dir = fixture("record-preserved");
        fs::write(dir.join("operation-reconciliation.json"), raw).unwrap();
        let mut reader = NativeSavedRecord::open(&dir).unwrap();
        assert!(reader.record().is_some());
        if admitted == 0 {
            probe(&dir, true);
        }
        reader.close().unwrap();
        reader.close().unwrap();
        assert_eq!(
            fs::read(dir.join("operation-reconciliation.json")).unwrap(),
            raw.as_bytes()
        );
        assert_eq!(fs::metadata(dir.join(NAME)).unwrap().len(), 0);
        fs::remove_dir_all(dir).unwrap();
        admitted += 1;
    }
    assert!(admitted > 1);
    let dir = fixture("record-absent");
    let mut reader = NativeSavedRecord::open(&dir).unwrap();
    assert!(reader.record().is_none());
    reader.close().unwrap();
    assert!(!dir.join("operation-reconciliation.json").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_record_markers_and_nonregular_targets_are_preserved_and_refused() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    for marker in [
        "operation-reconciliation.json.publication",
        "operation-reconciliation.json.publication-recovery.json",
    ] {
        let dir = fixture("record-marker");
        fs::write(dir.join(marker), b"private-sentinel").unwrap();
        let error = NativeSavedRecord::open(&dir).unwrap_err();
        assert!(error.0._markers.iter().any(|m| m._present.is_some()));
        assert!(error.0._record_observation.is_none());
        assert_eq!(fs::read(dir.join(marker)).unwrap(), b"private-sentinel");
        probe(&dir, false);
        fs::remove_dir_all(dir).unwrap();
    }
    for mode in ["empty", "large", "fifo", "link"] {
        let dir = fixture("record-refusal");
        let path = dir.join("operation-reconciliation.json");
        match mode {
            "empty" => fs::write(&path, b"").unwrap(),
            "large" => fs::write(&path, vec![b'x'; 4097]).unwrap(),
            "fifo" => {
                let name = CString::new(path.as_os_str().as_bytes()).unwrap();
                assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0)
            }
            _ => {
                fs::write(dir.join("original"), b"private-sentinel").unwrap();
                symlink("original", &path).unwrap()
            }
        }
        let before = fs::symlink_metadata(&path).unwrap();
        assert!(NativeSavedRecord::open(&dir).is_err());
        let after = fs::symlink_metadata(&path).unwrap();
        assert_eq!(before.ino(), after.ino());
        assert_eq!(before.len(), after.len());
        if mode == "link" {
            assert_eq!(fs::read(dir.join("original")).unwrap(), b"private-sentinel")
        }
        probe(&dir, false);
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn native_record_preimage_refusal_keeps_actual_separate_read_buffer() {
    let _fixture_isolation = NATIVE_TESTS.lock().unwrap();
    let dir = fixture("record-preimage");
    let raw=br#"{"version":2,"operationId":"kept","connectionName":"local","reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#;
    fs::write(dir.join("operation-reconciliation.json"), raw).unwrap();
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../.governance/project/evidence/374/custody-cases.json"
    ))
    .unwrap();
    let body = cases
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "single-ready")
        .unwrap()["first"]
        .as_str()
        .unwrap();
    use sha2::{Digest, Sha256};
    let mut journal = vec![0; 131072];
    journal[..8].copy_from_slice(b"SLARC001");
    journal[8..12].copy_from_slice(&(body.len() as u32).to_le_bytes());
    journal[16..48].copy_from_slice(&Sha256::digest(body));
    journal[48..48 + body.len()].copy_from_slice(body.as_bytes());
    let snapshot = SavedCustody::decode(&journal).unwrap();
    assert!(!snapshot.current_record_matches(Some(raw)));
    let mut owner = NativeCustodyOwner::acquire(&dir).unwrap();
    // Directly test byte agreement independently of native-journal identity admission.
    let inner = owner.inner.as_mut().unwrap();
    assert!(inner.read_record(&snapshot).is_err());
    let observed = inner.record_observation.as_ref().unwrap();
    assert_eq!(observed._buffer, raw);
    assert_eq!(observed._confirmed_prefix, raw.len());
    assert!(inner.raw_observation.is_none());
    owner.close().unwrap();
    assert_eq!(
        fs::read(dir.join("operation-reconciliation.json")).unwrap(),
        raw
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn admitted_absence_keeps_original_exclusions_through_held_publication() {
    let _isolation = NATIVE_TESTS.lock().unwrap();
    let dir = fixture("held-publication");
    let mut reader = NativeSavedRecord::open(&dir).unwrap();
    reader.admit_absent_write().unwrap();
    probe(&dir, true);
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../.governance/project/evidence/374/retained-cases.json"
    ))
    .unwrap();
    let replacement = cases[0]["raw"].as_str().unwrap().as_bytes();
    let mut prepared = NativePreparedRecord::prepare_held(reader, replacement).unwrap();
    probe(&dir, true);
    assert_eq!(
        prepared.publish_replacement().unwrap(),
        NativePublicationEffect::ReplacementApplied
    );
    probe(&dir, false);
    assert_eq!(
        fs::read(dir.join("operation-reconciliation.json")).unwrap(),
        replacement
    );
    let mut reopened = NativeSavedRecord::open(&dir).unwrap();
    assert!(reopened.admit_absent_write().is_err());
    reopened.close().unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn explicit_config_bootstrap_creates_private_parents_and_refuses_links_or_files() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let _isolation = NATIVE_TESTS.lock().unwrap();
    let dir = fixture("config-bootstrap");
    let nested = dir.join("missing/base/service-lasso-tui");
    assert!(
        NativeSavedRecord::open(&nested).is_err(),
        "ordinary open must not create missing ancestors"
    );
    assert!(!dir.join("missing").exists());
    let mut record = NativeSavedRecord::open_config_directory(&nested).unwrap();
    assert!(record.record().is_none());
    for part in [
        dir.join("missing"),
        dir.join("missing/base"),
        nested.clone(),
    ] {
        let metadata = fs::metadata(part).unwrap();
        assert_eq!(metadata.mode() & 0o7777, 0o700);
        assert_eq!(metadata.uid(), unsafe { libc::geteuid() });
    }
    record.close().unwrap();
    assert_eq!(
        fs::read(nested.join("operation-reconciliation.json.custody")).unwrap(),
        b""
    );
    let foreign = fixture("config-bootstrap-foreign");
    fs::write(foreign.join("sentinel"), b"unchanged").unwrap();
    symlink(&foreign, dir.join("linked")).unwrap();
    assert!(
        NativeSavedRecord::open_config_directory(&dir.join("linked/config/service-lasso-tui"))
            .is_err()
    );
    assert!(!foreign.join("config").exists());
    assert_eq!(fs::read(foreign.join("sentinel")).unwrap(), b"unchanged");
    fs::write(dir.join("regular"), b"regular-sentinel").unwrap();
    fs::set_permissions(dir.join("regular"), fs::Permissions::from_mode(0o600)).unwrap();
    assert!(
        NativeSavedRecord::open_config_directory(&dir.join("regular/config/service-lasso-tui"))
            .is_err()
    );
    assert_eq!(fs::read(dir.join("regular")).unwrap(), b"regular-sentinel");
    fs::remove_dir_all(dir).unwrap();
    fs::remove_dir_all(foreign).unwrap();
}
