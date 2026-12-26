//! Source-owned selections; private payloads and issued handles are never diagnostics.
use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyModifiers,
};
use lasso_core::forms::{
    ActionForm, ActionSelection, RemovalForm, RemovalSelection, SetupForm, SetupSelection,
};
use ratatui::{prelude::*, widgets::Paragraph};
pub enum Form {
    Actions(ActionForm),
    Setup(SetupForm),
    Removal(RemovalForm),
}
pub enum Edit {
    None,
    Close,
    Action(ActionSelection),
    Setup(SetupSelection),
    Removal(RemovalSelection),
}
pub struct ServiceForm {
    form: Form,
    index: usize,
    editing: bool,
    text: String,
    payload: Option<String>,
    reference: Option<usize>,
    force: bool,
    manual: bool,
    error: Option<&'static str>,
}
impl ServiceForm {
    pub fn new(form: Form) -> Self {
        Self {
            form,
            index: 0,
            editing: false,
            text: String::new(),
            payload: None,
            reference: None,
            force: false,
            manual: false,
            error: None,
        }
    }
    fn count(&self) -> usize {
        match &self.form {
            Form::Actions(f) => f.actions().len(),
            Form::Setup(f) => f.steps().len(),
            Form::Removal(f) => f.categories().len(),
        }
    }
    fn clear(&mut self) {
        self.editing = false;
        self.text.clear();
        self.payload = None;
        self.reference = None;
        self.error = None
    }
    pub fn input(&mut self, key: Option<KeyCode>, event: Event) -> Edit {
        if self.editing {
            match (key, event) {
                (Some(Esc), _) => {
                    self.editing = false;
                    self.text.clear()
                }
                (Some(Enter), _) => {
                    if let Form::Actions(f) = &self.form {
                        let a = &f.actions()[self.index];
                        let reference = self
                            .reference
                            .and_then(|i| a.references().get(i))
                            .and_then(|r| r.private_handle());
                        if f.select(a.id(), Some(self.text.as_bytes()), reference)
                            .is_ok()
                        {
                            self.payload = Some(std::mem::take(&mut self.text));
                            self.editing = false;
                            self.error = None
                        } else {
                            self.error =
                                Some("Payload does not satisfy the selected source contract")
                        }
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
                    if self.text.len() + v.len() <= 65536
                        && !v
                            .chars()
                            .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n')) =>
                {
                    self.text.push_str(&v)
                }
                (Some(Char(c)), _)
                    if !c.is_control() && self.text.len() + c.len_utf8() <= 65536 =>
                {
                    self.text.push(c)
                }
                _ => {}
            }
            return Edit::None;
        }
        match key {
            Some(Esc) => return Edit::Close,
            Some(Up) => {
                self.index = self.index.saturating_sub(1);
                self.clear()
            }
            Some(Down) => {
                self.index = (self.index + 1).min(self.count().saturating_sub(1));
                self.clear()
            }
            Some(Char('x')) => self.clear(),
            Some(Char('f')) if matches!(self.form, Form::Setup(_)) => self.force = !self.force,
            Some(Char('m')) if matches!(self.form, Form::Setup(_)) => self.manual = !self.manual,
            Some(Enter) => {
                if let Form::Actions(f) = &self.form
                    && let Some(a) = f.actions().get(self.index)
                {
                    if a.allows_inline() {
                        self.editing = true;
                        self.text = self.payload.clone().unwrap_or_default();
                        self.error = None
                    } else {
                        self.error = Some("Selected action has no admitted inline payload schema")
                    }
                }
            }
            Some(Char('r')) => {
                if let Form::Actions(f) = &self.form
                    && let Some(a) = f.actions().get(self.index)
                {
                    let start = self.reference.map_or(0, |i| i + 1);
                    self.reference = (start..a.references().len())
                        .find(|&i| a.references()[i].availability().available);
                    self.error = None
                }
            }
            Some(Char('p')) => {
                let selected = match &self.form {
                    Form::Actions(f) => f
                        .actions()
                        .get(self.index)
                        .and_then(|a| {
                            f.select(
                                a.id(),
                                self.payload.as_deref().map(str::as_bytes),
                                self.reference
                                    .and_then(|i| a.references().get(i))
                                    .and_then(|r| r.private_handle()),
                            )
                            .ok()
                        })
                        .map(Edit::Action),
                    Form::Setup(f) => f
                        .steps()
                        .get(self.index)
                        .and_then(|s| f.select(s.id(), self.manual, self.force).ok())
                        .map(Edit::Setup),
                    Form::Removal(f) => f.select().ok().map(Edit::Removal),
                };
                if let Some(v) = selected {
                    return v;
                }
                self.error = Some("Core does not admit this source selection or payload")
            }
            _ => {}
        }
        Edit::None
    }
    pub fn draw(&self, f: &mut Frame, area: Rect, external: Option<&str>) {
        let mut rows = vec![];
        let title = match &self.form {
            Form::Actions(_) => "Declared actions",
            Form::Setup(_) => "Setup steps",
            Form::Removal(_) => "Remove service · retain data",
        };
        rows.push(Line::raw(format!(" {title}")).fg(CYAN));
        let available = match &self.form {
            Form::Actions(v) => v.availability(),
            Form::Setup(v) => v.availability(),
            Form::Removal(v) => v.availability(),
        };
        if !available.available {
            rows.push(Line::raw(" Core does not admit this form").fg(AMBER));
        }
        let height = usize::from(area.height.saturating_sub(8));
        let start = self.index.saturating_sub(height.saturating_sub(1));
        for i in start..self.count().min(start + height) {
            let line = match &self.form {
                Form::Actions(v) => {
                    let a = &v.actions()[i];
                    format!(
                        "{} · {} · {}",
                        a.id(),
                        a.required_profile(),
                        if a.availability().available {
                            "available"
                        } else {
                            "unavailable"
                        }
                    )
                }
                Form::Setup(v) => {
                    let s = &v.steps()[i];
                    format!(
                        "{} · {} · {}",
                        s.id(),
                        s.rerun(),
                        s.status().unwrap_or("not run")
                    )
                }
                Form::Removal(v) => {
                    let c = &v.categories()[i];
                    format!("{} · {}", c.code(), c.disposition())
                }
            };
            rows.push(
                Line::raw(format!(
                    " {} {}",
                    if i == self.index { "›" } else { " " },
                    safe(&line)
                ))
                .fg(if i == self.index { AMBER } else { INK }),
            );
        }
        if let Form::Actions(v) = &self.form
            && let Some(a) = v.actions().get(self.index)
        {
            rows.push(Line::raw(format!(" {}", safe(a.description()))).fg(DIM));
            rows.push(
                Line::raw(format!(
                    " Payload {} · reference {}",
                    if self.payload.is_some() {
                        "staged (private)"
                    } else {
                        "none"
                    },
                    self.reference
                        .and_then(|i| a.references().get(i))
                        .map(|r| safe(r.label()))
                        .unwrap_or_else(|| "none".into())
                ))
                .fg(INK),
            );
            if self.editing {
                rows.push(Line::raw(format!(" JSON › {}▏", safe(&self.text))).fg(AMBER));
            }
            rows.push(
                Line::raw(" Enter Inline JSON  r Next reference/none  x Clear input").fg(DIM),
            );
        }
        if matches!(self.form, Form::Setup(_)) {
            rows.push(
                Line::raw(format!(
                    " f Force {} · m Include manual {}",
                    self.force, self.manual
                ))
                .fg(AMBER),
            );
        }
        rows.push(Line::raw(" p Review exact selection  ↑↓ Select  Esc Back").fg(DIM));
        if let Some(e) = self.error.or(external) {
            rows.push(Line::raw(format!(" {}", safe(e))).fg(AMBER));
        }
        f.render_widget(Paragraph::new(rows), area);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use serde_json::{Value, json};
    fn bytes(data: &Value) -> Vec<u8> {
        json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":data}).to_string().into_bytes()
    }
    fn action() -> ActionForm {
        let cases: Value = serde_json::from_str(include_str!(
            "../../lasso-core/tests/fixtures/action-forms-go.json"
        ))
        .unwrap();
        let data: Value =
            serde_json::from_str(cases["cases"][0]["form"].as_str().unwrap()).unwrap();
        ActionForm::decode(&bytes(&data), "fixture").unwrap()
    }
    fn key(e: &mut ServiceForm, k: KeyCode) -> Edit {
        e.input(
            Some(k),
            Event::Key(crossterm::event::KeyEvent::new(k, KeyModifiers::NONE)),
        )
    }
    #[test]
    fn payload_is_typed_before_source_selection_and_leaves_diagnostics() {
        let mut e = ServiceForm::new(Form::Actions(action()));
        assert!(matches!(key(&mut e, Char('p')), Edit::None));
        assert!(e.error.is_some());
        key(&mut e, Enter);
        e.text = "{\"name\":9}".into();
        key(&mut e, Enter);
        assert!(e.editing);
        e.text = "{\"name\":\"private-value\"}".into();
        key(&mut e, Enter);
        assert!(!e.editing);
        let Edit::Action(v) = key(&mut e, Char('p')) else {
            panic!("typed selection missing")
        };
        assert_eq!(
            v.private_input()["payload"],
            json!({"name":"private-value"})
        );
        let mut terminal = ratatui::Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| e.draw(f, f.area(), None)).unwrap();
        let screen = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        assert!(!screen.contains("private-value") && !screen.contains("issued-a"));
        assert!(screen.contains("staged (private)"));
    }
    #[test]
    fn references_are_explicit_and_selection_navigation_retires_payload() {
        let mut e = ServiceForm::new(Form::Actions(action()));
        assert!(e.reference.is_none());
        key(&mut e, Char('r'));
        let Edit::Action(v) = key(&mut e, Char('p')) else {
            panic!("issued reference missing")
        };
        assert_eq!(v.private_input()["payloadRef"], "issued-a");
        key(&mut e, Down);
        assert!(e.reference.is_none() && e.payload.is_none());
        assert!(matches!(key(&mut e, Char('p')), Edit::None));
    }
    #[test]
    fn setup_flags_are_explicit_and_empty_denied_form_cannot_preview() {
        let cases: Value = serde_json::from_str(include_str!(
            "../../lasso-core/tests/fixtures/service-forms-go.json"
        ))
        .unwrap();
        let data: Value =
            serde_json::from_str(cases["cases"][0]["form"].as_str().unwrap()).unwrap();
        let mut e = ServiceForm::new(Form::Setup(
            SetupForm::decode(&bytes(&data), "fixture").unwrap(),
        ));
        key(&mut e, Char('f'));
        key(&mut e, Char('m'));
        let Edit::Setup(v) = key(&mut e, Char('p')) else {
            panic!("setup missing")
        };
        assert_eq!(
            v.private_input(),
            json!({"stepId":"step","values":{},"force":true,"includeManual":true})
        );
        let mut data = data;
        data["steps"] = json!([]);
        data["availability"] =
            json!({"supported":true,"available":false,"reasonCode":"permission_denied"});
        let mut e = ServiceForm::new(Form::Setup(
            SetupForm::decode(&bytes(&data), "fixture").unwrap(),
        ));
        assert!(matches!(key(&mut e, Char('p')), Edit::None));
    }
}
