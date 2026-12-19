//! Operator/v2 guarded actions. The caller cannot construct or edit an admitted
//! plan, and the only dispatch interface consumes that plan.
use crate::{
    Availability, Client, Error,
    wire::{self, Object, id, object, rows, service_id, timestamp},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, fmt, time::SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleAction {
    Start,
    Stop,
    Restart,
}

impl LifecycleAction {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
        }
    }
    fn id(self) -> String {
        format!("service_{}", self.verb())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleError {
    Core(Error),
    Denied(&'static str),
    Stale,
    Confirmation,
    /// Dispatch may have succeeded. Never automatically retry a submission.
    Uncertain,
}
impl From<Error> for LifecycleError {
    fn from(e: Error) -> Self {
        match e {
            Error::Incomplete => Self::Stale,
            _ => Self::Core(e),
        }
    }
}
impl fmt::Display for LifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core(e) => f.write_str(&e.to_string().replace("inventory", "lifecycle")),
            Self::Denied(reason) => write!(f, "Action unavailable · {reason}"),
            Self::Stale => f.write_str("Context changed or plan expired · review again"),
            Self::Confirmation => f.write_str("Exact confirmation required"),
            Self::Uncertain => f.write_str("Dispatch outcome unknown · check Core before retrying"),
        }
    }
}
impl std::error::Error for LifecycleError {}
type Result<T> = std::result::Result<T, LifecycleError>;

