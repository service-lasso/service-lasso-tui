//! The preview is consumed once. Only receipt reads can be retried.
use crate::panels::*;
use crossterm::event::{
    Event,
    KeyCode::{self, *},
    KeyModifiers,
};
use lasso_core::{
    CatalogPlan, Client, LifecycleAction as Action, LifecycleError as Failure, LifecyclePlan,
    RegisterInput,
};
use ratatui::{
    prelude::*,
    widgets::{Clear, Paragraph},
};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub enum Receipt {
    Fleet(lasso_core::forms::FleetReceipt),
    Meta(lasso_core::forms::MetaReceipt),
    Inbox(lasso_core::forms::InboxReceipt),
    Queue(lasso_core::forms::QueueReceipt),
    GuardedQueue(lasso_core::forms::QueueGuardedReceipt),
    Service(lasso_core::LifecycleReceipt),
    Restore(lasso_core::forms::ConfigRestoreReceipt),
}
impl Receipt {
    fn saved_metadata(
        &self,
    ) -> Result<Option<lasso_core::SavedOperation>, lasso_core::SavedRecordError> {
        match self {
            Self::Fleet(v) => v.saved_metadata().map(Some),
            Self::Service(v) => v.saved_metadata().map(Some),
            Self::Restore(v) => v.saved_metadata().map(Some),
            Self::GuardedQueue(v) => v.saved_metadata().map(Some),
            _ => Ok(None),
        }
    }
    fn cleanup(&self, c: &Client) -> Result<Option<lasso_core::SavedCleanup>, Failure> {
        match self {
            Self::Fleet(v) => c.fleet_saved_cleanup(v),
            Self::Service(v) => c.saved_receipt_cleanup(v),
            Self::Restore(v) => c.restore_saved_cleanup(v),
            Self::GuardedQueue(v) => c.queue_saved_cleanup(v),
            _ => Ok(None),
        }
    }

