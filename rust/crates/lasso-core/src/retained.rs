//! Compatible metadata-only retained-record codec. Decoding confers no authority.
use super::Context;
use serde::Deserialize;
use serde_json::{Number, Value};
use std::{error::Error as StdError, fmt};
const SERVICE: &[&str] = &[
    "service_start",
    "service_stop",
    "service_restart",
    "service_reload",
    "service_install",
    "service_configure",
    "update_check",
    "update_download",
    "setup_step_run",
    "update_install",
    "declared_action_run",
    "service_remove_retain_data",
    "config_patch",
    "queue_plan_execute",
    "service_registration",
    "service_recovery_doctor",
];
const RUNTIME: &[&str] = &[
    "runtime_start_all",
    "runtime_stop_all",
    "runtime_reload",
    "runtime_set_autostart",
];
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct V3 {
    version: Number,
    operation_id: String,
    #[serde(default)]
    service_id: String,
    #[serde(default)]
    scope: String,
    action_id: String,
    context: Context,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct V2 {
    version: Number,
    operation_id: String,
    connection_name: String,
    reconciliation_context: String,
}
#[derive(Clone)]
enum Record {
    Current(V3),
    Legacy(V2),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedScope {
    Legacy,
    Service,
    Runtime,
}
#[derive(Clone)]
pub struct SavedOperation {
    original: Vec<u8>,
    record: Record,
}
pub struct SavedRecordError {
    cause: Option<PrivateDecodeCause>,
}
struct PrivateDecodeCause {
    _cause: serde_json::Error,
}
impl fmt::Display for PrivateDecodeCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Retained metadata decoding failed")
    }
}
impl fmt::Debug for PrivateDecodeCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateDecodeCause")
    }
}
impl StdError for PrivateDecodeCause {}
impl fmt::Debug for SavedRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InvalidRetainedRecord")
    }
}
impl fmt::Display for SavedRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Invalid retained operation metadata")
    }
}
impl StdError for SavedRecordError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.cause.as_ref().map(|e| e as &dyn StdError)
    }
}
impl fmt::Debug for SavedOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private retained operation]")
    }
}
fn bad() -> SavedRecordError {
    SavedRecordError { cause: None }
}
// Match Go's metadata identity/display admission. These strings are never URLs.
fn display(s: &str) -> bool {
    s.len() <= 128 && !s.chars().any(char::is_control)
}
fn id(s: &str) -> bool {
    !s.is_empty() && display(s)
}
impl SavedOperation {
    pub(crate) fn emitted(
        operation: &str,
        action: &str,
        service: Option<&str>,
        context: &Context,
    ) -> Result<Self, SavedRecordError> {
        let mut raw = serde_json::json!({"version":3,"operationId":operation,"actionId":action,"context":context});
        if let Some(service) = service {
            raw["serviceId"] = serde_json::json!(service)
        } else {
            raw["scope"] = serde_json::json!("runtime")
        }
        let bytes = serde_json::to_vec(&raw).map_err(|cause| SavedRecordError {
            cause: Some(PrivateDecodeCause { _cause: cause }),
        })?;
        Self::decode(&bytes)
    }
    /// Identity equality only. Existing byte spelling is not a migration grant.
    pub fn same_owner(&self, other: &Self) -> bool {
        match (&self.record, &other.record) {
            (Record::Current(a), Record::Current(b)) => {
                a.operation_id == b.operation_id
                    && a.service_id == b.service_id
                    && a.scope == b.scope
                    && a.action_id == b.action_id
                    && a.context == b.context
            }
            (Record::Legacy(a), Record::Legacy(b)) => {
                a.operation_id == b.operation_id
                    && a.connection_name == b.connection_name
                    && a.reconciliation_context == b.reconciliation_context
            }
            _ => false,
        }
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, SavedRecordError> {
        if bytes.is_empty() || bytes.len() > 4096 {
            return Err(bad());
        }
        let value: Value = serde_json::from_slice(bytes).map_err(|cause| SavedRecordError {
            cause: Some(PrivateDecodeCause { _cause: cause }),
        })?;
        crate::forms::validate_private_wire(bytes).map_err(|_| bad())?;
        let object = value.as_object().ok_or_else(bad)?;
        let version = object
            .get("version")
            .and_then(Value::as_f64)
            .ok_or_else(bad)?;
        let record = if version == 3.0 {
            let raw: V3 = serde_json::from_slice(bytes).map_err(|cause| SavedRecordError {
                cause: Some(PrivateDecodeCause { _cause: cause }),
            })?;
            let runtime = object.contains_key("scope");
            if raw.version.as_f64() != Some(3.0)
                || !id(&raw.operation_id)
                || !raw.context.valid()
                || if runtime {
                    raw.scope != "runtime"
                        || object.contains_key("serviceId")
                        || !RUNTIME.contains(&raw.action_id.as_str())
                } else {
                    !object.contains_key("serviceId")
                        || !crate::wire::service_id(&raw.service_id)
                        || !SERVICE.contains(&raw.action_id.as_str())
                }
            {
                return Err(bad());
            }
            Record::Current(raw)
        } else if version == 2.0 {
            let raw: V2 = serde_json::from_slice(bytes).map_err(|cause| SavedRecordError {
                cause: Some(PrivateDecodeCause { _cause: cause }),
            })?;
            if raw.version.as_f64() != Some(2.0)
                || !id(&raw.operation_id)
                || !id(&raw.connection_name)
                || !raw
                    .reconciliation_context
                    .strip_prefix("slrc1_")
                    .is_some_and(|s| {
                        s.len() == 64
                            && s.bytes()
                                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
                    })
            {
                return Err(bad());
            }
            Record::Legacy(raw)
        } else {
            return Err(bad());
        };
        Ok(Self {
            original: bytes.to_vec(),
            record,
        })
    }
    pub fn original_record_bytes(&self) -> &[u8] {
        &self.original
    }
    pub fn is_legacy(&self) -> bool {
        matches!(self.record, Record::Legacy(_))
    }
    pub fn operation_id(&self) -> &str {
        match &self.record {
            Record::Current(v) => &v.operation_id,
            Record::Legacy(v) => &v.operation_id,
        }
    }
    pub fn action_id(&self) -> Option<&str> {
        match &self.record {
            Record::Current(v) => Some(&v.action_id),
            Record::Legacy(_) => None,
        }
    }
    pub fn service_id(&self) -> Option<&str> {
        match &self.record {
            Record::Current(v) if v.scope.is_empty() => Some(&v.service_id),
            _ => None,
        }
    }
    pub fn scope(&self) -> SavedScope {
        match &self.record {
            Record::Legacy(_) => SavedScope::Legacy,
            Record::Current(v) if v.scope == "runtime" => SavedScope::Runtime,
            Record::Current(_) => SavedScope::Service,
        }
    }
    pub fn legacy_connection_name(&self) -> Option<&str> {
        match &self.record {
            Record::Legacy(v) => Some(&v.connection_name),
            _ => None,
        }
    }
}

/// An authoritative root observation, without the original private intent.
/// It grants no submission, cancellation, clearing or postcondition authority.
pub(crate) struct SavedRootIdentity {
    pub(crate) correlation_id: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) outcome: Option<String>,
}
pub struct SavedObservation {
    endpoint: String,
    context: Context,
    identity: SavedRootIdentity,
    operation_id: String,
    scope: SavedScope,
    action_id: String,
    service_id: Option<String>,
    status: String,
    phase: String,
    settled: bool,
}
impl fmt::Debug for SavedObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SavedObservation")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}
impl SavedObservation {
    pub fn operation_id(&self) -> &str {
        &self.operation_id
    }
    pub fn scope(&self) -> SavedScope {
        self.scope
    }
    pub fn action_id(&self) -> &str {
        &self.action_id
    }
    pub fn service_id(&self) -> Option<&str> {
        self.service_id.as_deref()
    }
    pub fn status(&self) -> &str {
        &self.status
    }
    pub fn phase(&self) -> &str {
        &self.phase
    }
    pub fn settled(&self) -> bool {
        self.settled
    }
}
fn path_segment(id: &str) -> Result<String, crate::Error> {
    if matches!(id, "." | "..") {
        return Err(crate::Error::Configuration);
    }
    Ok(id
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~:$&+=@".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect())
}
impl crate::Client {
    /// Reads only the original V3 root, with the saved actor context on both sides.
    /// Legacy records remain preserved; this method performs no file access.
    pub fn saved_operation(
        &self,
        saved: &SavedOperation,
    ) -> Result<SavedObservation, crate::Error> {
        use crate::Error;
        let Record::Current(record) = &saved.record else {
            return Err(Error::Unsupported);
        };
        let path = format!("/operations/{}", path_segment(&record.operation_id)?);
        let bytes = self.bounded(async {
            if self.reconciliation_context().await? != record.context {
                return Err(Error::Incomplete);
            }
            let bytes = self.fetch(self.get(&path)).await?;
            if self.reconciliation_context().await? != record.context {
                return Err(Error::Incomplete);
            }
            Ok(bytes)
        })?;
        self.saved_observation_bytes(saved, &bytes)
    }
    fn saved_observation_bytes(
        &self,
        saved: &SavedOperation,
        bytes: &[u8],
    ) -> Result<SavedObservation, crate::Error> {
        use crate::Error;
        let Record::Current(record) = &saved.record else {
            return Err(Error::Unsupported);
        };
        let (status, phase, settled, identity) = if saved.scope() == SavedScope::Runtime {
            crate::forms::saved_runtime_observation(bytes, &record.operation_id, &record.action_id)?
        } else {
            use super::LifecycleAction::*;
            let actions = [
                Start,
                Stop,
                Restart,
                Reload,
                Install,
                Configure,
                UpdateCheck,
                UpdateDownload,
                SetupStep,
                UpdateInstall,
                DeclaredAction,
                RemoveRetainData,
                ConfigPatch,
                QueuePlan,
                Registration,
                RecoveryDoctor,
            ];
            let action = actions
                .into_iter()
                .find(|a| a.id() == record.action_id)
                .ok_or(Error::InvalidResponse)?;
            let r = crate::wire::envelope::<super::Readback>(bytes)?.0;
            let op = r.operation;
            if op.operation_id != record.operation_id
                || !op.valid(&record.service_id, action)
                || !super::valid_result(r.result.as_ref(), &op, action)
            {
                return Err(Error::InvalidResponse);
            }
            let settled = op.outcome.is_some()
                && op.status != "unknown_after_crash"
                && op.phase != "interrupted";
            (
                op.status,
                op.phase,
                settled,
                SavedRootIdentity {
                    correlation_id: op.correlation_id,
                    created_at: op.created_at,
                    updated_at: op.updated_at,
                    outcome: op.outcome,
                },
            )
        };
        Ok(SavedObservation {
            endpoint: self.endpoint.clone(),
            context: record.context.clone(),
            identity,
            operation_id: record.operation_id.clone(),
            scope: saved.scope(),
            action_id: record.action_id.clone(),
            service_id: saved.service_id().map(str::to_owned),
            status,
            phase,
            settled,
        })
    }
}

impl crate::Client {
    /// Follows the same root while rejecting changes to its immutable identity
    /// and regressions of the previously observed authoritative terminal outcome.
    pub fn saved_operation_follow(
        &self,
        saved: &SavedOperation,
        previous: &SavedObservation,
    ) -> Result<SavedObservation, crate::Error> {
        use crate::Error;
        let Record::Current(record) = &saved.record else {
            return Err(Error::Unsupported);
        };
        if previous.endpoint != self.endpoint
            || previous.context != record.context
            || previous.operation_id() != saved.operation_id()
            || previous.scope() != saved.scope()
            || Some(previous.action_id()) != saved.action_id()
            || previous.service_id() != saved.service_id()
        {
            return Err(Error::Incomplete);
        }
        let fresh = self.saved_operation(saved)?;
        let old = &previous.identity;
        let new = &fresh.identity;
        if new.correlation_id != old.correlation_id
            || new.created_at != old.created_at
            || new.updated_at < old.updated_at
            || old.outcome.is_some() && new.outcome != old.outcome
        {
            return Err(Error::InvalidResponse);
        }
        Ok(fresh)
    }
}

impl super::LifecycleReceipt {
    /// Metadata only; acceptance does not authorize automatic local cleanup.
    pub fn saved_metadata(&self) -> Result<SavedOperation, SavedRecordError> {
        SavedOperation::emitted(
            &self.operation.operation_id,
            &self.action.id(),
            Some(&self.operation.service_id),
            &self.context,
        )
    }
}

/// Read-only legacy recovery and a proposal; no local migration or clear authority.
pub struct SavedLegacyObservation {
    metadata: SavedOperation,
    observation: SavedObservation,
}
impl fmt::Debug for SavedLegacyObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private legacy recovery proposal]")
    }
}
impl SavedLegacyObservation {
    pub fn into_parts(self) -> (SavedOperation, SavedObservation) {
        (self.metadata, self.observation)
    }
    pub fn migration_proposal(&self) -> &SavedOperation {
        &self.metadata
    }
    pub fn observation(&self) -> &SavedObservation {
        &self.observation
    }
}
impl crate::Client {
    pub fn saved_legacy_operation(
        &self,
        saved: &SavedOperation,
        connection_name: &str,
    ) -> Result<SavedLegacyObservation, crate::Error> {
        use crate::Error;
        let Record::Legacy(legacy) = &saved.record else {
            return Err(Error::Unsupported);
        };
        if connection_name != legacy.connection_name {
            return Err(Error::Incomplete);
        }
        let path = format!("/operations/{}", path_segment(&legacy.operation_id)?);
        let (bytes, context) = self.bounded(async {
            let context = self.reconciliation_context().await?;
            if context.legacy_digest()? != legacy.reconciliation_context {
                return Err(Error::Incomplete);
            }
            let bytes = self.fetch(self.get(&path)).await?;
            if self.reconciliation_context().await? != context {
                return Err(Error::Incomplete);
            }
            Ok((bytes, context))
        })?;
        let envelope = crate::wire::envelope::<Value>(&bytes)?.0;
        let operation = envelope
            .get("operation")
            .and_then(Value::as_object)
            .ok_or(Error::InvalidResponse)?;
        let action = operation
            .get("actionId")
            .and_then(Value::as_str)
            .ok_or(Error::InvalidResponse)?;
        let service = match operation.get("scope") {
            Some(Value::String(scope)) if scope == "runtime" => None,
            None => Some(
                operation
                    .get("serviceId")
                    .and_then(Value::as_str)
                    .ok_or(Error::InvalidResponse)?,
            ),
            _ => return Err(Error::InvalidResponse),
        };
        let metadata = SavedOperation::emitted(&legacy.operation_id, action, service, &context)
            .map_err(|_| Error::InvalidResponse)?;
        let observation = self.saved_observation_bytes(&metadata, &bytes)?;
        Ok(SavedLegacyObservation {
            metadata,
            observation,
        })
    }
}

