//! Public scalar editor. Typed source admission owns selectors and staged values.
use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyModifiers,
};
use lasso_core::forms::{ConfigBatch, ConfigForm};
use ratatui::{prelude::*, widgets::Paragraph};
use serde_json::{Value, json};
pub enum Edit {
    None,
    Close,
    Preview(ConfigBatch),
    External(Box<crate::external_editor::Request>),
}
pub struct ConfigEditor {
    form: ConfigForm,
    selected: usize,
    filter: String,
    filtering: bool,
    editing: bool,
    text: String,
    staged: Vec<Value>,
    error: Option<&'static str>,
}
impl ConfigEditor {
    pub fn new(form: ConfigForm) -> Self {
        Self {
            form,
            selected: 0,
            filter: String::new(),
            filtering: false,
            editing: false,
            text: String::new(),
            staged: vec![],
            error: None,
        }
    }
    fn indices(&self) -> Vec<usize> {
        self.form
            .fields()
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                f.selector()
                    .to_ascii_lowercase()
                    .contains(&self.filter.to_ascii_lowercase())
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn field_index(&self) -> Option<usize> {
        self.indices().get(self.selected).copied()
    }
    fn stage(&mut self, unset: bool) {
        let Some(index) = self.field_index() else {
            self.error = Some("Choose an editable scalar field");
            return;
        };
        let field = &self.form.fields()[index];
        if !self.form.availability().available
            || !field.editable_scalar()
            || unset && !field.accepts_scalar(None)
        {
            self.error = Some("Core does not admit this scalar edit");
            return;
        }
        let operation = if unset {
            json!({"op":"unset","selector":field.selector()})
        } else {
            let Ok(value) = field.parse_scalar(self.text.as_bytes()) else {
                self.error = Some("Value does not satisfy this field's source contract");
                return;
            };
            json!({"op":"set","selector":field.selector(),"value":value.private_value()})
        };
        if let Some(old) = self
            .staged
            .iter_mut()
            .find(|op| op["selector"] == field.selector())
        {
            *old = operation;
        } else {
            self.staged.push(operation);
        }
        self.editing = false;
        self.text.clear();
        self.error = None;
    }
    pub fn input(&mut self, key: Option<KeyCode>, event: Event) -> Edit {
        if self.filtering {
            match (key, event) {
                (Some(Enter), _) => self.filtering = false,
                (Some(Esc), _) => {
                    self.filtering = false;
                    self.filter.clear();
                }
                (Some(Backspace), _) => {
                    self.filter.pop();
                }
                (Some(Char(c)), _) if !c.is_control() && self.filter.len() < 128 => {
                    self.filter.push(c)
                }
                _ => {}
            }
            self.selected = 0;
            return Edit::None;
        }
        if self.editing {
            match (key, event) {
                (Some(Esc), _) => {
                    self.editing = false;
                    self.text.clear();
                    self.error = None;
                }
                (Some(Enter), _) => self.stage(false),
                (_, Event::Key(k))
                    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == Char('u') =>
                {
                    self.text.clear()
                }
                (Some(Backspace), _) => {
                    self.text.pop();
                }
                (_, Event::Paste(s))
                    if self.text.len() + s.len() <= 65536 && !s.chars().any(char::is_control) =>
                {
                    self.text.push_str(&s)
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
        self.error = None;
        match key {
            Some(Esc) => return Edit::Close,
            Some(Char('/')) => {
                self.filter.clear();
                self.filtering = true;
            }
            Some(Up) => self.selected = self.selected.saturating_sub(1),
            Some(Down) => {
                self.selected = (self.selected + 1).min(self.indices().len().saturating_sub(1))
            }
            Some(Enter) => {
                if let Some(index) = self.field_index() {
                    let field = &self.form.fields()[index];
                    if self.form.availability().available && field.editable_scalar() {
                        self.text = field
                            .value()
                            .map(|v| v.private_value().to_string())
                            .unwrap_or_default();
                        self.editing = true;
                    } else {
                        self.error = Some("Core does not admit this scalar edit");
                    }
                }
            }
            Some(Char('E')) => {
                match crate::external_editor::Request::new(self.form.clone(), &self.staged) {
                    Ok(request) => return Edit::External(Box::new(request)),
                    Err(error) => self.error = Some(error),
                }
            }
            Some(Char('u')) => self.stage(true),
            Some(Char('p')) => {
                match self
                    .form
                    .parse_batch(Value::Array(self.staged.clone()).to_string().as_bytes())
                {
                    Ok(batch) => return Edit::Preview(batch),
                    Err(_) => self.error = Some("Stage valid changes before requesting a review"),
                }
            }
            Some(Char('d')) => {
                if let Some(index) = self.field_index() {
                    let selector = self.form.fields()[index].selector();
                    self.staged.retain(|op| op["selector"] != selector);
                }
            }
            _ => {}
        }
        Edit::None
    }
    pub fn external_result(&mut self, result: Result<Option<ConfigBatch>, &'static str>) {
        match result {
            Ok(batch) => {
                self.staged = batch
                    .map(|b| b.private_body()["operations"].as_array().unwrap().clone())
                    .unwrap_or_default();
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
    pub fn draw(&self, f: &mut Frame, area: Rect, outer_error: Option<&str>) {
        let heading = Rect::new(area.x, area.y, area.width, 1);
        f.render_widget(
            Paragraph::new(format!(
                " Public scalar configuration · {} · {} staged",
                self.form.service_id(),
                self.staged.len()
            ))
            .fg(CYAN),
            heading,
        );
        let list_height = area.height.saturating_sub(8).max(1);
        let indices = self.indices();
        let start = self.selected / list_height as usize * list_height as usize;
        let lines = indices
            .iter()
            .skip(start)
            .take(list_height as usize)
            .enumerate()
            .map(|(visible, index)| {
                let field = &self.form.fields()[*index];
                let selected = start + visible == self.selected;
                let changed = self
                    .staged
                    .iter()
                    .any(|op| op["selector"] == field.selector());
                Line::raw(format!(
                    " {}{} {} · {}",
                    if selected { "›" } else { " " },
                    if changed { "*" } else { " " },
                    field.selector(),
                    if field.editable_scalar() {
                        "editable"
                    } else {
                        "readonly"
                    }
                ))
                .style(
                    Style::new()
                        .fg(if selected { AMBER } else { INK })
                        .bg(if selected { FOCUS } else { BG }),
                )
            })
            .collect::<Vec<_>>();
        f.render_widget(
            Paragraph::new(lines),
            Rect::new(area.x, area.y + 1, area.width, list_height),
        );
        let y = area.y + 1 + list_height;
        let selected = self.field_index().map(|index| &self.form.fields()[index]);
        let value = if self.filtering {
            format!(" Filter › {}▏", safe(&self.filter))
        } else if self.editing {
            format!(" JSON › {}▏", safe(&self.text))
        } else {
            format!(
                " Current · {}",
                selected
                    .filter(|_| self.form.availability().available)
                    .and_then(|field| field.value())
                    .map(|v| {
                        if matches!(
                            v,
                            lasso_core::forms::ConfigValue::File(_)
                                | lasso_core::forms::ConfigValue::Template(_)
                                | lasso_core::forms::ConfigValue::Root(_)
                        ) {
                            "private catalog value".into()
                        } else {
                            v.private_value().to_string()
                        }
                    })
                    .unwrap_or_else(|| "unset / unavailable".into())
            )
        };
        f.render_widget(
            Paragraph::new(value).fg(INK),
            Rect::new(area.x, y, area.width, 1),
        );
        f.render_widget(
            Paragraph::new(if self.editing {
                " Enter Stage · Ctrl+U Clear · Esc Cancel edit"
            } else if self.filtering {
                " Enter Apply filter · Esc Clear"
            } else {
                " / Find · ↑/↓ Field · Enter Edit · u Unset · d Drop · E Editor · p Review"
            })
            .fg(DIM),
            Rect::new(area.x, y + 2, area.width, 1),
        );
        let status = if !self.form.availability().available {
            " Core form unavailable · no write is admitted"
        } else {
            " Public scalar changes only · Core must admit every preview"
        };
        f.render_widget(
            Paragraph::new(status).fg(DIM),
            Rect::new(area.x, y + 3, area.width, 1),
        );
        if let Some(error) = self
            .error
            .map(str::to_owned)
            .or_else(|| outer_error.map(str::to_owned))
        {
            f.render_widget(
                Paragraph::new(safe(&error)).fg(AMBER),
                Rect::new(area.x, y + 4, area.width, 2),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEvent;
    fn form() -> ConfigForm {
        let ready = json!({"supported":true,"available":true,"reasonCode":null});
        let data = json!({"serviceId":"fixture","definitionRevision":"def","modelEpoch":"epoch","fields":[{"selector":"monitoring.enabled","type":"boolean","value":false,"constraints":{},"readonly":false,"availability":ready},{"selector":"updates.track","type":"string","value":"stable","constraints":{"maxBytes":128},"readonly":true,"availability":ready}],"catalogs":[],"availability":ready});
        ConfigForm::decode(json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":data}).to_string().as_bytes(),"fixture").unwrap()
    }
    fn key(editor: &mut ConfigEditor, key: KeyCode) -> Edit {
        editor.input(
            Some(key),
            Event::Key(KeyEvent::new(key, KeyModifiers::NONE)),
        )
    }
    fn filter(editor: &mut ConfigEditor, name: &str) {
        key(editor, Char('/'));
        for c in name.chars() {
            key(editor, Char(c));
        }
        key(editor, Enter);
    }
    #[test]
    fn keyboard_stages_typed_value_then_reviews_without_dispatch() {
        let mut editor = ConfigEditor::new(form());
        filter(&mut editor, "monitoring.enabled");
        key(&mut editor, Enter);
        editor.input(
            Some(Char('u')),
            Event::Key(KeyEvent::new(Char('u'), KeyModifiers::CONTROL)),
        );
        editor.input(None, Event::Paste("invalid".into()));
        key(&mut editor, Enter);
        assert!(editor.staged.is_empty());
        editor.input(
            Some(Char('u')),
            Event::Key(KeyEvent::new(Char('u'), KeyModifiers::CONTROL)),
        );
        editor.input(None, Event::Paste("true".into()));
        key(&mut editor, Enter);
        let Edit::Preview(batch) = key(&mut editor, Char('p')) else {
            panic!("typed source did not admit review")
        };
        assert_eq!(
            batch.private_body(),
            json!({"expectedRevision":"def","operations":[{"op":"set","selector":"monitoring.enabled","value":true}]})
        );
        assert_eq!(batch.review_lines(), ["Set monitoring.enabled = true"]);
    }
    #[test]
    fn readonly_fields_and_empty_drafts_cannot_create_a_preview() {
        let mut editor = ConfigEditor::new(form());
        filter(&mut editor, "updates.track");
        key(&mut editor, Enter);
        assert!(!editor.editing);
        key(&mut editor, Char('u'));
        assert!(editor.staged.is_empty());
        assert!(matches!(key(&mut editor, Char('p')), Edit::None));
        assert!(matches!(key(&mut editor, Esc), Edit::Close));
    }
}
