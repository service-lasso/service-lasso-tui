//! Core preferences are separate from the Stack's session-only pins.
use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyModifiers,
};
use lasso_core::forms::{MetaEdit, Position, ServiceMeta};
use ratatui::{prelude::*, widgets::Paragraph};
pub enum Edit {
    None,
    Close,
    Preview(Box<MetaEdit>),
}
pub struct MetaEditor {
    source: ServiceMeta,
    writable: bool,
    favorite: Option<bool>,
    position: Option<Option<Position>>,
    editing: bool,
    text: String,
    error: Option<&'static str>,
}
impl MetaEditor {
    pub fn new(source: ServiceMeta, writable: bool) -> Self {
        Self {
            writable: writable && source.availability().available,
            source,
            favorite: None,
            position: None,
            editing: false,
            text: String::new(),
            error: None,
        }
    }
    pub fn input(&mut self, key: Option<KeyCode>, event: Event) -> Edit {
        if self.editing {
            match (key, event) {
                (Some(Esc), _) => {
                    self.editing = false;
                    self.text.clear()
                }
                (Some(Enter), _) => {
                    let parsed = if self.text.trim() == "null" || self.text == "automatic" {
                        Some(None)
                    } else {
                        self.text.split_once(',').and_then(|(x, y)| {
                            Some(Some(
                                Position::new(x.trim().parse().ok()?, y.trim().parse().ok()?)
                                    .ok()?,
                            ))
                        })
                    };
                    if let Some(v) = parsed {
                        self.position = Some(v);
                        self.editing = false;
                        self.text.clear();
                        self.error = None
                    } else {
                        self.error =
                            Some("Layout needs x,y within -100000..100000, automatic or null")
                    }
                }
                (_, Event::Key(k))
                    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == Char('u') =>
                {
                    self.text.clear()
                }
                (Some(Backspace), _) => {
                    self.text.pop();
                }
                (_, Event::Paste(v))
                    if v.len() + self.text.len() <= 256 && !v.chars().any(char::is_control) =>
                {
                    self.text.push_str(&v)
                }
                (Some(Char(c)), _) if !c.is_control() && self.text.len() + c.len_utf8() <= 256 => {
                    self.text.push(c)
                }
                _ => {}
            }
            return Edit::None;
        }
        match key {
            Some(Esc) => return Edit::Close,
            Some(Char('x')) => {
                self.favorite = None;
                self.position = None;
                self.error = None
            }
            Some(Char('f' | 'l' | 'c' | 'p')) if !self.writable => {
                self.error = Some("Core preference write unavailable · read only")
            }
            Some(Char('f')) => {
                self.favorite = Some(!self.favorite.or(self.source.favorite()).unwrap_or(false))
            }
            Some(Char('l')) => {
                self.editing = true;
                self.text = self
                    .position
                    .unwrap_or(self.source.position())
                    .map(|p| {
                        let (x, y) = p.coordinates();
                        format!("{x},{y}")
                    })
                    .unwrap_or_else(|| "null".into())
            }
            Some(Char('c')) => self.position = Some(None),
            Some(Char('p')) => match self.source.edit(self.favorite, self.position) {
                Ok(v) => return Edit::Preview(Box::new(v)),
                Err(_) => self.error = Some("Stage a favorite or layout change before review"),
            },
            _ => {}
        }
        Edit::None
    }
    pub fn draw(&self, f: &mut Frame, area: Rect, external: Option<&str>) {
        let layout = |p: Option<Position>| {
            p.map(|p| {
                let (x, y) = p.coordinates();
                format!("{x},{y}")
            })
            .unwrap_or_else(|| "none".into())
        };
        let mut rows = vec![
            Line::raw(format!(
                " Core Graph preferences · {}",
                safe(self.source.service_id())
            ))
            .fg(CYAN),
            Line::raw(" Session pins stay independent").fg(DIM),
            Line::raw(format!(
                " Current Core favorite {}",
                self.source
                    .favorite()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "unknown".into())
            ))
            .fg(INK),
            Line::raw(format!(
                " Current Core layout {}",
                if self.source.availability().available {
                    layout(self.source.position())
                } else {
                    "unknown".into()
                }
            ))
            .fg(INK),
        ];
        if let Some(v) = self.favorite {
            rows.push(Line::raw(format!(" Staged Core favorite {v}")).fg(AMBER));
        }
        if let Some(v) = self.position {
            rows.push(Line::raw(format!(" Staged Core layout {}", layout(v))).fg(AMBER));
        }
        if self.editing {
            rows.push(
                Line::raw(format!(
                    " Layout x,y or automatic/null › {}▏",
                    safe(&self.text)
                ))
                .fg(AMBER),
            );
        }
        rows.push(
            Line::raw(if self.writable {
                " f Toggle favorite  l Layout  c Clear layout  x Discard  p Review"
            } else {
                " Core preference writes unavailable · read only"
            })
            .fg(DIM),
        );
        rows.push(Line::raw(" Esc Back · Core preferences never change local pins").fg(DIM));
        if let Some(e) = self.error.or(external) {
            rows.push(Line::raw(format!(" {}", safe(e))).fg(AMBER));
        }
        f.render_widget(Paragraph::new(rows), area);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn source() -> ServiceMeta {
        source_at(serde_json::Value::Null)
    }
    fn source_at(position: serde_json::Value) -> ServiceMeta {
        ServiceMeta::decode(json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":{"serviceId":"demo","sourceRevision":"revision","favorite":false,"position":position,"availability":{"supported":true,"available":true,"reasonCode":null}}}).to_string().as_bytes(),"demo").unwrap()
    }

    fn key(e: &mut MetaEditor, k: KeyCode) -> Edit {
        e.input(
            Some(k),
            Event::Key(crossterm::event::KeyEvent::new(k, KeyModifiers::NONE)),
        )
    }
    #[test]
    fn denied_preferences_never_stage_or_preview() {
        let mut e = MetaEditor::new(source(), false);
        for k in ['f', 'l', 'c', 'p'] {
            assert!(matches!(key(&mut e, Char(k)), Edit::None));
        }
        assert!(!e.editing && e.favorite.is_none() && e.position.is_none());
    }
    #[test]
    fn layout_bounds_and_explicit_clear_preserve_original_source() {
        let mut e = MetaEditor::new(source(), true);
        key(&mut e, Char('l'));
        e.text = "100001,0".into();
        key(&mut e, Enter);
        assert!(e.editing && e.position.is_none());
        e.text = "4,-7".into();
        key(&mut e, Enter);
        assert_eq!(e.position.flatten().unwrap().coordinates(), (4, -7));
        key(&mut e, Char('f'));
        assert_eq!(e.favorite, Some(true));
        key(&mut e, Char('c'));
        assert_eq!(e.position, Some(None));
        assert_eq!(e.source.favorite(), Some(false));
        key(&mut e, Char('x'));
        assert!(e.favorite.is_none() && e.position.is_none());
    }
    #[test]
    fn go_automatic_layout_reset_stages_only_explicit_null() {
        let mut e = MetaEditor::new(source_at(json!({"x":2,"y":3})), true);
        key(&mut e, Char('l'));
        e.text = "automatic".into();
        key(&mut e, Enter);
        assert!(!e.editing);
        assert_eq!(e.position, Some(None));
        assert_eq!(e.source.position().unwrap().coordinates(), (2, 3));
        // A bare decoded projection is not a connection-bound edit grant.
        assert!(matches!(key(&mut e, Char('p')), Edit::None));
    }
}
