use super::{
    Client, Edge, Error, Service,
    wire::{self, id, object, rows, service_id, text},
};
use serde::{Deserialize, Deserializer};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Availability {
    pub supported: bool,
    pub available: bool,
    pub reason_code: Option<String>,
}

impl<'de> Deserialize<'de> for Availability {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        struct Raw {
            supported: bool,
            available: bool,
            #[serde(deserialize_with = "Option::deserialize")]
            reason_code: Option<String>,
        }
        let Raw {
            supported,
            available,
            reason_code,
        } = object(d)?;
        match (supported, available, reason_code.as_deref()) {
            (true, true, None)
            | (false, false, Some("unsupported_capability"))
            | (
                true,
                false,
                Some(
                    "authentication_required"
                    | "permission_denied"
                    | "confirmation_required"
                    | "binding_stale"
                    | "revision_conflict"
                    | "source_unavailable"
                    | "source_corrupt"
                    | "dependency_blocked"
                    | "ownership_unknown"
                    | "storage_unavailable"
                    | "no_mutation_required"
                    | "not_configured"
                    | "service_running"
                    | "service_protected"
                    | "service_has_dependents"
                    | "platform_unsupported",
                ),
            ) => Ok(Self {
                supported,
                available,
                reason_code,
            }),
            _ => Err(serde::de::Error::custom("invalid availability")),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub role: String,
    pub availability: Availability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub label: String,
    pub protocol: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub port: Option<u16>,
    pub availability: Availability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    pub name: String,
    pub scope: String,
    pub resolution: String,
}

#[derive(Clone, Debug)]
pub struct SetupStep {
    pub step_id: String,
    pub description: String,
    pub rerun: String,
    pub status: Option<String>,
    pub availability: Availability,
}

#[derive(Clone, Debug)]
pub struct DeclaredAction {
    pub action_id: String,
    pub description: String,
    pub required_profile: String,
    pub availability: Availability,
}

#[derive(Clone, Debug)]
pub struct Detail {
    pub summary: Service,
    pub provider: Provider,
    pub dependencies: Vec<Edge>,
    pub endpoints: Vec<Endpoint>,
    pub variable_metadata: Vec<Variable>,
    pub setup_metadata: Vec<SetupStep>,
    pub action_metadata: Vec<DeclaredAction>,
}

// The detail projection has no form values. Only admit Core's empty input
// schema and discard mutation bindings before handing metadata to the UI.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Step {
    step_id: String,
    description: String,
    rerun: String,
    definition_revision: String,
    #[serde(rename = "inputFields")]
    _input_fields: [(); 0],
    #[serde(deserialize_with = "Option::deserialize")]
    status: Option<String>,
    availability: Availability,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Policy {
    inline: bool,
    references: bool,
    allow_mixed: bool,
    required: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Action {
    action_id: String,
    description: String,
    definition_revision: String,
    #[serde(deserialize_with = "object")]
    payload_policy: Policy,
    #[serde(rename = "inputFields")]
    _input_fields: (),
    #[serde(rename = "payloadReferences")]
    _payload_references: [(); 0],
    required_profile: String,
    #[serde(rename = "requiredScopes")]
    _required_scopes: [(); 0],
    declared_permission: String,
    availability: Availability,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawDetail {
    #[serde(deserialize_with = "object")]
    summary: Service,
    #[serde(deserialize_with = "object")]
    provider: Provider,
    #[serde(deserialize_with = "rows")]
    dependencies: Vec<Edge>,
    #[serde(deserialize_with = "rows")]
    endpoints: Vec<Endpoint>,
    #[serde(deserialize_with = "rows")]
    variable_metadata: Vec<Variable>,
    #[serde(deserialize_with = "rows")]
    setup_metadata: Vec<Step>,
    #[serde(deserialize_with = "rows")]
    action_metadata: Vec<Action>,
}

impl RawDetail {
    fn project(self, service: &str) -> Result<Detail, Error> {
        if self.summary.service_id != service
            || !self.summary.valid()
            || !matches!(
                self.provider.role.as_str(),
                "service" | "provider" | "unknown"
            )
            || self.dependencies.len() > 256
            || !self.dependencies.iter().all(|e| e.valid_for(service))
            || self.endpoints.len() > 128
            || !self.endpoints.iter().all(|e| {
                text(&e.label, 256)
                    && matches!(e.protocol.as_str(), "http" | "https" | "tcp" | "udp")
                    && e.port != Some(0)
            })
            || self.variable_metadata.len() > 128
            || !self.variable_metadata.iter().all(|v| {
                id(&v.name)
                    && matches!(
                        v.scope.as_str(),
                        "manifest" | "global" | "runtime" | "derived"
                    )
                    && matches!(
                        v.resolution.as_str(),
                        "set"
                            | "unset"
                            | "masked"
                            | "configured"
                            | "resolved"
                            | "unresolved"
                            | "unavailable"
                    )
            })
            || self.setup_metadata.len() > 128
            || self.action_metadata.len() > 128
        {
            return Err(Error::InvalidResponse);
        }
        let mut setup_metadata = Vec::new();
        for step in self.setup_metadata {
            if !id(&step.step_id)
                || !text(&step.description, 1024)
                || !matches!(
                    step.rerun.as_str(),
                    "manual" | "ifMissing" | "always" | "ifChanged"
                )
                || !matches!(
                    step.status.as_deref(),
                    None | Some("succeeded" | "failed" | "timeout" | "skipped")
                )
                || step.definition_revision != self.summary.definition_revision
                || step.expected_revision.as_ref()
                    != step
                        .availability
                        .available
                        .then_some(&step.definition_revision)
            {
                return Err(Error::InvalidResponse);
            }
            setup_metadata.push(SetupStep {
                step_id: step.step_id,
                description: step.description,
                rerun: step.rerun,
                status: step.status,
                availability: step.availability,
            });
        }
        let mut action_metadata = Vec::new();
        for action in self.action_metadata {
            let policy = action.payload_policy;
            if policy.inline
                || policy.references
                || policy.allow_mixed
                || policy.required
                || !id(&action.action_id)
                || !text(&action.description, 1024)
                || !text(&action.declared_permission, 128)
                || !matches!(
                    action.required_profile.as_str(),
                    "observer" | "operator" | "maintainer" | "administrator"
                )
                || action.definition_revision != self.summary.definition_revision
                || action.expected_revision.as_ref()
                    != action
                        .availability
                        .available
                        .then_some(&action.definition_revision)
            {
                return Err(Error::InvalidResponse);
            }
            action_metadata.push(DeclaredAction {
                action_id: action.action_id,
                description: action.description,
                required_profile: action.required_profile,
                availability: action.availability,
            });
        }
        Ok(Detail {
            summary: self.summary,
            provider: self.provider,
            dependencies: self.dependencies,
            endpoints: self.endpoints,
            variable_metadata: self.variable_metadata,
            setup_metadata,
            action_metadata,
        })
    }
}

impl Client {
    pub fn detail(&self, service: &str) -> Result<Detail, Error> {
        if !service_id(service) {
            return Err(Error::InvalidResponse);
        }
        self.bounded(async {
            let body = self
                .fetch(self.get(&format!("/services/{service}")))
                .await?;
            wire::envelope::<RawDetail>(&body)?.0.project(service)
        })
    }
}
