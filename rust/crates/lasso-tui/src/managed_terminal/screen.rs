//! Private bounded cells. No raw output, terminal replies or host effects.
use super::printable::printable;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use zeroize::{Zeroize, Zeroizing};
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Style {
    pub bold: bool,
    pub inverse: bool,
    pub foreground: u8,
    pub background: u8,
}
#[derive(Default)]
pub(super) struct Cell {
    pub text: Zeroizing<String>,
    pub style: Style,
    pub width: i8,
}
#[derive(Clone, Copy)]
enum State {
    Ground,
    Escape,
    EscapeIntermediate,
    Csi,
    String(bool),
    StringEscape(bool),
}
pub(super) struct Screen {
    cells: Vec<Cell>,
    rows: usize,
    cols: usize,
    row: usize,
    col: usize,
    style: Style,
    positioned: bool,
    join: Option<(usize, usize)>,
    state: State,
    pending: [u8; 4],
    pending_len: usize,
    params: [u16; 16],
    param_len: usize,
    invalid: bool,
}
impl Screen {
    pub fn new(rows: usize, cols: usize) -> Self {
        let mut s = Self {
            cells: Vec::new(),
            rows: 0,
            cols: 0,
            row: 0,
            col: 0,
            style: Style::default(),
            positioned: false,
            join: None,
            state: State::Ground,
            pending: [0; 4],
            pending_len: 0,
            params: [0; 16],
            param_len: 0,
            invalid: false,
        };
        s.resize(rows, cols);
        s
    }
    pub fn resize(&mut self, rows: usize, cols: usize) {
        let (rows, cols) = (rows.clamp(1, 80), cols.clamp(1, 240));
        if (rows, cols) == (self.rows, self.cols) {
            return;
        }
        let mut cells: Vec<_> = std::iter::repeat_with(Cell::default)
            .take(rows * cols)
            .collect();
        for r in 0..rows.min(self.rows) {
            for c in 0..cols.min(self.cols) {
                cells[r * cols + c] = std::mem::take(&mut self.cells[r * self.cols + c]);
            }
            if cells[r * cols + cols - 1].width == 2 {
                cells[r * cols + cols - 1] = Cell::default();
            }
        }
        self.cells = cells;
        self.rows = rows;
        self.cols = cols;
        self.row = self.row.min(rows - 1);
        self.col = self.col.min(cols - 1);
        self.join = None;
    }
    pub fn reset(&mut self) {
        for cell in &mut self.cells {
            *cell = Cell::default();
        }
        self.row = 0;
        self.col = 0;
        self.style = Style::default();
        self.positioned = false;
        self.join = None;
        self.state = State::Ground;
        self.pending.zeroize();
        self.pending_len = 0;
        self.params.zeroize();
        self.param_len = 0;
        self.invalid = false;
    }
    pub fn feed(&mut self, raw: &[u8]) {
        for &b in raw {
            self.byte(b);
        }
    }
    fn byte(&mut self, b: u8) {
        if self.pending_len == 0 && !(0xc2..=0xf4).contains(&b) {
            if b < 0xa0 {
                self.ansi(b);
            } else if matches!(self.state, State::Ground) {
                self.print('\u{fffd}');
            }
            return;
        }
        self.pending[self.pending_len] = b;
        self.pending_len += 1;
        match std::str::from_utf8(&self.pending[..self.pending_len]) {
            Ok(s) => {
                let ch = s.chars().next().unwrap();
                self.pending.zeroize();
                self.pending_len = 0;
                if matches!(self.state, State::Ground) {
                    self.print(ch);
                }
            }
            Err(e) if e.error_len().is_none() => {}
            Err(e) => {
                let skip = e.error_len().unwrap();
                let mut tail = [0; 4];
                let len = self.pending_len - skip;
                tail[..len].copy_from_slice(&self.pending[skip..self.pending_len]);
                self.pending.zeroize();
                self.pending_len = 0;
                if matches!(self.state, State::Ground) {
                    self.print('\u{fffd}');
                }
                for &b in &tail[..len] {
                    self.byte(b);
                }
                tail.zeroize();
            }
        }
    }
    fn ansi(&mut self, b: u8) {
        if b == 0x1b {
            self.state = match self.state {
                State::String(o) | State::StringEscape(o) => State::StringEscape(o),
                _ => State::Escape,
            };
            return;
        }
        if b == 0x9c {
            self.state = State::Ground;
            return;
        }
        match self.state {
            State::String(o) => {
                if b == 7 && o {
                    self.state = State::Ground;
                }
            }
            State::StringEscape(o) => {
                self.state = if b == b'\\' {
                    State::Ground
                } else {
                    State::String(o)
                };
            }
            State::EscapeIntermediate => {
                if !(0x20..=0x2f).contains(&b) {
                    self.state = State::Ground;
                }
            }
            State::Escape => {
                self.state = match b {
                    0x20..=0x2f => State::EscapeIntermediate,
                    b'[' => {
                        self.begin_csi();
                        State::Csi
                    }
                    b']' => State::String(true),
                    b'P' | b'^' | b'_' | b'X' => State::String(false),
                    _ => State::Ground,
                };
            }
            State::Csi => {
                if (0x40..=0x7e).contains(&b) {
                    if !self.invalid {
                        self.csi(b);
                    }
                    self.state = State::Ground;
                } else if b == b';' {
                    if self.param_len == 16 {
                        self.invalid = true;
                    } else {
                        self.param_len += 1;
                    }
                } else if b.is_ascii_digit() {
                    let p = &mut self.params[self.param_len - 1];
                    *p = p.saturating_mul(10).saturating_add((b - b'0') as u16);
                    if *p > 1000 {
                        self.invalid = true;
                    }
                } else {
                    self.invalid = true;
                }
            }
            State::Ground => match b {
                0x9b => {
                    self.begin_csi();
                    self.state = State::Csi;
                }
                0x9d => self.state = State::String(true),
                0x90 | 0x98 | 0x9e | 0x9f => self.state = State::String(false),
                b'\r' => {
                    self.col = 0;
                    self.join = None;
                }
                b'\n' | 0x0b | 0x0c => {
                    self.newline();
                    self.col = self.col.min(self.cols - 1);
                }
                8 => {
                    self.col = self.col.saturating_sub(1);
                    self.join = None;
                }
                b'\t' => {
                    self.col = ((self.col / 8 + 1) * 8).min(self.cols - 1);
                    self.join = None;
                }
                0x20..=0x7e => self.print(b as char),
                _ => {}
            },
        }
    }
    fn begin_csi(&mut self) {
        self.params.zeroize();
        self.param_len = 1;
        self.invalid = false;
    }
    fn clear(&mut self, r: usize, c: usize) {
        let i = r * self.cols + c;
        let width = self.cells[i].width;
        self.cells[i] = Cell::default();
        if width == -1 && c > 0 {
            self.cells[i - 1] = Cell::default();
        }
        if width == 2 && c + 1 < self.cols {
            self.cells[i + 1] = Cell::default();
        }
    }
    fn newline(&mut self) {
        self.join = None;
        if self.row + 1 < self.rows {
            self.row += 1;
        } else {
            self.cells.rotate_left(self.cols);
            for c in &mut self.cells[(self.rows - 1) * self.cols..] {
                *c = Cell::default();
            }
        }
    }
    fn print(&mut self, ch: char) {
        if !printable(ch) {
            return;
        }
        let mut raw = [0; 4];
        let text = ch.encode_utf8(&mut raw);
        let width = text.width();
        if let Some((r, c)) = self.join {
            let mut joined = Zeroizing::new(self.cells[r * self.cols + c].text.to_string());
            joined.push_str(text);
            if joined.graphemes(true).count() == 1 {
                let w = joined.width();
                if joined.len() <= 32 && (1..=2).contains(&w) && c + w <= self.cols {
                    let old = self.cells[r * self.cols + c].width as usize;
                    if w > old {
                        self.clear(r, c + 1);
                        self.cells[r * self.cols + c + 1].width = -1;
                    } else if w < old {
                        self.cells[r * self.cols + c + 1] = Cell::default();
                    }
                    self.cells[r * self.cols + c].text = joined;
                    self.cells[r * self.cols + c].width = w as i8;
                    self.col = c + w;
                }
                raw.zeroize();
                return;
            }
        }
        if !(1..=2).contains(&width) || width > self.cols {
            raw.zeroize();
            return;
        }
        if self.col + width > self.cols {
            self.newline();
            self.col = 0;
        }
        self.clear(self.row, self.col);
        if width == 2 {
            self.clear(self.row, self.col + 1);
            self.cells[self.row * self.cols + self.col + 1].width = -1;
        }
        self.cells[self.row * self.cols + self.col] = Cell {
            text: Zeroizing::new(text.to_owned()),
            style: self.style,
            width: width as i8,
        };
        self.join = Some((self.row, self.col));
        self.col += width;
        raw.zeroize();
    }
    fn erase_line(&mut self, mode: u16) {
        let c = self.col.min(self.cols - 1);
        let range = match mode {
            0 => c..self.cols,
            1 => 0..c + 1,
            2 => 0..self.cols,
            _ => return,
        };
        for c in range {
            self.clear(self.row, c);
        }
    }
    fn erase_view(&mut self, mode: u16) {
        match mode {
            0 => {
                self.erase_line(0);
                for r in self.row + 1..self.rows {
                    for c in 0..self.cols {
                        self.clear(r, c);
                    }
                }
            }
            1 => {
                self.erase_line(1);
                for r in 0..self.row {
                    for c in 0..self.cols {
                        self.clear(r, c);
                    }
                }
            }
            2 => {
                for c in &mut self.cells {
                    *c = Cell::default();
                }
            }
            _ => {}
        }
    }
    fn csi(&mut self, b: u8) {
        self.join = None;
        let count = (self.params[0] as usize).max(1);
        match b {
            b'A' => self.row = self.row.saturating_sub(count),
            b'B' => self.row = (self.row + count).min(self.rows - 1),
            b'C' => self.col = (self.col + count).min(self.cols - 1),
            b'D' => self.col = self.col.min(self.cols - 1).saturating_sub(count),
            b'G' => self.col = (count - 1).min(self.cols - 1),
            b'H' | b'f' => {
                self.positioned = true;
                self.row = (count - 1).min(self.rows - 1);
                let col = if self.param_len > 1 {
                    self.params[1]
                } else {
                    1
                };
                self.col = (col.max(1) as usize - 1).min(self.cols - 1);
            }
            b'J' => self.erase_view(self.params[0]),
            b'K' => self.erase_line(self.params[0]),
            b'm' => self.sgr(),
            _ => {}
        }
    }
    fn sgr(&mut self) {
        let mut i = 0;
        while i < self.param_len {
            let p = self.params[i];
            match p {
                0 => self.style = Style::default(),
                1 | 22 => self.style.bold = p == 1,
                7 | 27 => self.style.inverse = p == 7,
                30..=37 => self.style.foreground = (p - 29) as u8,
                39 => self.style.foreground = 0,
                40..=47 => self.style.background = (p - 39) as u8,
                49 => self.style.background = 0,
                90..=97 => self.style.foreground = (p - 81) as u8,
                100..=107 => self.style.background = (p - 91) as u8,
                38 | 48 | 58 => match self.params.get(i + 1).filter(|_| i + 1 < self.param_len) {
                    Some(2) => i += 4,
                    Some(5) => i += 2,
                    _ => return,
                },
                _ => {}
            }
            i += 1;
        }
    }
    /// Borrow cells only inside the private renderer; never copy into UI messages.
    pub fn visit(&self, width: usize, height: usize, mut consume: impl FnMut(usize, usize, &Cell)) {
        let (width, height) = (width.min(self.cols), height.min(self.rows));
        let first = if self.positioned {
            0
        } else {
            self.row
                .saturating_add(1)
                .saturating_sub(height)
                .min(self.rows - height)
        };
        for r in 0..height {
            for c in 0..width {
                consume(r, c, &self.cells[(first + r) * self.cols + c]);
            }
        }
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        self.reset();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn text(s: &Screen, w: usize, h: usize) -> Vec<String> {
        let mut lines = vec![String::new(); h];
        s.visit(w, h, |r, c, cell| {
            if cell.width < 0 {
                return;
            }
            if cell.width == 0 || c + cell.width as usize > w {
                lines[r].push(' ');
            } else {
                lines[r].push_str(&cell.text);
            }
        });
        for line in &mut lines {
            *line = line.trim_end().to_owned();
        }
        lines
    }
    #[test]
    fn split_unicode_clusters_wide_overwrite_and_grapheme_cap() {
        let mut s = Screen::new(3, 12);
        for b in "aé x\u{301} 界 👩\u{200d}🔧".as_bytes() {
            s.feed(&[*b]);
        }
        assert_eq!(text(&s, 12, 3)[0], "aé x\u{301} 界 👩\u{200d}🔧");
        s.feed(b"\x1b[1;7HX");
        assert_eq!(text(&s, 12, 3)[0], "aé x\u{301}  X 👩\u{200d}🔧");
        s.reset();
        s.feed(format!("e{}", "\u{301}".repeat(10000)).as_bytes());
        assert!(s.cells[0].text.len() <= 32);
    }
    #[test]
    fn host_controls_are_discarded_and_broken_utf8_preserves_escape() {
        let mut s = Screen::new(2, 100);
        s.feed(b"before ");
        for raw in [
            b"\x1b]52;c;PRIVATE-CLIPBOARD\x07".as_slice(),
            b"\x1b]8;;https://invalid/private\x1b\\",
            b"\x1bPqPRIVATE-IMAGE\x07STILL-PRIVATE\x1b\\",
            b"\x1b_PRIVATE-APC\x1b\\",
            b"\x1b^PRIVATE-PM\x1b\\",
            b"\x1bXPRIVATE-SOS\x1b\\",
            b"\x1b[?1049h\x1b[6n\x1b[c\x1b[?2004h",
            "\u{202e}".as_bytes(),
            b"\xe2\x1b]52;c;PRIVATE-TRUNCATED\x07",
            "\x1b]0;☎œPRIVATE-TITLE\x07".as_bytes(),
        ] {
            for b in raw {
                s.feed(&[*b]);
            }
        }
        s.feed(b"after");
        assert_eq!(text(&s, 100, 2)[0], "before �after");
        assert!(s.cells.iter().all(|c| !c.text.contains('\x1b')));
    }
    #[test]
    fn scrolling_cursor_erasure_styles_and_fixed_viewport() {
        let mut s = Screen::new(1000, 1000);
        assert_eq!((s.rows, s.cols), (80, 240));
        s.resize(2, 10);
        s.feed(b"one\r\ntwo\r\nthree");
        assert_eq!(text(&s, 10, 2), ["two", "three"]);
        s.feed(b"\x1b[1;1H\x1b[32mZ\x1b[0m\x1b[K");
        assert_eq!(text(&s, 10, 2), ["Z", "three"]);
        assert_eq!(s.cells[0].style.foreground, 3);
        s.reset();
        assert_eq!(text(&s, 10, 2), ["", ""]);
        s.resize(32, 120);
        s.feed(b"\x1b[HService header\x1b[32;1H");
        assert_eq!(text(&s, 78, 18)[0], "Service header");
    }
    #[test]
    fn hostile_parameter_and_string_streams_stay_bounded() {
        let mut s = Screen::new(2, 4);
        s.feed(b"ok\x1b[");
        s.feed(&vec![b'9'; 100000]);
        s.feed(b"J");
        assert_eq!(text(&s, 4, 2)[0], "ok");
        s.feed(b"\x1b[1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1H");
        s.feed(b"\x1b]52;c;");
        s.feed(&vec![b'x'; 100000]);
        s.feed(b"\x07");
        assert_eq!(text(&s, 4, 2)[0], "ok");
        assert_eq!(s.cells.len(), 8);
        assert_eq!(s.pending_len, 0);
    }
}
