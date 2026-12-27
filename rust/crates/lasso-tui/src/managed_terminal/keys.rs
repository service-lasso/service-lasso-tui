//! Host shortcuts never become PTY bytes. Only this allowlist is forwarded.
use super::printable::printable;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use zeroize::{Zeroize, Zeroizing};
const PASTE: usize = 2048;
const QUEUE: usize = 4096;
pub(super) fn bytes(event: &Event) -> Option<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::new());
    match event {
        Event::Paste(text) => {
            if text.len() > PASTE {
                return None;
            }
            let mut chars = text.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    '\n' => out.push(b'\r'),
                    '\r' => {
                        if chars.peek() != Some(&'\n') {
                            out.push(b'\r');
                        }
                    }
                    '\t' => out.push(b'\t'),
                    c if printable(c) => {
                        let mut raw = [0; 4];
                        out.extend_from_slice(c.encode_utf8(&mut raw).as_bytes());
                        raw.zeroize();
                    }
                    _ => return None,
                }
            }
        }
        Event::Key(key) if key.kind != KeyEventKind::Release => {
            if key.modifiers.intersects(!KeyModifiers::SHIFT) {
                return None;
            }
            match key.code {
                KeyCode::Char(c) if printable(c) => {
                    let mut raw = [0; 4];
                    out.extend_from_slice(c.encode_utf8(&mut raw).as_bytes());
                    raw.zeroize();
                }
                _ if key.modifiers != KeyModifiers::NONE => return None,
                KeyCode::Enter => out.push(b'\r'),
                KeyCode::Backspace => out.push(0x7f),
                KeyCode::Tab => out.push(b'\t'),
                KeyCode::Up => out.extend_from_slice(b"\x1b[A"),
                KeyCode::Down => out.extend_from_slice(b"\x1b[B"),
                KeyCode::Right => out.extend_from_slice(b"\x1b[C"),
                KeyCode::Left => out.extend_from_slice(b"\x1b[D"),
                KeyCode::Home => out.extend_from_slice(b"\x1b[H"),
                KeyCode::End => out.extend_from_slice(b"\x1b[F"),
                KeyCode::Delete => out.extend_from_slice(b"\x1b[3~"),
                _ => return None,
            }
        }
        _ => return None,
    }
    (!out.is_empty() && out.len() <= PASTE).then_some(out)
}
#[derive(Default)]
pub(super) struct Queue(Zeroizing<Vec<u8>>);
impl Queue {
    pub fn push(&mut self, event: &Event) -> bool {
        let Some(raw) = bytes(event) else {
            return false;
        };
        if raw.len() > QUEUE - self.0.len() {
            return false;
        }
        self.0.extend_from_slice(&raw);
        true
    }
    pub fn pending(&self) -> bool {
        !self.0.is_empty()
    }
    pub fn take(&mut self) -> Zeroizing<Vec<u8>> {
        std::mem::take(&mut self.0)
    }
    pub fn clear(&mut self) {
        self.0.zeroize();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEvent;
    fn key(code: KeyCode, mods: KeyModifiers) -> Event {
        Event::Key(KeyEvent::new(code, mods))
    }
    #[test]
    fn host_shortcuts_alt_controls_and_pasted_escape_are_not_forwarded() {
        for event in [
            key(KeyCode::Esc, KeyModifiers::NONE),
            key(KeyCode::F(2), KeyModifiers::NONE),
            key(KeyCode::Char('c'), KeyModifiers::CONTROL),
            key(KeyCode::Char(']'), KeyModifiers::CONTROL),
            key(KeyCode::Char('x'), KeyModifiers::ALT),
            key(KeyCode::Up, KeyModifiers::SHIFT),
            Event::Paste("private\x1b[A".into()),
            Event::Paste("\u{202e}".into()),
        ] {
            assert!(bytes(&event).is_none());
        }
        assert_eq!(
            bytes(&key(KeyCode::Up, KeyModifiers::NONE))
                .unwrap()
                .as_slice(),
            b"\x1b[A"
        );
        assert_eq!(
            bytes(&key(KeyCode::Char('A'), KeyModifiers::SHIFT))
                .unwrap()
                .as_slice(),
            b"A"
        );
    }
    #[test]
    fn finite_unicode_paste_normalizes_enters_and_queue_refuses_overflow() {
        assert_eq!(
            bytes(&Event::Paste("a\r\nb\rc\n\t👩\u{200d}🔧".into()))
                .unwrap()
                .as_slice(),
            "a\rb\rc\r\t👩\u{200d}🔧".as_bytes()
        );
        assert!(bytes(&Event::Paste("é".repeat(1025))).is_none());
        let event = Event::Paste("x".repeat(2048));
        let mut q = Queue::default();
        assert!(q.push(&event));
        assert!(q.push(&event));
        assert!(!q.push(&key(KeyCode::Enter, KeyModifiers::NONE)));
        assert_eq!(q.take().len(), 4096);
        assert!(q.take().is_empty());
        assert!(q.push(&event));
        q.clear();
        assert!(q.take().is_empty());
    }
}