#[derive(Deserialize, Clone, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Context {
    instance_binding: String,
    workspace_binding: String,
    actor_binding: String,
    client_binding: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContextEnvelope {
    contract_version: String,
    #[serde(deserialize_with = "object")]
    context: Context,
}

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
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Binding {
    action_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
    availability: Availability,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Grants {
    service_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    definition_revision: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    generation: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    model_epoch: Option<String>,
    #[serde(deserialize_with = "rows")]
    capabilities: Vec<Capability>,
    #[serde(deserialize_with = "rows")]
    mutation_bindings: Vec<Binding>,
    availability: Availability,
}
fn available(a: &Availability) -> Result<()> {
    if a.available {
        return Ok(());
    }
    Err(LifecycleError::Denied(match a.reason_code.as_deref() {
        Some("permission_denied") => "permission denied",
        Some("authentication_required") => "authentication required",
        Some("dependency_blocked") => "dependency or preflight blocked",
        Some("service_running") => "service running",
        Some("no_mutation_required") => "no change needed",
        Some("not_configured") => "not configured",
        Some("unsupported_capability") => "unsupported by Core",
        _ => "Core refused preflight",
    }))
}
#[derive(PartialEq, Eq)]
struct Grant {
    definition: String,
    expected: String,
    generation: String,
    epoch: String,
}
impl Grants {
    fn admit(self, service: &str, action: LifecycleAction) -> Result<Grant> {
        const IDS: [&str; 8] = [
            "service_install",
            "service_configure",
            "service_start",
            "service_stop",
            "service_restart",
            "update_check",
            "update_download",
            "service_reload",
        ];
        if self.service_id != service {
            return Err(Error::InvalidResponse.into());
        }
        available(&self.availability)?;
        let field = |s: Option<String>| s.filter(|v| id(v)).ok_or(Error::InvalidResponse);
        let mut seen = HashSet::new();
        let mut selected = None;
        if self.capabilities.len() != IDS.len() || self.mutation_bindings.len() != IDS.len() {
            return Err(Error::InvalidResponse.into());
        }
        for (cap, binding) in self.capabilities.iter().zip(self.mutation_bindings) {
            if cap.id != binding.action_id
                || !IDS.contains(&cap.id.as_str())
                || !seen.insert(&cap.id)
                || !cap.availability.supported
                || !binding.availability.supported
                || binding.availability.available && !cap.availability.available
                || binding.availability.available != binding.expected_revision.is_some()
                || binding.expected_revision.as_deref().is_some_and(|v| !id(v))
                || cap.required_profile != "operator"
                || cap.confirmation_policy != "required"
                || cap.required_scopes != ["service-lasso:read", "service-lasso:lifecycle:write"]
                || cap.binding_requirements
                    != ["definition_revision", "runtime_generation", "model_epoch"]
            {
                return Err(Error::InvalidResponse.into());
            }
            if binding.action_id == action.id() {
                selected = Some(binding)
            }
        }
        let selected = selected.ok_or(Error::InvalidResponse)?;
        available(&selected.availability)?;
        Ok(Grant {
            definition: field(self.definition_revision)?,
            expected: field(selected.expected_revision)?,
            generation: field(self.generation)?,
            epoch: field(self.model_epoch)?,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Confirmation {
    required: bool,
    id: String,
    phrase_key: String,
    expires_at: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Preview {
    plan_id: String,
    service_id: String,
    action_id: String,
    definition_revision: String,
    expected_revision: String,
    generation: String,
    model_epoch: String,
    targets: Vec<String>,
    effects: Vec<String>,
    availability: Availability,
    #[serde(deserialize_with = "object")]
    confirmation: Confirmation,
    expires_at: String,
}
/// Short-lived Core authorization. Never log its phrase or private bindings.
pub struct LifecyclePlan {
    endpoint: String,
    context: Context,
    action: LifecycleAction,
    grant: Grant,
    preview: Preview,
}
impl fmt::Debug for LifecyclePlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LifecyclePlan")
            .field("action", &self.action)
            .finish_non_exhaustive()
    }
}
impl LifecyclePlan {
    pub fn service_id(&self) -> &str {
        &self.preview.service_id
    }
    pub fn action(&self) -> LifecycleAction {
        self.action
    }
    pub fn targets(&self) -> &[String] {
        &self.preview.targets
    }
    pub fn effects(&self) -> &[String] {
        &self.preview.effects
    }
    pub fn phrase(&self) -> &str {
        &self.preview.confirmation.phrase_key
    }
    pub fn expires_at(&self) -> &str {
        &self.preview.confirmation.expires_at
    }
    fn fresh(&self) -> Result<()> {
        if timestamp(self.expires_at())? <= DateTime::<Utc>::from(SystemTime::now()) {
            return Err(LifecycleError::Stale);
        }
        Ok(())
    }
    fn check(&self, service: &str, generated: DateTime<Utc>) -> Result<()> {
        let p = &self.preview;
        let c = &p.confirmation;
        available(&p.availability)?;
        let verb = self.action.verb();
        let nonce = c
            .phrase_key
            .strip_prefix(&format!("confirm service-{verb} "))
            .ok_or(Error::InvalidResponse)?;
        let mut seen = HashSet::new();
        if p.service_id != service
            || p.action_id != self.action.id()
            || !id(&p.plan_id)
            || p.definition_revision != self.grant.definition
            || p.expected_revision != self.grant.expected
            || p.generation != self.grant.generation
            || p.model_epoch != self.grant.epoch
            || p.targets.len() > 256
            || !p
                .targets
                .iter()
                .all(|s| service_id(s) && seen.insert(s.as_str()))
            || !seen.contains(service)
            || (self.action != LifecycleAction::Start && p.targets.len() != 1)
            || p.effects != [format!("{verb}_runtime")]
            || !c.required
            || !id(&c.id)
            || nonce.len() != 32
            || !nonce
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            || timestamp(&c.expires_at)? > timestamp(&p.expires_at)?
        {
            return Err(Error::InvalidResponse.into());
        }
        if timestamp(&c.expires_at)? <= generated {
            return Err(LifecycleError::Stale);
        }
        self.fresh()
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Operation {
    operation_id: String,
    action_id: String,
    service_id: String,
    targets: Vec<String>,
    status: String,
    phase: String,
    #[serde(deserialize_with = "Option::deserialize")]
    outcome: Option<String>,
    correlation_id: String,
    created_at: String,
    updated_at: String,
    expires_at: String,
    cancellation_supported: bool,
}
impl Operation {
    fn valid(&self, service: &str, action: LifecycleAction) -> bool {
        if self.service_id != service
            || self.action_id != action.id()
            || self.targets != [service]
            || !id(&self.operation_id)
            || !self
                .operation_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || !id(&self.correlation_id)
            || self.cancellation_supported
            || [&self.created_at, &self.updated_at, &self.expires_at]
                .iter()
                .any(|s| timestamp(s).is_err())
            || self.created_at > self.updated_at
            || self.created_at > self.expires_at
        {
            return false;
        }
        let phase = self.phase.as_str();
        match self.status.as_str() {
            "queued" | "running" | "cancelling" => {
                self.outcome.is_none()
                    && matches!(
                        phase,
                        "preflight"
                            | "preflight_complete"
                            | "executing"
                            | "finalizing"
                            | "detached"
                            | "cancellation_requested"
                    )
            }
            status => {
                self.outcome.as_deref() == Some(status)
                    && matches!(
                        (status, phase),
                        ("succeeded", "completed" | "guarded_result_reconciled")
                            | (
                                "failed",
                                "failed" | "interrupted" | "guarded_result_reconciled"
                            )
                            | ("cancelled", "cancelled")
                            | (
                                "skipped",
                                "skipped" | "replayed" | "guarded_result_reconciled"
                            )
                            | ("unknown_after_crash", "unknown_after_crash")
                    )
            }
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    kind: String,
    #[serde(deserialize_with = "object")]
    operation: Operation,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Readback {
    #[serde(deserialize_with = "object")]
    operation: Operation,
}
#[derive(Clone)]
pub struct LifecycleReceipt {
    endpoint: String,
    context: Context,
    action: LifecycleAction,
    operation: Operation,
}
impl fmt::Debug for LifecycleReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LifecycleReceipt")
            .field("action", &self.action)
            .field("status", &self.status())
            .finish_non_exhaustive()
    }
}
impl LifecycleReceipt {
    pub fn service_id(&self) -> &str {
        &self.operation.service_id
    }
    pub fn action(&self) -> LifecycleAction {
        self.action
    }
    pub fn operation_id(&self) -> &str {
        &self.operation.operation_id
    }
    pub fn status(&self) -> &str {
        &self.operation.status
    }
    pub fn phase(&self) -> &str {
        &self.operation.phase
    }
    pub fn terminal(&self) -> bool {
        self.operation.outcome.is_some()
    }
    pub fn targets(&self) -> &[String] {
        &self.operation.targets
    }
}

impl Client {
    async fn lifecycle_context(&self) -> std::result::Result<Context, Error> {
        let raw = self.fetch(self.get("/reconciliation-context")).await?;
        if raw.len() > 4096 {
            return Err(Error::InvalidResponse);
        }
        let Object(value) = serde_json::from_slice::<Object<ContextEnvelope>>(&raw)
            .map_err(|_| Error::InvalidResponse)?;
        let c = value.context;
        if value.contract_version != "service-lasso-durable-reconciliation-context.v1"
            || ![
                &c.instance_binding,
                &c.workspace_binding,
                &c.actor_binding,
                &c.client_binding,
            ]
            .iter()
            .all(|s| {
                s.strip_prefix("slrc_").is_some_and(|v| {
                    v.len() == 64
                        && v.bytes()
                            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                })
            })
        {
            return Err(Error::InvalidResponse);
        }
        Ok(c)
    }
    async fn lifecycle_grants(&self, service: &str) -> std::result::Result<Grants, Error> {
        let raw = self
            .fetch(self.get(&format!("/services/{service}/lifecycle-availability")))
            .await?;
        Ok(wire::envelope::<Grants>(&raw)?.0)
    }
    fn lifecycle_post(&self, service: &str, route: &str, body: Value) -> reqwest::RequestBuilder {
        let request = self
            .http
            .post(format!("{}/services/{service}/{route}", self.endpoint))
            .header("content-type", "application/json")
            .body(body.to_string());
        if self.credential.is_empty() {
            request
        } else {
            request.header("x-service-lasso-admin-token", self.credential.clone())
        }
    }
    pub fn preview(&self, service: &str, action: LifecycleAction) -> Result<LifecyclePlan> {
        if !service_id(service) {
            return Err(Error::InvalidResponse.into());
        }
        let (context, grant) = self.bounded(async {
            let context = self.lifecycle_context().await?;
            Ok((context, self.lifecycle_grants(service).await?))
        })?;
        let grant = grant.admit(service, action)?;
        let body = json!({
            "actionId":action.id(),
            "definitionRevision":grant.definition,
            "expectedRevision":grant.expected,
            "input":{}
        });
        let (preview, generated) = self.bounded(async {
            let request = self.lifecycle_post(service, "preview", body);
            let preview = wire::envelope::<Preview>(&self.fetch(request).await?)?;
            if self.lifecycle_context().await? != context {
                return Err(Error::Incomplete);
            }
            Ok(preview)
        })?;
        let plan = LifecyclePlan {
            endpoint: self.endpoint.clone(),
            context,
            action,
            grant,
            preview,
        };
        plan.check(service, generated)?;
        Ok(plan)
    }

    pub fn execute(&self, plan: LifecyclePlan, response: &str) -> Result<LifecycleReceipt> {
        if plan.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        if response != plan.phrase() {
            return Err(LifecycleError::Confirmation);
        }
        plan.fresh()?;
        let service = plan.service_id();
        let grants = self.bounded(async {
            if self.lifecycle_context().await? != plan.context {
                return Err(Error::Incomplete);
            }
            let grants = self.lifecycle_grants(service).await?;
            if self.lifecycle_context().await? != plan.context {
                return Err(Error::Incomplete);
            }
            Ok(grants)
        })?;
        if grants.admit(service, plan.action)? != plan.grant {
            return Err(LifecycleError::Stale);
        }
        let mut key = [0u8; 16];
        getrandom::fill(&mut key).map_err(|_| Error::Unavailable)?;
        let request = self.lifecycle_post(
            service,
            "execute",
            json!({
                "planId":plan.preview.plan_id,"expectedRevision":plan.grant.expected,
                "confirmationId":plan.preview.confirmation.id,"confirmationResponse":response,
                "idempotencyKey":format!("{:032x}",u128::from_le_bytes(key))
            }),
        );
        plan.fresh()?;
        // Any failure beyond this point may follow a committed operation.
        let submission = self
            .bounded(async {
                let body = self.fetch_status(request, true).await?;
                Ok(wire::envelope::<Submission>(&body)?.0)
            })
            .map_err(|_| LifecycleError::Uncertain)?;
        if submission.kind != "accepted" || !submission.operation.valid(service, plan.action) {
            return Err(LifecycleError::Uncertain);
        }
        Ok(LifecycleReceipt {
            endpoint: plan.endpoint,
            context: plan.context,
            action: plan.action,
            operation: submission.operation,
        })
    }

    pub fn operation(&self, previous: &LifecycleReceipt) -> Result<LifecycleReceipt> {
        if previous.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let op = self.bounded(async {
            if self.lifecycle_context().await? != previous.context {
                return Err(Error::Incomplete);
            }
            let path = format!("/operations/{}", previous.operation_id());
            let response = wire::envelope::<Readback>(&self.fetch(self.get(&path)).await?)?.0;
            if self.lifecycle_context().await? != previous.context {
                return Err(Error::Incomplete);
            }
            Ok(response.operation)
        })?;
        let old = &previous.operation;
        if !op.valid(previous.service_id(), previous.action)
            || op.operation_id != old.operation_id
            || op.correlation_id != old.correlation_id
            || op.created_at != old.created_at
            || op.updated_at < old.updated_at
            || previous.terminal() && op.outcome != old.outcome
        {
            return Err(Error::InvalidResponse.into());
        }
        Ok(LifecycleReceipt {
            operation: op,
            ..previous.clone()
        })
    }
}