    fn cancellable(&self) -> Option<&lasso_core::LifecycleReceipt> {
        match self {
            Self::Service(v) if v.can_request_cancellation() => Some(v),
            _ => None,
        }
    }
    fn action(&self) -> Action {
        match self {
            Self::Fleet(_) => Action::Configure,
            Self::Service(v) => v.action(),
            Self::Restore(_) => Action::Configure,
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => Action::Configure,
            Self::GuardedQueue(_) => Action::QueuePlan,
        }
    }
    fn verb(&self) -> &str {
        match self {
            Self::Fleet(v) => crate::fleet_view::label(v.action()),
            Self::Service(v) => v.action().verb(),
            Self::Restore(_) => "restore configuration",
            Self::Meta(_) => "Core preferences",
            Self::Inbox(_) => "Inbox review",
            Self::Queue(_) => "Queue review",
            Self::GuardedQueue(_) => "Queue plan",
        }
    }
    fn service_id(&self) -> &str {
        match self {
            Self::Fleet(_) => "runtime",
            Self::Service(v) => v.service_id(),
            Self::Restore(v) => v.service_id(),
            Self::Meta(v) => v.service_id(),
            Self::Inbox(v) => v.service_id(),
            Self::Queue(v) => v.service_id(),
            Self::GuardedQueue(v) => v.service_id(),
        }
    }
    fn operation_id(&self) -> &str {
        match self {
            Self::Fleet(v) => v.operation_id(),
            Self::Service(v) => v.operation_id(),
            Self::Restore(v) => v.operation_id(),
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => "",
            Self::GuardedQueue(v) => v.operation_id(),
        }
    }
    fn status(&self) -> &str {
        match self {
            Self::Fleet(v) => v.status(),
            Self::Service(v) => v.status(),
            Self::Restore(v) => v.status(),
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => "applied",
            Self::GuardedQueue(v) => v.status(),
        }
    }
    fn phase(&self) -> &str {
        match self {
            Self::Fleet(v) => v.phase(),
            Self::Service(v) => v.phase(),
            Self::Restore(v) => v.phase(),
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => "Core accepted",
            Self::GuardedQueue(v) => v.phase(),
        }
    }
    fn terminal(&self) -> bool {
        match self {
            Self::Fleet(v) => v.terminal(),
            Self::Service(v) => v.terminal(),
            Self::Restore(v) => v.terminal(),
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => true,
            Self::GuardedQueue(v) => v.terminal(),
        }
    }
    fn settled(&self) -> bool {
        match self {
            Self::Fleet(v) => v.settled(),
            Self::Service(v) => v.settled(),
            Self::Restore(v) => v.settled(),
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => true,
            Self::GuardedQueue(v) => v.settled(),
        }
    }
    fn targets(&self) -> &[String] {
        match self {
            Self::Fleet(v) => v.targets(),
            Self::Service(v) => v.targets(),
            Self::Restore(v) => v.targets(),
            Self::Meta(v) => v.targets(),
            Self::Inbox(v) => v.targets(),
            Self::Queue(v) => v.targets(),
            Self::GuardedQueue(v) => v.targets(),
        }
    }
    fn postconditions(&self) -> Vec<String> {
        match self {
            Self::Fleet(v) => {
                if v.status() == "succeeded" {
                    vec![
                        match v.readback() {
                            lasso_core::forms::FleetReadback::Verified => {
                                "Fresh fleet state verified"
                            }
                            lasso_core::forms::FleetReadback::Changed => {
                                "Fleet postcondition mismatch · no retry"
                            }
                            lasso_core::forms::FleetReadback::Unavailable => {
                                "Fleet postcondition unverified · no retry"
                            }
                            lasso_core::forms::FleetReadback::NotObservable => {
                                "Runtime reload accepted · no scalar postcondition published"
                            }
                        }
                        .into(),
                    ]
                } else {
                    vec![]
                }
            }
            Self::Service(v) => v.postconditions(),
            Self::Queue(v) => vec![
                format!("Core accepted · {}", v.status()),
                queue_readback(v.readback()),
            ],
            Self::GuardedQueue(v) => {
                let mut lines = vec![queue_readback(v.readback())];
                if v.status() == "succeeded" {
                    lines.push(
                        match v.runtime_verified() {
                            Some(true) => "Fresh Queue runtime source verified",
                            Some(false) => "Queue runtime postcondition mismatch · no retry",
                            None => "Queue runtime postcondition unverified · no retry",
                        }
                        .into(),
                    );
                }
                lines
            }
            Self::Inbox(v) => vec![
                format!("Core accepted · {} / {}", v.status(), v.visibility()),
                match v.readback() {
                    lasso_core::forms::ReviewReadback::Verified => {
                        "Fresh Inbox projection verified"
                    }
                    lasso_core::forms::ReviewReadback::Changed => {
                        "Inbox postcondition changed · no retry"
                    }
                    lasso_core::forms::ReviewReadback::Unavailable => {
                        "Inbox postcondition unverified · no retry"
                    }
                }
                .into(),
            ],
            Self::Meta(v) => vec![
                match v.readback() {
                    lasso_core::forms::MetaReadback::Verified => "Fresh Core preferences verified",
                    lasso_core::forms::MetaReadback::Changed => {
                        "Core preference postcondition changed · no retry"
                    }
                    lasso_core::forms::MetaReadback::Unavailable => {
                        "Core preference postcondition unverified · no retry"
                    }
                }
                .into(),
            ],
            Self::Restore(v) => {
                if v.status() == "succeeded" {
                    vec![
                        match v.hash_verified() {
                            Some(true) => "Fresh configuration hash verified",
                            Some(false) => "Configuration hash postcondition mismatch · no retry",
                            None => "Configuration hash postcondition unverified · no retry",
                        }
                        .into(),
                    ]
                } else {
                    vec![]
                }
            }
        }
    }
}
fn queue_readback(v: lasso_core::forms::QueueReadback) -> String {
    match v {
        lasso_core::forms::QueueReadback::Verified => "Fresh Queue projection verified",
        lasso_core::forms::QueueReadback::Changed => "Queue postcondition changed · no retry",
        lasso_core::forms::QueueReadback::Unavailable => {
            "Queue postcondition unverified · no retry"
        }
    }
    .into()
}
pub enum Plan {
    Fleet(lasso_core::forms::FleetPlan),
    Queue(lasso_core::forms::QueueReview),
    GuardedQueue(lasso_core::forms::QueueGuardedPlan),
    Meta(lasso_core::forms::MetaPlan),
    Inbox(lasso_core::forms::InboxPlan),
    Restore(lasso_core::forms::ConfigRestorePlan),
    Service(LifecyclePlan),
    Catalog(CatalogPlan),
}
impl Plan {
    fn verb(&self) -> &str {
        if let Self::Fleet(p) = self {
            crate::fleet_view::label(p.action())
        } else if matches!(self, Self::Queue(_)) {
            "Queue review"
        } else if matches!(self, Self::GuardedQueue(_)) {
            "Queue plan"
        } else if matches!(self, Self::Inbox(_)) {
            "Inbox review"
        } else if matches!(self, Self::Meta(_)) {
            "Core preferences"
        } else if matches!(self, Self::Restore(_)) {
            "restore configuration"
        } else {
            self.action().verb()
        }
    }
    fn service_id(&self) -> &str {
        match self {
            Self::Fleet(_) => "runtime",
            Self::Service(p) => p.service_id(),
            Self::Catalog(p) => p.service_id(),
            Self::Restore(p) => p.service_id(),
            Self::Meta(p) => p.service_id(),
            Self::Inbox(p) => p.service_id(),
            Self::Queue(p) => p.service_id(),
            Self::GuardedQueue(p) => p.service_id(),
        }
    }
    fn action(&self) -> Action {
        match self {
            Self::Fleet(_) => Action::Configure,
            Self::Service(p) => p.action(),
            Self::Catalog(p) => p.action(),
            Self::Restore(_) => Action::Configure,
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => Action::Configure,
            Self::GuardedQueue(_) => Action::QueuePlan,
        }
    }
    fn phrase(&self) -> &str {
        match self {
            Self::Fleet(p) => p.phrase(),
            Self::Service(p) => p.phrase(),
            Self::Catalog(p) => p.phrase(),
            Self::Restore(p) => p.phrase(),
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => "",
            Self::GuardedQueue(p) => p.phrase(),
        }
    }
    fn expires_at(&self) -> &str {
        match self {
            Self::Fleet(p) => p.expires_at(),
            Self::Service(p) => p.expires_at(),
            Self::Catalog(p) => p.expires_at(),
            Self::Restore(p) => p.expires_at(),
            Self::Meta(_) | Self::Inbox(_) | Self::Queue(_) => "",
            Self::GuardedQueue(p) => p.expires_at(),
        }
    }
    fn targets(&self) -> &[String] {
        match self {
            Self::Fleet(p) => p.targets(),
            Self::Service(p) => p.targets(),
            Self::Catalog(p) => p.targets(),
            Self::Restore(p) => p.targets(),
            Self::Meta(p) => p.targets(),
            Self::Inbox(p) => p.targets(),
            Self::Queue(p) => p.targets(),
            Self::GuardedQueue(p) => p.targets(),
        }
    }
    fn effects(&self) -> Vec<String> {
        match self {
            Self::Fleet(p) => p.effects().to_vec(),
            Self::Service(p) => p.effects().to_vec(),
            Self::Catalog(p) => p.effects().to_vec(),
            Self::Restore(_) => vec!["restore selected configuration backup".into()],
            Self::Meta(_) => vec!["update reviewed Core preferences".into()],
            Self::Inbox(_) => vec!["apply reviewed Inbox projection change".into()],
            Self::Queue(_) => vec!["apply reviewed Queue projection change".into()],
            Self::GuardedQueue(p) => p.effects().to_vec(),
        }
    }
}
pub enum Command {
    SavedLegacyRead(lasso_core::SavedOperation),
    SavedRead(
        lasso_core::SavedOperation,
        Option<Box<lasso_core::SavedObservation>>,
    ),
    RetirementReview(
        lasso_core::SavedOperation,
        Box<lasso_core::SavedObservation>,
    ),
    Retire(Box<lasso_core::SavedRetirementReview>, String),
    CancellationReview(Box<lasso_core::LifecycleReceipt>),
    Cancellation(Box<lasso_core::CancellationReview>),
    Fleet,
    FleetPreview(Box<lasso_core::forms::FleetChoice>),
    FleetRestartStart(Box<lasso_core::forms::FleetReceipt>),
    Queue(lasso_core::forms::QueueFilter),
    QueuePreview(Box<lasso_core::forms::QueueSelection>),
    QueuePlanPreview(Box<lasso_core::forms::QueuePlanChoice>),
    Inbox(lasso_core::forms::InboxFilter),
    InboxPreview(Box<lasso_core::forms::InboxSelection>),
    Meta(String),
    MetaPreview(Box<lasso_core::forms::MetaEdit>),
    History(String, Option<String>),
    HistoryDiff(String, String),
    HistoryDrift(String),
    RestorePreview(crate::history_view::RestoreChoice),
    ServiceForm(String, u8),
    ActionPreview(Box<lasso_core::forms::ActionSelection>),
    SetupPreview(Box<lasso_core::forms::SetupSelection>),
    RemovalPreview(Box<lasso_core::forms::RemovalSelection>),
    Preview(String, Action),
    Config(String),
    ConfigPreview(lasso_core::forms::ConfigBatch),
    Catalog(String),
    Register(RegisterInput),
    Execute(Box<Plan>, String),
    Poll(Box<Receipt>),
}
pub enum Update {
    LegacyFailure(Failure),
    LegacyProposal(
        lasso_core::SavedOperation,
        Box<lasso_core::SavedLegacyObservation>,
    ),
    Saved(Box<lasso_core::SavedObservation>),
    RetirementReview(Box<lasso_core::SavedRetirementReview>),
    Cleanup(lasso_core::SavedCleanup),
    LocalRetired(bool),
    CancellationReview(Box<lasso_core::CancellationReview>),
    Cancellation(Box<lasso_core::CancellationOutcome>),
    Fleet(Box<lasso_core::forms::FleetSource>),
    Queue(Box<lasso_core::forms::QueueSnapshot>),
    Inbox(Box<lasso_core::forms::InboxSnapshot>),
    Meta(Box<lasso_core::forms::ServiceMeta>, bool),
    History(String, bool, Box<lasso_core::forms::ConfigBackups>),
    HistoryDiff(Box<lasso_core::forms::ConfigDiff>),
    HistoryDrift(Box<lasso_core::forms::ConfigDrift>),
    ServiceForm(crate::service_forms::Form),
    Review(Box<Plan>),
    Config(Box<lasso_core::forms::ConfigForm>),
    Receipt(Box<Receipt>),
}
pub type Reply = Result<Update, Failure>;
impl Command {
    pub fn legacy_read(&self) -> bool {
        matches!(self, Self::SavedLegacyRead(_))
    }
    pub fn run_with_store(
        self,
        c: &Client,
        store: Option<&crate::durable::Shared>,
        connection_name: Option<&str>,
    ) -> Reply {
        if let Self::SavedLegacyRead(original) = self {
            let name = connection_name.ok_or(Failure::Stale)?;
            return c
                .saved_legacy_operation(&original, name)
                .map(|v| Update::LegacyProposal(original, Box::new(v)))
                .map_err(Failure::Core);
        }
        let submitting = matches!(&self, Self::Execute(..));
        if submitting && store.is_some_and(|s| s.admit().is_err()) {
            return Err(Failure::Stale);
        }
        let mut reply = self.run_inner(c);
        if let Ok(Update::Cleanup(permit)) = reply {
            reply = match store {
                Some(store) => {
                    let outcome = store.clear_live(permit);
                    Ok(Update::LocalRetired(
                        outcome == crate::durable::ClearOutcome::Confirmed,
                    ))
                }
                None => Err(Failure::Stale),
            };
        }
        if submitting && let (Some(store), Err(error)) = (store, &reply) {
            store.finish_without_root(*error == Failure::Uncertain);
        }
        if let (Some(store), Ok(Update::Receipt(receipt))) = (store, &reply) {
            if submitting {
                match receipt.saved_metadata() {
                    Ok(Some(metadata)) => store.accepted(metadata),
                    Err(e) => store.unconfirmed(e),
                    Ok(None) => store.finish_without_root(false),
                }
            }
            if receipt.settled()
                && let Ok(Some(permit)) = receipt.cleanup(c)
            {
                let _ = store.clear_live(permit);
            }
        }
        reply
    }
    fn run_inner(self, c: &Client) -> Reply {
        match self {
            Self::SavedLegacyRead(_) => Err(Failure::Stale),
            Self::SavedRead(saved, previous) => match previous {
                Some(previous) => c.saved_operation_follow(&saved, &previous),
                None => c.saved_operation(&saved),
            }
            .map(|v| Update::Saved(Box::new(v)))
            .map_err(Failure::Core),
            Self::RetirementReview(saved, previous) => c
                .saved_retirement_review(&saved, &previous)
                .map(|v| Update::RetirementReview(Box::new(v))),
            Self::Retire(review, phrase) => c
                .confirm_saved_retirement(*review, &phrase)
                .map(Update::Cleanup),
            Self::CancellationReview(v) => c
                .cancellation_review(&v)
                .map(|r| Update::CancellationReview(Box::new(r))),
            Self::Cancellation(v) => c
                .request_cancellation(*v)
                .map(|r| Update::Cancellation(Box::new(r))),
            Self::Fleet => c
                .fleet_source(true)
                .map(|s| Update::Fleet(Box::new(s)))
                .map_err(Into::into),
            Self::FleetPreview(v) => c
                .fleet_preview(*v)
                .map(|p| Update::Review(Box::new(Plan::Fleet(p)))),
            Self::FleetRestartStart(v) => c
                .fleet_restart_start(&v)
                .map(|p| Update::Review(Box::new(Plan::Fleet(p)))),
            Self::Queue(filter) => c
                .queue(None, filter)
                .map(|p| Update::Queue(Box::new(p)))
                .map_err(Into::into),
            Self::QueuePreview(v) => c
                .queue_preview(*v)
                .map(|p| Update::Review(Box::new(Plan::Queue(p)))),
            Self::QueuePlanPreview(v) => c
                .queue_plan_preview(*v)
                .map(|p| Update::Review(Box::new(Plan::GuardedQueue(p)))),
            Self::Inbox(filter) => c
                .inbox(None, filter)
                .map(|p| Update::Inbox(Box::new(p)))
                .map_err(Into::into),
            Self::InboxPreview(s) => c
                .inbox_preview(*s)
                .map(|p| Update::Review(Box::new(Plan::Inbox(p)))),
            Self::Meta(id) => {
                let meta = c.service_meta(&id)?;
                let allowed = c.connect()?.allows("service_meta_patch");
                Ok(Update::Meta(Box::new(meta), allowed))
            }
            Self::MetaPreview(v) => c
                .meta_preview(*v)
                .map(|p| Update::Review(Box::new(Plan::Meta(p)))),
            Self::History(id, cursor) => c
                .config_backups(&id, cursor.as_deref())
                .map(|p| Update::History(id, cursor.is_some(), Box::new(p)))
                .map_err(Failure::Core),
            Self::HistoryDiff(id, rev) => c
                .config_diff(&id, &rev)
                .map(|v| Update::HistoryDiff(Box::new(v)))
                .map_err(Failure::Core),
            Self::HistoryDrift(id) => c
                .config_drift(&id)
                .map(|v| Update::HistoryDrift(Box::new(v)))
                .map_err(Failure::Core),
            Self::RestorePreview(v) => {
                let p = c.config_restore_preview(&v.service, &v.revision)?;
                if p.backup_hash() != v.backup_hash || p.current_hash() != v.current_hash {
                    return Err(Failure::Stale);
                }
                Ok(Update::Review(Box::new(Plan::Restore(p))))
            }
            Self::ServiceForm(id, kind) => match kind {
                0 => c.action_form(&id).map(crate::service_forms::Form::Actions),
                1 => c.setup_form(&id).map(crate::service_forms::Form::Setup),
                _ => c.removal_form(&id).map(crate::service_forms::Form::Removal),
            }
            .map(Update::ServiceForm)
            .map_err(Failure::Core),
            Self::ActionPreview(v) => c
                .declared_action_preview(*v)
                .map(|p| Update::Review(Box::new(Plan::Service(p)))),
            Self::SetupPreview(v) => c
                .setup_step_preview(*v)
                .map(|p| Update::Review(Box::new(Plan::Service(p)))),
            Self::RemovalPreview(v) => c
                .removal_preview(*v)
                .map(|p| Update::Review(Box::new(Plan::Service(p)))),
            Self::Config(id) => c
                .config_form(&id)
                .map(|form| Update::Config(Box::new(form)))
                .map_err(Failure::Core),
            Self::ConfigPreview(batch) => c
                .config_preview(batch)
                .map(|plan| Update::Review(Box::new(Plan::Service(plan)))),
            Self::Preview(id, a) => c
                .preview(&id, a)
                .map(|p| Update::Review(Box::new(Plan::Service(p)))),
            Self::Catalog(id) => c
                .catalog_preview(&id)
                .map(|p| Update::Review(Box::new(Plan::Catalog(p)))),
            Self::Register(input) => c
                .registration_preview(input)
                .map(|p| Update::Review(Box::new(Plan::Catalog(p)))),
            Self::Execute(plan, response) => match *plan {
                Plan::Meta(p) => c.meta_execute(p).map(Receipt::Meta),
                Plan::Inbox(p) => c.inbox_execute(p).map(Receipt::Inbox),
                Plan::Queue(p) => c.queue_execute(p).map(Receipt::Queue),
                Plan::Fleet(p) => c.fleet_execute(p, &response).map(Receipt::Fleet),
                Plan::GuardedQueue(p) => c
                    .queue_plan_execute(p, &response)
                    .map(Receipt::GuardedQueue),
                Plan::Service(p) => c.execute(p, &response).map(Receipt::Service),
                Plan::Catalog(p) => c.catalog_execute(p, &response).map(Receipt::Service),
                Plan::Restore(p) => c.config_restore_execute(p, &response).map(Receipt::Restore),
            }
            .map(|r| Update::Receipt(Box::new(r))),
            Self::Poll(receipt) => match *receipt {
                Receipt::Meta(v) => Ok(Receipt::Meta(v)),
                Receipt::Inbox(v) => Ok(Receipt::Inbox(v)),
                Receipt::Queue(v) => Ok(Receipt::Queue(v)),
                Receipt::Fleet(v) => c.fleet_operation(&v).map(Receipt::Fleet),
                Receipt::GuardedQueue(v) => c.queue_plan_operation(&v).map(Receipt::GuardedQueue),
                Receipt::Service(v) => c.operation(&v).map(Receipt::Service),
                Receipt::Restore(v) => c.config_restore_operation(&v).map(Receipt::Restore),
            }
            .map(|r| Update::Receipt(Box::new(r))),
        }
    }
}
#[derive(Default)]
pub struct Operations {
    pub store: Option<crate::durable::Shared>,
    saved: Option<Box<lasso_core::SavedObservation>>,
    retirement_review: Option<Box<lasso_core::SavedRetirementReview>>,
    pub open: bool,
    registration: Option<[String; 4]>,
    config: Option<crate::config_editor::ConfigEditor>,
    external: Option<Box<crate::external_editor::Request>>,
    service_form: Option<crate::service_forms::ServiceForm>,
    history: Option<crate::history_view::HistoryView>,
    metadata: Option<crate::meta_editor::MetaEditor>,
    inbox: Option<crate::inbox_view::InboxView>,
    queue: Option<crate::queue_view::QueueView>,
    fleet: Option<crate::fleet_view::FleetView>,
    cancel_review: Option<Box<lasso_core::CancellationReview>>,
    cancel_notice: Option<&'static str>,
    restart_intent: bool,
    restart_stop: Option<lasso_core::forms::FleetReceipt>,
    field: usize,
    pub queued: Option<Command>,
    busy: bool,
    legacy_epoch: Option<u64>,
    plan: Option<Box<Plan>>,
    last: Option<Box<Receipt>>,
    error: Option<String>,
    input: String,
    next: Option<Instant>,
    offset: usize,
    limit: usize,
    uncertain: bool,
    remaining: std::collections::VecDeque<String>,
}
impl Operations {
    pub fn fleet(&mut self, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start("runtime", Action::Configure, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::Fleet);
        }
    }

    pub fn queue(&mut self, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start("Queue", Action::QueuePlan, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::Queue(lasso_core::forms::QueueFilter::All));
        }
    }

    pub fn inbox(&mut self, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start("Inbox", Action::Configure, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::Inbox(lasso_core::forms::InboxFilter::All));
        }
    }

    pub fn metadata(&mut self, id: &str, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start(id, Action::Configure, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::Meta(id.into()));
        }
    }
    pub fn history(&mut self, id: &str, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start(id, Action::Configure, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::History(id.into(), None));
        }
    }
    pub fn service_form(&mut self, id: &str, kind: u8, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start(id, Action::DeclaredAction, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::ServiceForm(id.into(), kind));
        }
    }
    pub fn config(&mut self, id: &str, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start(id, Action::ConfigPatch, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::Config(id.into()));
        }
    }
    pub fn catalog(&mut self, package: &str, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start(package, Action::Install, demo);
        if !demo && self.queued.is_some() {
            self.queued = Some(Command::Catalog(package.into()));
        }
    }
    pub fn register(&mut self, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        self.start("released service", Action::Registration, demo);
        if !demo && self.queued.is_some() {
            self.queued = None;
            self.registration = Some(Default::default());
            self.field = 0;
        }
    }

    pub fn cancel_batch(&mut self) {
        self.remaining.clear();
    }
    pub fn batch(&mut self, ids: &std::collections::BTreeSet<String>, action: Action, demo: bool) {
        if self.locked() {
            self.open = true;
            return;
        }
        let mut ids = ids.iter();
        if let Some(first) = ids.next() {
            self.start(first, action, demo);
            if !demo {
                self.remaining = ids.cloned().collect();
            }
        }
    }
    fn advance(&self) -> Option<Action> {
        self.last
            .as_ref()
            .filter(|r| {
                r.terminal()
                    && r.status() == "succeeded"
                    && !self.remaining.is_empty()
                    && !self.locked()
                    && self.error.is_none()
            })
            .map(|r| r.action())
    }
    fn restart_ready(&self) -> bool {
        self.restart_intent
            && self.plan.is_none()
            && !self.locked()
            && self.error.is_none()
            && self.restart_stop.as_ref().is_some_and(|stop| {
                stop.status() == "succeeded"
                    && stop.settled()
                    && stop.readback() == lasso_core::forms::FleetReadback::Verified
                    && self
                        .last
                        .as_ref()
                        .is_some_and(|r| r.operation_id() == stop.operation_id())
            })
    }
    pub fn start(&mut self, id: &str, action: Action, demo: bool) {
        self.open = true;
        if self.locked() {
            return;
        }
        self.cancel_batch();
        self.cancel_review = None;
        self.cancel_notice = None;
        self.offset = 0;
        self.error = None;
        self.last = None;
        self.plan = None;
        self.registration = None;
        self.config = None;
        self.service_form = None;
        self.history = None;
        self.metadata = None;
        self.inbox = None;
        self.queue = None;
        self.fleet = None;
        self.restart_intent = false;
        self.restart_stop = None;
        if demo {
            self.error = Some("Offline demo · lifecycle requests require live Core".into());
            return;
        }
        self.queued = Some(Command::Preview(id.to_owned(), action));
    }
    pub fn locked(&self) -> bool {
        self.store.as_ref().is_some_and(|s| s.blocked()) || self.session_locked()
    }
    pub fn session_locked(&self) -> bool {
        self.uncertain
            || self.busy
            || self.external.is_some()
            || self.queued.is_some()
            || self.last.as_ref().is_some_and(|r| !r.settled())
    }
    pub fn take_external(&mut self) -> Option<Box<crate::external_editor::Request>> {
        if self.busy || self.queued.is_some() || self.uncertain {
            return None;
        }
        self.external.take()
    }
    pub fn external_result(
        &mut self,
        result: Result<Option<lasso_core::forms::ConfigBatch>, &'static str>,
    ) {
        if let Some(editor) = &mut self.config {
            editor.external_result(result);
        }
    }
    pub fn take_for_epoch(&mut self, epoch: u64) -> Option<Command> {
        let command = self.take()?;
        self.legacy_epoch = command.legacy_read().then_some(epoch);
        Some(command)
    }
    pub fn finish_legacy_epoch(&mut self, reply_epoch: u64, current_epoch: u64) -> bool {
        if self.legacy_epoch != Some(reply_epoch) {
            return false;
        }
        self.legacy_epoch = None;
        if reply_epoch != current_epoch {
            self.receive(Err(Failure::Stale));
            return false;
        }
        true
    }
    #[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
    pub fn legacy_test_state(&self) -> (bool, Option<String>) {
        (self.busy, self.error.clone())
    }
    pub fn take(&mut self) -> Option<Command> {
        if self.queued.is_none()
            && self.cancel_review.is_none()
            && self.next.is_some_and(|t| Instant::now() >= t)
        {
            self.next = None;
            self.queued = self.last.clone().map(Command::Poll)
        }
        let cmd = self.queued.take()?;
        self.busy = true;
        Some(cmd)
    }
    pub fn receive(&mut self, reply: Reply) {
        self.legacy_epoch = None;
        self.busy = false;
        self.offset = 0;
        self.error = None;
        match reply {
            Ok(Update::CancellationReview(v)) => self.cancel_review = Some(v),
            Ok(Update::Cancellation(v)) => {
                use lasso_core::CancellationStatus::*;
                self.cancel_notice = Some(match v.status() {
                    Requested => "Cancellation requested · read original operation for completion",
                    Unsupported => {
                        "Core reports cancellation unsupported · original operation retained"
                    }
                    TooLate => "Core reports cancellation too late · read original operation",
                    Uncertain => {
                        "Cancellation outcome unknown · do not repeat · read original operation"
                    }
                });
                self.last = Some(Box::new(Receipt::Service(v.into_receipt())));
                self.next = Some(Instant::now());
            }
            Ok(Update::LegacyProposal(_, _) | Update::LegacyFailure(_)) => {
                self.error = Some("Legacy proposal requires the current UI epoch".into())
            }
            Ok(Update::Saved(v)) => self.saved = Some(v),
            Ok(Update::RetirementReview(v)) => {
                self.retirement_review = Some(v);
                self.input.clear();
            }
            Ok(Update::LocalRetired(true)) => {
                self.saved = None;
                self.error =
                    Some("Local metadata retired. No backend action was submitted.".into());
            }
            Ok(Update::LocalRetired(false) | Update::Cleanup(_)) => {
                self.error = Some("Local retirement unconfirmed; preserve recovery evidence".into())
            }
            Ok(Update::Fleet(v)) => self.fleet = Some(crate::fleet_view::FleetView::new(*v)),
            Ok(Update::Queue(v)) => self.queue = Some(crate::queue_view::QueueView::new(*v)),
            Ok(Update::Inbox(v)) => self.inbox = Some(crate::inbox_view::InboxView::new(*v)),
            Ok(Update::Meta(v, writable)) => {
                self.metadata = Some(crate::meta_editor::MetaEditor::new(*v, writable))
            }
            Ok(Update::History(id, more, page)) => {
                if more {
                    if let Some(h) = &mut self.history {
                        h.append(*page)
                    }
                } else {
                    self.history = Some(crate::history_view::HistoryView::new(id, *page))
                }
            }
            Ok(Update::HistoryDiff(d)) => {
                if let Some(h) = &mut self.history {
                    h.diff(*d)
                }
            }
            Ok(Update::HistoryDrift(d)) => {
                if let Some(h) = &mut self.history {
                    h.drift(*d)
                }
            }
            Ok(Update::ServiceForm(v)) => {
                self.service_form = Some(crate::service_forms::ServiceForm::new(v))
            }
            Ok(Update::Config(form)) => {
                self.config = Some(crate::config_editor::ConfigEditor::new(*form))
            }
            Ok(Update::Review(p)) => {
                self.plan = Some(p);
                self.input.clear()
            }
            Ok(Update::Receipt(r)) => {
                if self.restart_intent
                    && let Receipt::Fleet(v) = r.as_ref()
                {
                    if v.action() == lasso_core::forms::FleetAction::StopAll {
                        self.restart_stop = Some(v.clone());
                    } else if v.action() == lasso_core::forms::FleetAction::StartAll && v.settled()
                    {
                        self.restart_intent = false;
                    }
                }
                if !r.terminal() {
                    self.next = Some(Instant::now() + Duration::from_secs(1))
                }
                self.last = Some(r)
            }
            Err(e) => {
                self.cancel_batch();
                self.uncertain = e == Failure::Uncertain;
                self.error = Some(e.to_string())
            }
        }
    }
    pub fn receive_legacy(
        &mut self,
        original: lasso_core::SavedOperation,
        proposal: lasso_core::SavedLegacyObservation,
        reply_epoch: u64,
        current_epoch: u64,
    ) {
        if !self.finish_legacy_epoch(reply_epoch, current_epoch) {
            return;
        }
        if self
            .store
            .as_ref()
            .is_some_and(|s| s.migrate(&original, &proposal))
        {
            let (_, observation) = proposal.into_parts();
            self.receive(Ok(Update::Saved(Box::new(observation))));
        } else {
            self.receive(Err(Failure::Stale));
        }
    }
    pub fn input(&mut self, key: Option<KeyCode>, e: Event) -> bool {
        if self.busy || self.queued.is_some() || self.external.is_some() {
            return false;
        }
        if self.plan.is_none() && self.last.as_ref().is_none_or(|r| r.settled()) {
            if self.retirement_review.is_some() {
                match (key, e) {
                    (Some(Esc), _) => {
                        self.retirement_review = None;
                        self.input.clear();
                    }
                    (Some(Enter), _) => {
                        self.queued = self
                            .retirement_review
                            .take()
                            .map(|r| Command::Retire(r, std::mem::take(&mut self.input)));
                    }
                    (Some(Backspace), _) => {
                        self.input.pop();
                    }
                    (_, Event::Paste(s))
                        if s.len() + self.input.len() <= 256
                            && !s.chars().any(char::is_control) =>
                    {
                        self.input.push_str(&s)
                    }
                    (Some(Char(c)), _) if !c.is_control() && self.input.len() < 256 => {
                        self.input.push(c)
                    }
                    _ => {}
                }
                return false;
            }
            if let Some(pending) = self.store.as_ref().and_then(|s| s.pending()) {
                match key {
                    Some(F(5)) => {
                        let previous = self.saved.take();
                        let store = self.store.clone();
                        // Explicit metadata-only inspection drops all private
                        // continuation and batch state, while retaining custody.
                        *self = Self {
                            store,
                            open: true,
                            ..Default::default()
                        };
                        self.queued = Some(if pending.is_legacy() {
                            Command::SavedLegacyRead(pending)
                        } else {
                            Command::SavedRead(pending, previous)
                        });
                        return false;
                    }
                    Some(Char('t')) if self.saved.as_ref().is_some_and(|s| s.settled()) => {
                        self.queued = self
                            .saved
                            .take()
                            .map(|s| Command::RetirementReview(pending, s));
                        return false;
                    }
                    _ => {}
                }
            }
        }
        if self.uncertain {
            if key == Some(Esc) {
                self.cancel_batch();
                self.open = false;
                return true;
            }
            return false;
        }
        if self.cancel_review.is_some() {
            match key {
                Some(Esc) => self.cancel_review = None,
                Some(Char('y')) => {
                    let review = self.cancel_review.take().unwrap();
                    if self
                        .last
                        .as_ref()
                        .and_then(|r| r.cancellable())
                        .is_some_and(|r| r.operation_id() == review.operation_id())
                    {
                        self.queued = Some(Command::Cancellation(review));
                    } else {
                        self.error = Some(
                            "Original operation is no longer eligible for cancellation".into(),
                        );
                    }
                }
                _ => {}
            }
            return false;
        }
        if key == Some(Char('C'))
            && self.plan.is_none()
            && let Some(receipt) = self.last.as_ref().and_then(|r| r.cancellable())
        {
            self.queued = Some(Command::CancellationReview(Box::new(receipt.clone())));
            return false;
        }
        if self.plan.is_none()
            && self.last.is_none()
            && let Some(view) = &mut self.fleet
        {
            use crate::fleet_view::Edit;
            match view.input(key) {
                Edit::None => {}
                Edit::Close => {
                    self.fleet = None;
                    self.open = false;
                    return true;
                }
                Edit::Reload => {
                    self.fleet = None;
                    self.queued = Some(Command::Fleet);
                }
                Edit::Preview(v) => self.queued = Some(Command::FleetPreview(v)),
                Edit::Restart(v) => {
                    self.restart_intent = true;
                    self.restart_stop = None;
                    self.queued = Some(Command::FleetPreview(v));
                }
            }
            return false;
        }
        if self.plan.is_none()
            && self.last.is_none()
            && let Some(view) = &mut self.queue
        {
            use crate::queue_view::Edit;
            match view.input(key, e) {
                Edit::None => {}
                Edit::Close => {
                    self.queue = None;
                    self.fleet = None;
                    self.open = false;
                    return true;
                }
                Edit::Reload(f) => {
                    self.queue = None;
                    self.fleet = None;
                    self.queued = Some(Command::Queue(f));
                }
                Edit::Preview(v) => self.queued = Some(Command::QueuePreview(v)),
                Edit::Plan(v) => self.queued = Some(Command::QueuePlanPreview(v)),
            }
            return false;
        }
        if self.plan.is_none()
            && self.last.is_none()
            && let Some(view) = &mut self.inbox
        {
            use crate::inbox_view::Edit;
            match view.input(key) {
                Edit::None => {}
                Edit::Close => {
                    self.inbox = None;
                    self.queue = None;
                    self.fleet = None;
                    self.open = false;
                    return true;
                }
                Edit::Reload(f) => {
                    self.inbox = None;
                    self.queue = None;
                    self.fleet = None;
                    self.queued = Some(Command::Inbox(f));
                }
                Edit::Preview(s) => self.queued = Some(Command::InboxPreview(s)),
            }
            return false;
        }
        if self.plan.is_none()
            && self.last.is_none()
            && let Some(editor) = &mut self.metadata
        {
            use crate::meta_editor::Edit;
            match editor.input(key, e) {
                Edit::None => {}
                Edit::Close => {
                    self.metadata = None;
                    self.inbox = None;
                    self.queue = None;
                    self.fleet = None;
                    self.open = false;
                    return true;
                }
                Edit::Preview(v) => self.queued = Some(Command::MetaPreview(v)),
            }
            return false;
        }
        if self.plan.is_none()
            && self.last.is_none()
            && let Some(history) = &mut self.history
        {
            use crate::history_view::Edit;
            match history.input(key) {
                Edit::None => {}
                Edit::Close => {
                    self.history = None;
                    self.metadata = None;
                    self.inbox = None;
                    self.queue = None;
                    self.fleet = None;
                    self.open = false;
                    return true;
                }
                Edit::More(c) => {
                    self.queued = Some(Command::History(history.service.clone(), Some(c)))
                }
                Edit::Reload => self.queued = Some(Command::History(history.service.clone(), None)),
                Edit::Diff(rev) => {
                    self.queued = Some(Command::HistoryDiff(history.service.clone(), rev))
                }
                Edit::Drift => self.queued = Some(Command::HistoryDrift(history.service.clone())),
                Edit::Restore(v) => self.queued = Some(Command::RestorePreview(v)),
            }
            return false;
        }
        if self.plan.is_none()
            && self.last.is_none()
            && let Some(editor) = &mut self.service_form
        {
            use crate::service_forms::Edit;
            match editor.input(key, e) {
                Edit::None => {}
                Edit::Close => {
                    self.service_form = None;
                    self.history = None;
                    self.open = false;
                    return true;
                }
                Edit::Action(v) => self.queued = Some(Command::ActionPreview(Box::new(v))),
                Edit::Setup(v) => self.queued = Some(Command::SetupPreview(Box::new(v))),
                Edit::Removal(v) => self.queued = Some(Command::RemovalPreview(Box::new(v))),
            }
            return false;
        }
        if self.plan.is_none()
            && self.last.is_none()
            && let Some(editor) = &mut self.config
        {
            match editor.input(key, e) {
                crate::config_editor::Edit::None => {}
                crate::config_editor::Edit::Close => {
                    self.config = None;
                    self.open = false;
                    return true;
                }
                crate::config_editor::Edit::External(request) => self.external = Some(request),
                crate::config_editor::Edit::Preview(batch) => {
                    self.queued = Some(Command::ConfigPreview(batch));
                    self.error = None;
                }
            }
            return false;
        }
        if let Some(fields) = &mut self.registration {
            match (key, e) {
                (Some(Esc), _) => {
                    self.registration = None;
                    self.open = false;
                    return true;
                }
                (Some(Tab), _) => self.field = (self.field + 1) % 4,
                (Some(BackTab), _) => self.field = (self.field + 3) % 4,
                (Some(Enter), _) if self.field < 3 => self.field += 1,
                (Some(Enter), _) => {
                    let [repo, tag, expected_commit, expected_manifest_sha256] =
                        self.registration.take().unwrap();
                    self.queued = Some(Command::Register(RegisterInput {
                        repo,
                        tag,
                        expected_commit,
                        expected_manifest_sha256,
                    }));
                }
                (Some(Backspace), _) => {
                    fields[self.field].pop();
                }
                (_, Event::Paste(s))
                    if s.len() + fields[self.field].len() <= 256
                        && !s.chars().any(char::is_control) =>
                {
                    fields[self.field].push_str(&s)
                }
                (Some(Char(c)), _) if !c.is_control() && fields[self.field].len() < 256 => {
                    fields[self.field].push(c)
                }
                _ => {}
            }
            return false;
        }
        match key {
            Some(Enter) if self.restart_ready() => {
                self.queued = self
                    .restart_stop
                    .clone()
                    .map(|r| Command::FleetRestartStart(Box::new(r)));
                self.last = None;
                self.fleet = None;
            }
            Some(Enter) if self.advance().is_some() => {
                let action = self.advance().unwrap();
                let id = self.remaining.pop_front().unwrap();
                self.last = None;
                self.queued = Some(Command::Preview(id, action));
            }
            Some(Esc) => {
                self.cancel_batch();
                self.restart_intent = false;
                self.plan = None;
                self.config = None;
                self.service_form = None;
                self.input.clear();
                self.open = false;
                return true;
            }
            Some(PageUp | Up) => self.offset = self.offset.saturating_sub(4),
            Some(PageDown | Down) => self.offset = (self.offset + 4).min(self.limit),
            Some(F(5))
                if self.plan.is_none() && self.last.as_ref().is_some_and(|r| !r.settled()) =>
            {
                self.next = Some(Instant::now())
            }
            _ => {
                if let Some(p) = &self.plan {
                    match (key, e) {
                        (Some(Enter), _)
                            if self.input == p.phrase() && self.offset == self.limit =>
                        {
                            self.queued = Some(Command::Execute(
                                self.plan.take().unwrap(),
                                std::mem::take(&mut self.input),
                            ));
                            self.error = None;
                            self.last = None
                        }
                        (Some(Enter), _) => {
                            self.error = Some(
                                if self.offset < self.limit {
                                    "Review all effects with Page Down"
                                } else {
                                    "Type the exact confirmation phrase"
                                }
                                .into(),
                            )
                        }
                        (_, Event::Paste(s))
                            if s.len() + self.input.len() <= 512
                                && !s.chars().any(char::is_control) =>
                        {
                            self.input.push_str(&s)
                        }
                        (_, Event::Key(k))
                            if k.modifiers.contains(KeyModifiers::CONTROL)
                                && k.code == Char('u') =>
                        {
                            self.input.clear()
                        }
                        (Some(Backspace), _) => {
                            self.input.pop();
                        }
                        (Some(Char(c)), _) if !c.is_control() && self.input.len() < 512 => {
                            self.input.push(c)
                        }
                        _ => {}
                    }
                }
            }
        }
        false
    }
    pub fn draw(&mut self, f: &mut Frame, hits: &mut Hits, endpoint: &str) {
        let r = f.area();
        hits.clear();
        let w = r.width.min(100) - 4;
        let h = r.height.min(36) - 2;
        let box_area = Rect::new((r.width - w) / 2, (r.height - h) / 2, w, h);
        f.render_widget(Clear, box_area);
        let area = pane(
            f,
            box_area,
            format!(" F3  /  Operations  ·  {} ", safe(endpoint)),
        );
        if !self.uncertain
            && self.plan.is_none()
            && self.last.is_none()
            && !self.busy
            && self.queued.is_none()
            && let Some(view) = &self.fleet
        {
            view.draw(f, area, self.error.as_deref());
            return;
        }
        if !self.uncertain
            && self.plan.is_none()
            && self.last.is_none()
            && !self.busy
            && self.queued.is_none()
            && let Some(view) = &self.queue
        {
            view.draw(f, area, self.error.as_deref());
            return;
        }
        if !self.uncertain
            && self.plan.is_none()
            && self.last.is_none()
            && !self.busy
            && self.queued.is_none()
            && let Some(view) = &self.inbox
        {
            view.draw(f, area, self.error.as_deref());
            return;
        }
        if !self.uncertain
            && self.plan.is_none()
            && self.last.is_none()
            && !self.busy
            && self.queued.is_none()
            && let Some(editor) = &self.metadata
        {
            editor.draw(f, area, self.error.as_deref());
            return;
        }
        if !self.uncertain
            && self.plan.is_none()
            && self.last.is_none()
            && !self.busy
            && self.queued.is_none()
            && let Some(history) = &mut self.history
        {
            history.draw(f, area, self.error.as_deref());
            return;
        }
        if !self.uncertain
            && self.plan.is_none()
            && self.last.is_none()
            && !self.busy
            && self.queued.is_none()
            && let Some(editor) = &self.service_form
        {
            editor.draw(f, area, self.error.as_deref());
            return;
        }
        if !self.uncertain
            && self.plan.is_none()
            && self.last.is_none()
            && !self.busy
            && self.queued.is_none()
            && let Some(editor) = &self.config
        {
            editor.draw(f, area, self.error.as_deref());
            return;
        }
        let [content, confirm, error, buttons_area] = Layout::vertical([
            Constraint::Min(4),
            Constraint::Length(4),
            Constraint::Length(2),
            Constraint::Length(1),
        ])
        .areas(area);
        let mut lines = vec![];
        let mut add = |s: String, c| {
            for l in wrap(&s, content.width - 2) {
                lines.push(Line::from(format!(" {l}").fg(c)))
            }
        };
        if let Some(id) = self.remaining.front() {
            add(
                format!(
                    "{} remaining · next {} · Esc cancels queue",
                    self.remaining.len(),
                    safe(id)
                ),
                LAV,
            )
        }
        if let Some(stop) = &self.restart_stop {
            add(
                format!(
                    "Restart sequence · Stop root {} · {}",
                    stop.operation_id(),
                    stop.status()
                ),
                LAV,
            );
            if self.restart_ready() {
                add(
                    "Stop all verified · Enter reviews a fresh Start all · Esc leaves stopped"
                        .into(),
                    AMBER,
                );
            } else if self.plan.is_some() {
                add(
                    "Start all requires its own confirmation · Esc leaves a partial sequence"
                        .into(),
                    AMBER,
                );
            }
        }
        if self.uncertain {
            add(
                "Unresolved dispatch · original connection retained".into(),
                AMBER,
            );
            add("No replacement preview or retry is available".into(), DIM);
        } else if let Some(review) = &self.retirement_review {
            add("Retire resolved local metadata only".into(), CYAN);
            add(
                "No backend effect, retry, cancellation or private postcondition is inferred."
                    .into(),
                DIM,
            );
            add(
                format!("Type the exact local phrase: {}", safe(review.phrase())),
                AMBER,
            );
            add(format!("> {}", safe(&self.input)), INK);
            add("Enter confirms · Esc retains metadata".into(), DIM);
        } else if let Some(saved) = &self.saved {
            add(
                format!(
                    "Saved root {} · {} · {}",
                    safe(saved.operation_id()),
                    safe(saved.status()),
                    safe(saved.phase())
                ),
                CYAN,
            );
            add(
                "Metadata-only read · no execution or cancellation capability".into(),
                DIM,
            );
            add(
                if saved.settled() {
                    "F5 fresh read · t review local retirement"
                } else {
                    "Unresolved · F5 reads original root · metadata retained"
                }
                .into(),
                AMBER,
            );
        } else if let Some(review) = &self.cancel_review {
            add("Review cancellation · explicit request only".into(), CYAN);
            add(format!("Original operation {}", review.operation_id()), INK);
            add(format!("Service {}", review.service_id()), INK);
            for target in review.targets() {
                add(format!("  ◆ {target}"), INK);
            }
            add(
                "y requests cancellation · Esc keeps tracking · no execution retry".into(),
                AMBER,
            );
            add(
                "Only original operation readback can establish completion".into(),
                DIM,
            );
        } else if let Some(fields) = &self.registration {
            add(
                "Register an approved released service · Tab fields · Enter review · Esc cancel"
                    .into(),
                CYAN,
            );
            for (i, label) in [
                "Repository (owner/repo)",
                "Release tag",
                "Exact commit (40 hex)",
                "Manifest SHA256 (64 hex)",
            ]
            .iter()
            .enumerate()
            {
                add(
                    format!(
                        "{} {label}: {}",
                        if i == self.field { "›" } else { " " },
                        safe(&fields[i])
                    ),
                    if i == self.field { AMBER } else { INK },
                );
            }
        } else if let Some(p) = &self.plan {
            match p.as_ref() {
                Plan::Queue(v) => {
                    for line in v.review_lines() {
                        add(line, INK);
                    }
                }
                Plan::GuardedQueue(v) => {
                    for line in v.review_lines() {
                        add(line, INK);
                    }
                }
                _ => {}
            }
            if let Plan::Inbox(p) = p.as_ref() {
                for line in p.review_lines() {
                    add(line, INK);
                }
            }
            if let Plan::Meta(p) = p.as_ref() {
                for line in p.review_lines() {
                    add(line, INK);
                }
            }
            if let Plan::Restore(p) = p.as_ref() {
                let (added, removed) = p.diff_summary();
                add(
                    format!(
                        "Selected backup {} · {} added / {} removed redacted lines",
                        p.revision_id(),
                        added,
                        removed
                    ),
                    INK,
                );
            }
            if let Plan::Catalog(p) = p.as_ref() {
                for line in p.provenance() {
                    add(line, INK);
                }
            }
            if let Plan::Service(p) = p.as_ref()
                && let Some(lines) = p.selected_review()
            {
                for line in lines {
                    add(line, INK);
                }
            }
            if let Plan::Service(p) = p.as_ref()
                && let Some(changes) = p.config_changes()
            {
                add("Staged configuration changes".into(), CYAN);
                for change in changes {
                    add(change, INK);
                }
            }
            if let Plan::Service(p) = p.as_ref()
                && let Some(candidate) = p.candidate_id()
            {
                add(format!("Core candidate release tag · {candidate}"), INK);
            }
            add(format!("Review {}  /  {}", p.verb(), p.service_id()), AMBER);
            if matches!(p.as_ref(), Plan::Meta(_) | Plan::Inbox(_) | Plan::Queue(_)) {
                add("Bound to the original Core source revision".into(), DIM);
            } else {
                add(format!("Expires  {}", p.expires_at()), DIM);
            }
            add(format!("Targets  ·  {}", p.targets().len()), CYAN);
            for t in p.targets() {
                add(format!("  ◆ {t}"), INK)
            }
            add("Effects".into(), CYAN);
            for t in p.effects() {
                add(format!("  → {t}"), INK)
            }
            f.render_widget(
                Paragraph::new(vec![
                    if p.phrase().is_empty() {
                        " Core requires no phrase · Enter explicitly submits"
                    } else {
                        " Type the exact phrase to submit"
                    }
                    .fg(DIM)
                    .into(),
                    format!(" {}", p.phrase()).fg(AMBER).into(),
                    format!(" › {}▏", safe(&self.input))
                        .fg(INK)
                        .bg(FOCUS)
                        .into(),
                ]),
                confirm,
            );
        } else if self.busy || self.queued.is_some() {
            add("Waiting for Core…".into(), CYAN)
        } else if let Some(r) = &self.last {
            add(format!("{}  /  {}", r.verb(), r.service_id()), CYAN);
            add(
                format!("Status  {}   ·   Phase  {}", r.status(), r.phase()),
                if matches!(r.status(), "succeeded" | "applied") {
                    GREEN
                } else {
                    AMBER
                },
            );
            if !r.operation_id().is_empty() {
                add(format!("Operation  {}", r.operation_id()), INK);
            }
            if r.cancellable().is_some() {
                add("C Review cancellation".into(), AMBER);
            }
            if let Some(notice) = self.cancel_notice {
                add(notice.into(), AMBER);
            }
            for state in r.postconditions() {
                add(state, INK);
            }
            for t in r.targets() {
                add(format!("  ◆ {t}"), DIM)
            }
            if !r.terminal() {
                add("Tracking Core receipt · F5 reads status again".into(), LAV)
            } else if !r.settled() {
                add(
                    "Unresolved Core receipt · F5 reads original status".into(),
                    AMBER,
                )
            }
        } else if self.error.is_none() {
            add("No operations this session".into(), DIM);
            add(
                "Select a service in Stack · s start · x stop · r restart".into(),
                INK,
            )
        }
        if let Some(notice) = self.store.as_ref().and_then(|s| s.notice()) {
            add(notice.into(), AMBER);
        }
        if self.locked() && !self.busy && self.queued.is_none() {
            add(
                if self.uncertain {
                    "F3 keeps this unresolved submission in this session · Ctrl+C exits"
                } else {
                    "F3 keeps the latest receipt in this session · Ctrl+C exits"
                }
                .into(),
                DIM,
            );
        }
        self.limit = lines.len().saturating_sub(content.height as usize);
        self.offset = self.offset.min(self.limit);
        f.render_widget(
            Paragraph::new(lines).scroll((self.offset as u16, 0)),
            content,
        );
        if let Some(err) = &self.error {
            f.render_widget(
                Paragraph::new(safe(err))
                    .fg(AMBER)
                    .wrap(ratatui::widgets::Wrap { trim: true }),
                error,
            )
        }
        if !self.busy && self.queued.is_none() {
            buttons(
                f,
                hits,
                buttons_area,
                &[
                    (" Esc Back ", Esc),
                    (" PgUp ", PageUp),
                    (" PgDn ", PageDown),
                    if self.cancel_review.is_some() {
                        (" y Request cancel ", Char('y'))
                    } else if self.plan.is_some() {
                        (" Enter Confirm ", Enter)
                    } else if self.advance().is_some() {
                        (" Enter Next preview ", Enter)
                    } else {
                        (" F5 Status ", F(5))
                    },
                ],
                None,
            )
        }
    }
}

