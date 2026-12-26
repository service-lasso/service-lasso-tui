//! Cancellation acknowledges one request; only original-root readback determines completion.
use super::*;
use std::sync::atomic::Ordering;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancellationStatus {
    Requested,
    Unsupported,
    TooLate,
    Uncertain,
}
pub struct CancellationReview {
    receipt: LifecycleReceipt,
}
impl CancellationReview {
    pub fn operation_id(&self) -> &str {
        self.receipt.operation_id()
    }
    pub fn service_id(&self) -> &str {
        self.receipt.service_id()
    }
    pub fn targets(&self) -> &[String] {
        self.receipt.targets()
    }
}
pub struct CancellationOutcome {
    receipt: LifecycleReceipt,
    status: CancellationStatus,
}
impl CancellationOutcome {
    pub fn status(&self) -> CancellationStatus {
        self.status
    }
    pub fn receipt(&self) -> &LifecycleReceipt {
        &self.receipt
    }
    pub fn into_receipt(self) -> LifecycleReceipt {
        self.receipt
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Response {
    operation_id: String,
    action_id: String,
    status: String,
}
impl LifecycleReceipt {
    pub fn cancellation_attempted(&self) -> bool {
        self.cancel_attempted.load(Ordering::SeqCst)
    }
    pub fn can_request_cancellation(&self) -> bool {
        self.operation.cancellation_supported && !self.terminal() && !self.cancellation_attempted()
    }
}
impl Client {
    pub fn cancellation_review(&self, previous: &LifecycleReceipt) -> Result<CancellationReview> {
        if !previous.can_request_cancellation() {
            return Err(LifecycleError::Denied("cancellation unavailable"));
        }
        let fresh = self.poll_receipt(previous)?;
        if !fresh.can_request_cancellation() {
            return Err(LifecycleError::Denied("cancellation unavailable"));
        }
        Ok(CancellationReview { receipt: fresh })
    }
    pub fn request_cancellation(&self, review: CancellationReview) -> Result<CancellationOutcome> {
        let previous = review.receipt;
        if !previous.can_request_cancellation() {
            return Err(LifecycleError::Denied(
                "cancellation already attempted or unavailable",
            ));
        }
        let fresh = self.poll_receipt(&previous)?;
        if !fresh.can_request_cancellation() {
            return Err(LifecycleError::Denied("cancellation unavailable"));
        }
        if self.bounded(self.reconciliation_context())? != fresh.context {
            return Err(LifecycleError::Stale);
        }
        let request = self.authorize(
            self.http
                .post(format!(
                    "{}/operations/{}/cancel",
                    self.endpoint,
                    fresh.operation_id()
                ))
                .header("content-type", "application/json")
                .body("{}"),
        );
        if fresh
            .cancel_attempted
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(LifecycleError::Denied("cancellation already attempted"));
        }
        // A failure from here retains the known root and prohibits another POST.
        let response = self.bounded(async {
            wire::envelope::<Response>(&self.fetch_status(request, true).await?).map(|v| v.0)
        });
        let status = match response {
            Ok(reply)
                if reply.operation_id == fresh.operation_id()
                    && reply.action_id == fresh.action.id() =>
            {
                match reply.status.as_str() {
                    "requested" => CancellationStatus::Requested,
                    "unsupported" => CancellationStatus::Unsupported,
                    "too_late" => CancellationStatus::TooLate,
                    _ => CancellationStatus::Uncertain,
                }
            }
            _ => CancellationStatus::Uncertain,
        };
        Ok(CancellationOutcome {
            receipt: fresh,
            status,
        })
    }
}
