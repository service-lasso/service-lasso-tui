//! Connection proof for a local operator. Discovery carries capability hints.
//! Target-specific operations still require their own server admission checks.
use super::{
    Availability, Client, Error,
    wire::{self, Object, id, object, rows},
};
use serde::Deserialize;
use std::{collections::HashSet, fmt};

const DISCOVERY: &str = "/discovery?metadata=cas&mutations=cas&plans=queue";
const CONTEXT_LIMIT: usize = 4096;
const READ: &str = "service-lasso:read";
const JOURNEYS: &[&str] = &[
    "overview",
    "detail",
    "graph",
    "variables",
    "endpoints",
    "lifecycle",
    "config",
    "setup",
    "declared_actions",
    "updates",
    "health_history",
    "inbox",
    "queue",
    "audit",
    "logs",
];
const SCOPES: &[&str] = &[
    READ,
    "service-lasso:logs:read",
    "service-lasso:audit:read",
    "service-lasso:lifecycle:write",
    "service-lasso:config:write",
    "service-lasso:update:write",
    "service-lasso:runtime:admin",
];
const BINDINGS: &[&str] = &[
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub metadata_revision: String,
    pub model_epoch: String,
    pub mutation_semantics: String,
    pub journeys: Vec<String>,
    pub capabilities: Vec<String>,
    context: Context,
}

impl Connection {
    pub(crate) fn custody_context(&self) -> &Context {
        &self.context
    }
    pub fn same_context(&self, other: &Self) -> bool {
        self.context == other.context
    }
    pub(crate) fn matches_context(&self, context: &Context) -> bool {
        self.context == *context
    }
    /// Workspace discovery only. Never use this as permission to submit a mutation.
    pub fn allows(&self, id: &str) -> bool {
        self.capabilities.iter().any(|c| c == id)
    }
}

pub fn connection_hint(error: Error) -> &'static str {
    match error {
        Error::Configuration => {
            "Use HTTP loopback for local access or explicit OAuth with verified HTTPS."
        }
        Error::Authentication => "Check the selected credential or sign in again.",
        Error::PermissionDenied => {
            "Core denied access. Check the identity and workspace read permission."
        }
        Error::Unavailable => {
            "Check the Core listener, TLS trust and reconciliation context. Retry."
        }
        Error::Timeout => "Core timed out. Check the listener and retry.",
        Error::Unsupported => {
            "This endpoint lacks operator/v2 discovery, overview or context. Check Core."
        }
        Error::InvalidResponse => {
            "Core returned incompatible operator metadata. Check the endpoint and version."
        }
        Error::Incomplete => "Core state changed during connection. Refresh and retry.",
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContextEnvelope {
    contract_version: String,
    #[serde(deserialize_with = "object")]
    context: Context,
}

#[derive(Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Context {
    instance_binding: String,
    workspace_binding: String,
    actor_binding: String,
    client_binding: String,
}
impl fmt::Debug for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private context]")
    }
}

