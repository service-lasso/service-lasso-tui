//! Local focus owns its exact segment/cache and never creates a remote query.
use super::{cache::Cache, editor::Editor};
use crossterm::event::KeyCode;
pub(crate) struct Focus {
    pub cache: Cache,
    pub active: bool,
    pub query: String,
    pub edit: Option<Editor>,
    pub following: bool,
    pub wrap: bool,
    pub timestamps: bool,
    pub selected: usize,
    pub occurrence: u32,
    pub offset: usize,
    pub height: usize,
    pub match_focus: bool,
    pub status: Option<&'static str>,
}
impl Default for Focus {
    fn default() -> Self {
        Self {
            cache: Cache::default(),
            active: false,
            query: String::new(),
            edit: None,
            following: false,
            wrap: false,
            timestamps: true,
            selected: 0,
            occurrence: 0,
            offset: 0,
            height: 1,
            match_focus: false,
            status: None,
        }
    }
}
impl Focus {
    pub fn enter(&mut self) {
        self.active = true;
        self.following = true;
        self.selected = self.cache.segment().rows().len().saturating_sub(1);
    }
    pub fn pause(&mut self) {
        self.following = false;
    }
    pub fn key(&mut self, key: KeyCode) {
        if let Some(edit) = &mut self.edit {
            match key {
                KeyCode::Esc => self.edit = None,
                KeyCode::Enter => {
                    self.query = self.edit.take().unwrap().text().to_owned();
                    self.refresh();
                }
                _ => edit.key(key),
            }
            return;
        }
        let len = self.cache.segment().rows().len();
        if matches!(
            key,
            KeyCode::Char('g' | 'G' | 'f' | 'j' | 'k')
                | KeyCode::Home
                | KeyCode::End
                | KeyCode::Up
                | KeyCode::Down
                | KeyCode::PageUp
                | KeyCode::PageDown
        ) {
            self.match_focus = false;
            self.offset = 0;
        }
        match key {
            KeyCode::Esc => {
                self.active = false;
                self.pause();
            }
            KeyCode::Char('/') => {
                self.edit = Editor::new(&self.query);
                self.pause();
            }
            KeyCode::Char('f') => {
                self.following = !self.following;
                if self.following {
                    self.selected = len.saturating_sub(1);
                }
            }
            KeyCode::Char('w') => self.wrap = !self.wrap,
            KeyCode::Char('T') => self.timestamps = !self.timestamps,
            KeyCode::Char('g') | KeyCode::Home => {
                self.selected = 0;
                self.pause();
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.selected = len.saturating_sub(1);
                self.following = true;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected = self.selected.saturating_sub(1);
                self.pause();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.selected = self.selected.saturating_add(1).min(len.saturating_sub(1));
                self.pause();
            }
            KeyCode::PageUp => {
                self.selected = self
                    .selected
                    .saturating_sub(self.height.saturating_sub(1).max(1));
                self.pause();
            }
            KeyCode::PageDown => {
                self.selected = self
                    .selected
                    .saturating_add(self.height.saturating_sub(1).max(1))
                    .min(len.saturating_sub(1));
                self.pause();
            }
            KeyCode::Char('n') => self.next_match(false),
            KeyCode::Char('N') => self.next_match(true),
            _ => {}
        }
    }
    pub fn refresh(&mut self) {
        self.status = self.cache.update(&self.query).err();
        self.occurrence = 0;
        self.match_focus = false;
        let len = self.cache.segment().rows().len();
        self.selected = if self.following {
            len.saturating_sub(1)
        } else {
            self.selected.min(len.saturating_sub(1))
        };
    }
    fn next_match(&mut self, reverse: bool) {
        self.pause();
        let rows = self.cache.segment().rows();
        let len = rows.len();
        if len == 0 || self.cache.total() == 0 {
            return;
        }
        self.match_focus = true;
        let count = self.cache.count(rows[self.selected].stamp);
        if !reverse && self.occurrence.saturating_add(1) < count {
            self.occurrence += 1;
            return;
        }
        if reverse && count > 0 && self.occurrence > 0 {
            self.occurrence -= 1;
            return;
        }
        for distance in 1..=len {
            let index = if reverse {
                (self.selected + len - distance) % len
            } else {
                (self.selected + distance) % len
            };
            if self.cache.count(rows[index].stamp) > 0 {
                self.selected = index;
                self.occurrence = if reverse {
                    self.cache.count(rows[index].stamp) - 1
                } else {
                    0
                };
                break;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_editor_owns_keys_and_leaving_focus_pauses() {
        let mut f = Focus::default();
        f.enter();
        assert!(f.active && f.following);
        f.key(KeyCode::Char('/'));
        assert!(!f.following);
        for c in "nqTf".chars() {
            f.key(KeyCode::Char(c));
        }
        assert_eq!(f.edit.as_ref().unwrap().text(), "nqTf");
        assert!(f.timestamps);
        f.key(KeyCode::Enter);
        assert_eq!(f.query, "nqTf");
        f.key(KeyCode::Char('f'));
        assert!(f.following);
        f.key(KeyCode::Esc);
        assert!(!f.active && !f.following);
    }
    #[test]
    fn next_previous_visit_each_nonoverlapping_match_then_wrap() {
        let mut f = Focus::default();
        let row = |id: &str, text: &str| {
            serde_json::from_value(serde_json::json!({"rowId":id,"serviceId":"demo","stream":"stdout","runId":"run1","time":"2026-12-27T00:00:00.000Z","text":text,"truncated":false})).unwrap()
        };
        f.cache
            .admit(
                crate::log_viewer::model::Scope {
                    epoch: 1,
                    service: "demo".into(),
                    stream: "combined".into(),
                    search: String::new(),
                },
                vec![row("a", "WARNWARN"), row("b", "ok"), row("c", "WARN")],
            )
            .unwrap();
        f.query = "warn".into();
        f.refresh();
        f.selected = 0;
        f.key(KeyCode::Char('n'));
        assert_eq!((f.selected, f.occurrence), (0, 1));
        f.key(KeyCode::Char('n'));
        assert_eq!((f.selected, f.occurrence), (2, 0));
        f.key(KeyCode::Char('n'));
        assert_eq!((f.selected, f.occurrence), (0, 0));
        f.key(KeyCode::Char('N'));
        assert_eq!((f.selected, f.occurrence), (2, 0));
        f.key(KeyCode::Char('N'));
        assert_eq!((f.selected, f.occurrence), (0, 1));
    }
}
