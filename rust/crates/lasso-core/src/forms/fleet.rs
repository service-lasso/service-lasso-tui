//! Read-only runtime/recovery sources. A projection is not execution authority.
use crate::{
    Availability, Client, Error,
    wire::{self, object, rows, timestamp},
};
use serde::{Deserialize, Deserializer, de};
use std::collections::HashSet;
const ACTIONS: [&str; 4] = [
    "runtime_start_all",
    "runtime_stop_all",
    "runtime_reload",
    "runtime_set_autostart",
];
const SCOPES: [&str; 7] = [
    "service-lasso:read",
    "service-lasso:logs:read",
    "service-lasso:audit:read",
    "service-lasso:lifecycle:write",
    "service-lasso:config:write",
    "service-lasso:update:write",
    "service-lasso:runtime:admin",
];
const BINDINGS: [&str; 13] = [
    "metadata_revision",
    "graph_revision",
    "definition_revision",
    "manifest_revision",
    "runtime_generation",
    "model_epoch",
    "provider_revision",
    "artifact_revision",
    "setup_revision",
    "payload_revision",
    "registry_revision",
    "allocation_revision",
    "projection_revision",
];
fn unique(values: &[String], max: usize, allowed: &[&str]) -> bool {
    let mut seen = HashSet::new();
    values.len() <= max
        && values
            .iter()
            .all(|s| allowed.contains(&s.as_str()) && seen.insert(s))
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capability {
    id: String,
    availability: Availability,
    required_profile: String,
    required_scopes: Vec<String>,
    confirmation_policy: String,
    binding_requirements: Vec<String>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Binding {
    action_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
    availability: Availability,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Startup {
    autostart: bool,
}
fn startup<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Startup>, D::Error> {
    Ok(Option::<wire::Object<Startup>>::deserialize(d)?.map(|s| s.0))
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FleetRaw {
    runtime_revision: String,
    generation: String,
    model_epoch: String,
    #[serde(deserialize_with = "rows")]
    capabilities: Vec<Capability>,
    #[serde(deserialize_with = "rows")]
    mutation_bindings: Vec<Binding>,
    availability: Availability,
    #[serde(default, deserialize_with = "startup")]
    startup: Option<Startup>,
}
#[derive(Clone)]
pub struct FleetAvailability(FleetRaw);
impl FleetAvailability {
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        super::validate_private_wire(bytes)?;
        let (raw, _) = wire::envelope::<FleetRaw>(bytes)?;
        let count = raw.capabilities.len();
        if !wire::id(&raw.runtime_revision)
            || !wire::id(&raw.generation)
            || !wire::id(&raw.model_epoch)
            || !matches!(count, 2 | 4)
            || raw.mutation_bindings.len() != count
            || count == 2 && raw.startup.is_some()
        {
            return Err(Error::InvalidResponse);
        }
        for (index, (cap, binding)) in raw
            .capabilities
            .iter()
            .zip(&raw.mutation_bindings)
            .enumerate()
        {
            let (profile, scope) = match index {
                0 | 1 => ("administrator", "service-lasso:runtime:admin"),
                2 => ("operator", "service-lasso:lifecycle:write"),
                _ => ("maintainer", "service-lasso:config:write"),
            };
            if cap.id != ACTIONS[index]
                || cap.required_profile != profile
                || cap.confirmation_policy != "required"
                || !unique(&cap.required_scopes, 7, &SCOPES)
                || !cap
                    .required_scopes
                    .iter()
                    .any(|s| s == "service-lasso:read")
                || !cap.required_scopes.iter().any(|s| s == scope)
                || !unique(&cap.binding_requirements, 12, &BINDINGS)
                || binding.action_id != cap.id
                || binding.availability.supported != cap.availability.supported
                || binding.availability.available != cap.availability.available
                || binding.availability.available != binding.expected_revision.is_some()
                || binding
                    .expected_revision
                    .as_deref()
                    .is_some_and(|s| s != raw.runtime_revision)
            {
                return Err(Error::InvalidResponse);
            }
        }
        Ok(Self(raw))
    }
    pub fn is_extended(&self) -> bool {
        self.0.capabilities.len() == 4
    }
    pub fn runtime_revision(&self) -> &str {
        &self.0.runtime_revision
    }
    pub fn generation(&self) -> &str {
        &self.0.generation
    }
    pub fn model_epoch(&self) -> &str {
        &self.0.model_epoch
    }
    pub fn availability(&self) -> &Availability {
        &self.0.availability
    }
    pub fn startup(&self) -> Option<bool> {
        self.0.startup.as_ref().map(|s| s.autostart)
    }
    pub fn capabilities(&self) -> impl Iterator<Item = (&str, &Availability)> {
        self.0
            .capabilities
            .iter()
            .map(|c| (c.id.as_str(), &c.availability))
    }
}
#[derive(Clone, Copy, Debug)]
struct Count(u32);
impl<'de> Deserialize<'de> for Count {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = serde_json::Number::deserialize(d)?
            .as_f64()
            .ok_or_else(|| de::Error::custom("invalid recovery count"))?;
        if n.fract() != 0. || !(0. ..=100.).contains(&n) {
            return Err(de::Error::custom("invalid recovery count"));
        }
        Ok(Self(n as u32))
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecoveryRow {
    kind: String,
    at: String,
    status: String,
    #[serde(deserialize_with = "Option::deserialize")]
    phase: Option<String>,
    step_count: Count,
    failed_steps: Count,
    blocked: bool,
}
impl RecoveryRow {
    fn valid(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "monitor" | "doctor" | "restart" | "hook"
        ) && timestamp(&self.at).is_ok()
            && matches!(self.status.as_str(), "observed" | "succeeded" | "failed")
            && (self.kind == "monitor") == (self.status == "observed")
            && (self.kind == "hook") == self.phase.is_some()
            && self.phase.as_deref().is_none_or(|s| {
                matches!(
                    s,
                    "preRestart"
                        | "postRestart"
                        | "preUpgrade"
                        | "postUpgrade"
                        | "rollback"
                        | "onFailure"
                        | "hook"
                )
            })
            && self.failed_steps.0 <= self.step_count.0
            && (matches!(self.kind.as_str(), "doctor" | "hook")
                || self.step_count.0 == 0 && !self.blocked)
    }
    pub fn kind(&self) -> &str {
        &self.kind
    }
    pub fn at(&self) -> &str {
        &self.at
    }
    pub fn status(&self) -> &str {
        &self.status
    }
    pub fn phase(&self) -> Option<&str> {
        self.phase.as_deref()
    }
    pub fn counts(&self) -> (u32, u32) {
        (self.step_count.0, self.failed_steps.0)
    }
    pub fn blocked(&self) -> bool {
        self.blocked
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Doctor {
    id: String,
    availability: Availability,
    required_profile: String,
    required_scopes: Vec<String>,
    confirmation_policy: String,
    binding_requirements: Vec<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryRaw {
    service_id: String,
    definition_revision: String,
    generation: String,
    model_epoch: String,
    #[serde(deserialize_with = "object")]
    doctor: Doctor,
    #[serde(deserialize_with = "object")]
    history: wire::Page<RecoveryRow>,
}
#[derive(Clone)]
pub struct Recovery(RecoveryRaw);
impl Recovery {
    pub fn decode(bytes: &[u8], service: &str) -> Result<Self, Error> {
        super::validate_private_wire(bytes)?;
        let (raw, generated) = wire::envelope::<RecoveryRaw>(bytes)?;
        let d = &raw.doctor;
        let h = &raw.history;
        if !wire::service_id(service)
            || raw.service_id != service
            || !wire::id(&raw.definition_revision)
            || !wire::id(&raw.generation)
            || !wire::id(&raw.model_epoch)
            || d.id != "service_recovery_doctor"
            || d.required_profile != "operator"
            || d.confirmation_policy != "required"
            || d.required_scopes
                != [
                    "service-lasso:read",
                    "service-lasso:logs:read",
                    "service-lasso:lifecycle:write",
                ]
            || d.binding_requirements
                != [
                    "definition_revision",
                    "runtime_generation",
                    "artifact_revision",
                ]
            || d.availability.available != d.expected_revision.is_some()
            || d.expected_revision
                .as_deref()
                .is_some_and(|s| s != raw.definition_revision)
            || !wire::id(&h.snapshot_id)
            || !wire::id(&h.source_revision)
            || h.rows.len() > 25
            || h.next_cursor.as_deref().is_some_and(|s| !wire::id(s))
            || !h.rows.iter().all(RecoveryRow::valid)
        {
            return Err(Error::InvalidResponse);
        }
        let expires = timestamp(&h.expires_at)?;
        if expires <= generated
            || expires <= chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            || h.rows.is_empty() && h.next_cursor.is_some()
        {
            return Err(Error::Incomplete);
        }
        Ok(Self(raw))
    }
    pub fn service_id(&self) -> &str {
        &self.0.service_id
    }
    pub fn definition_revision(&self) -> &str {
        &self.0.definition_revision
    }
    pub fn generation(&self) -> &str {
        &self.0.generation
    }
    pub fn model_epoch(&self) -> &str {
        &self.0.model_epoch
    }
    pub fn doctor_availability(&self) -> &Availability {
        &self.0.doctor.availability
    }
    pub fn history(&self) -> &wire::Page<RecoveryRow> {
        &self.0.history
    }
}
impl Client {
    /// One explicit projection. Negotiation/fallback cannot infer another grant.
    pub fn fleet_availability_projection(
        &self,
        extended: bool,
    ) -> Result<FleetAvailability, Error> {
        self.bounded(async {
            let path = if extended {
                "/runtime/availability?actions=extended"
            } else {
                "/runtime/availability"
            };
            FleetAvailability::decode(&self.fetch(self.get(path)).await?)
        })
    }
    pub fn recovery(&self, service: &str, cursor: Option<&str>) -> Result<Recovery, Error> {
        if !wire::service_id(service) || cursor.is_some_and(|c| !wire::id(c)) {
            return Err(Error::InvalidResponse);
        }
        let mut request = self
            .get(&format!("/services/{service}/recovery"))
            .query(&[("limit", "25")]);
        if let Some(cursor) = cursor {
            request = request.query(&[("cursor", cursor)]);
        }
        self.bounded(async {
            let recovery = Recovery::decode(&self.fetch(request).await?, service)?;
            if cursor.is_some() && cursor == recovery.history().next_cursor.as_deref() {
                return Err(Error::Incomplete);
            }
            Ok(recovery)
        })
    }
}

#[path = "fleet_execution.rs"]
mod execution;
pub use execution::{
    FleetAction, FleetChoice, FleetPlan, FleetReadback, FleetReceipt, FleetSource,
};

pub(crate) use execution::saved_runtime_observation;
