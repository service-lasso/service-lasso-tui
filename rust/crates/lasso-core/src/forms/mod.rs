//! Typed mutation form inputs. Availability and rendered metadata never grant dispatch.
mod field;
pub use field::{ConfigField, ConfigValue, FieldKind};
mod config;
pub use config::{ConfigBatch, ConfigForm, ConfigReadback};

mod service;
pub use service::{
    RemovalCategory, RemovalForm, RemovalSelection, SetupForm, SetupSelection, SetupStep,
};

mod numbers;

mod private_json;

mod payload;
pub use payload::{DeclaredPayload, PayloadSchema};

mod actions;
pub use actions::{ActionForm, ActionSelection, DeclaredAction, PayloadReference};

impl crate::Client {
    pub(crate) async fn mutation_form<T>(
        &self,
        service: &str,
        route: &str,
        decode: fn(&[u8], &str) -> Result<T, crate::Error>,
    ) -> Result<T, crate::Error> {
        if !crate::wire::service_id(service) {
            return Err(crate::Error::InvalidResponse);
        }
        let raw = self
            .fetch(self.get(&format!("/services/{service}/{route}")))
            .await?;
        decode(&raw, service)
    }
    pub fn config_form(&self, service: &str) -> Result<ConfigForm, crate::Error> {
        self.bounded(self.mutation_form(service, "config-form", ConfigForm::decode))
    }
    pub fn setup_form(&self, service: &str) -> Result<SetupForm, crate::Error> {
        self.bounded(self.mutation_form(service, "setup-form", SetupForm::decode))
    }
    pub fn removal_form(&self, service: &str) -> Result<RemovalForm, crate::Error> {
        self.bounded(self.mutation_form(service, "removal-form", RemovalForm::decode))
    }
    pub fn action_form(&self, service: &str) -> Result<ActionForm, crate::Error> {
        self.bounded(self.mutation_form(service, "action-form", ActionForm::decode))
    }
}

pub(crate) use actions::metadata_roster_valid;
pub(crate) fn validate_private_wire(bytes: &[u8]) -> Result<(), crate::Error> {
    private_json::parse(bytes, 262_144)
        .map(|_| ())
        .map_err(|_| crate::Error::InvalidResponse)
}

mod fleet;
pub use fleet::{FleetAvailability, Recovery, RecoveryRow};

mod history;
pub use history::{
    ConfigBackups, ConfigDiff, ConfigDiffLine, ConfigDrift, ConfigRestorePlan,
    ConfigRestoreReceipt, ConfigRevision, DriftFile, DriftSummary,
};

mod projection;

mod metadata;
pub use metadata::{MetaEdit, MetaPlan, MetaReadback, MetaReceipt, Position, ServiceMeta};

mod inbox;
pub use inbox::{
    InboxChange, InboxFilter, InboxPage, InboxPlan, InboxReceipt, InboxRow, InboxSelection,
    InboxSnapshot, ReviewReadback, Visibility,
};

mod queue;
pub use queue::{
    QueueChange, QueueFilter, QueuePage, QueueReadback, QueueReceipt, QueueReview, QueueRow,
    QueueSelection, QueueSnapshot,
};

pub use queue::{QueueGuardedPlan, QueueGuardedReceipt, QueuePlanChoice};

pub use fleet::{FleetAction, FleetChoice, FleetPlan, FleetReadback, FleetReceipt, FleetSource};

pub(crate) use fleet::saved_runtime_observation;
