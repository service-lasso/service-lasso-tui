//! Action permission, source schema and issued reference roster stay together.
use super::{
    PayloadSchema,
    private_json::{parse, same},
};
use crate::{
    Availability, Error,
    wire::{self, object, rows},
};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Value, json};
use std::collections::HashSet;
const SCOPES: [&str; 7] = [
    "service-lasso:read",
    "service-lasso:logs:read",
    "service-lasso:audit:read",
    "service-lasso:lifecycle:write",
    "service-lasso:config:write",
    "service-lasso:update:write",
    "service-lasso:runtime:admin",
];
#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Policy {
    inline: bool,
    references: bool,
    allow_mixed: bool,
    required: bool,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PayloadReference {
    #[serde(deserialize_with = "Option::deserialize")]
    payload_ref: Option<String>,
    label: String,
    availability: Availability,
}
impl PayloadReference {
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn availability(&self) -> &Availability {
        &self.availability
    }
    /// Only an explicit selection may use this opaque token; never render it.
    pub fn private_handle(&self) -> Option<&str> {
        self.payload_ref.as_deref()
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawAction {
    action_id: String,
    description: String,
    definition_revision: String,
    #[serde(deserialize_with = "object")]
    payload_policy: Policy,
    #[serde(deserialize_with = "super::private_json::optional")]
    input_fields: Option<Value>,
    #[serde(deserialize_with = "rows")]
    payload_references: Vec<PayloadReference>,
    required_profile: String,
    required_scopes: Vec<String>,
    declared_permission: String,
    availability: Availability,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawForm {
    service_id: String,
    definition_revision: String,
    #[serde(deserialize_with = "rows")]
    actions: Vec<RawAction>,
    availability: Availability,
}
#[derive(Clone)]
pub struct DeclaredAction {
    raw: RawAction,
    schema: Option<PayloadSchema>,
}
impl<'de> Deserialize<'de> for DeclaredAction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw: RawAction = object(d)?;
        Self::admit(raw).ok_or_else(|| de::Error::custom("invalid declared action"))
    }
}
impl DeclaredAction {
    pub fn required_profile(&self) -> &str {
        &self.raw.required_profile
    }
    fn admit(raw: RawAction) -> Option<Self> {
        let p = &raw.payload_policy;
        let mut scopes = HashSet::new();
        let mut refs = HashSet::new();
        if !wire::id(&raw.action_id)
            || !wire::text(&raw.description, 1024)
            || !wire::id(&raw.definition_revision)
            || !matches!(
                raw.required_profile.as_str(),
                "observer" | "operator" | "maintainer" | "administrator"
            )
            || raw.required_scopes.len() > 7
            || raw
                .required_scopes
                .iter()
                .any(|s| !SCOPES.contains(&s.as_str()) || !scopes.insert(s))
            || !wire::text(&raw.declared_permission, 128)
            || raw.availability.available != raw.expected_revision.is_some()
            || raw
                .expected_revision
                .as_deref()
                .is_some_and(|s| !wire::id(s))
            || p.allow_mixed && (!p.inline || !p.references)
            || p.required && !p.inline && !p.references
            || raw.payload_references.len() > 128
            || !p.references && !raw.payload_references.is_empty()
        {
            return None;
        }
        for row in &raw.payload_references {
            if row.label.is_empty()
                || !wire::text(&row.label, 128)
                || row.availability.available != row.payload_ref.is_some()
                || row
                    .payload_ref
                    .as_deref()
                    .is_some_and(|s| !wire::id(s) || !refs.insert(s))
            {
                return None;
            }
        }
        let schema = match &raw.input_fields {
            Some(value) => {
                if !p.inline {
                    return None;
                }
                Some(PayloadSchema::decode(value.to_string().as_bytes()).ok()?)
            }
            None => None,
        };
        if schema.is_none()
            && raw.availability.available
            && p.required
            && !raw
                .payload_references
                .iter()
                .any(|r| p.references && r.availability.available && r.payload_ref.is_some())
        {
            return None;
        }
        Some(Self { raw, schema })
    }
    pub fn id(&self) -> &str {
        &self.raw.action_id
    }
    pub fn description(&self) -> &str {
        &self.raw.description
    }
    pub fn availability(&self) -> &Availability {
        &self.raw.availability
    }
    pub fn references(&self) -> &[PayloadReference] {
        &self.raw.payload_references
    }
    pub fn allows_inline(&self) -> bool {
        self.raw.payload_policy.inline && self.schema.is_some()
    }
    pub fn requires_payload(&self) -> bool {
        self.raw.payload_policy.required
    }
    pub fn allows_mixed(&self) -> bool {
        self.raw.payload_policy.allow_mixed
    }
    fn accepts(&self, payload: Option<&Value>, reference: Option<&str>) -> bool {
        let p = &self.raw.payload_policy;
        if !self.raw.availability.available
            || payload.is_some() && !p.inline
            || reference.is_some()
                && (!p.references
                    || !self
                        .raw
                        .payload_references
                        .iter()
                        .any(|r| r.availability.available && r.payload_ref.as_deref() == reference))
            || payload.is_some() && reference.is_some() && !p.allow_mixed
            || p.required && payload.is_none() && reference.is_none()
        {
            return false;
        }
        payload.is_none_or(|v| {
            self.schema.as_ref().is_some_and(|s| {
                s.parse_payload(v.to_string().as_bytes(), reference.is_some())
                    .is_ok()
            })
        })
    }
}
#[derive(Clone)]
pub struct ActionForm {
    service: String,
    definition: String,
    actions: Vec<DeclaredAction>,
    availability: Availability,
}
/// Immutable original action input and permission/schema policy, without diagnostics.
/// ```compile_fail
/// fn diagnostic(value: lasso_core::forms::ActionSelection) { let _ = format!("{value:?}"); }
/// ```
/// ```compile_fail
/// fn receipt(value: lasso_core::forms::ActionSelection) { let _ = serde_json::to_string(&value); }
/// ```
#[derive(Clone)]
pub struct ActionSelection {
    service: String,
    definition: String,
    expected: String,
    action: String,
    payload: Option<Value>,
    reference: Option<String>,
    source: RawAction,
}
impl ActionSelection {
    pub fn service_id(&self) -> &str {
        &self.service
    }
    pub fn definition_revision(&self) -> &str {
        &self.definition
    }
    pub fn expected_revision(&self) -> &str {
        &self.expected
    }
    pub fn private_input(&self) -> Value {
        let mut value = json!({"declaredActionId":self.action});
        if let Some(payload) = &self.payload {
            value["payload"] = payload.clone();
        }
        if let Some(reference) = &self.reference {
            value["payloadRef"] = json!(reference);
        }
        value
    }
}
impl ActionForm {
    pub fn decode(bytes: &[u8], service: &str) -> Result<Self, Error> {
        parse(bytes, 262_144).map_err(|_| Error::InvalidResponse)?;
        let (raw, _) = wire::envelope::<RawForm>(bytes)?;
        if raw.service_id != service
            || !wire::service_id(service)
            || !wire::id(&raw.definition_revision)
            || raw.actions.len() > 128
            || !raw.availability.available && !raw.actions.is_empty()
        {
            return Err(Error::InvalidResponse);
        }
        let mut ids = HashSet::new();
        let mut handles = HashSet::new();
        let mut references = 0;
        let mut actions = Vec::new();
        for row in raw.actions {
            if row.definition_revision != raw.definition_revision
                || !ids.insert(row.action_id.clone())
            {
                return Err(Error::InvalidResponse);
            }
            let action = DeclaredAction::admit(row).ok_or(Error::InvalidResponse)?;
            references += action.raw.payload_references.len();
            if references > 128 {
                return Err(Error::InvalidResponse);
            }
            for row in &action.raw.payload_references {
                if row
                    .payload_ref
                    .as_ref()
                    .is_some_and(|s| !handles.insert(s.clone()))
                {
                    return Err(Error::InvalidResponse);
                }
            }
            actions.push(action);
        }
        Ok(Self {
            service: raw.service_id,
            definition: raw.definition_revision,
            actions,
            availability: raw.availability,
        })
    }
    pub fn actions(&self) -> &[DeclaredAction] {
        &self.actions
    }
    pub fn availability(&self) -> &Availability {
        &self.availability
    }
    pub fn select(
        &self,
        action: &str,
        payload: Option<&[u8]>,
        reference: Option<&str>,
    ) -> Result<ActionSelection, Error> {
        if !self.availability.available {
            return Err(Error::Configuration);
        }
        let row = self
            .actions
            .iter()
            .find(|a| a.id() == action)
            .ok_or(Error::Configuration)?;
        let payload = payload.map(|p| parse(p, 65_536)).transpose()?;
        if !row.accepts(payload.as_ref(), reference) {
            return Err(Error::Configuration);
        }
        let selected = ActionSelection {
            service: self.service.clone(),
            definition: self.definition.clone(),
            expected: row
                .raw
                .expected_revision
                .clone()
                .ok_or(Error::Configuration)?,
            action: action.into(),
            payload,
            reference: reference.map(str::to_owned),
            source: row.raw.clone(),
        };
        if selected.private_input().to_string().len() > 65_536 {
            return Err(Error::Configuration);
        }
        Ok(selected)
    }
    pub fn revalidate(&self, input: &ActionSelection) -> bool {
        self.availability.available
            && self.service == input.service
            && self.definition == input.definition
            && self.actions.iter().any(|a| {
                a.id() == input.action
                    && a.raw.expected_revision.as_deref() == Some(&input.expected)
                    && a.raw.required_profile == input.source.required_profile
                    && a.raw.required_scopes == input.source.required_scopes
                    && a.raw.declared_permission == input.source.declared_permission
                    && a.raw.payload_policy == input.source.payload_policy
                    && match (&a.raw.input_fields, &input.source.input_fields) {
                        (None, None) => true,
                        (Some(a), Some(b)) => same(a, b),
                        _ => false,
                    }
                    && a.accepts(input.payload.as_ref(), input.reference.as_deref())
            })
    }
}

pub(crate) fn metadata_roster_valid(actions: &[DeclaredAction], definition: &str) -> bool {
    let mut ids = HashSet::new();
    let mut handles = HashSet::new();
    let mut count = 0;
    actions.len() <= 128
        && actions.iter().all(|a| {
            count += a.raw.payload_references.len();
            a.raw.definition_revision == definition
                && ids.insert(a.id())
                && count <= 128
                && a.raw
                    .payload_references
                    .iter()
                    .all(|r| r.payload_ref.as_ref().is_none_or(|s| handles.insert(s)))
        })
}
