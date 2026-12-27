//! Server-owned Queue plans never borrow grants from a display record.
use super::*;
use crate::{Availability, LifecycleAction, LifecycleReceipt};
use serde::Deserialize;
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
    confirmation: Confirmation,
    expires_at: String,
}
pub struct QueueGuardedPlan {
    choice: QueuePlanChoice,
    preview: Preview,
}
impl QueueGuardedPlan {
    pub fn service_id(&self) -> &str {
        &self.preview.service_id
    }
    pub fn targets(&self) -> &[String] {
        &self.preview.targets
    }
    pub fn phrase(&self) -> &str {
        &self.preview.confirmation.phrase_key
    }
    pub fn expires_at(&self) -> &str {
        &self.preview.expires_at
    }
    pub fn effects(&self) -> &[String] {
        &self.preview.effects
    }
    pub fn review_lines(&self) -> Vec<String> {
        vec![
            format!("Queue plan · {}", self.choice.row.summary()),
            format!(
                "Original status filter {}",
                self.choice.binding.filter.as_str()
            ),
        ]
    }
    fn fresh(&self) -> Result<()> {
        self.choice.binding.fresh()?;
        if wire::timestamp(self.expires_at())?
            <= chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        {
            Err(Error::Incomplete)
        } else {
            Ok(())
        }
    }
}
#[derive(Clone)]
pub struct QueueGuardedReceipt {
    receipt: LifecycleReceipt,
    row: String,
    scope: Option<String>,
    effects: Vec<String>,
    readback: QueueReadback,
    runtime: Option<bool>,
}
impl QueueGuardedReceipt {
    pub fn saved_metadata(
        &self,
    ) -> std::result::Result<crate::SavedOperation, crate::SavedRecordError> {
        self.receipt.saved_metadata()
    }
    pub fn service_id(&self) -> &str {
        self.receipt.service_id()
    }
    pub fn targets(&self) -> &[String] {
        self.receipt.targets()
    }
    pub fn operation_id(&self) -> &str {
        self.receipt.operation_id()
    }
    pub fn status(&self) -> &str {
        self.receipt.status()
    }
    pub fn phase(&self) -> &str {
        self.receipt.phase()
    }
    pub fn terminal(&self) -> bool {
        self.receipt.terminal()
    }
    pub fn settled(&self) -> bool {
        self.receipt.settled()
    }
    pub fn readback(&self) -> QueueReadback {
        self.readback
    }
    pub fn runtime_verified(&self) -> Option<bool> {
        self.runtime
    }
}
impl Client {
    pub fn queue_saved_cleanup(
        &self,
        previous: &QueueGuardedReceipt,
    ) -> std::result::Result<Option<crate::SavedCleanup>, LifecycleError> {
        let receipt = self.queue_plan_operation(previous)?;
        if !receipt.settled()
            || receipt.status() != "succeeded"
            || receipt.readback() != QueueReadback::Verified
            || receipt.runtime_verified() != Some(true)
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
    pub fn queue_plan_preview(
        &self,
        choice: QueuePlanChoice,
    ) -> std::result::Result<QueueGuardedPlan, LifecycleError> {
        self.fresh_queue_choice(&choice)?;
        let path = format!("/queue/{}/preview", segment(choice.row.id())?);
        let request = self.authorize(
            self.http
                .post(format!("{}{}", self.endpoint, path))
                .header("content-type", "application/json")
                .body(json!({"expectedRevision":choice.binding.revision}).to_string()),
        );
        let (preview, generated) =
            self.bounded(async { wire::envelope::<Preview>(&self.fetch(request).await?) })?;
        let p = &preview;
        let c = &p.confirmation;
        if p.service_id != choice.row.service_id
            || p.action_id != "queue_plan_execute"
            || p.expected_revision != choice.binding.revision
            || ![
                &p.plan_id,
                &p.definition_revision,
                &p.generation,
                &p.model_epoch,
            ]
            .iter()
            .all(|v| wire::id(v))
            || p.targets != [choice.row.service_id.clone()]
            || p.effects.len() != 2
            || p.effects[1] != "acknowledge_queue"
            || Some(p.effects[0].as_str()) != choice.row.plan_effect()
            || !matches!(
                p.effects[0].as_str(),
                "start_runtime" | "restart_runtime" | "materialize_config" | "check_update"
            )
            || !p.availability.available
            || !c.required
            || !wire::id(&c.id)
            || !wire::action_phrase("queue_plan_execute", &c.phrase_key)
            || c.expires_at != p.expires_at
            || wire::timestamp(&p.expires_at)? <= generated
        {
            return Err(Error::InvalidResponse.into());
        }
        self.fresh_queue_choice(&choice)?;
        let plan = QueueGuardedPlan { choice, preview };
        plan.fresh()?;
        Ok(plan)
    }
    pub fn queue_plan_execute(
        &self,
        plan: QueueGuardedPlan,
        response: &str,
    ) -> std::result::Result<QueueGuardedReceipt, LifecycleError> {
        if response != plan.phrase() {
            return Err(LifecycleError::Confirmation);
        }
        plan.fresh()?;
        self.fresh_queue_choice(&plan.choice)?;
        let mut key = [0; 16];
        getrandom::fill(&mut key).map_err(|_| Error::Unavailable)?;
        let body = json!({"planId":plan.preview.plan_id,"expectedRevision":plan.preview.expected_revision,"idempotencyKey":format!("{:032x}",u128::from_le_bytes(key)),"confirmationId":plan.preview.confirmation.id,"confirmationResponse":response});
        plan.fresh()?;
        let sub = self
            .bounded(async {
                wire::envelope::<crate::lifecycle::Submission>(
                    &self
                        .fetch_status(
                            self.lifecycle_post(plan.service_id(), "execute", body),
                            true,
                        )
                        .await?,
                )
                .map(|v| v.0)
            })
            .map_err(|_| LifecycleError::Uncertain)?;
        if sub.kind != "accepted"
            || !sub
                .operation
                .valid(plan.service_id(), LifecycleAction::QueuePlan)
            || !crate::lifecycle::valid_queue_result(
                sub.result.as_ref(),
                &sub.operation,
                &plan.preview.effects,
            )
        {
            return Err(LifecycleError::Uncertain);
        }
        let r = QueueGuardedReceipt {
            receipt: LifecycleReceipt {
                endpoint: self.endpoint.clone(),
                context: plan.choice.binding.context.custody_context().clone(),
                action: LifecycleAction::QueuePlan,
                operation: sub.operation,
                result: sub.result,
                catalog_identity: None,
                registration_repo: None,
                update_candidate: None,
                config_batch: None,
                config_readback: None,
                observed: vec![],
                postcondition_error: None,
                cancel_attempted: Default::default(),
            },
            row: plan.choice.row.row_id,
            scope: plan.choice.binding.service,
            effects: plan.preview.effects,
            readback: QueueReadback::Unavailable,
            runtime: None,
        };
        Ok(self.queue_plan_readback(r))
    }
    fn queue_plan_readback(&self, mut r: QueueGuardedReceipt) -> QueueGuardedReceipt {
        if r.status() == "succeeded" {
            let read = self.queue(r.scope.as_deref(), QueueFilter::All);
            r.readback = match read {
                Ok(p) if p.binding.context.custody_context() == &r.receipt.context => {
                    if p.rows.iter().any(|row| {
                        row.id() == r.row
                            && row.service_id() == r.service_id()
                            && row.status() == "acknowledged"
                    }) {
                        QueueReadback::Verified
                    } else {
                        QueueReadback::Changed
                    }
                }
                _ => QueueReadback::Unavailable,
            };
            r.runtime = self
                .bounded(async {
                    if self.reconciliation_context().await? != r.receipt.context {
                        return Err(Error::Incomplete);
                    }
                    let d = self.service_detail(r.service_id()).await?;
                    if self.reconciliation_context().await? != r.receipt.context {
                        return Err(Error::Incomplete);
                    }
                    Ok(match r.effects[0].as_str() {
                        "start_runtime" | "restart_runtime" => d.summary.running == "yes",
                        "materialize_config" => d.summary.configured == "yes",
                        _ => return Err(Error::Unavailable),
                    })
                })
                .ok();
        }
        r
    }
    pub fn queue_plan_operation(
        &self,
        previous: &QueueGuardedReceipt,
    ) -> std::result::Result<QueueGuardedReceipt, LifecycleError> {
        let receipt = self.poll_receipt(&previous.receipt)?;
        if !crate::lifecycle::valid_queue_result(
            receipt.result.as_ref(),
            &receipt.operation,
            &previous.effects,
        ) {
            return Err(Error::InvalidResponse.into());
        }
        Ok(self.queue_plan_readback(QueueGuardedReceipt {
            receipt,
            ..previous.clone()
        }))
    }
}
