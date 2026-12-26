//! Redacted history sources and single-consumption restore custody.
use crate::{
    Client, Error, LifecycleAction, LifecycleError,
    connection::Context,
    wire::{self, object, rows, timestamp},
};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;
type Result<T> = std::result::Result<T, Error>;
fn hash(v: &str) -> bool {
    v.len() == 64
        && v.bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}
fn revision(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 128
        && v.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
fn display(v: &str, n: usize) -> bool {
    v.chars().count() <= n && !v.chars().any(char::is_control)
}
fn text(v: &str, n: usize) -> bool {
    v.chars().count() <= n
        && !v
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigRevision {
    pub revision_id: String,
    pub created_at: String,
    pub actor: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub reason: Option<String>,
    pub previous_hash: String,
    pub current_hash: String,
    pub validation_status: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BackupPage {
    #[serde(deserialize_with = "Option::deserialize")]
    next_cursor: Option<String>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigBackups {
    service_id: String,
    #[serde(deserialize_with = "rows")]
    revisions: Vec<ConfigRevision>,
    #[serde(deserialize_with = "object")]
    page: BackupPage,
    current_hash: String,
}
impl ConfigBackups {
    pub fn decode(bytes: &[u8], service: &str) -> Result<Self> {
        if bytes.len() > 262_144 {
            return Err(Error::InvalidResponse);
        }
        let v = wire::envelope::<Self>(bytes)?.0;
        let mut seen = HashSet::new();
        if v.service_id != service
            || !hash(&v.current_hash)
            || v.revisions.len() > 25
            || v.page.next_cursor.as_deref().is_some_and(|v| !wire::id(v))
            || !v.revisions.iter().all(|r| {
                revision(&r.revision_id)
                    && seen.insert(&r.revision_id)
                    && timestamp(&r.created_at).is_ok()
                    && display(&r.actor, 128)
                    && r.reason.as_deref().is_none_or(|v| display(v, 512))
                    && hash(&r.previous_hash)
                    && hash(&r.current_hash)
                    && matches!(r.validation_status.as_str(), "valid" | "invalid")
            })
        {
            return Err(Error::InvalidResponse);
        }
        Ok(v)
    }
    pub fn revisions(&self) -> &[ConfigRevision] {
        &self.revisions
    }
    pub fn current_hash(&self) -> &str {
        &self.current_hash
    }
    pub fn next_cursor(&self) -> Option<&str> {
        self.page.next_cursor.as_deref()
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigDiffLine {
    pub kind: String,
    pub text: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigDiff {
    service_id: String,
    revision_id: String,
    backup_hash: String,
    current_hash: String,
    #[serde(deserialize_with = "rows")]
    pub lines: Vec<ConfigDiffLine>,
    pub truncated: bool,
}
impl ConfigDiff {
    pub fn decode(bytes: &[u8], service: &str, rev: &str) -> Result<Self> {
        if bytes.len() > 262_144 {
            return Err(Error::InvalidResponse);
        }
        let v = wire::envelope::<Self>(bytes)?.0;
        if v.service_id != service
            || v.revision_id != rev
            || !revision(rev)
            || !hash(&v.backup_hash)
            || !hash(&v.current_hash)
            || v.lines.len() > 400
            || !v.lines.iter().all(|l| {
                matches!(l.kind.as_str(), "context" | "added" | "removed") && text(&l.text, 4096)
            })
        {
            return Err(Error::InvalidResponse);
        }
        Ok(v)
    }
    pub fn backup_hash(&self) -> &str {
        &self.backup_hash
    }
    pub fn current_hash(&self) -> &str {
        &self.current_hash
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DriftSummary {
    pub total: u32,
    pub drifted: u32,
    pub unchanged: u32,
    pub changed: u32,
    pub missing: u32,
    pub unmanaged: u32,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DriftFile {
    pub path: String,
    pub status: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub desired_hash: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub current_hash: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub desired_size: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub current_size: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub desired_preview: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub current_preview: Option<String>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigDrift {
    service_id: String,
    pub checked_at: String,
    pub configured: bool,
    #[serde(deserialize_with = "object")]
    pub summary: DriftSummary,
    #[serde(deserialize_with = "rows")]
    pub files: Vec<DriftFile>,
}
impl ConfigDrift {
    pub fn decode(bytes: &[u8], service: &str) -> Result<Self> {
        if bytes.len() > 262_144 {
            return Err(Error::InvalidResponse);
        }
        let v = wire::envelope::<Self>(bytes)?.0;
        let s = &v.summary;
        let sum = u64::from(s.changed) + u64::from(s.missing) + u64::from(s.unmanaged);
        if v.service_id != service
            || timestamp(&v.checked_at).is_err()
            || v.files.len() > 2048
            || sum != u64::from(s.drifted)
            || sum + u64::from(s.unchanged) != u64::from(s.total)
            || !v.files.iter().all(|f| {
                !f.path.is_empty()
                    && display(&f.path, 512)
                    && matches!(
                        f.status.as_str(),
                        "unchanged" | "changed" | "missing" | "unmanaged"
                    )
                    && [&f.desired_hash, &f.current_hash]
                        .iter()
                        .all(|v| v.as_deref().is_none_or(hash))
                    && [f.desired_size, f.current_size]
                        .iter()
                        .all(|v| v.is_none_or(|n| n <= 1 << 30))
                    && [&f.desired_preview, &f.current_preview]
                        .iter()
                        .all(|v| v.as_deref().is_none_or(|s| text(s, 1024)))
            })
        {
            return Err(Error::InvalidResponse);
        }
        Ok(v)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RestoreConfirmation {
    required: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    id: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    phrase_key: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RestoreSummary {
    added: u32,
    removed: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RestorePreview {
    plan_id: String,
    expected_revision: String,
    revision_id: String,
    backup_hash: String,
    current_hash: String,
    #[serde(deserialize_with = "object")]
    diff_summary: RestoreSummary,
    #[serde(deserialize_with = "object")]
    confirmation: RestoreConfirmation,
    expires_at: String,
}
/// Not Clone, Debug or Serialize: dispatch consumes this exact source-bound plan.
pub struct ConfigRestorePlan {
    endpoint: String,
    context: Context,
    service: String,
    preview: RestorePreview,
}
impl ConfigRestorePlan {
    pub fn service_id(&self) -> &str {
        &self.service
    }
    pub fn targets(&self) -> &[String] {
        std::slice::from_ref(&self.service)
    }
    pub fn expires_at(&self) -> &str {
        &self.preview.expires_at
    }
    pub fn backup_hash(&self) -> &str {
        &self.preview.backup_hash
    }
    pub fn current_hash(&self) -> &str {
        &self.preview.current_hash
    }

    pub fn phrase(&self) -> &str {
        self.preview
            .confirmation
            .phrase_key
            .as_deref()
            .unwrap_or("")
    }
    pub fn revision_id(&self) -> &str {
        &self.preview.revision_id
    }
    pub fn diff_summary(&self) -> (u32, u32) {
        (
            self.preview.diff_summary.added,
            self.preview.diff_summary.removed,
        )
    }
    fn fresh(&self) -> std::result::Result<(), LifecycleError> {
        if timestamp(&self.preview.expires_at)?
            <= chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        {
            Err(LifecycleError::Stale)
        } else {
            Ok(())
        }
    }
}
#[derive(Clone)]
pub struct ConfigRestoreReceipt {
    receipt: crate::LifecycleReceipt,
    backup_hash: String,
    verified: Option<bool>,
}
impl ConfigRestoreReceipt {
    pub fn saved_metadata(
        &self,
    ) -> std::result::Result<crate::SavedOperation, crate::SavedRecordError> {
        self.receipt.saved_metadata()
    }
    pub fn service_id(&self) -> &str {
        self.receipt.service_id()
    }
    pub fn operation_id(&self) -> &str {
        self.receipt.operation_id()
    }
    pub fn phase(&self) -> &str {
        self.receipt.phase()
    }
    pub fn targets(&self) -> &[String] {
        self.receipt.targets()
    }

    pub fn status(&self) -> &str {
        self.receipt.status()
    }
    pub fn terminal(&self) -> bool {
        self.receipt.terminal()
    }
    pub fn settled(&self) -> bool {
        self.receipt.settled()
    }
    pub fn hash_verified(&self) -> Option<bool> {
        self.verified
    }
}
impl Client {
    pub fn restore_saved_cleanup(
        &self,
        previous: &ConfigRestoreReceipt,
    ) -> std::result::Result<Option<crate::SavedCleanup>, LifecycleError> {
        let receipt = self.config_restore_operation(previous)?;
        if !receipt.settled()
            || receipt.status() != "succeeded"
            || receipt.hash_verified() != Some(true)
        {
            return Ok(None);
        }
        self.cleanup_permit(
            receipt
                .saved_metadata()
                .map_err(|_| LifecycleError::Core(Error::InvalidResponse))?,
            crate::CleanupBasis::BoundProjection,
        )
    }
    fn history_path(service: &str, tail: &str) -> Result<String> {
        if !wire::service_id(service) {
            return Err(Error::InvalidResponse);
        }
        Ok(format!("/services/{service}/config/{tail}"))
    }
    pub fn config_backups(&self, service: &str, cursor: Option<&str>) -> Result<ConfigBackups> {
        if cursor.is_some_and(|v| !wire::id(v)) {
            return Err(Error::InvalidResponse);
        }
        let mut path = Self::history_path(service, "backups")?;
        path.push_str("?limit=25");
        if let Some(c) = cursor {
            path.push_str("&cursor=");
            path.push_str(&c.bytes().map(|b| format!("%{b:02X}")).collect::<String>())
        }
        self.bounded(async { ConfigBackups::decode(&self.fetch(self.get(&path)).await?, service) })
    }
    pub fn config_diff(&self, service: &str, rev: &str) -> Result<ConfigDiff> {
        if !revision(rev) {
            return Err(Error::InvalidResponse);
        }
        let path = Self::history_path(service, &format!("backups/{rev}/diff"))?;
        self.bounded(async {
            ConfigDiff::decode(&self.fetch(self.get(&path)).await?, service, rev)
        })
    }
    pub fn config_drift(&self, service: &str) -> Result<ConfigDrift> {
        let path = Self::history_path(service, "drift")?;
        self.bounded(async { ConfigDrift::decode(&self.fetch(self.get(&path)).await?, service) })
    }
    pub fn config_restore_preview(
        &self,
        service: &str,
        rev: &str,
    ) -> std::result::Result<ConfigRestorePlan, LifecycleError> {
        if !revision(rev) || !wire::service_id(service) {
            return Err(Error::InvalidResponse.into());
        }
        let context = self.bounded(self.reconciliation_context())?;
        let (preview, generated) = self.bounded(async {
            let detail = self.service_detail(service).await?;
            let form = self
                .mutation_form(service, "config-form", super::ConfigForm::decode)
                .await?;
            let expected = form.definition_revision().to_owned();
            if detail.summary.definition_revision != expected {
                return Err(Error::Incomplete);
            }
            let path = format!("config/backups/{rev}/restore/preview");
            let pair = wire::envelope::<RestorePreview>(
                &self
                    .fetch(self.lifecycle_post(
                        service,
                        &path,
                        json!({"expectedRevision":expected}),
                    ))
                    .await?,
            )?;
            if pair.0.expected_revision != expected
                || self.reconciliation_context().await? != context
            {
                return Err(Error::Incomplete);
            }
            Ok(pair)
        })?;
        let c = &preview.confirmation;
        if !wire::id(&preview.plan_id)
            || !wire::id(&preview.expected_revision)
            || preview.revision_id != rev
            || !hash(&preview.backup_hash)
            || !hash(&preview.current_hash)
            || !c.required
            || !c.id.as_deref().is_some_and(wire::id)
            || !c.phrase_key.as_deref().is_some_and(|p| {
                p.strip_prefix("confirm service-configure ")
                    .is_some_and(|n| {
                        n.len() == 32
                            && n.bytes()
                                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
                    })
            })
            || timestamp(&preview.expires_at)? <= generated
        {
            return Err(Error::InvalidResponse.into());
        }
        let plan = ConfigRestorePlan {
            endpoint: self.endpoint.clone(),
            context,
            service: service.into(),
            preview,
        };
        plan.fresh()?;
        Ok(plan)
    }
    pub fn config_restore_execute(
        &self,
        plan: ConfigRestorePlan,
        response: &str,
    ) -> std::result::Result<ConfigRestoreReceipt, LifecycleError> {
        if plan.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        if response != plan.phrase() {
            return Err(LifecycleError::Confirmation);
        }
        plan.fresh()?;
        self.bounded(async {
            if self.reconciliation_context().await? != plan.context {
                return Err(Error::Incomplete);
            }
            let detail = self.service_detail(&plan.service).await?;
            if detail.summary.definition_revision != plan.preview.expected_revision {
                return Err(Error::Incomplete);
            }
            let form = self
                .mutation_form(&plan.service, "config-form", super::ConfigForm::decode)
                .await?;
            if form.definition_revision() != plan.preview.expected_revision {
                return Err(Error::Incomplete);
            }
            Ok(())
        })?;
        let diff = self.config_diff(&plan.service, plan.revision_id())?;
        if diff.backup_hash != plan.preview.backup_hash
            || diff.current_hash != plan.preview.current_hash
        {
            return Err(LifecycleError::Stale);
        }
        if self.bounded(self.reconciliation_context())? != plan.context {
            return Err(LifecycleError::Stale);
        }
        let mut key = [0u8; 16];
        getrandom::fill(&mut key).map_err(|_| Error::Unavailable)?;
        let body = json!({"planId":plan.preview.plan_id,"expectedRevision":plan.preview.expected_revision,"idempotencyKey":format!("{:032x}",u128::from_le_bytes(key)),"confirmationId":plan.preview.confirmation.id,"confirmationResponse":response});
        let path = format!("config/backups/{}/restore/execute", plan.revision_id());
        plan.fresh()?;
        let sub = self
            .bounded(async {
                wire::envelope::<crate::lifecycle::Submission>(
                    &self
                        .fetch_status(self.lifecycle_post(&plan.service, &path, body), true)
                        .await?,
                )
                .map(|v| v.0)
            })
            .map_err(|_| LifecycleError::Uncertain)?;
        if sub.kind != "accepted"
            || sub.result.is_some()
            || !sub
                .operation
                .valid(&plan.service, LifecycleAction::Configure)
        {
            return Err(LifecycleError::Uncertain);
        }
        let r = ConfigRestoreReceipt {
            receipt: crate::LifecycleReceipt {
                endpoint: plan.endpoint,
                context: plan.context,
                action: LifecycleAction::Configure,
                operation: sub.operation,
                result: None,
                catalog_identity: None,
                registration_repo: None,
                update_candidate: None,
                config_batch: None,
                config_readback: None,
                observed: vec![],
                postcondition_error: None,
                cancel_attempted: Default::default(),
            },
            backup_hash: plan.preview.backup_hash,
            verified: None,
        };
        self.restore_readback(r)
    }
    fn restore_readback(
        &self,
        mut r: ConfigRestoreReceipt,
    ) -> std::result::Result<ConfigRestoreReceipt, LifecycleError> {
        if r.status() == "succeeded" {
            r.verified = if self.bounded(self.reconciliation_context()).ok().as_ref()
                == Some(&r.receipt.context)
            {
                self.config_backups(r.receipt.service_id(), None)
                    .ok()
                    .filter(|_| {
                        self.bounded(self.reconciliation_context()).ok().as_ref()
                            == Some(&r.receipt.context)
                    })
                    .map(|b| b.current_hash == r.backup_hash)
            } else {
                None
            }
        }
        Ok(r)
    }
    pub fn config_restore_operation(
        &self,
        previous: &ConfigRestoreReceipt,
    ) -> std::result::Result<ConfigRestoreReceipt, LifecycleError> {
        let r = self.poll_receipt(&previous.receipt)?;
        self.restore_readback(ConfigRestoreReceipt {
            receipt: r,
            ..previous.clone()
        })
    }
}
