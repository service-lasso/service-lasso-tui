//! Owned-fixture consuming probe; metadata only, never an installed command.
use lasso_core::Client;
use std::{error::Error, ffi::OsStr};
fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args_os().len() != 2
        || std::env::args_os().nth(1).as_deref() != Some(OsStr::new("metadata"))
    {
        return Err("owned terminal metadata mode required".into());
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
