//! Generated Logs proof only. No catalog discovery, subprocesses or file writes.
use std::{io::Write, thread, time::Duration};
fn main() {
    for index in 0..28 {
        if matches!(index, 20 | 21) {
            println!("WARN repeated generated line");
        } else {
            println!(
                "WARN generated line {index:03} {} tail-{index:03}",
                "span ".repeat(70)
            );
        }
    }
    std::io::stdout().flush().unwrap();
    for index in 0..4 {
        eprintln!("ERROR generated line {index:03}");
    }
    std::io::stderr().flush().unwrap();
    loop {
        thread::sleep(Duration::from_secs(60));
    }
}
