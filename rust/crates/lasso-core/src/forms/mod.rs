//! Typed mutation form inputs. Availability and rendered metadata never grant dispatch.
mod field;
pub use field::{ConfigField, ConfigValue, FieldKind};
mod config;
pub use config::{ConfigBatch, ConfigForm};

mod service;
pub use service::{
    RemovalCategory, RemovalForm, RemovalSelection, SetupForm, SetupSelection, SetupStep,
};

mod numbers;

mod private_json;

mod payload;
pub use payload::{DeclaredPayload, PayloadSchema};
