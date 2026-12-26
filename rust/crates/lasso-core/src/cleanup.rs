//! Distinct live automatic evidence and explicitly reviewed local retirement.
use crate::{
    Client, Error, LifecycleAction as Action, LifecycleError, LifecycleReceipt, SavedOperation,
    SessionRetirement,
};
use std::{
    fmt,
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupBasis {
    ScalarPostcondition,
    BoundProjection,
    AuthoritativeReceipt,
    ReviewedLocalRetirement,
}
/// Short-lived local retirement evidence. It is not a backend execution grant.
/// ```compile_fail
/// let client: &lasso_core::Client = todo!();
/// let restored: &lasso_core::SavedObservation = todo!();
/// client.saved_receipt_cleanup(restored);
/// ```
pub struct SavedCleanup {
    metadata: SavedOperation,
    basis: CleanupBasis,
    issued: Instant,
    retirement: SessionRetirement,
}
impl fmt::Debug for SavedCleanup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SavedCleanup")
            .field("basis", &self.basis)
            .finish_non_exhaustive()
    }
}
impl SavedCleanup {
    pub(crate) fn issue(
        metadata: SavedOperation,
        basis: CleanupBasis,
        retirement: SessionRetirement,
    ) -> Self {
        Self {
            metadata,
            basis,
            retirement,
            issued: Instant::now(),
        }
    }
    pub fn metadata_if_fresh(&self) -> Option<&SavedOperation> {
        (self.retirement.active() && self.issued.elapsed() <= Duration::from_secs(10))
            .then_some(&self.metadata)
    }
    pub fn basis(&self) -> CleanupBasis {
        self.basis
    }
}
impl Client {
    pub(crate) fn cleanup_permit(
        &self,
        metadata: SavedOperation,
        basis: CleanupBasis,
    ) -> Result<Option<SavedCleanup>, LifecycleError> {
        if !self.retirement().active() {
            return Err(LifecycleError::Core(Error::Authentication));
        }
        Ok(Some(SavedCleanup::issue(
            metadata,
            basis,
            self.retirement(),
        )))
    }
    /// Reads the exact original root again before considering live intent and
    /// postconditions. Failure/unknown and missing proof preserve local custody.
    pub fn saved_receipt_cleanup(
        &self,
        previous: &LifecycleReceipt,
    ) -> Result<Option<SavedCleanup>, LifecycleError> {
        let receipt = self.operation(previous)?;
        if !receipt.settled()
            || receipt.status() != "succeeded"
            || receipt.postcondition_error().is_some()
        {
            return Ok(None);
        }
        let basis = match receipt.action() {
            Action::ConfigPatch => {
                if receipt.config_readback() != Some(crate::forms::ConfigReadback::VerifiedScalar) {
                    return Ok(None);
                }
                CleanupBasis::ScalarPostcondition
            }
            Action::Install | Action::Registration | Action::UpdateInstall => {
                CleanupBasis::BoundProjection
            }
            Action::UpdateCheck => {
                let recorded = self.bounded(async {
                    if self.reconciliation_context().await? != receipt.context {
                        return Err(Error::Incomplete);
                    }
                    let recorded = self.update_check_recorded(receipt.service_id()).await?;
                    if self.reconciliation_context().await? != receipt.context {
                        return Err(Error::Incomplete);
                    }
                    Ok(recorded)
                });
                if recorded != Ok(true) {
                    return Ok(None);
                }
                CleanupBasis::BoundProjection
            }
            Action::DeclaredAction | Action::SetupStep | Action::RecoveryDoctor => {
                CleanupBasis::AuthoritativeReceipt
            }
            Action::UpdateDownload => {
                if receipt.update_candidate.is_none() {
                    return Ok(None);
                }
                CleanupBasis::AuthoritativeReceipt
            }
            Action::QueuePlan => return Ok(None), // The dedicated wrapper retains effects and row binding.
            Action::Start
            | Action::Stop
            | Action::Restart
            | Action::Configure
            | Action::Reload
            | Action::RemoveRetainData => {
                let matches = self.bounded(async {
                    if self.reconciliation_context().await? != receipt.context {
                        return Err(Error::Incomplete);
                    }
                    let rows = self.inventory().await?;
                    let valid = if receipt.action() == Action::RemoveRetainData {
                        !rows.iter().any(|s| s.service_id == receipt.service_id())
                    } else {
                        let row = rows
                            .iter()
                            .find(|s| s.service_id == receipt.service_id())
                            .ok_or(Error::Incomplete)?;
                        match receipt.action() {
                            Action::Stop => row.running == "no",
                            Action::Configure => row.configured == "yes",
                            _ => row.running == "yes",
                        }
                    };
                    if self.reconciliation_context().await? != receipt.context {
                        return Err(Error::Incomplete);
                    }
                    Ok(valid)
                });
                if matches != Ok(true) {
                    return Ok(None);
                }
                CleanupBasis::ScalarPostcondition
            }
        };
        self.cleanup_permit(
            receipt
                .saved_metadata()
                .map_err(|_| LifecycleError::Core(Error::InvalidResponse))?,
            basis,
        )
    }
}
/// A local metadata retirement review; no backend execution or postcondition proof.
pub struct SavedRetirementReview {
    metadata: SavedOperation,
    observation: crate::SavedObservation,
    phrase: String,
    issued: Instant,
    retirement: SessionRetirement,
}
impl fmt::Debug for SavedRetirementReview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private local retirement review]")
    }
}
impl SavedRetirementReview {
    fn current(&self) -> bool {
        review_current(self.issued, &self.retirement)
    }
    pub fn phrase(&self) -> &str {
        &self.phrase
    }
    pub fn observation(&self) -> &crate::SavedObservation {
        &self.observation
    }
}
fn review_current(issued: Instant, retirement: &SessionRetirement) -> bool {
    issued.elapsed() <= Duration::from_secs(60) && retirement.active()
}
impl Client {
    pub fn saved_retirement_review(
        &self,
        saved: &SavedOperation,
        previous: &crate::SavedObservation,
    ) -> Result<SavedRetirementReview, LifecycleError> {
        if saved.is_legacy() {
            return Err(LifecycleError::Core(Error::Unsupported));
        }
        if !previous.settled() {
            return Err(LifecycleError::Denied("unresolved operation stays pending"));
        }
        let observation = self.saved_operation_follow(saved, previous)?;
        if !observation.settled() {
            return Err(LifecycleError::Denied("unresolved operation stays pending"));
        }
        if !self.retirement().active() {
            return Err(LifecycleError::Stale);
        }
        Ok(SavedRetirementReview {
            metadata: saved.clone(),
            observation,
            phrase: format!("retire local record {}", saved.operation_id()),
            issued: Instant::now(),
            retirement: self.retirement(),
        })
    }
    /// Consumes an explicit review and performs only exact-root reads. The caller
    /// still needs fresh local custody before removing the expected metadata.
    pub fn confirm_saved_retirement(
        &self,
        review: SavedRetirementReview,
        response: &str,
    ) -> Result<SavedCleanup, LifecycleError> {
        if response != review.phrase {
            return Err(LifecycleError::Confirmation);
        }
        if !review.current()
            || !review.retirement.same_session(&self.retirement())
            || !self.retirement().active()
        {
            return Err(LifecycleError::Stale);
        }
        let observed = self.saved_operation_follow(&review.metadata, &review.observation)?;
        if !observed.settled() {
            return Err(LifecycleError::Denied("unresolved operation stays pending"));
        }
        if !review.current()
            || !review.retirement.same_session(&self.retirement())
            || !self.retirement().active()
        {
            return Err(LifecycleError::Stale);
        }
        self.cleanup_permit(review.metadata, CleanupBasis::ReviewedLocalRetirement)?
            .ok_or(LifecycleError::Stale)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture_context() -> crate::connection::Context {
        let b = format!("slrc_{}", "a".repeat(64));
        serde_json::from_value(serde_json::json!({"instanceBinding":b,"workspaceBinding":b,"actorBinding":b,"clientBinding":b})).unwrap()
    }
    fn operation(status: &str, phase: &str, outcome: Option<&str>) -> serde_json::Value {
        serde_json::json!({"operationId":"doctor-root","actionId":"service_recovery_doctor","serviceId":"app","targets":["app"],"status":status,"phase":phase,"outcome":outcome,"correlationId":"correlation","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false})
    }
    #[test]
    fn automatic_cleanup_never_follows_unknown_interrupted_failed_or_cancelled_roots() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
            thread,
        };
        for (status, phase, outcome, eligible) in [
            (
                "unknown_after_crash",
                "unknown_after_crash",
                Some("unknown_after_crash"),
                false,
            ),
            ("failed", "interrupted", Some("failed"), false),
            ("failed", "failed", Some("failed"), false),
            ("cancelled", "cancelled", Some("cancelled"), false),
            ("running", "executing", None, false),
            ("succeeded", "completed", Some("succeeded"), true),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let endpoint = format!("http://{}", listener.local_addr().unwrap());
            let client = Client::new(&endpoint, "PRIVATE-CREDENTIAL").unwrap();
            let context = fixture_context();
            let receipt = LifecycleReceipt {
                endpoint: client.endpoint.clone(),
                context: context.clone(),
                action: Action::RecoveryDoctor,
                operation: serde_json::from_value(operation("running", "executing", None)).unwrap(),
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
            let worker = thread::spawn(move || {
                for path in [
                    "reconciliation-context",
                    "operations/doctor-root",
                    "reconciliation-context",
                ] {
                    let deadline = Instant::now() + Duration::from_secs(3);
                    let mut socket = loop {
                        match listener.accept() {
                            Ok((s, _)) => break s,
                            Err(e)
                                if e.kind() == std::io::ErrorKind::WouldBlock
                                    && Instant::now() < deadline =>
                            {
                                thread::sleep(Duration::from_millis(1))
                            }
                            _ => panic!("missing own-root cleanup read"),
                        }
                    };
                    socket.set_nonblocking(false).unwrap();
                    socket
                        .set_read_timeout(Some(Duration::from_secs(2)))
                        .unwrap();
                    let lines: Vec<_> = BufReader::new(&socket)
                        .lines()
                        .map(std::result::Result::unwrap)
                        .take_while(|l| !l.is_empty())
                        .collect();
                    assert_eq!(lines[0], format!("GET /api/operator/v2/{path} HTTP/1.1"));
                    let body = if path == "reconciliation-context" {
                        serde_json::json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":context})
                    } else {
                        serde_json::json!({"contractVersion":"service-lasso-operator.v2","generatedAt":"2026-01-01T00:00:00.000Z","requestId":"read","data":{"operation":operation(status,phase,outcome)}})
                    };
                    let raw = serde_json::to_vec(&body).unwrap();
                    write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        raw.len()
                    )
                    .unwrap();
                    socket.write_all(&raw).unwrap();
                }
            });
            let permit = client.saved_receipt_cleanup(&receipt).unwrap();
            assert_eq!(permit.is_some(), eligible);
            if let Some(permit) = permit {
                assert_eq!(permit.basis(), CleanupBasis::AuthoritativeReceipt)
            }
            worker.join().unwrap();
        }
    }
    #[test]
    fn review_expiring_during_blocking_follow_cannot_issue_a_new_permit() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
            thread,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let client = Client::new(&endpoint, "PRIVATE-CREDENTIAL").unwrap();
        let context = fixture_context();
        let metadata = SavedOperation::emitted(
            "doctor-root",
            "service_recovery_doctor",
            Some("app"),
            &context,
        )
        .unwrap();
        let worker = thread::spawn(move || {
            for (index, path) in [
                "reconciliation-context",
                "operations/doctor-root",
                "reconciliation-context",
                "reconciliation-context",
                "operations/doctor-root",
                "reconciliation-context",
            ]
            .into_iter()
            .enumerate()
            {
                let deadline = Instant::now() + Duration::from_secs(3);
                let mut socket = loop {
                    match listener.accept() {
                        Ok((s, _)) => break s,
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            thread::sleep(Duration::from_millis(1))
                        }
                        _ => panic!("missing retirement follow request"),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let lines: Vec<_> = BufReader::new(&socket)
                    .lines()
                    .map(std::result::Result::unwrap)
                    .take_while(|l| !l.is_empty())
                    .collect();
                assert_eq!(lines[0], format!("GET /api/operator/v2/{path} HTTP/1.1"));
                if index == 4 {
                    thread::sleep(Duration::from_secs(2))
                }
                let body = if path == "reconciliation-context" {
                    serde_json::json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":context})
                } else {
                    serde_json::json!({"contractVersion":"service-lasso-operator.v2","generatedAt":"2026-01-01T00:00:00.000Z","requestId":"read","data":{"operation":operation("succeeded","completed",Some("succeeded"))}})
                };
                let raw = serde_json::to_vec(&body).unwrap();
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    raw.len()
                )
                .unwrap();
                socket.write_all(&raw).unwrap();
            }
        });
        let observation = client.saved_operation(&metadata).unwrap();
        let review = SavedRetirementReview {
            metadata,
            observation,
            phrase: "retire local record doctor-root".into(),
            issued: Instant::now() - Duration::from_secs(59),
            retirement: client.retirement(),
        };
        assert!(matches!(
            client.confirm_saved_retirement(review, "retire local record doctor-root"),
            Err(LifecycleError::Stale)
        ));
        worker.join().unwrap();
    }
    #[test]
    fn permits_expire_and_retirement_prevents_later_local_clear_authority() {
        let raw =
            include_bytes!("../../../../.governance/project/evidence/374/retained-cases.json");
        let cases: serde_json::Value = serde_json::from_slice(raw).unwrap();
        let saved = SavedOperation::decode(cases[0]["raw"].as_str().unwrap().as_bytes()).unwrap();
        let client = Client::new("http://127.0.0.1:1", "PRIVATE-CREDENTIAL").unwrap();
        let mut permit = SavedCleanup::issue(
            saved.clone(),
            CleanupBasis::ScalarPostcondition,
            client.retirement(),
        );
        assert!(permit.metadata_if_fresh().is_some());
        assert!(review_current(Instant::now(), &client.retirement()));
        assert!(!review_current(
            Instant::now() - Duration::from_secs(61),
            &client.retirement()
        ));
        permit.issued -= Duration::from_secs(11);
        assert!(permit.metadata_if_fresh().is_none());
        let permit = SavedCleanup::issue(
            saved,
            CleanupBasis::AuthoritativeReceipt,
            client.retirement(),
        );
        client.retirement().retire();
        assert!(permit.metadata_if_fresh().is_none());
        assert!(!format!("{permit:?}").contains("PRIVATE"));
    }
}
