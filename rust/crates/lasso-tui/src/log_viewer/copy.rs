//! A consumed local ticket can emit one encoded OSC52 frame after a fresh fence.
use super::matching::display_text;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use std::{io::Write, time::SystemTime};
use zeroize::Zeroizing;
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Binding {
    pub epoch: u64,
    pub endpoint: String,
    pub service: String,
    pub snapshot: String,
    pub source: String,
    pub row: String,
    pub segment: u64,
    pub stamp: u64,
    pub expires: DateTime<Utc>,
}
pub(crate) struct Ticket {
    binding: Binding,
    text: Zeroizing<String>,
}
impl Ticket {
    pub fn new(binding: Binding, text: &str, terminal: &str) -> Option<Self> {
        if terminal == "dumb"
            || text.len() > 4096
            || binding.expires <= DateTime::<Utc>::from(SystemTime::now())
        {
            return None;
        }
        Some(Self {
            binding,
            text: Zeroizing::new(display_text(text)),
        })
    }
    /// Consumption prevents a retry after partial output. Success means emitted,
    /// not that a terminal or remote clipboard accepted the frame.
    pub fn emit(
        self,
        current: &Binding,
        text: &str,
        terminal: &str,
        writer: &mut impl Write,
    ) -> Result<(), &'static str> {
        if terminal == "dumb"
            || &self.binding != current
            || current.expires <= DateTime::<Utc>::from(SystemTime::now())
            || self.text.as_str() != display_text(text)
        {
            return Err("Clipboard source is no longer current");
        }
        let encoded = Zeroizing::new(STANDARD.encode(self.text.as_bytes()));
        let mut frame = Zeroizing::new(String::with_capacity(encoded.len() + 9));
        frame.push_str("\x1b]52;c;");
        frame.push_str(&encoded);
        frame.push('\x07');
        writer
            .write_all(frame.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|_| "Clipboard output failed")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn binding() -> Binding {
        Binding {
            epoch: 1,
            endpoint: "http://127.0.0.1:12345".into(),
            service: "demo".into(),
            snapshot: "snapshot".into(),
            source: "source".into(),
            row: "row".into(),
            segment: 1,
            stamp: 1,
            expires: DateTime::<Utc>::from(SystemTime::now()) + chrono::Duration::minutes(1),
        }
    }
    #[test]
    fn copied_data_is_encoded_and_bound_again_at_emission() {
        let b = binding();
        let text = "hello\x1b]52;c;foreign\x07";
        let ticket = Ticket::new(b.clone(), text, "xterm").unwrap();
        let mut bytes = vec![];
        ticket.emit(&b, text, "xterm", &mut bytes).unwrap();
        assert!(bytes.starts_with(b"\x1b]52;c;"));
        assert_eq!(bytes.iter().filter(|&&v| v == 0x1b).count(), 1);
        let decoded = STANDARD.decode(&bytes[7..bytes.len() - 1]).unwrap();
        assert_eq!(decoded, display_text(text).as_bytes());
        for change in 0..9 {
            let ticket = Ticket::new(b.clone(), text, "xterm").unwrap();
            let mut next = b.clone();
            match change {
                0 => next.epoch += 1,
                1 => next.service.push('x'),
                2 => next.snapshot.push('x'),
                3 => next.source.push('x'),
                4 => next.row.push('x'),
                5 => next.endpoint.push('x'),
                6 => next.segment += 1,
                7 => next.stamp += 1,
                _ => {
                    next.expires =
                        DateTime::<Utc>::from(SystemTime::now()) - chrono::Duration::seconds(1)
                }
            };
            let mut output = vec![];
            assert!(ticket.emit(&next, text, "xterm", &mut output).is_err());
            assert!(output.is_empty());
        }
        assert!(Ticket::new(b, text, "dumb").is_none());
    }
    #[test]
    fn partial_failure_is_static_and_does_not_reissue_the_consumed_frame() {
        struct Fails(usize);
        impl std::io::Write for Fails {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0 += 1;
                if self.0 == 1 {
                    Ok(bytes.len().min(3))
                } else {
                    Err(std::io::Error::other("PRIVATE-SENTINEL"))
                }
            }
            fn flush(&mut self) -> std::io::Result<()> {
                panic!("failed write must not flush")
            }
        }
        let b = binding();
        let ticket = Ticket::new(b.clone(), "private", "xterm").unwrap();
        let mut writer = Fails(0);
        assert_eq!(
            ticket.emit(&b, "private", "xterm", &mut writer),
            Err("Clipboard output failed")
        );
        assert_eq!(writer.0, 2);
        for terminal in ["xterm", "dumb"] {
            let mut ticket = Ticket::new(b.clone(), "private", "xterm").unwrap();
            ticket.binding.expires =
                DateTime::<Utc>::from(SystemTime::now()) - chrono::Duration::seconds(1);
            let current = ticket.binding.clone();
            let mut bytes = vec![];
            assert!(
                ticket
                    .emit(&current, "private", terminal, &mut bytes)
                    .is_err()
            );
            assert!(bytes.is_empty());
        }
    }
}
