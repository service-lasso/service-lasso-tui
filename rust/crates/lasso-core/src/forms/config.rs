//! Full config form roster and immutable private edit batches. No dispatch authority.
use super::field::{ConfigField, ConfigValue, Constraints, FieldKind};
use crate::{
    Availability, Error,
    wire::{self, object, rows},
};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Target {
    target_handle: String,
    source_handles: Vec<String>,
    availability: Availability,
}
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    #[serde(deserialize_with = "Option::deserialize")]
    entry_handle: Option<String>,
    selector: String,
    #[serde(deserialize_with = "Option::deserialize")]
    value: Option<ConfigValue>,
    #[serde(deserialize_with = "rows")]
    edit_targets: Vec<Target>,
    readonly: bool,
    availability: Availability,
}
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Slot {
    #[serde(deserialize_with = "Option::deserialize")]
    slot_handle: Option<String>,
    #[serde(deserialize_with = "rows")]
    targets: Vec<Target>,
    readonly: bool,
    availability: Availability,
}
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Catalog {
    selector: String,
    #[serde(rename = "type")]
    kind: FieldKind,
    constraints: Constraints,
    catalog_revision: String,
    #[serde(deserialize_with = "rows")]
    entries: Vec<Entry>,
    #[serde(deserialize_with = "rows")]
    slots: Vec<Slot>,
    readonly: bool,
    availability: Availability,
}
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Raw {
    service_id: String,
    definition_revision: String,
    model_epoch: String,
    #[serde(deserialize_with = "rows")]
    fields: Vec<ConfigField>,
    #[serde(deserialize_with = "rows")]
    catalogs: Vec<Catalog>,
    availability: Availability,
}
/// Private form contents cannot enter diagnostic or receipt serialization.
/// ```compile_fail
/// fn diagnostic(value: lasso_core::forms::ConfigForm) { let _ = format!("{value:?}"); }
/// ```
#[derive(Clone)]
pub struct ConfigForm(Raw);
fn catalog_kind(selector: &str) -> Option<FieldKind> {
    Some(match selector {
        "config.files" | "install.files" => FieldKind::FileEntry,
        "config.templates" | "install.templates" => FieldKind::TemplateEntry,
        "files.roots" => FieldKind::RootEntry,
        _ => return None,
    })
}
fn entry_selector(collection: &str, selector: &str) -> bool {
    selector
        .strip_prefix(&format!("{collection}["))
        .and_then(|s| s.strip_suffix(']'))
        .is_some_and(wire::id)
}
fn admit_target(kind: FieldKind, targets: &[Target], value: &ConfigValue) -> bool {
    targets.iter().any(|target| {
        target.availability.available
            && value.target() == Some(target.target_handle.as_str())
            && (kind != FieldKind::TemplateEntry
                || value
                    .source()
                    .is_some_and(|s| target.source_handles.iter().any(|v| v == s)))
    })
}
#[derive(Default)]
struct Roster {
    handles: HashSet<String>,
    entries: usize,
    slots: usize,
    targets: usize,
    sources: usize,
}
impl Roster {
    fn handle(&mut self, id: &str) -> bool {
        wire::id(id) && self.handles.insert(id.to_owned())
    }
    fn targets(&mut self, kind: FieldKind, rows: &[Target]) -> bool {
        if rows.len() > 128 {
            return false;
        }
        for row in rows {
            if !self.handle(&row.target_handle)
                || row.source_handles.len() > 128
                || (kind != FieldKind::TemplateEntry && !row.source_handles.is_empty())
            {
                return false;
            }
            for source in &row.source_handles {
                if !self.handle(source) {
                    return false;
                }
                self.sources += 1;
            }
            self.targets += 1;
        }
        self.bounded()
    }
    fn bounded(&self) -> bool {
        [self.entries, self.slots, self.targets, self.sources]
            .iter()
            .all(|n| *n <= 128)
    }
}
impl Raw {
    fn valid(&self) -> bool {
        if !wire::service_id(&self.service_id)
            || !wire::id(&self.definition_revision)
            || !wire::id(&self.model_epoch)
            || self.fields.len() > 128
            || self.catalogs.len() > 128
        {
            return false;
        }
        let mut fields = HashMap::new();
        for field in &self.fields {
            if fields.insert(field.selector(), field).is_some() {
                return false;
            }
        }
        let mut catalogs = HashSet::new();
        let mut entries = HashSet::new();
        let mut roster = Roster::default();
        for catalog in &self.catalogs {
            if catalog_kind(&catalog.selector) != Some(catalog.kind)
                || !catalogs.insert(&catalog.selector)
                || !wire::id(&catalog.catalog_revision)
                || catalog.entries.len() > 128
                || catalog.slots.len() > 128
                || !catalog.constraints.admits(catalog.kind, None)
                || catalog.constraints.private_json().to_string().len() > 8192
            {
                return false;
            }
            let Some((revision, maximum)) = catalog.constraints.catalog_meta() else {
                return false;
            };
            if revision != catalog.catalog_revision
                || !(1..=128).contains(&maximum)
                || catalog.entries.len() > maximum as usize
                || (!catalog.availability.available
                    && (!catalog.entries.is_empty() || !catalog.slots.is_empty()))
            {
                return false;
            }
            for entry in &catalog.entries {
                let Some(field) = fields.get(entry.selector.as_str()) else {
                    return false;
                };
                if field.kind() != catalog.kind
                    || field.readonly() != entry.readonly
                    || field.availability() != &entry.availability
                    || !entries.insert(&entry.selector)
                    || !entry_selector(&catalog.selector, &entry.selector)
                    || !field.same_constraints(&catalog.constraints)
                    || field.value() != entry.value.as_ref()
                    || catalog.readonly && !entry.readonly
                    || entry.edit_targets.len() > 128
                    || (!entry.availability.available || entry.readonly)
                        && !entry.edit_targets.is_empty()
                    || entry.availability.available != entry.value.is_some()
                {
                    return false;
                }
                if entry
                    .entry_handle
                    .as_ref()
                    .is_some_and(|s| !roster.handle(s))
                {
                    return false;
                }
                if !roster.targets(catalog.kind, &entry.edit_targets) {
                    return false;
                }
                if let Some(value) = &entry.value {
                    if !catalog.constraints.admits(catalog.kind, Some(value)) {
                        return false;
                    }
                    if entry.availability.available && !entry.readonly {
                        if !admit_target(catalog.kind, &entry.edit_targets, value) {
                            return false;
                        }
                    } else {
                        if !value.target().is_some_and(|s| roster.handle(s)) {
                            return false;
                        }
                        if catalog.kind == FieldKind::TemplateEntry {
                            if !value.source().is_some_and(|s| roster.handle(s)) {
                                return false;
                            }
                            roster.sources += 1;
                        }
                    }
                }
                roster.entries += 1;
            }
            for slot in &catalog.slots {
                if slot.targets.len() > 128
                    || catalog.readonly && !slot.readonly
                    || !slot.availability.available && !slot.targets.is_empty()
                    || slot.availability.available
                        && !slot.readonly
                        && (slot.slot_handle.is_none() || slot.targets.is_empty())
                {
                    return false;
                }
                if slot.slot_handle.as_ref().is_some_and(|s| !roster.handle(s)) {
                    return false;
                }
                if !roster.targets(catalog.kind, &slot.targets) {
                    return false;
                }
                roster.slots += 1;
            }
            if !roster.bounded() {
                return false;
            }
        }
        for left in fields.keys() {
            for right in fields.keys() {
                if left != right
                    && (right.starts_with(&format!("{left}."))
                        || right.starts_with(&format!("{left}[")))
                {
                    return false;
                }
            }
        }
        true
    }
}
impl<'de> Deserialize<'de> for ConfigForm {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw: Raw = object(d)?;
        if !raw.valid() {
            return Err(de::Error::custom("invalid config form"));
        }
        Ok(Self(raw))
    }
}
#[derive(Clone, Deserialize)]
#[serde(tag = "op", deny_unknown_fields)]
enum Edit {
    #[serde(rename = "set")]
    Set {
        selector: String,
        value: ConfigValue,
    },
    #[serde(rename = "unset")]
    Unset { selector: String },
    #[serde(rename = "add_entry")]
    Add {
        selector: String,
        #[serde(rename = "slotHandle")]
        slot_handle: String,
        value: ConfigValue,
    },
    #[serde(rename = "remove_entry")]
    Remove {
        selector: String,
        #[serde(rename = "entryHandle")]
        entry_handle: String,
    },
}
impl Edit {
    fn private_json(&self) -> Value {
        match self {
            Self::Set { selector, value } => {
                json!({"op":"set","selector":selector,"value":value.private_value()})
            }
            Self::Unset { selector } => json!({"op":"unset","selector":selector}),
            Self::Add {
                selector,
                slot_handle,
                value,
            } => {
                json!({"op":"add_entry","selector":selector,"slotHandle":slot_handle,"value":value.private_value()})
            }
            Self::Remove {
                selector,
                entry_handle,
            } => json!({"op":"remove_entry","selector":selector,"entryHandle":entry_handle}),
        }
    }
}
/// Immutable edits retain their original form identity and never serialize publicly.
/// ```compile_fail
/// fn receipt(value: lasso_core::forms::ConfigBatch) { let _ = serde_json::to_string(&value); }
/// ```
#[derive(Clone)]
pub struct ConfigBatch {
    service: String,
    definition: String,
    epoch: String,
    edits: Vec<Edit>,
}
/// Readback describes observed public values, never inferred physical paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigReadback {
    VerifiedScalar,
    UnverifiedCatalog,
    UnverifiedSource,
    Mismatch,
}
impl ConfigBatch {
    pub fn definition_revision(&self) -> &str {
        &self.definition
    }
    pub fn model_epoch(&self) -> &str {
        &self.epoch
    }
    pub fn service_id(&self) -> &str {
        &self.service
    }
    /// Explicit review projection; catalog contents and issued handles stay private.
    pub fn review_lines(&self) -> Vec<String> {
        self.edits
            .iter()
            .map(|edit| match edit {
                Edit::Set { selector, value } if value.target().is_none() => {
                    format!("Set {selector} = {}", value.private_value())
                }
                Edit::Set { selector, .. } => format!("Set {selector} · private catalog value"),
                Edit::Unset { selector } => format!("Unset {selector}"),
                Edit::Add { selector, .. } => {
                    format!("Add entry {selector} · private catalog value")
                }
                Edit::Remove { selector, .. } => format!("Remove entry {selector}"),
            })
            .collect()
    }
    pub fn private_body(&self) -> Value {
        json!({"expectedRevision":self.definition,"operations":self.edits.iter().map(Edit::private_json).collect::<Vec<_>>()})
    }
    pub fn len(&self) -> usize {
        self.edits.len()
    }
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }
}
impl ConfigForm {
    pub fn decode(bytes: &[u8], service: &str) -> Result<Self, Error> {
        if bytes.len() > 262_144 || !super::numbers::admitted(bytes) {
            return Err(Error::InvalidResponse);
        }
        let (form, _) = wire::envelope::<Self>(bytes)?;
        if form.0.service_id != service {
            return Err(Error::InvalidResponse);
        }
        Ok(form)
    }
    pub fn service_id(&self) -> &str {
        &self.0.service_id
    }
    pub fn definition_revision(&self) -> &str {
        &self.0.definition_revision
    }
    pub fn model_epoch(&self) -> &str {
        &self.0.model_epoch
    }
    pub fn availability(&self) -> &Availability {
        &self.0.availability
    }
    pub fn fields(&self) -> &[ConfigField] {
        &self.0.fields
    }
    pub fn parse_batch(&self, bytes: &[u8]) -> Result<ConfigBatch, Error> {
        if bytes.len() > 65_536 || !super::numbers::admitted(bytes) {
            return Err(Error::Configuration);
        }
        let edits = serde_json::from_slice(bytes).map_err(|_| Error::Configuration)?;
        let batch = ConfigBatch {
            service: self.0.service_id.clone(),
            definition: self.0.definition_revision.clone(),
            epoch: self.0.model_epoch.clone(),
            edits,
        };
        if !self.revalidate(&batch) || batch.private_body().to_string().len() > 65_536 {
            return Err(Error::Configuration);
        }
        Ok(batch)
    }
    /// Handles/selectors are revision-bound. Catalog effects need authoritative
    /// result evidence; fresh content alone cannot identify the intended old target.
    pub fn readback(&self, batch: &ConfigBatch) -> ConfigReadback {
        if !self.0.availability.available || self.0.service_id != batch.service {
            return ConfigReadback::UnverifiedSource;
        }
        let mut catalog = false;
        for edit in &batch.edits {
            let (selector, wanted) = match edit {
                Edit::Set { selector, value } if value.target().is_none() => {
                    (selector, Some(value))
                }
                Edit::Unset { selector } => (selector, None),
                _ => {
                    catalog = true;
                    continue;
                }
            };
            let Some(field) = self.0.fields.iter().find(|f| f.selector() == selector) else {
                return ConfigReadback::UnverifiedSource;
            };
            if !field.availability().available {
                return ConfigReadback::UnverifiedSource;
            }
            let matches = match (field.value(), wanted) {
                (None, None) => true,
                (Some(observed), Some(wanted)) => {
                    super::private_json::same(&observed.private_value(), &wanted.private_value())
                }
                _ => false,
            };
            if !matches {
                return ConfigReadback::Mismatch;
            }
        }
        if catalog {
            ConfigReadback::UnverifiedCatalog
        } else {
            ConfigReadback::VerifiedScalar
        }
    }
    pub fn revalidate(&self, batch: &ConfigBatch) -> bool {
        if !self.0.availability.available
            || batch.service != self.0.service_id
            || batch.definition != self.0.definition_revision
            || batch.epoch != self.0.model_epoch
            || batch.edits.is_empty()
            || batch.edits.len() > 128
        {
            return false;
        }
        let fields: HashMap<_, _> = self.0.fields.iter().map(|f| (f.selector(), f)).collect();
        let catalogs: HashMap<_, _> = self
            .0
            .catalogs
            .iter()
            .map(|c| (c.selector.as_str(), c))
            .collect();
        let mut seen_fields = HashSet::new();
        let mut seen_handles = HashSet::new();
        let mut delta: HashMap<&str, i32> = HashMap::new();
        for edit in &batch.edits {
            match edit {
                Edit::Set { selector, value } => {
                    let Some(field) = fields.get(selector.as_str()) else {
                        return false;
                    };
                    if !seen_fields.insert(selector.as_str()) {
                        return false;
                    }
                    if field.accepts_scalar(Some(value)) {
                        continue;
                    }
                    if !field.accepts_entry(value) {
                        return false;
                    }
                    let admitted = self.0.catalogs.iter().any(|c| {
                        !c.readonly
                            && c.availability.available
                            && c.entries.iter().any(|e| {
                                e.selector == *selector
                                    && !e.readonly
                                    && e.availability.available
                                    && admit_target(c.kind, &e.edit_targets, value)
                            })
                    });
                    if !admitted {
                        return false;
                    }
                }
                Edit::Unset { selector } => {
                    let Some(field) = fields.get(selector.as_str()) else {
                        return false;
                    };
                    if !seen_fields.insert(selector.as_str()) || !field.accepts_scalar(None) {
                        return false;
                    }
                }
                Edit::Add {
                    selector,
                    slot_handle,
                    value,
                } => {
                    let Some(c) = catalogs.get(selector.as_str()) else {
                        return false;
                    };
                    if c.readonly
                        || !c.availability.available
                        || !seen_handles.insert(slot_handle.as_str())
                        || !c.constraints.admits(c.kind, Some(value))
                    {
                        return false;
                    }
                    if !c.slots.iter().any(|s| {
                        s.slot_handle.as_deref() == Some(slot_handle)
                            && !s.readonly
                            && s.availability.available
                            && admit_target(c.kind, &s.targets, value)
                    }) {
                        return false;
                    }
                    let change = delta.entry(selector).or_default();
                    let Some((_, max)) = c.constraints.catalog_meta() else {
                        return false;
                    };
                    if c.entries.len() as i32 + *change >= max as i32 {
                        return false;
                    }
                    *change += 1;
                }
                Edit::Remove {
                    selector,
                    entry_handle,
                } => {
                    let Some(c) = catalogs.get(selector.as_str()) else {
                        return false;
                    };
                    if c.readonly
                        || !c.availability.available
                        || !seen_handles.insert(entry_handle.as_str())
                    {
                        return false;
                    }
                    let Some(entry) = c.entries.iter().find(|e| {
                        e.entry_handle.as_deref() == Some(entry_handle)
                            && !e.readonly
                            && e.availability.available
                    }) else {
                        return false;
                    };
                    let Some(field) = fields.get(entry.selector.as_str()) else {
                        return false;
                    };
                    if field.readonly()
                        || !field.availability().available
                        || !seen_fields.insert(entry.selector.as_str())
                    {
                        return false;
                    }
                    let change = delta.entry(selector).or_default();
                    if c.entries.len() as i32 + *change <= 0 {
                        return false;
                    }
                    *change -= 1;
                }
            }
        }
        delta.into_iter().all(|(selector, change)| {
            catalogs[selector]
                .constraints
                .catalog_meta()
                .is_some_and(|(_, max)| {
                    let count = catalogs[selector].entries.len() as i32 + change;
                    (0..=max as i32).contains(&count)
                })
        })
    }
}
