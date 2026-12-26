//! Runtime scope has no service identity. Availability and the original actor own a choice.
use super::*;
use crate::{Connection, LifecycleError, connection::Context};
use serde_json::json;
type Outcome<T> = std::result::Result<T, LifecycleError>;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FleetAction {
    StartAll,
    StopAll,
    Reload,
    SetAutostart(bool),
}
impl FleetAction {
    pub fn id(self) -> &'static str {
        match self {
            Self::StartAll => ACTIONS[0],
            Self::StopAll => ACTIONS[1],
            Self::Reload => ACTIONS[2],
            Self::SetAutostart(_) => ACTIONS[3],
        }
    }
    pub fn effect(self) -> &'static str {
        match self {
            Self::StartAll => "start_runtime",
            Self::StopAll => "stop_runtime",
            Self::Reload => "reload_runtime",
            Self::SetAutostart(true) => "enable_autostart",
            Self::SetAutostart(false) => "disable_autostart",
        }
    }
    fn index(self) -> usize {
        match self {
            Self::StartAll => 0,
            Self::StopAll => 1,
            Self::Reload => 2,
            Self::SetAutostart(_) => 3,
        }
    }
}
pub struct FleetSource {
    endpoint: String,
    context: Connection,
    extended: bool,
    source: FleetAvailability,
}
impl FleetSource {
    pub fn availability(&self) -> &FleetAvailability {
        &self.source
    }
    pub fn select(&self, action: FleetAction) -> Result<FleetChoice, Error> {
        let i = action.index();
        let a = &self.source.0;
        if !a.availability.available
            || !a
                .capabilities
                .get(i)
                .is_some_and(|c| c.availability.available)
            || !a.mutation_bindings.get(i).is_some_and(|b| {
                b.availability.available
                    && b.expected_revision.as_deref() == Some(&a.runtime_revision)
            })
            || matches!(action, FleetAction::SetAutostart(_)) && a.startup.is_none()
        {
            return Err(Error::PermissionDenied);
        }
        Ok(FleetChoice {
            endpoint: self.endpoint.clone(),
            context: self.context.clone(),
            extended: self.extended,
            source: self.source.clone(),
            action,
        })
    }
}
pub struct FleetChoice {
    endpoint: String,
    context: Connection,
    extended: bool,
    source: FleetAvailability,
    action: FleetAction,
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
    scope: String,
    action_id: String,
    plan_id: String,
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
pub struct FleetPlan {
    choice: FleetChoice,
    preview: Preview,
}
impl FleetPlan {
    pub fn action(&self) -> FleetAction {
        self.choice.action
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
        &self.preview.expires_at
    }
    fn fresh(&self) -> Result<(), Error> {
        if timestamp(self.expires_at())?
            <= chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        {
            Err(Error::Incomplete)
        } else {
            Ok(())
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Operation {
    scope: String,
    operation_id: String,
    action_id: String,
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
fn target_list(values: &[String]) -> bool {
    let mut seen = HashSet::new();
    values.len() <= 256
        && values
            .iter()
            .all(|id| wire::service_id(id) && seen.insert(id))
}
impl Operation {
    fn valid(&self, action: FleetAction, targets: &[String]) -> bool {
        self.scope == "runtime"
            && self.action_id == action.id()
            && self.targets == targets
            && target_list(&self.targets)
            && wire::id(&self.operation_id)
            && self
                .operation_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            && wire::id(&self.correlation_id)
            && [&self.created_at, &self.updated_at, &self.expires_at]
                .iter()
                .all(|s| timestamp(s).is_ok())
            && self.created_at <= self.updated_at
            && self.created_at <= self.expires_at
            && !self.cancellation_supported
            && crate::lifecycle::operation_state(&self.status, &self.phase, self.outcome.as_deref())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    kind: String,
    #[serde(deserialize_with = "object")]
    operation: Operation,
    #[serde(default)]
    result: Option<()>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Readback {
    #[serde(deserialize_with = "object")]
    operation: Operation,
    #[serde(default)]
    result: Option<()>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetReadback {
    Verified,
    Changed,
    Unavailable,
    NotObservable,
}
#[derive(Clone)]
pub struct FleetReceipt {
    endpoint: String,
    context: Context,
    action: FleetAction,
    operation: Operation,
    readback: FleetReadback,
}
impl FleetReceipt {
    /// Runtime metadata omits service identity and all approved-target/autostart intent.
    pub fn saved_metadata(
        &self,
    ) -> std::result::Result<crate::SavedOperation, crate::SavedRecordError> {
        crate::SavedOperation::emitted(
            &self.operation.operation_id,
            self.action.id(),
            None,
            &self.context,
        )
    }
    pub fn action(&self) -> FleetAction {
        self.action
    }
    pub fn operation_id(&self) -> &str {
        &self.operation.operation_id
    }
    pub fn targets(&self) -> &[String] {
        &self.operation.targets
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
    pub fn settled(&self) -> bool {
        self.terminal() && self.status() != "unknown_after_crash" && self.phase() != "interrupted"
    }
    pub fn readback(&self) -> FleetReadback {
        self.readback
    }
}
impl Client {
    pub fn fleet_source(&self, extended: bool) -> Result<FleetSource, Error> {
        let before = self.connect()?;
        let source = self.bounded(async {
            let path = if extended {
                "/runtime/availability?actions=extended"
            } else {
                "/runtime/availability"
            };
            let bytes = match self.fetch_reply(self.get(path), false, extended).await? {
                Some(bytes) => bytes,
                None => self.fetch(self.get("/runtime/availability")).await?,
            };
            FleetAvailability::decode(&bytes)
        })?;
        let after = self.connect()?;
        if !before.same_context(&after) {
            return Err(Error::Incomplete);
        }
        Ok(FleetSource {
            endpoint: self.endpoint.clone(),
            context: after,
            extended,
            source,
        })
    }
    fn fresh_fleet(&self, choice: &FleetChoice) -> Outcome<()> {
        if choice.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let fresh = self.fleet_source(choice.extended)?;
        let old = &choice.source.0;
        let new = &fresh.source.0;
        let i = choice.action.index();
        if !choice.context.same_context(&fresh.context)
            || old.runtime_revision != new.runtime_revision
            || old.generation != new.generation
            || old.model_epoch != new.model_epoch
            || choice.source.is_extended() != fresh.source.is_extended()
            || choice.source.startup() != fresh.source.startup()
            || !new.availability.available
            || !new.capabilities.get(i).is_some_and(|c| {
                c.availability.available && c.availability == old.capabilities[i].availability
            })
            || !new.mutation_bindings.get(i).is_some_and(|b| {
                b.availability.available
                    && b.expected_revision == old.mutation_bindings[i].expected_revision
            })
        {
            return Err(LifecycleError::Stale);
        }
        Ok(())
    }
    pub fn fleet_preview(&self, choice: FleetChoice) -> Outcome<FleetPlan> {
        self.fresh_fleet(&choice)?;
        let mut body = json!({"actionId":choice.action.id(),"expectedRevision":choice.source.runtime_revision()});
        if let FleetAction::SetAutostart(value) = choice.action {
            body["autostart"] = json!(value);
        }
        let request = self.authorize(
            self.http
                .post(format!("{}/runtime/preview", self.endpoint))
                .header("content-type", "application/json")
                .body(body.to_string()),
        );
        let (p, generated) =
            self.bounded(async { wire::envelope::<Preview>(&self.fetch(request).await?) })?;
        let c = &p.confirmation;
        if p.scope != "runtime"
            || p.action_id != choice.action.id()
            || p.expected_revision != choice.source.runtime_revision()
            || p.generation != choice.source.generation()
            || p.model_epoch != choice.source.model_epoch()
            || !wire::id(&p.plan_id)
            || !target_list(&p.targets)
            || if matches!(choice.action, FleetAction::SetAutostart(_)) {
                !p.targets.is_empty()
            } else {
                p.targets.is_empty()
            }
            || p.effects != [choice.action.effect()]
            || !p.availability.available
            || !c.required
            || !wire::id(&c.id)
            || !wire::action_phrase(choice.action.id(), &c.phrase_key)
            || c.expires_at != p.expires_at
            || timestamp(&p.expires_at)? <= generated
        {
            return Err(Error::InvalidResponse.into());
        }
        self.fresh_fleet(&choice)?;
        let plan = FleetPlan { choice, preview: p };
        plan.fresh()?;
        Ok(plan)
    }
    pub fn fleet_execute(&self, plan: FleetPlan, response: &str) -> Outcome<FleetReceipt> {
        if response != plan.phrase() {
            return Err(LifecycleError::Confirmation);
        }
        plan.fresh()?;
        self.fresh_fleet(&plan.choice)?;
        let mut key = [0; 16];
        getrandom::fill(&mut key).map_err(|_| Error::Unavailable)?;
        let body = json!({"actionId":plan.action().id(),"planId":plan.preview.plan_id,"expectedRevision":plan.preview.expected_revision,"idempotencyKey":format!("{:032x}",u128::from_le_bytes(key)),"confirmationId":plan.preview.confirmation.id,"confirmationResponse":response});
        let request = self.authorize(
            self.http
                .post(format!("{}/runtime/execute", self.endpoint))
                .header("content-type", "application/json")
                .body(body.to_string()),
        );
        plan.fresh()?;
        let sub = self
            .bounded(async {
                wire::envelope::<Submission>(&self.fetch_status(request, true).await?).map(|v| v.0)
            })
            .map_err(|_| LifecycleError::Uncertain)?;
        if sub.kind != "accepted"
            || sub.result.is_some()
            || !sub.operation.valid(plan.action(), plan.targets())
        {
            return Err(LifecycleError::Uncertain);
        }
        Ok(self.fleet_readback(FleetReceipt {
            endpoint: self.endpoint.clone(),
            context: plan.choice.context.custody_context().clone(),
            action: plan.action(),
            operation: sub.operation,
            readback: FleetReadback::Unavailable,
        }))
    }
    fn fleet_readback(&self, mut r: FleetReceipt) -> FleetReceipt {
        if r.status() == "succeeded" {
            r.readback = if r.action == FleetAction::Reload {
                FleetReadback::NotObservable
            } else {
                let observed = self.bounded(async {
                    if self.reconciliation_context().await? != r.context {
                        return Err(Error::Incomplete);
                    }
                    let valid = match r.action {
                        FleetAction::SetAutostart(value) => {
                            FleetAvailability::decode(
                                &self
                                    .fetch(self.get("/runtime/availability?actions=extended"))
                                    .await?,
                            )?
                            .startup()
                            .ok_or(Error::Incomplete)?
                                == value
                        }
                        FleetAction::StartAll | FleetAction::StopAll => {
                            let rows = self.inventory().await?;
                            r.targets().iter().all(|id| {
                                rows.iter().any(|s| {
                                    s.service_id == *id
                                        && s.running
                                            == if r.action == FleetAction::StartAll {
                                                "yes"
                                            } else {
                                                "no"
                                            }
                                })
                            })
                        }
                        FleetAction::Reload => unreachable!(),
                    };
                    if self.reconciliation_context().await? != r.context {
                        return Err(Error::Incomplete);
                    }
                    Ok(valid)
                });
                match observed {
                    Ok(true) => FleetReadback::Verified,
                    Ok(false) => FleetReadback::Changed,
                    Err(_) => FleetReadback::Unavailable,
                }
            };
        }
        r
    }
    /// A fresh preview only. Starting requires another explicit confirmation.
    pub fn fleet_restart_start(&self, stopped: &FleetReceipt) -> Outcome<FleetPlan> {
        if stopped.endpoint != self.endpoint
            || stopped.action != FleetAction::StopAll
            || !stopped.settled()
            || stopped.status() != "succeeded"
            || stopped.readback() != FleetReadback::Verified
        {
            return Err(LifecycleError::Stale);
        }
        let read = self.fleet_operation(stopped)?;
        if read.status() != "succeeded" || read.readback() != FleetReadback::Verified {
            return Err(LifecycleError::Stale);
        }
        let fresh = self.fleet_source(true)?;
        if fresh.context.custody_context() != &stopped.context {
            return Err(LifecycleError::Stale);
        }
        self.fleet_preview(fresh.select(FleetAction::StartAll)?)
    }
    pub fn fleet_operation(&self, previous: &FleetReceipt) -> Outcome<FleetReceipt> {
        if previous.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let read = self.bounded(async {
            if self.reconciliation_context().await? != previous.context {
                return Err(Error::Incomplete);
            }
            let bytes = self
                .fetch(self.get(&format!("/operations/{}", previous.operation_id())))
                .await?;
            let r = wire::envelope::<Readback>(&bytes)?.0;
            if self.reconciliation_context().await? != previous.context {
                return Err(Error::Incomplete);
            }
            Ok(r)
        })?;
        let op = read.operation;
        let old = &previous.operation;
        if read.result.is_some()
            || !op.valid(previous.action, previous.targets())
            || op.operation_id != old.operation_id
            || op.correlation_id != old.correlation_id
            || op.created_at != old.created_at
            || op.updated_at < old.updated_at
            || previous.terminal() && op.outcome != old.outcome
        {
            return Err(Error::InvalidResponse.into());
        }
        Ok(self.fleet_readback(FleetReceipt {
            operation: op,
            ..previous.clone()
        }))
    }
}

// Recovered metadata contains no startup intent or prior target roster. Validate
// only the authoritative operation; never synthesize a choice or effect readback.
pub(crate) fn saved_runtime_observation(
    bytes: &[u8],
    id: &str,
    action_id: &str,
) -> Result<(String, String, bool, crate::lifecycle::SavedRootIdentity), Error> {
    let action = match action_id {
        "runtime_start_all" => FleetAction::StartAll,
        "runtime_stop_all" => FleetAction::StopAll,
        "runtime_reload" => FleetAction::Reload,
        "runtime_set_autostart" => FleetAction::SetAutostart(false),
        _ => return Err(Error::InvalidResponse),
    };
    let r = wire::envelope::<Readback>(bytes)?.0;
    let op = r.operation;
    if r.result.is_some() || op.operation_id != id || !op.valid(action, &op.targets) {
        return Err(Error::InvalidResponse);
    }
    let settled =
        op.outcome.is_some() && op.status != "unknown_after_crash" && op.phase != "interrupted";
    Ok((
        op.status,
        op.phase,
        settled,
        crate::lifecycle::SavedRootIdentity {
            correlation_id: op.correlation_id,
            created_at: op.created_at,
            updated_at: op.updated_at,
            outcome: op.outcome,
        },
    ))
}

#[cfg(test)]
mod metadata_emission_tests {
    use super::*;
    #[test]
    fn runtime_metadata_omits_roster_and_autostart_choice_and_cannot_gain_service_scope() {
        for action in [
            FleetAction::StartAll,
            FleetAction::StopAll,
            FleetAction::Reload,
            FleetAction::SetAutostart(false),
            FleetAction::SetAutostart(true),
        ] {
            let binding = format!("slrc_{}", "a".repeat(64));
            let context:Context=serde_json::from_value(json!({"instanceBinding":binding,"workspaceBinding":binding,"actorBinding":binding,"clientBinding":binding})).unwrap();
            let targets = vec!["private-roster".to_owned()];
            let operation:Operation=serde_json::from_value(json!({"scope":"runtime","operationId":"runtime-root","actionId":action.id(),"targets":targets,"status":"running","phase":"executing","outcome":null,"correlationId":"PRIVATE-CORRELATION","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false})).unwrap();
            assert!(operation.valid(action, &targets));
            let receipt = FleetReceipt {
                endpoint: "PRIVATE-ENDPOINT".into(),
                context,
                action,
                operation,
                readback: FleetReadback::Unavailable,
            };
            let saved = receipt.saved_metadata().unwrap();
            let raw = saved.original_record_bytes();
            let value: serde_json::Value = serde_json::from_slice(raw).unwrap();
            let keys: std::collections::BTreeSet<_> = value
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(
                keys,
                ["version", "operationId", "scope", "actionId", "context"]
                    .into_iter()
                    .collect()
            );
            assert_eq!(saved.scope(), crate::SavedScope::Runtime);
            assert_eq!(saved.service_id(), None);
            assert_eq!(saved.action_id(), Some(action.id()));
            assert!(!String::from_utf8_lossy(raw).contains("PRIVATE-"));
            assert!(!String::from_utf8_lossy(raw).contains("private-roster"));
        }
    }
}