impl Context {
    pub(crate) fn legacy_digest(&self) -> Result<String, Error> {
        use sha2::{Digest, Sha256};
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Canonical<'a> {
            contract_version: &'static str,
            context: &'a Context,
        }
        if !self.valid() {
            return Err(Error::InvalidResponse);
        }
        let raw = serde_json::to_vec(&Canonical {
            contract_version: "service-lasso-durable-reconciliation-context.v1",
            context: self,
        })
        .map_err(|_| Error::InvalidResponse)?;
        Ok(format!("slrc1_{:x}", Sha256::digest(raw)))
    }
    pub(crate) fn valid(&self) -> bool {
        [
            &self.instance_binding,
            &self.workspace_binding,
            &self.actor_binding,
            &self.client_binding,
        ]
        .iter()
        .all(|s| {
            s.strip_prefix("slrc_").is_some_and(|h| {
                h.len() == 64
                    && h.bytes()
                        .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
            })
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Discovery {
    metadata_revision: String,
    model_epoch: String,
    supported_journeys: Vec<String>,
    mutation_semantics: String,
    #[serde(deserialize_with = "object")]
    limits: Limits,
    #[serde(deserialize_with = "rows")]
    capabilities: Vec<Capability>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Limits {
    request_bytes: usize,
    response_bytes: usize,
    error_bytes: usize,
    depth: usize,
    total_values: usize,
    property_name_bytes: usize,
    public_string_bytes: usize,
    id_bytes: usize,
    summary_bytes: usize,
    display_name_bytes: usize,
    description_bytes: usize,
    page_rows: usize,
    context_bytes: usize,
}

const V2_LIMITS: Limits = Limits {
    request_bytes: 65536,
    response_bytes: super::MAX_BYTES,
    error_bytes: 8192,
    depth: 16,
    total_values: 8192,
    property_name_bytes: 128,
    public_string_bytes: 4096,
    id_bytes: 128,
    summary_bytes: 512,
    display_name_bytes: 256,
    description_bytes: 1024,
    page_rows: 100,
    context_bytes: CONTEXT_LIMIT,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capability {
    id: String,
    availability: Availability,
    required_profile: String,
    required_scopes: Vec<String>,
    confirmation_policy: String,
    binding_requirements: Vec<String>,
}

fn unique(values: &[String], allow: &[&str]) -> bool {
    let mut seen = HashSet::new();
    values.len() <= allow.len()
        && values
            .iter()
            .all(|v| allow.contains(&v.as_str()) && seen.insert(v))
}

impl Capability {
    fn valid(&self, atomic: bool) -> bool {
        if !wire::CAPABILITIES.contains(&self.id.as_str())
            || !matches!(
                self.required_profile.as_str(),
                "observer" | "operator" | "maintainer" | "administrator"
            )
            || !matches!(self.confirmation_policy.as_str(), "none" | "required")
            || self.binding_requirements.len() > 12
            || !unique(&self.binding_requirements, BINDINGS)
            || !unique(&self.required_scopes, SCOPES)
        {
            return false;
        }
        let scope = |name: &str| self.required_scopes.iter().any(|s| s == name);
        match self.id.as_str() {
            "read_logs" => return scope(READ) && scope("service-lasso:logs:read"),
            "read_audit" => return scope(READ) && scope("service-lasso:audit:read"),
            "read_overview" => return scope(READ),
            _ => {}
        }
        if atomic
            || !self.availability.available
            || self.id.starts_with("read_")
            || self.id == "service_meta_read"
        {
            return true;
        }
        // These are the only exceptions negotiated by the discovery query.
        let (binding, confirmation, write) = match self.id.as_str() {
            "service_meta_patch" => ("metadata_revision", "none", "service-lasso:config:write"),
            "inbox_mark_read" | "inbox_set_visibility" | "queue_acknowledge" | "queue_defer" => {
                ("projection_revision", "none", "service-lasso:config:write")
            }
            "queue_plan_execute" => (
                "projection_revision",
                "required",
                "service-lasso:lifecycle:write",
            ),
            _ => return false,
        };
        self.required_profile == "operator"
            && self.confirmation_policy == confirmation
            && self.binding_requirements == [binding]
            && self.required_scopes.len() == 2
            && scope(READ)
            && scope(write)
    }
}

impl Discovery {
    fn validate(&self) -> Result<(), Error> {
        let mut seen = HashSet::new();
        if !id(&self.metadata_revision)
            || !id(&self.model_epoch)
            || !unique(&self.supported_journeys, JOURNEYS)
            || !matches!(
                self.mutation_semantics.as_str(),
                "all_writer_atomic_revision" | "legacy_serialized_current_model" | "unavailable"
            )
            || self.limits != V2_LIMITS
            || self.capabilities.len() > 128
            || !self.capabilities.iter().all(|c| {
                seen.insert(&c.id)
                    && c.valid(self.mutation_semantics == "all_writer_atomic_revision")
            })
        {
            return Err(Error::InvalidResponse);
        }
        if !self.supported_journeys.iter().any(|j| j == "overview") {
            return Err(Error::Unsupported);
        }
        match self.capabilities.iter().find(|c| c.id == "read_overview") {
            Some(c) if c.availability.available => Ok(()),
            Some(c) if c.availability.supported => Err(Error::PermissionDenied),
            _ => Err(Error::Unsupported),
        }
    }
}

impl Client {
    /// Verify both contracts before allowing the UI to call a target connected.
    pub fn connect(&self) -> Result<Connection, Error> {
        self.bounded(async {
            let body = self.fetch(self.get(DISCOVERY)).await?;
            let (d, _) = wire::envelope::<Discovery>(&body)?;
            d.validate()?;
            let context = self.reconciliation_context().await?;
            Ok(Connection {
                metadata_revision: d.metadata_revision,
                model_epoch: d.model_epoch,
                mutation_semantics: d.mutation_semantics,
                journeys: d.supported_journeys,
                capabilities: d
                    .capabilities
                    .into_iter()
                    .filter(|c| c.availability.available)
                    .map(|c| c.id)
                    .collect(),
                context,
            })
        })
    }

    pub(crate) async fn reconciliation_context(&self) -> Result<Context, Error> {
        let body = self.fetch(self.get("/reconciliation-context")).await?;
        decode_context(&body)
    }
}

pub(crate) fn decode_context(body: &[u8]) -> Result<Context, Error> {
    if body.len() > CONTEXT_LIMIT {
        return Err(Error::InvalidResponse);
    }
    let Object(reply) = serde_json::from_slice::<Object<ContextEnvelope>>(body)
        .map_err(|_| Error::InvalidResponse)?;
    if reply.contract_version != "service-lasso-durable-reconciliation-context.v1"
        || !reply.context.valid()
    {
        return Err(Error::InvalidResponse);
    }
    Ok(reply.context)
}

#[cfg(test)]
mod legacy_digest_tests {
    use super::*;
    #[test]
    fn canonical_v1_digest_matches_unchanged_go_and_refuses_invalid_bindings() {
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../.governance/project/evidence/374/legacy-context-cases.json"
        ))
        .unwrap();
        for case in cases.as_array().unwrap() {
            let context: Context = serde_json::from_value(case["context"].clone()).unwrap();
            let expected = case["digest"].as_str().unwrap();
            if expected.is_empty() {
                assert!(context.legacy_digest().is_err())
            } else {
                assert_eq!(context.legacy_digest().unwrap(), expected)
            }
        }
    }
}
