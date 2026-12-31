//! Owned-fixture native exclusion probe; not a shipped operator command.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{
        io::{Read, Write},
        path::PathBuf,
    };
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("owned fixture directory required")?,
    );
    if std::fs::read(dir.join(".owned-custody-fixture"))? != b"generated-tui374-native-owner-v1" {
        return Err("not an owned fixture".into());
    }
    if matches!(
        std::env::args().nth(2).as_deref(),
        Some("prepare" | "publish" | "clear")
    ) {
        let expected = match std::fs::read(dir.join("operation-reconciliation.json")) {
            Ok(raw) => Some(raw),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        let replacement = br#"{"version":3,"operationId":"planned-owned-root","serviceId":"app","actionId":"service_start","context":{"instanceBinding":"slrc_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","workspaceBinding":"slrc_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","actorBinding":"slrc_cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc","clientBinding":"slrc_dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"}}"#;
        let mut preparation = if std::env::args().nth(2).as_deref() == Some("clear") {
            lasso_core::NativePreparedRecord::prepare_clear(
                &dir,
                expected
                    .as_deref()
                    .ok_or("owned existing record required")?,
            )?
        } else {
            lasso_core::NativePreparedRecord::prepare(&dir, expected.as_deref(), replacement)?
        };
        println!("{{\"prepared\":true,\"recordApplied\":false}}");
        std::io::stdout().flush()?;
        let mut stop = [0];
        std::io::stdin().read_exact(&mut stop)?;
        if stop[0] != b'x' {
            return Err("owned preparation interrupted".into());
        }
        if std::env::args().nth(2).as_deref() == Some("publish") {
            assert_eq!(
                preparation.publish_replacement()?,
                lasso_core::NativePublicationEffect::ReplacementApplied
            );
            assert_eq!(
                preparation.publish_replacement()?,
                lasso_core::NativePublicationEffect::ReplacementApplied
            );
        } else if std::env::args().nth(2).as_deref() == Some("clear") {
            assert_eq!(
                preparation.clear_record()?,
                lasso_core::NativePublicationEffect::ClearApplied
            );
            assert_eq!(
                preparation.clear_record()?,
                lasso_core::NativePublicationEffect::ClearApplied
            );
        } else {
            preparation.settle_without_applying()?;
            preparation.settle_without_applying()?;
        }
        println!("{{\"released\":true}}");
        return Ok(());
    }
    if std::env::args().nth(2).as_deref() == Some("record-read") {
        let mut reader = lasso_core::NativeSavedRecord::open(&dir)?;
        println!(
            "{}",
            serde_json::json!({"recordPresent": reader.record().is_some(), "publicationQualified": false})
        );
        std::io::stdout().flush()?;
        let mut stop = [0];
        std::io::stdin().read_exact(&mut stop)?;
        reader.close()?;
        reader.close()?;
        println!("{{\"released\":true}}");
        return Ok(());
    }
    let mut owner = lasso_core::NativeCustodyOwner::acquire(&dir)?;
    if std::env::args().nth(2).as_deref() == Some("write-check") {
        let eligible = owner.check_write_file().is_ok();
        owner.close()?;
        println!(
            "{}",
            serde_json::json!({"writeFileEligible":eligible,"publicationQualified":false})
        );
        return Ok(());
    }

    let snapshot = owner.snapshot()?;
    let record = std::fs::read(dir.join("operation-reconciliation.json"))?;
    println!(
        "{}",
        serde_json::json!({"nativeOwner":true,"generation":snapshot.generation(),"preimageMatches":snapshot.current_record_matches(Some(&record))})
    );
    std::io::stdout().flush()?;
    let mut stop = [0];
    std::io::stdin().read_exact(&mut stop)?;
    owner.close()?;
    owner.close()?;
    println!("{{\"released\":true}}");
    Ok(())
}
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn main() {
    eprintln!("Native fixture is not qualified on this host");
    std::process::exit(2)
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{
        io::{Read, Write},
        path::PathBuf,
    };
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("owned fixture directory required")?,
    );
    if std::fs::read(dir.join(".owned-custody-fixture"))? != b"generated-tui374-native-owner-v1" {
        return Err("not an owned fixture".into());
    }
    let mode = std::env::args().nth(2).ok_or("fixture mode required")?;
    if mode == "busy" {
        match lasso_core::WindowsSavedRecord::open(&dir) {
            Err(_) => {
                println!("{{\"busy\":true}}");
                return Ok(());
            }
            Ok(mut reader) => {
                reader.close()?;
                return Err("foreign exclusion bypassed".into());
            }
        }
    }
    let reader = lasso_core::WindowsSavedRecord::open(&dir)?;
    if mode == "record-read" {
        let mut reader = reader;
        println!(
            "{}",
            serde_json::json!({"recordPresent":reader.record().is_some(),"publicationQualified":false})
        );
        std::io::stdout().flush()?;
        let mut stop = [0];
        std::io::stdin().read_exact(&mut stop)?;
        if stop[0] != b'x' {
            return Err("owned read interrupted".into());
        }
        reader.close()?;
        reader.close()?;
    } else if matches!(
        mode.as_str(),
        "prepare" | "publish" | "rollback" | "crash-captured" | "crash-applied"
    ) {
        let existing = reader.record().is_some();
        if matches!(
            mode.as_str(),
            "rollback" | "crash-captured" | "crash-applied"
        ) && !existing
        {
            return Err("existing rollback preimage required".into());
        }
        let replacement = br#"{"version":3,"operationId":"planned-owned-root","serviceId":"app","actionId":"service_start","context":{"instanceBinding":"slrc_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","workspaceBinding":"slrc_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","actorBinding":"slrc_cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc","clientBinding":"slrc_dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"}}"#;
        let mut prepared = lasso_core::WindowsPreparedRecord::prepare_held(reader, replacement)?;
        println!("{{\"prepared\":true,\"recordApplied\":false}}");
        std::io::stdout().flush()?;
        let mut stop = [0];
        std::io::stdin().read_exact(&mut stop)?;
        if stop[0] != b'x' {
            return Err("owned preparation interrupted".into());
        }
        if mode == "prepare" {
            prepared.settle_without_applying()?;
        } else {
            if existing {
                prepared.capture_existing_record()?;
                if mode == "crash-captured" {
                    println!("{{\"captured\":true,\"replacementApplied\":false}}");
                    std::io::stdout().flush()?;
                    std::io::stdin().read_exact(&mut stop)?;
                    return Err("crash fixture must be terminated".into());
                }
                prepared.apply_captured_replacement()?;
                if mode == "crash-applied" {
                    println!("{{\"captured\":true,\"replacementApplied\":true}}");
                    std::io::stdout().flush()?;
                    std::io::stdin().read_exact(&mut stop)?;
                    return Err("crash fixture must be terminated".into());
                }
                if mode == "rollback" {
                    prepared.capture_inserted_for_rollback()?;
                    prepared.restore_original_after_rollback_capture()?;
                    prepared.dispose_rolled_back_replacement()?;
                } else {
                    prepared.dispose_replaced_original()?;
                }
            } else {
                prepared.apply_absent_replacement()?;
            }
            if mode == "rollback" {
                prepared.settle_rolled_back_replacement()?;
                prepared.settle_rolled_back_replacement()?;
            } else {
                prepared.settle_applied_replacement()?;
            }
        }
    } else {
        return Err("unsupported owned Windows fixture mode".into());
    }
    println!("{{\"released\":true}}");
    Ok(())
}