#[cfg(test)]
mod metadata_emission_tests {
    use super::*;
    use crate::lifecycle::{LifecycleAction as Action, LifecycleReceipt, Operation};
    fn context() -> Context {
        let binding = format!("slrc_{}", "a".repeat(64));
        serde_json::from_value(serde_json::json!({"instanceBinding":binding,"workspaceBinding":binding,"actorBinding":binding,"clientBinding":binding})).unwrap()
    }
    #[test]
    fn accepted_service_receipts_emit_only_closed_identity_and_context_for_all_actions() {
        for action in [
            Action::Start,
            Action::Stop,
            Action::Restart,
            Action::Configure,
            Action::Reload,
            Action::ConfigPatch,
            Action::QueuePlan,
            Action::DeclaredAction,
            Action::SetupStep,
            Action::RecoveryDoctor,
            Action::RemoveRetainData,
            Action::Install,
            Action::Registration,
            Action::UpdateCheck,
            Action::UpdateDownload,
            Action::UpdateInstall,
        ] {
            let operation:Operation=serde_json::from_value(serde_json::json!({"operationId":"accepted-root","actionId":action.id(),"serviceId":"app","targets":["app"],"status":"running","phase":"executing","outcome":null,"correlationId":"PRIVATE-CORRELATION","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false})).unwrap();
            assert!(operation.valid("app", action));
            let receipt = LifecycleReceipt {
                cancel_attempted: Default::default(),
                endpoint: "PRIVATE-ENDPOINT".into(),
                context: context(),
                action,
                operation,
                result: None,
                catalog_identity: Some(("PRIVATE-CATALOG".into(), "PRIVATE-REVISION".into())),
                registration_repo: Some("PRIVATE-REPOSITORY".into()),
                update_candidate: Some("PRIVATE-CANDIDATE".into()),
                config_batch: None,
                config_readback: None,
                observed: vec!["PRIVATE-POSTCONDITION".into()],
                postcondition_error: None,
            };
            let saved = receipt.saved_metadata().unwrap();
            let raw = saved.original_record_bytes();
            let value: Value = serde_json::from_slice(raw).unwrap();
            let keys: std::collections::BTreeSet<_> = value
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(
                keys,
                ["actionId", "context", "operationId", "serviceId", "version"]
                    .into_iter()
                    .collect()
            );
            assert!(!String::from_utf8_lossy(raw).contains("PRIVATE-"));
            assert_eq!(saved.scope(), SavedScope::Service);
            assert_eq!(saved.action_id(), Some(action.id().as_str()));
            assert_eq!(saved.service_id(), Some("app"));
            assert!(saved.same_owner(&saved.clone()));
        }
    }
    #[test]
    fn same_decoded_owner_preserves_spelling_but_never_upgrades_legacy_or_other_context() {
        let saved =
            SavedOperation::emitted("root", "service_start", Some("app"), &context()).unwrap();
        let raw = String::from_utf8(saved.original_record_bytes().to_vec())
            .unwrap()
            .replace("\"version\":3", "\"version\":3.0");
        let spelled = SavedOperation::decode(raw.as_bytes()).unwrap();
        assert!(saved.same_owner(&spelled));
        assert_eq!(spelled.original_record_bytes(), raw.as_bytes());
        let mut value: Value = serde_json::from_slice(saved.original_record_bytes()).unwrap();
        for field in ["operationId", "serviceId", "actionId"] {
            let mut other = value.clone();
            other[field] = serde_json::json!(match field {
                "operationId" => "other-root",
                "serviceId" => "other",
                _ => "service_stop",
            });
            assert!(
                !saved.same_owner(
                    &SavedOperation::decode(&serde_json::to_vec(&other).unwrap()).unwrap()
                )
            )
        }
        value["context"]["actorBinding"] = serde_json::json!(format!("slrc_{}", "b".repeat(64)));
        assert!(
            !saved
                .same_owner(&SavedOperation::decode(&serde_json::to_vec(&value).unwrap()).unwrap())
        );
        let legacy = serde_json::json!({"version":2,"operationId":"root","connectionName":"local","reconciliationContext":format!("slrc1_{}","a".repeat(64))});
        let legacy = SavedOperation::decode(&serde_json::to_vec(&legacy).unwrap()).unwrap();
        assert!(!saved.same_owner(&legacy));
        assert!(legacy.same_owner(&legacy.clone()));
    }
}
