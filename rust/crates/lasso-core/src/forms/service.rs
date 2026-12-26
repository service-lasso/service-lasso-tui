//! Selected setup and retain-data removal bindings. These are sources, not plans.
use crate::{
    Availability, Error,
    wire::{self, object, rows},
};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Value, json};
use std::collections::HashSet;
fn revision(rev: &Option<String>, availability: &Availability) -> bool {
    availability.available == rev.is_some() && rev.as_deref().is_none_or(wire::id)
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetupStep {
    step_id: String,
    description: String,
    rerun: String,
    definition_revision: String,
    input_fields: [(); 0],
    #[serde(deserialize_with = "Option::deserialize")]
    status: Option<String>,
    availability: Availability,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
}
impl SetupStep {
    fn valid(&self) -> bool {
        wire::id(&self.step_id)
            && wire::text(&self.description, 1024)
            && matches!(
                self.rerun.as_str(),
                "manual" | "ifMissing" | "always" | "ifChanged"
            )
            && wire::id(&self.definition_revision)
            && self.input_fields.is_empty()
            && self
                .status
                .as_deref()
                .is_none_or(|s| matches!(s, "succeeded" | "failed" | "timeout" | "skipped"))
            && revision(&self.expected_revision, &self.availability)
    }
    pub fn id(&self) -> &str {
        &self.step_id
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn rerun(&self) -> &str {
        &self.rerun
    }
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }
    pub fn availability(&self) -> &Availability {
        &self.availability
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetupRaw {
    service_id: String,
    definition_revision: String,
    #[serde(deserialize_with = "rows")]
    steps: Vec<SetupStep>,
    availability: Availability,
}
#[derive(Clone)]
pub struct SetupForm(SetupRaw);
impl<'de> Deserialize<'de> for SetupForm {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw: SetupRaw = object(d)?;
        let mut seen = HashSet::new();
        if !wire::service_id(&raw.service_id)
            || !wire::id(&raw.definition_revision)
            || raw.steps.len() > 128
            || !raw.availability.available && !raw.steps.is_empty()
            || raw.steps.iter().any(|s| !s.valid() || !seen.insert(s.id()))
        {
            return Err(de::Error::custom("invalid setup form"));
        }
        Ok(Self(raw))
    }
}
/// The selected setup contract has no public input schema or credential values.
#[derive(Clone)]
pub struct SetupSelection {
    service: String,
    definition: String,
    step: String,
    expected: String,
    include_manual: bool,
    force: bool,
    source: SetupStep,
}
impl SetupSelection {
    pub fn service_id(&self) -> &str {
        &self.service
    }
    pub fn expected_revision(&self) -> &str {
        &self.expected
    }
    pub fn definition_revision(&self) -> &str {
        &self.definition
    }
    pub fn private_input(&self) -> Value {
        json!({"stepId":self.step,"values":{},"includeManual":self.include_manual,"force":self.force})
    }
}
impl SetupForm {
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
    pub fn steps(&self) -> &[SetupStep] {
        &self.0.steps
    }
    pub fn availability(&self) -> &Availability {
        &self.0.availability
    }
    pub fn select(
        &self,
        step: &str,
        include_manual: bool,
        force: bool,
    ) -> Result<SetupSelection, Error> {
        if !self.0.availability.available {
            return Err(Error::Configuration);
        }
        let row = self
            .0
            .steps
            .iter()
            .find(|s| s.id() == step && s.availability.available)
            .ok_or(Error::Configuration)?;
        Ok(SetupSelection {
            service: self.0.service_id.clone(),
            definition: self.0.definition_revision.clone(),
            step: row.step_id.clone(),
            expected: row.expected_revision.clone().ok_or(Error::Configuration)?,
            include_manual,
            force,
            source: row.clone(),
        })
    }
    pub fn revalidate(&self, input: &SetupSelection) -> bool {
        self.0.availability.available
            && self.0.service_id == input.service
            && self.0.definition_revision == input.definition
            && self.0.steps.iter().any(|s| {
                s.id() == input.step
                    && s.definition_revision == input.source.definition_revision
                    && s.rerun == input.source.rerun
                    && s.availability.available
                    && s.expected_revision.as_deref() == Some(&input.expected)
            })
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemovalCategory {
    code: String,
    disposition: String,
}
impl RemovalCategory {
    pub fn code(&self) -> &str {
        &self.code
    }
    pub fn disposition(&self) -> &str {
        &self.disposition
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RemovalRaw {
    service_id: String,
    definition_revision: String,
    generation: String,
    #[serde(deserialize_with = "rows")]
    categories: Vec<RemovalCategory>,
    availability: Availability,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
}
#[derive(Clone)]
pub struct RemovalForm(RemovalRaw);
impl<'de> Deserialize<'de> for RemovalForm {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw: RemovalRaw = object(d)?;
        let mut seen = HashSet::new();
        if !wire::service_id(&raw.service_id)
            || !wire::id(&raw.definition_revision)
            || !wire::id(&raw.generation)
            || !revision(&raw.expected_revision, &raw.availability)
            || raw.categories.len() != 6
            || raw.categories.iter().any(|c| {
                !matches!(
                    c.code.as_str(),
                    "runtime_artifacts"
                        | "config"
                        | "userdata"
                        | "backups"
                        | "logs"
                        | "private_recovery"
                ) || !seen.insert(&c.code)
                    || !matches!(
                        c.disposition.as_str(),
                        "retain" | "eligible_remove" | "unknown"
                    )
                    || c.code != "runtime_artifacts" && c.disposition == "eligible_remove"
            })
        {
            return Err(de::Error::custom("invalid removal form"));
        }
        Ok(Self(raw))
    }
}
#[derive(Clone)]
pub struct RemovalSelection {
    service: String,
    definition: String,
    generation: String,
    expected: String,
}
impl RemovalSelection {
    pub fn service_id(&self) -> &str {
        &self.service
    }
    pub fn definition_revision(&self) -> &str {
        &self.definition
    }
    pub fn generation(&self) -> &str {
        &self.generation
    }
    pub fn expected_revision(&self) -> &str {
        &self.expected
    }
    pub fn private_input(&self) -> Value {
        json!({"retainData":true})
    }
}
impl RemovalForm {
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
    pub fn categories(&self) -> &[RemovalCategory] {
        &self.0.categories
    }
    pub fn availability(&self) -> &Availability {
        &self.0.availability
    }
    pub fn select(&self) -> Result<RemovalSelection, Error> {
        if !self.0.availability.available {
            return Err(Error::Configuration);
        }
        Ok(RemovalSelection {
            service: self.0.service_id.clone(),
            definition: self.0.definition_revision.clone(),
            generation: self.0.generation.clone(),
            expected: self
                .0
                .expected_revision
                .clone()
                .ok_or(Error::Configuration)?,
        })
    }
    pub fn revalidate(&self, input: &RemovalSelection) -> bool {
        self.0.availability.available
            && self.0.service_id == input.service
            && self.0.definition_revision == input.definition
            && self.0.generation == input.generation
            && self.0.expected_revision.as_deref() == Some(&input.expected)
    }
}
