//! Local query bytes remain bounded; editing never dispatches a Core search.
use crossterm::event::KeyCode;
use unicode_segmentation::UnicodeSegmentation;
#[derive(Default)]
pub(crate) struct Editor {
    text: String,
    cursor: usize,
}
impl Editor {
    pub fn new(text: &str) -> Option<Self> {
        (text.len() <= 256 && !text.chars().any(char::is_control)).then(|| Self {
            text: text.into(),
            cursor: text.len(),
        })
    }
    pub fn visible(&self, width: usize) -> String {
        if width == 0 {
            return String::new();
        }
        let mut before = super::matching::display_text(&self.text[..self.cursor]);
        while ratatui::text::Line::raw(&before).width() + 1 > width && !before.is_empty() {
            let count = before.graphemes(true).next().unwrap().len();
            before.drain(..count);
        }
        let mut result = before;
        result.push('▏');
        for g in super::matching::display_text(&self.text[self.cursor..]).graphemes(true) {
            if ratatui::text::Line::raw(&result).width() + ratatui::text::Line::raw(g).width()
                > width
            {
                break;
            }
            result.push_str(g);
        }
        result
    }
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    #[cfg(test)]
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    fn previous(&self) -> usize {
        self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn next(&self) -> usize {
        self.text[self.cursor..]
            .graphemes(true)
            .next()
            .map_or(self.cursor, |s| self.cursor + s.len())
    }
    pub fn key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Left => self.cursor = self.previous(),
            KeyCode::Right => self.cursor = self.next(),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.text.len(),
            KeyCode::Backspace => {
                let start = self.previous();
                self.text.replace_range(start..self.cursor, "");
                self.cursor = start;
            }
            KeyCode::Delete => {
                let end = self.next();
                self.text.replace_range(self.cursor..end, "");
            }
            KeyCode::Char(c) if !c.is_control() && self.text.len() + c.len_utf8() <= 256 => {
                self.text.insert(self.cursor, c);
                self.cursor += c.len_utf8();
                // Inserting a joiner/combining mark can join following scalars.
                while self.cursor < self.text.len()
                    && !self
                        .text
                        .grapheme_indices(true)
                        .any(|(i, _)| i == self.cursor)
                {
                    self.cursor += self.text[self.cursor..].chars().next().unwrap().len_utf8();
                }
            }
            _ => {}
        }
        // Deletion can join neighboring graphemes (for example regional flags).
        // Keep every later slicing operation on a real boundary as well.
        if self.cursor != self.text.len()
            && !self
                .text
                .grapheme_indices(true)
                .any(|(i, _)| i == self.cursor)
        {
            self.cursor = self
                .text
                .grapheme_indices(true)
                .take_while(|(i, _)| *i < self.cursor)
                .last()
                .map_or(0, |(i, _)| i);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_whole_graphemes_with_bounded_private_bytes() {
        let mut e = Editor::new("a👩‍💻é").unwrap();
        e.key(KeyCode::Left);
        assert_eq!(&e.text()[e.cursor()..], "é");
        e.key(KeyCode::Backspace);
        assert_eq!(e.text(), "aé");
        e.key(KeyCode::Delete);
        assert_eq!(e.text(), "a");
        e.key(KeyCode::Home);
        e.key(KeyCode::Char('é'));
        assert_eq!(e.text(), "éa");
        let mut full = Editor::new(&"a".repeat(256)).unwrap();
        full.key(KeyCode::Char('b'));
        assert_eq!(full.text().len(), 256);
        assert!(Editor::new("\x1bprivate").is_none());
    }
}