#[test]
fn marked_actions_only_queue_one_preview_and_stop_on_denial() {
    let mut ops = Operations::default();
    ops.batch(
        &["api".to_owned(), "worker".to_owned()].into(),
        Action::Stop,
        false,
    );
    assert!(matches!(ops.take(),Some(Command::Preview(id,Action::Stop)) if id=="api"));
    assert!(ops.take().is_none());
    ops.receive(Err(Failure::Core(lasso_core::Error::PermissionDenied)));
    assert!(ops.remaining.is_empty() && ops.take().is_none());
    assert!(ops.advance().is_none());
}

#[cfg(test)]
mod catalog_tests {
    use super::*;
    fn key(o: &mut Operations, k: KeyCode) {
        o.input(
            Some(k),
            Event::Key(crossterm::event::KeyEvent::new(k, KeyModifiers::NONE)),
        );
    }
    #[test]
    fn catalog_and_register_cannot_replace_queued_operations() {
        let mut o = Operations::default();
        o.start("original", Action::Start, false);
        o.catalog("other", false);
        o.register(false);
        assert!(matches!(o.take(),Some(Command::Preview(id,Action::Start)) if id=="original"));
        assert!(o.registration.is_none());
    }
    #[test]
    fn registration_editor_owns_navigation_and_cancels_without_request() {
        let mut o = Operations::default();
        o.register(false);
        assert!(o.take().is_none());
        key(&mut o, Char('5'));
        key(&mut o, Tab);
        key(&mut o, Char('q'));
        assert_eq!(o.registration.as_ref().unwrap()[0], "5");
        assert_eq!(o.registration.as_ref().unwrap()[1], "q");
        key(&mut o, Esc);
        assert!(!o.open && o.take().is_none());
    }
    #[test]
    fn registration_submits_only_after_all_fields_and_explicit_review() {
        let mut o = Operations::default();
        o.register(false);
        for (i, value) in ["org/repo", "v1", &"a".repeat(40), &"b".repeat(64)]
            .iter()
            .enumerate()
        {
            o.input(None, Event::Paste(value.to_string()));
            if i < 3 {
                key(&mut o, Tab)
            }
        }
        assert!(o.take().is_none());
        key(&mut o, Enter);
        let Some(Command::Register(input)) = o.take() else {
            panic!("registration command")
        };
        assert_eq!(input.repo, "org/repo");
        assert_eq!(input.expected_commit, "a".repeat(40));
    }
    #[test]
    fn demo_catalog_and_registration_never_queue() {
        let mut o = Operations::default();
        o.catalog("pkg", true);
        assert!(o.take().is_none());
        o.register(true);
        assert!(o.take().is_none());
        assert!(o.registration.is_none());
    }
    #[test]
    fn keyboard_form_renders_at_minimum_terminal() {
        let mut o = Operations::default();
        o.register(false);
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        t.draw(|f| o.draw(f, &mut vec![], "http://127.0.0.1:1"))
            .unwrap();
        let b = t.backend().buffer();
        let text = (0..24)
            .map(|y| (0..80).map(|x| b[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("Manifest SHA256") && text.contains("Repository"));
    }
}
#[test]
fn uncertain_submission_cannot_reenter_a_retained_action_form() {
    let available = serde_json::json!({"supported":true,"available":true,"reasonCode":null});
    let form = serde_json::json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":{"serviceId":"app","definitionRevision":"definition","availability":available,"actions":[{"actionId":"run","description":"Run","definitionRevision":"definition","payloadPolicy":{"inline":false,"references":false,"allowMixed":false,"required":false},"inputFields":null,"payloadReferences":[],"requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:lifecycle:write"],"declaredPermission":"execute","availability":available,"expectedRevision":"conditional"}]}});
    let form = lasso_core::forms::ActionForm::decode(form.to_string().as_bytes(), "app").unwrap();
    let mut o = Operations {
        open: true,
        service_form: Some(crate::service_forms::ServiceForm::new(
            crate::service_forms::Form::Actions(form),
        )),
        ..Default::default()
    };
    o.receive(Err(Failure::Uncertain));
    o.input(
        Some(Char('p')),
        Event::Key(crossterm::event::KeyEvent::new(
            Char('p'),
            KeyModifiers::NONE,
        )),
    );
    assert!(
        o.queued.is_none(),
        "an unknown dispatch cannot create a replacement preview"
    );
    assert!(o.locked());
    assert!(o.input(
        Some(Esc),
        Event::Key(crossterm::event::KeyEvent::new(Esc, KeyModifiers::NONE))
    ));
    o.start("other", Action::Start, false);
    assert!(o.queued.is_none() && o.locked());
}
