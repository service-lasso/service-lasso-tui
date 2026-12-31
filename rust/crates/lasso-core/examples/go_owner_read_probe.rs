//! Test-only read of an unchanged-Go generated owner fixture.
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{fs, path::PathBuf};
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("generated fixture required")?,
    );
    if fs::read(root.join(".owner-probe"))? != b"generated-go-owner-probe-v1" {
        return Err("generated fixture marker required".into());
    }
    let directory = root.join("service-lasso-tui");
    let expected = fs::read(directory.join("operation-reconciliation.json"))?;
    match lasso_core::WindowsSavedRecord::open(&directory) {
        Ok(mut reader) => {
            if reader
                .record()
                .is_none_or(|record| record.original_record_bytes() != expected)
            {
                return Err("generated record read mismatch".into());
            }
            reader.close()?;
            println!("{{\"admission\":\"accepted\"}}");
        }
        Err(_) => println!("{{\"admission\":\"refused\"}}"),
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Native Windows generated fixture required");
    std::process::exit(2);
}
