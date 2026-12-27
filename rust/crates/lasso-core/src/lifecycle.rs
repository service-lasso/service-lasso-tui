//! Operator/v2 guarded actions. The caller cannot construct or edit an admitted
//! plan, and the only dispatch interface consumes that plan.
use crate::{
    Availability, Client, Error,
    connection::Context,
    wire::{self, id, object, rows, service_id, timestamp},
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
    Configure,
    Reload,
    ConfigPatch,
    QueuePlan,
    DeclaredAction,
    SetupStep,
    RecoveryDoctor,
    RemoveRetainData,
    Install,
    Registration,
    UpdateCheck,
    UpdateDownload,
    UpdateInstall,
}

impl LifecycleAction {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Configure => "configure",
            Self::Reload => "reload",
            Self::ConfigPatch => "config patch",
            Self::QueuePlan => "Queue plan",
            Self::DeclaredAction => "declared action",
            Self::SetupStep => "setup step",
            Self::RecoveryDoctor => "recovery doctor",
            Self::RemoveRetainData => "remove retain data",
            Self::Install => "install",
            Self::Registration => "registration",
            Self::UpdateCheck => "check",
            Self::UpdateDownload => "download",
            Self::UpdateInstall => "install",
        }
    }
    fn id(self) -> String {
        match self {
            Self::ConfigPatch => "config_patch".into(),
            Self::QueuePlan => "queue_plan_execute".into(),
            Self::DeclaredAction => "declared_action_run".into(),
            Self::SetupStep => "setup_step_run".into(),
            Self::RecoveryDoctor => "service_recovery_doctor".into(),
            Self::RemoveRetainData => "service_remove_retain_data".into(),
            Self::UpdateCheck | Self::UpdateDownload | Self::UpdateInstall => {
                format!("update_{}", self.verb())
            }
            _ => format!("service_{}", self.verb()),
        }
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
            if binding.action_id == action.id()
                || action == LifecycleAction::UpdateInstall
                    && binding.action_id == "service_install"
            {
                selected = Some(binding)
            }
        }
        let selected = selected.ok_or(Error::InvalidResponse)?;
        if action != LifecycleAction::UpdateInstall {
            available(&selected.availability)?;
        }
        Ok(Grant {
            definition: field(self.definition_revision)?,
            expected: if action == LifecycleAction::UpdateInstall {
                "pending-form".into()
            } else {
                field(selected.expected_revision)?
            },
            generation: field(self.generation)?,
            epoch: field(self.model_epoch)?,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Confirmation {
    required: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    id: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    phrase_key: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    expires_at: Option<String>,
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
fn removal_effects() -> Vec<String> {
    [
        "detach_registration",
        "remove_eligible_artifact",
        "retain_data",
        "retain_recovery",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}
#[derive(Clone)]
enum SelectedInput {
    Action(Box<crate::forms::ActionSelection>),
    Setup(Box<crate::forms::SetupSelection>),
    Removal(Box<crate::forms::RemovalSelection>),
}
impl SelectedInput {
    fn service(&self) -> &str {
        match self {
            Self::Action(s) => s.service_id(),
            Self::Setup(s) => s.service_id(),
            Self::Removal(s) => s.service_id(),
        }
    }
    fn definition(&self) -> &str {
        match self {
            Self::Action(s) => s.definition_revision(),
            Self::Setup(s) => s.definition_revision(),
            Self::Removal(s) => s.definition_revision(),
        }
    }
    fn expected(&self) -> &str {
        match self {
            Self::Action(s) => s.expected_revision(),
            Self::Setup(s) => s.expected_revision(),
            Self::Removal(s) => s.expected_revision(),
        }
    }
    fn input(&self) -> Value {
        match self {
            Self::Action(s) => s.private_input(),
            Self::Setup(s) => s.private_input(),
            Self::Removal(s) => s.private_input(),
        }
    }
    fn action(&self) -> LifecycleAction {
        match self {
            Self::Action(_) => LifecycleAction::DeclaredAction,
            Self::Setup(_) => LifecycleAction::SetupStep,
            Self::Removal(_) => LifecycleAction::RemoveRetainData,
        }
    }
}
/// Short-lived Core authorization. Never log its phrase or private bindings.
pub struct LifecyclePlan {
    endpoint: String,
    context: Context,
    action: LifecycleAction,
    grant: Grant,
    preview: Preview,
    input: Value,
    config: Option<crate::forms::ConfigBatch>,
    selected: Option<SelectedInput>,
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
    pub fn config_changes(&self) -> Option<Vec<String>> {
        self.config.as_ref().map(|batch| batch.review_lines())
    }
    pub fn selected_review(&self) -> Option<Vec<String>> {
        self.selected.as_ref().map(|s| match s {
            SelectedInput::Action(v) => vec![
                format!(
                    "Declared action {}",
                    v.private_input()["declaredActionId"].as_str().unwrap_or("")
                ),
                "Private payload/reference stays bound to the original source selection".into(),
            ],
            SelectedInput::Setup(v) => {
                let i = v.private_input();
                vec![
                    format!("Setup step {}", i["stepId"].as_str().unwrap_or("")),
                    format!(
                        "Force {} · include manual {}",
                        i["force"], i["includeManual"]
                    ),
                ]
            }
            SelectedInput::Removal(_) => vec![
                "Remove the service registration and eligible runtime artifacts".into(),
                "Retain config, userdata, backups, logs and private recovery".into(),
            ],
        })
    }
    pub fn candidate_id(&self) -> Option<&str> {
        self.input.get("candidateId").and_then(Value::as_str)
    }
    pub fn phrase(&self) -> &str {
        self.preview
            .confirmation
            .phrase_key
            .as_deref()
            .unwrap_or("")
    }
    pub fn expires_at(&self) -> &str {
        self.preview
            .confirmation
            .expires_at
            .as_deref()
            .unwrap_or(&self.preview.expires_at)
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
        let confirmation_valid = if c.required {
            c.id.as_deref().is_some_and(id)
                && c.phrase_key
                    .as_deref()
                    .and_then(|p| {
                        p.strip_prefix(&format!("confirm {} ", self.action.id().replace('_', "-")))
                    })
                    .is_some_and(|n| {
                        n.len() == 32
                            && n.bytes()
                                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                    })
                && c.expires_at.as_deref().is_some_and(|t| {
                    timestamp(t).is_ok_and(|v| timestamp(&p.expires_at).is_ok_and(|e| v <= e))
                })
        } else {
            self.action == LifecycleAction::UpdateCheck
                && c.id.is_none()
                && c.phrase_key.is_none()
                && c.expires_at.is_none()
        };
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
            || p.effects
                != if self.action == LifecycleAction::RemoveRetainData {
                    removal_effects()
                } else {
                    vec![match self.action {
                        LifecycleAction::DeclaredAction => "run_declared_action".into(),
                        LifecycleAction::SetupStep => "run_setup".into(),
                        LifecycleAction::RecoveryDoctor => "run_recovery_doctor".into(),
                        LifecycleAction::Configure | LifecycleAction::ConfigPatch => {
                            "materialize_config".into()
                        }
                        LifecycleAction::UpdateCheck => "check_update".into(),
                        LifecycleAction::UpdateDownload => "download_update".into(),
                        LifecycleAction::UpdateInstall => "install_update".into(),
                        _ => format!("{verb}_runtime"),
                    }]
                }
            || !confirmation_valid
        {
            return Err(Error::InvalidResponse.into());
        }
        if timestamp(self.expires_at())? <= generated {
            return Err(LifecycleError::Stale);
        }
        self.fresh()
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Operation {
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
    #[serde(rename = "cancellationSupported")]
    cancellation_supported: bool,
}
impl Operation {
    pub(crate) fn valid(&self, service: &str, action: LifecycleAction) -> bool {
        if matches!(
            action,
            LifecycleAction::Configure
                | LifecycleAction::Start
                | LifecycleAction::Stop
                | LifecycleAction::Restart
                | LifecycleAction::Install
                | LifecycleAction::Registration
                | LifecycleAction::RecoveryDoctor
                | LifecycleAction::Reload
                | LifecycleAction::RemoveRetainData
        ) && self.cancellation_supported
            || self.service_id != service
            || self.action_id != action.id()
            || self.targets != [service]
            || !id(&self.operation_id)
            || !self
                .operation_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || !id(&self.correlation_id)
            || [&self.created_at, &self.updated_at, &self.expires_at]
                .iter()
                .any(|s| timestamp(s).is_err())
            || self.created_at > self.updated_at
            || self.created_at > self.expires_at
        {
            return false;
        }
        operation_state(&self.status, &self.phase, self.outcome.as_deref())
    }
}
pub(crate) fn operation_state(status: &str, phase: &str, outcome: Option<&str>) -> bool {
    match status {
        "queued" | "running" | "cancelling" => {
            outcome.is_none()
                && matches!(
                    phase,
                    "preflight"
                        | "preflight_complete"
                        | "executing"
                        | "checking_update"
                        | "downloading_update"
                        | "verifying_update"
                        | "finalizing"
                        | "detached"
                        | "cancellation_requested"
                )
        }
        status => {
            outcome == Some(status)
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Submission {
    pub(crate) kind: String,
    #[serde(deserialize_with = "object")]
    pub(crate) operation: Operation,
    #[serde(default, deserialize_with = "optional_result")]
    pub(crate) result: Option<OperationResult>,
}
fn optional_result<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<OperationResult>, D::Error> {
    Ok(Option::<wire::Object<OperationResult>>::deserialize(d)?.map(|v| v.0))
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ResultState {
    service_id: String,
    installed: bool,
    configured: bool,
    running: bool,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct OperationResult {
    operation_id: String,
    action_id: String,
    service_id: String,
    targets: Vec<String>,
    effects: Vec<String>,
    summary: String,
    #[serde(deserialize_with = "rows")]
    resulting_state: Vec<ResultState>,
}
impl OperationResult {
    fn valid(&self, op: &Operation, action: LifecycleAction) -> bool {
        if action == LifecycleAction::QueuePlan
            && (self.effects.len() != 2
                || self.effects[1] != "acknowledge_queue"
                || !matches!(
                    self.effects[0].as_str(),
                    "start_runtime" | "restart_runtime" | "materialize_config" | "check_update"
                ))
        {
            return false;
        }
        let effect = match action {
            LifecycleAction::DeclaredAction => "run_declared_action".into(),
            LifecycleAction::SetupStep => "run_setup".into(),
            LifecycleAction::RecoveryDoctor => "run_recovery_doctor".into(),
            LifecycleAction::Configure | LifecycleAction::ConfigPatch => {
                "materialize_config".into()
            }
            LifecycleAction::Install => "catalog_install".into(),
            LifecycleAction::Registration => "service_registration".into(),
            LifecycleAction::UpdateCheck => "check_update".into(),
            LifecycleAction::UpdateDownload => "download_update".into(),
            LifecycleAction::UpdateInstall => "install_update".into(),
            _ => format!("{}_runtime", action.verb()),
        };
        let mut seen = HashSet::new();
        self.operation_id == op.operation_id
            && self.action_id == op.action_id
            && self.service_id == op.service_id
            && self.targets == op.targets
            && self.effects
                == if action == LifecycleAction::RemoveRetainData {
                    removal_effects()
                } else if action == LifecycleAction::QueuePlan {
                    self.effects.clone()
                } else {
                    vec![effect]
                }
            && self.summary.len() <= 512
            && !self.summary.chars().any(char::is_control)
            && !self.resulting_state.is_empty()
            && self.resulting_state.len() <= 256
            && self
                .resulting_state
                .iter()
                .all(|s| service_id(&s.service_id) && seen.insert(&s.service_id))
            && seen.contains(&op.service_id)
    }
}
pub(crate) fn valid_result(
    result: Option<&OperationResult>,
    op: &Operation,
    action: LifecycleAction,
) -> bool {
    match result {
        Some(r) => {
            op.outcome.is_some()
                && r.valid(op, action)
                && (op.status != "succeeded"
                    || !matches!(
                        action,
                        LifecycleAction::Install | LifecycleAction::UpdateInstall
                    )
                    || r.resulting_state
                        .iter()
                        .any(|s| s.service_id == op.service_id && s.installed))
        }
        None => true,
    }
}
pub(crate) fn valid_queue_result(
    result: Option<&OperationResult>,
    op: &Operation,
    effects: &[String],
) -> bool {
    valid_result(result, op, LifecycleAction::QueuePlan)
        && result.is_none_or(|r| r.effects == effects)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Readback {
    #[serde(deserialize_with = "object")]
    pub(crate) operation: Operation,
    #[serde(default, deserialize_with = "optional_result")]
    pub(crate) result: Option<OperationResult>,
}
#[derive(Clone)]
pub struct LifecycleReceipt {
    pub(crate) cancel_attempted: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) endpoint: String,
    pub(crate) context: Context,
    pub(crate) action: LifecycleAction,
    pub(crate) operation: Operation,
    pub(crate) result: Option<OperationResult>,
    pub(crate) catalog_identity: Option<(String, String)>,
    pub(crate) registration_repo: Option<String>,
    pub(crate) update_candidate: Option<String>,
    pub(crate) config_batch: Option<crate::forms::ConfigBatch>,
    pub(crate) config_readback: Option<crate::forms::ConfigReadback>,
    pub(crate) observed: Vec<String>,
    pub(crate) postcondition_error: Option<LifecycleError>,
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
    /// A source observation failed after this exact operation was accepted.
    /// None is not a verification claim; action-specific readback still applies.
    pub fn postcondition_error(&self) -> Option<LifecycleError> {
        self.postcondition_error
    }
    pub fn config_readback(&self) -> Option<crate::forms::ConfigReadback> {
        self.config_readback
    }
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
    pub fn postconditions(&self) -> Vec<String> {
        let mut states: Vec<String> = self
            .result
            .as_ref()
            .filter(|_| self.action != LifecycleAction::Registration)
            .map(|r| {
                r.resulting_state
                    .iter()
                    .map(|s| {
                        format!(
                            "Core result · {} · installed {} · configured {} · running {}",
                            s.service_id, s.installed, s.configured, s.running
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        states.extend(self.observed.clone());
        states
    }
    /// A terminal record can still have an unresolved effect. Retain its custody.
    pub fn settled(&self) -> bool {
        self.terminal() && self.status() != "unknown_after_crash" && self.phase() != "interrupted"
    }
    pub fn terminal(&self) -> bool {
        self.operation.outcome.is_some()
    }
    pub fn targets(&self) -> &[String] {
        &self.operation.targets
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateForm {
    service_id: String,
    definition_revision: String,
    mode: String,
    running_service: String,
    #[serde(deserialize_with = "Option::deserialize")]
    candidate_id: Option<String>,
    check_status: String,
    availability: Availability,
    #[serde(deserialize_with = "Option::deserialize")]
    expected_revision: Option<String>,
}
impl UpdateForm {
    fn valid(&self, service: &str) -> bool {
        self.service_id == service
            && id(&self.definition_revision)
            && ["disabled", "notify", "download", "install"].contains(&self.mode.as_str())
            && ["skip", "require-stopped", "stop-start", "restart"]
                .contains(&self.running_service.as_str())
            && [
                "pinned",
                "latest",
                "update_available",
                "unavailable",
                "check_failed",
                "not_checked",
                "unknown",
            ]
            .contains(&self.check_status.as_str())
            && self.candidate_id.as_deref().is_none_or(id)
            && self.expected_revision.as_deref().is_none_or(id)
            && self.availability.available == self.expected_revision.is_some()
    }
}
impl Client {
    pub(crate) async fn update_check_recorded(
        &self,
        service: &str,
    ) -> std::result::Result<bool, Error> {
        let form = wire::envelope::<UpdateForm>(
            &self
                .fetch(self.get(&format!("/services/{service}/update-form")))
                .await?,
        )?
        .0;
        if !form.valid(service) {
            return Err(Error::InvalidResponse);
        }
        Ok(!matches!(
            form.check_status.as_str(),
            "not_checked" | "unknown"
        ))
    }
    pub(crate) fn complete_receipt(&self, receipt: LifecycleReceipt) -> Result<LifecycleReceipt> {
        let known = receipt.clone();
        match self.observe_receipt(receipt) {
            Ok(mut r) => {
                r.postcondition_error = None;
                Ok(r)
            }
            Err(error) => {
                let mut r = known;
                r.postcondition_error = Some(error);
                r.observed.clear();
                r.observed.push(match error {
                    LifecycleError::Denied(_) => {
                        format!("Postcondition mismatch · {error} · no retry")
                    }
                    _ => {
                        "Postcondition unverified · source unavailable or changed · no retry".into()
                    }
                });
                Ok(r)
            }
        }
    }
    fn observe_receipt(&self, mut receipt: LifecycleReceipt) -> Result<LifecycleReceipt> {
        if receipt.status() != "succeeded" {
            return Ok(receipt);
        }
        let action = receipt.action();
        if !matches!(
            action,
            LifecycleAction::ConfigPatch
                | LifecycleAction::Configure
                | LifecycleAction::Reload
                | LifecycleAction::Install
                | LifecycleAction::Registration
                | LifecycleAction::UpdateCheck
                | LifecycleAction::UpdateDownload
                | LifecycleAction::UpdateInstall
                | LifecycleAction::RemoveRetainData
        ) {
            return Ok(receipt);
        }
        receipt.observed.clear();
        if action == LifecycleAction::RemoveRetainData {
            let observed = if self.bounded(self.reconciliation_context()).ok().as_ref()
                == Some(&receipt.context)
            {
                self.services()
                    .ok()
                    .filter(|_| {
                        self.bounded(self.reconciliation_context()).ok().as_ref()
                            == Some(&receipt.context)
                    })
                    .map(|rows| !rows.iter().any(|s| s.service_id == receipt.service_id()))
            } else {
                None
            };
            receipt.observed.push(match observed {
                Some(true)=>"Fresh Core inventory no longer contains the service · retained data not independently verified",
                Some(false)=>"Removal postcondition mismatch · service still present · no retry",
                None=>"Removal postcondition unverified · source unavailable · no retry",
            }.into());
            return Ok(receipt);
        }
        if action == LifecycleAction::UpdateDownload {
            receipt.observed.push(
                "Core operation succeeded · download artifact not independently verified".into(),
            );
            return Ok(receipt);
        }
        if self.bounded(self.reconciliation_context())? != receipt.context {
            return Err(LifecycleError::Stale);
        }
        match action {
            LifecycleAction::ConfigPatch => {
                use crate::forms::ConfigReadback;
                let batch = receipt
                    .config_batch
                    .as_ref()
                    .ok_or(Error::InvalidResponse)?;
                let readback = self
                    .config_form(receipt.service_id())
                    .map(|f| f.readback(batch))
                    .unwrap_or(ConfigReadback::UnverifiedSource);
                receipt.config_readback = Some(readback);
                receipt.observed.push(
                    match readback {
                        ConfigReadback::VerifiedScalar => {
                            "Fresh scalar configuration postcondition verified"
                        }
                        ConfigReadback::UnverifiedCatalog => {
                            "Catalog postcondition unverified · revision-bound handles · no retry"
                        }
                        ConfigReadback::UnverifiedSource => {
                            "Configuration postcondition unverified · source unavailable · no retry"
                        }
                        ConfigReadback::Mismatch => {
                            "Configuration postcondition mismatch · no retry"
                        }
                    }
                    .into(),
                );
            }
            LifecycleAction::Configure | LifecycleAction::Reload => {
                let row = self
                    .services()?
                    .into_iter()
                    .find(|s| s.service_id == receipt.service_id())
                    .ok_or(LifecycleError::Denied("service postcondition not observed"))?;
                if action == LifecycleAction::Configure && row.configured != "yes" {
                    return Err(LifecycleError::Denied(
                        "configuration postcondition not observed",
                    ));
                }
                receipt.observed.push(format!(
                    "Fresh Core inventory · {} · configured {} · running {}",
                    row.service_id, row.configured, row.running
                ));
            }
            LifecycleAction::Install => {
                let (package, version) = receipt
                    .catalog_identity
                    .as_ref()
                    .ok_or(Error::InvalidResponse)?;
                let records = self.records(crate::Collection::Catalog)?;
                let row = records
                    .iter()
                    .find(|r| {
                        r.id == *package
                            && r.service.as_deref() == Some(receipt.service_id())
                            && r.state == "installed"
                    })
                    .ok_or(LifecycleError::Denied(
                        "catalog installation postcondition not observed",
                    ))?;
                if !row
                    .fields
                    .iter()
                    .any(|(k, v)| k == "installedVersion" && v == version)
                {
                    return Err(LifecycleError::Denied(
                        "installed catalog version differs from confirmed release",
                    ));
                }
                receipt.observed.push(format!(
                    "Core catalog readback · {} · installed true · version {}",
                    receipt.service_id(),
                    version
                ));
            }
            LifecycleAction::Registration => {
                let records = self.records(crate::Collection::Installed)?;
                let row = records
                    .iter()
                    .find(|r| r.service.as_deref() == Some(receipt.service_id()))
                    .ok_or(LifecycleError::Denied(
                        "registration postcondition not observed",
                    ))?;
                let runtime_installed = row
                    .fields
                    .iter()
                    .find(|(k, _)| k == "installed")
                    .map(|(_, v)| v.as_str())
                    .ok_or(Error::InvalidResponse)?;
                receipt.observed.push(format!(
                    "Core registration readback · {} · registered true · runtime installed {}",
                    receipt.service_id(),
                    runtime_installed
                ));
                receipt.observed.push(format!("Repository {} bound by confirmed preview · installed read does not expose repository",receipt.registration_repo.as_deref().ok_or(Error::InvalidResponse)?));
            }
            LifecycleAction::UpdateCheck => {
                let form =
                    self.bounded(async {
                        Ok(wire::envelope::<UpdateForm>(
                            &self
                                .fetch(self.get(&format!(
                                    "/services/{}/update-form",
                                    receipt.service_id()
                                )))
                                .await?,
                        )?
                        .0)
                    })?;
                if !form.valid(receipt.service_id()) {
                    return Err(Error::InvalidResponse.into());
                }
                receipt.observed.push(format!(
                    "Core update-form · {} · check {}",
                    receipt.service_id(),
                    form.check_status
                ));
            }
            LifecycleAction::UpdateInstall => {
                let records = self.records(crate::Collection::Installed)?;
                let row = records
                    .iter()
                    .find(|r| {
                        r.service.as_deref() == Some(receipt.service_id())
                            && r.fields.iter().any(|(k, v)| k == "installed" && v == "yes")
                    })
                    .ok_or(LifecycleError::Denied(
                        "installed update artifact not observed",
                    ))?;
                let version = row
                    .fields
                    .iter()
                    .find(|(k, _)| k == "installedVersion")
                    .map(|(_, v)| v.as_str())
                    .ok_or(LifecycleError::Denied("installed artifact tag not exposed"))?;
                let expected = receipt
                    .update_candidate
                    .as_deref()
                    .filter(|v| id(v))
                    .ok_or(Error::InvalidResponse)?;
                if version != expected {
                    return Err(LifecycleError::Denied(
                        "installed artifact tag differs from confirmed update candidate",
                    ));
                }
                receipt.observed.push(format!(
                    "Core installed readback · {} · exact confirmed artifact tag {}",
                    receipt.service_id(),
                    version
                ));
            }
            _ => unreachable!(),
        }
        if self.bounded(self.reconciliation_context())? != receipt.context {
            return Err(LifecycleError::Stale);
        }
        Ok(receipt)
    }
    async fn action_grant(&self, service: &str, action: LifecycleAction) -> Result<(Grant, Value)> {
        if action == LifecycleAction::RecoveryDoctor {
            let recovery = crate::forms::Recovery::decode(
                &self
                    .fetch(
                        self.get(&format!("/services/{service}/recovery"))
                            .query(&[("limit", "25")]),
                    )
                    .await?,
                service,
            )?;
            available(recovery.doctor_availability())?;
            return Ok((
                Grant {
                    definition: recovery.definition_revision().into(),
                    expected: recovery.definition_revision().into(),
                    generation: recovery.generation().into(),
                    epoch: recovery.model_epoch().into(),
                },
                json!({}),
            ));
        }
        let mut grant = self
            .lifecycle_grants(service)
            .await?
            .admit(service, action)?;
        if action != LifecycleAction::UpdateInstall {
            return Ok((grant, json!({})));
        }
        let form = wire::envelope::<UpdateForm>(
            &self
                .fetch(self.get(&format!("/services/{service}/update-form")))
                .await?,
        )?
        .0;
        available(&form.availability)?;
        if !form.valid(service) || form.definition_revision != grant.definition {
            return Err(Error::InvalidResponse.into());
        }
        grant.expected = form
            .expected_revision
            .filter(|s| id(s))
            .ok_or(Error::InvalidResponse)?;
        let candidate = form
            .candidate_id
            .filter(|s| id(s))
            .ok_or(Error::InvalidResponse)?;
        Ok((grant, json!({"candidateId":candidate})))
    }
    async fn lifecycle_grants(&self, service: &str) -> std::result::Result<Grants, Error> {
        let raw = self
            .fetch(self.get(&format!("/services/{service}/lifecycle-availability")))
            .await?;
        Ok(wire::envelope::<Grants>(&raw)?.0)
    }
    pub(crate) fn lifecycle_post(
        &self,
        service: &str,
        route: &str,
        body: Value,
    ) -> reqwest::RequestBuilder {
        let request = self
            .http
            .post(format!("{}/services/{service}/{route}", self.endpoint))
            .header("content-type", "application/json")
            .body(body.to_string());
        self.authorize(request)
    }
    async fn selected_grant(&self, selected: &SelectedInput) -> std::result::Result<Grant, Error> {
        let valid = match selected {
            SelectedInput::Action(v) => self
                .mutation_form(
                    v.service_id(),
                    "action-form",
                    crate::forms::ActionForm::decode,
                )
                .await?
                .revalidate(v),
            SelectedInput::Setup(v) => self
                .mutation_form(
                    v.service_id(),
                    "setup-form",
                    crate::forms::SetupForm::decode,
                )
                .await?
                .revalidate(v),
            SelectedInput::Removal(v) => self
                .mutation_form(
                    v.service_id(),
                    "removal-form",
                    crate::forms::RemovalForm::decode,
                )
                .await?
                .revalidate(v),
        };
        let detail = self.service_detail(selected.service()).await?;
        if !valid
            || detail.summary.definition_revision != selected.definition()
            || matches!(selected,SelectedInput::Removal(v) if v.generation()!=detail.summary.generation)
        {
            return Err(Error::Incomplete);
        }
        Ok(Grant {
            definition: selected.definition().into(),
            expected: selected.expected().into(),
            generation: detail.summary.generation,
            epoch: detail.summary.model_epoch,
        })
    }
    pub fn declared_action_preview(
        &self,
        selection: crate::forms::ActionSelection,
    ) -> Result<LifecyclePlan> {
        self.selected_preview(SelectedInput::Action(Box::new(selection)))
    }
    pub fn setup_step_preview(
        &self,
        selection: crate::forms::SetupSelection,
    ) -> Result<LifecyclePlan> {
        self.selected_preview(SelectedInput::Setup(Box::new(selection)))
    }
    pub fn removal_preview(
        &self,
        selection: crate::forms::RemovalSelection,
    ) -> Result<LifecyclePlan> {
        self.selected_preview(SelectedInput::Removal(Box::new(selection)))
    }
    fn selected_preview(&self, selection: SelectedInput) -> Result<LifecyclePlan> {
        let context = self.bounded(self.reconciliation_context())?;
        let service = selection.service();
        let action = selection.action();
        let input = selection.input();
        let (grant,preview,generated)=self.bounded(async {
            let grant=self.selected_grant(&selection).await?;
            let body=json!({"actionId":action.id(),"definitionRevision":grant.definition,"expectedRevision":grant.expected,"input":input});
            let (preview,generated)=wire::envelope::<Preview>(&self.fetch(self.lifecycle_post(service,"preview",body)).await?)?;
            if self.reconciliation_context().await?!=context{return Err(Error::Incomplete)}
            Ok((grant,preview,generated))
        })?;
        let plan = LifecyclePlan {
            endpoint: self.endpoint.clone(),
            context,
            action,
            grant,
            preview,
            input,
            config: None,
            selected: Some(selection),
        };
        plan.check(plan.service_id(), generated)?;
        Ok(plan)
    }
    async fn config_grant(&self, batch: &crate::forms::ConfigBatch) -> Result<Grant> {
        let service = batch.service_id();
        let detail = self.service_detail(service).await?;
        let form = self
            .mutation_form(service, "config-form", crate::forms::ConfigForm::decode)
            .await?;
        available(form.availability())?;
        if !form.revalidate(batch)
            || detail.summary.definition_revision != batch.definition_revision()
            || detail.summary.model_epoch != batch.model_epoch()
        {
            return Err(LifecycleError::Stale);
        }
        Ok(Grant {
            definition: batch.definition_revision().into(),
            expected: batch.definition_revision().into(),
            generation: detail.summary.generation,
            epoch: batch.model_epoch().into(),
        })
    }
    pub fn config_preview(&self, batch: crate::forms::ConfigBatch) -> Result<LifecyclePlan> {
        let service = batch.service_id();
        if !service_id(service) {
            return Err(Error::InvalidResponse.into());
        }
        let context = self.bounded(self.reconciliation_context())?;
        let grant = self.runtime.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(8), self.config_grant(&batch))
                .await
                .map_err(|_| LifecycleError::Core(Error::Timeout))?
        })?;
        let (preview, generated) = self.bounded(async {
            let value = wire::envelope::<Preview>(
                &self
                    .fetch(self.lifecycle_post(service, "config-preview", batch.private_body()))
                    .await?,
            )?;
            if self.reconciliation_context().await? != context {
                return Err(Error::Incomplete);
            }
            Ok(value)
        })?;
        let plan = LifecyclePlan {
            endpoint: self.endpoint.clone(),
            context,
            action: LifecycleAction::ConfigPatch,
            grant,
            preview,
            input: json!({}),
            config: Some(batch),
            selected: None,
        };
        plan.check(plan.service_id(), generated)?;
        Ok(plan)
    }
    pub fn preview(&self, service: &str, action: LifecycleAction) -> Result<LifecyclePlan> {
        if !service_id(service)
            || matches!(
                action,
                LifecycleAction::Install
                    | LifecycleAction::Registration
                    | LifecycleAction::ConfigPatch
                    | LifecycleAction::QueuePlan
                    | LifecycleAction::DeclaredAction
                    | LifecycleAction::SetupStep
                    | LifecycleAction::RemoveRetainData
            )
        {
            return Err(Error::InvalidResponse.into());
        }
        let context = self.bounded(self.reconciliation_context())?;
        let (grant, input) = self.runtime.block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(8),
                self.action_grant(service, action),
            )
            .await
            .map_err(|_| LifecycleError::Core(Error::Timeout))?
        })?;
        let mut body = json!({
            "actionId":action.id(),
            "definitionRevision":grant.definition,
            "expectedRevision":grant.expected,
            "input":input
        });
        if action == LifecycleAction::RecoveryDoctor {
            body.as_object_mut().unwrap().remove("input");
        }
        let (preview, generated) = self.bounded(async {
            let request = self.lifecycle_post(service, "preview", body);
            let preview = wire::envelope::<Preview>(&self.fetch(request).await?)?;
            if self.reconciliation_context().await? != context {
                return Err(Error::Incomplete);
            }
            Ok(preview)
        })?;
        let plan = LifecyclePlan {
            config: None,
            selected: None,
            endpoint: self.endpoint.clone(),
            context,
            action,
            grant,
            preview,
            input,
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
        let (grant, input) = self.runtime.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(8), async {
                if self.reconciliation_context().await? != plan.context {
                    return Err(LifecycleError::Stale);
                }
                let g = if let Some(selected) = &plan.selected {
                    (self.selected_grant(selected).await?, selected.input())
                } else if let Some(batch) = &plan.config {
                    (self.config_grant(batch).await?, json!({}))
                } else {
                    self.action_grant(service, plan.action).await?
                };
                if self.reconciliation_context().await? != plan.context {
                    return Err(LifecycleError::Stale);
                }
                Ok(g)
            })
            .await
            .map_err(|_| LifecycleError::Core(Error::Timeout))?
        })?;
        if grant != plan.grant || input != plan.input {
            return Err(LifecycleError::Stale);
        }
        let mut key = [0u8; 16];
        getrandom::fill(&mut key).map_err(|_| Error::Unavailable)?;
        let mut body = json!({"planId":plan.preview.plan_id,"expectedRevision":plan.grant.expected,"idempotencyKey":format!("{:032x}",u128::from_le_bytes(key))});
        if plan.preview.confirmation.required {
            body["confirmationId"] = json!(plan.preview.confirmation.id);
            body["confirmationResponse"] = json!(response);
        }
        if plan.action == LifecycleAction::RemoveRetainData {
            body["actionId"] = json!(plan.action.id());
            body["confirm"] = json!(true);
        }
        let request = self.lifecycle_post(service, "execute", body);
        plan.fresh()?;
        // Any failure beyond this point may follow a committed operation.
        let submission = self
            .bounded(async {
                let body = self.fetch_status(request, true).await?;
                Ok(wire::envelope::<Submission>(&body)?.0)
            })
            .map_err(|_| LifecycleError::Uncertain)?;
        if submission.kind != "accepted"
            || !submission.operation.valid(service, plan.action)
            || !valid_result(
                submission.result.as_ref(),
                &submission.operation,
                plan.action,
            )
        {
            return Err(LifecycleError::Uncertain);
        }
        self.complete_receipt(LifecycleReceipt {
            endpoint: plan.endpoint,
            context: plan.context,
            action: plan.action,
            operation: submission.operation,
            result: submission.result,
            config_batch: plan.config,
            config_readback: None,
            catalog_identity: None,
            registration_repo: None,
            update_candidate: plan
                .input
                .get("candidateId")
                .and_then(Value::as_str)
                .map(str::to_owned),
            observed: vec![],
            postcondition_error: None,
            cancel_attempted: Default::default(),
        })
    }

    pub fn operation(&self, previous: &LifecycleReceipt) -> Result<LifecycleReceipt> {
        self.complete_receipt(self.poll_receipt(previous)?)
    }
    pub(crate) fn poll_receipt(&self, previous: &LifecycleReceipt) -> Result<LifecycleReceipt> {
        if previous.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let response = self.bounded(async {
            if self.reconciliation_context().await? != previous.context {
                return Err(Error::Incomplete);
            }
            let path = format!("/operations/{}", previous.operation_id());
            let response = wire::envelope::<Readback>(&self.fetch(self.get(&path)).await?)?.0;
            if self.reconciliation_context().await? != previous.context {
                return Err(Error::Incomplete);
            }
            Ok(response)
        })?;
        let op = response.operation;
        let old = &previous.operation;
        if !op.valid(previous.service_id(), previous.action)
            || !valid_result(response.result.as_ref(), &op, previous.action)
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
            result: response.result,
            ..previous.clone()
        })
    }
}
#[cfg(test)]
mod receipt_custody_tests {
    use super::*;
    #[test]
    fn published_terminal_record_does_not_erase_unknown_or_interrupted_custody() {
        for (status, phase, clear) in [
            ("succeeded", "completed", true),
            ("failed", "failed", true),
            ("cancelled", "cancelled", true),
            ("unknown_after_crash", "unknown_after_crash", false),
            ("failed", "interrupted", false),
            ("running", "executing", false),
        ] {
            let operation:Operation=serde_json::from_value(json!({"operationId":"mcp-operation-fixture","actionId":"service_start","serviceId":"app","targets":["app"],"status":status,"phase":phase,"outcome":if status=="running"{Value::Null}else{json!(status)},"correlationId":"correlation","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false})).unwrap();
            assert!(operation.valid("app", LifecycleAction::Start));
            let binding = format!("slrc_{}", "a".repeat(64));
            let context:Context=serde_json::from_value(json!({"instanceBinding":binding,"workspaceBinding":binding,"actorBinding":binding,"clientBinding":binding})).unwrap();
            let receipt = LifecycleReceipt {
                endpoint: "fixture".into(),
                context,
                action: LifecycleAction::Start,
                operation,
                result: None,
                catalog_identity: None,
                registration_repo: None,
                update_candidate: None,
                config_batch: None,
                config_readback: None,
                observed: vec![],
                postcondition_error: None,
                cancel_attempted: Default::default(),
            };
            assert_eq!(receipt.terminal(), status != "running");
            assert_eq!(receipt.settled(), clear, "{status}/{phase}");
        }
    }
    #[test]
    fn synchronous_operation_cancellation_flags_match_reference_refusals() {
        for action in [
            LifecycleAction::Start,
            LifecycleAction::Stop,
            LifecycleAction::Restart,
            LifecycleAction::Configure,
            LifecycleAction::Reload,
            LifecycleAction::Install,
            LifecycleAction::Registration,
            LifecycleAction::RecoveryDoctor,
        ] {
            let mut value = json!({"operationId":"operation","actionId":action.id(),"serviceId":"app","targets":["app"],"status":"queued","phase":"preflight","outcome":null,"correlationId":"correlation","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":true});
            assert!(
                !serde_json::from_value::<Operation>(value.clone())
                    .unwrap()
                    .valid("app", action)
            );
            value["cancellationSupported"] = json!(false);
            assert!(
                serde_json::from_value::<Operation>(value)
                    .unwrap()
                    .valid("app", action)
            );
        }
    }
}

#[path = "cancellation.rs"]
mod cancellation;
pub use cancellation::{CancellationOutcome, CancellationReview, CancellationStatus};

#[path = "retained.rs"]
mod retained;
pub use retained::{
    SavedLegacyObservation, SavedObservation, SavedOperation, SavedRecordError, SavedScope,
};

pub(crate) use retained::SavedRootIdentity;
