//! Owned-fixture consuming probe, never an installed command.
use lasso_core::{Client, TerminalCleanup};
use std::{error::Error, ffi::OsStr};
fn main() -> Result<(), Box<dyn Error>> {
    let mode = std::env::args_os().nth(1);
    if std::env::args_os().len() != 2
        || !matches!(mode.as_deref(), Some(value) if value == OsStr::new("metadata") || value == OsStr::new("viewer"))
    {
        return Err("owned terminal probe mode required".into());
    }
    let origin =
        std::env::var("TERMINAL_TEST_ORIGIN").map_err(|_| "private fixture origin unavailable")?;
    let token = std::env::var("TERMINAL_TEST_ADMIN_TOKEN")
        .map_err(|_| "private fixture credential unavailable")?;
    let service =
        std::env::var("TERMINAL_TEST_SERVICE").map_err(|_| "owned fixture service required")?;
    if !matches!(service.as_str(), "demo" | "echo-tui") {
        return Err("only owned terminal fixture services admitted".into());
    }
    let client = Client::new(&origin, &token)?;
    if mode.as_deref() == Some(OsStr::new("viewer")) {
        return viewer(&client, &service);
    }
    let value = client.terminal_metadata(&service)?;
    println!(
        "{}",
        serde_json::json!({"qualified":false,"scope":"terminal-metadata-only",
        "serviceId":value.service_id(),"available":value.availability().available,
        "sessionPresent":value.session_id().is_some(),"closed":value.closed(),
        "inputAllowed":value.input_allowed(),"readOnly":true,
        "rows":value.size().rows,"cols":value.size().cols,"sequence":value.sequence(),
        "effectsVerified":false,"uiVerified":false})
    );
    Ok(())
}

fn viewer(client: &Client, service: &str) -> Result<(), Box<dyn Error>> {
    let expected = std::env::var("TERMINAL_TEST_EXPECT_TEXT")
        .map_err(|_| "owned finite output witness required")?;
    if expected.is_empty() || expected.len() > 256 {
        return Err("bounded owned output witness required".into());
    }
    let session = client.terminal_session(service)?;
    let metadata = session.metadata()?;
    let mut viewer = session.attach(metadata)?;
    let result = (|| -> Result<serde_json::Value, Box<dyn Error>> {
        let mut raw = zeroize::Zeroizing::new(Vec::new());
        let (mut sequence, mut frames, mut gaps) = (0, 0, 0);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        loop {
            let mut overflow = false;
            let page = viewer.read_output(sequence, |gap, bytes| {
                if gap {
                    gaps += 1;
                    zeroize::Zeroize::zeroize(&mut *raw);
                } else {
                    frames += 1;
                    if bytes.len() > 262144 - raw.len() {
                        overflow = true;
                    } else {
                        raw.extend_from_slice(bytes);
                    }
                }
            })?;
            if overflow {
                return Err("owned output buffer limit".into());
            }
            sequence = page.sequence;
            if raw
                .windows(expected.len())
                .any(|v| v == expected.as_bytes())
            {
                return Ok(
                    serde_json::json!({"qualified":false,"scope":"terminal-readonly-client","serviceId":service,
                    "readOnly":true,"matchedOutput":true,"byteCount":raw.len(),"frameCount":frames,"gaps":gaps,
                    "effectsVerified":false,"uiVerified":false}),
                );
            }
            if std::time::Instant::now() >= until
                || page.closed && page.sequence == page.latest_sequence
            {
                return Err("owned terminal output witness missing".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    })();
    let cleanup = viewer.detach();
    let mut receipt = result?;
    if cleanup? != TerminalCleanup::Confirmed {
        return Err("remote terminal cleanup unconfirmed".into());
    }
    receipt["detachedConfirmed"] = serde_json::json!(true);
    println!("{receipt}");
    Ok(())
}
