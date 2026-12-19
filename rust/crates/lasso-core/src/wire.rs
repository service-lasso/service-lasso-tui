//! Closed operator/v2 DTOs. Serde normally accepts positional arrays for
//! structs and silently treats absent Option fields as null. Neither is on wire.
use super::Error;
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{collections::HashSet, fmt, marker::PhantomData, time::SystemTime};

struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapOnly<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for MapOnly<T> {
            type Value = Object<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }
        deserializer.deserialize_map(MapOnly(PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Envelope {
    contract_version: String,
    request_id: String,
    generated_at: String,
    data: Object<Page>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Page {
    pub snapshot_id: String,
    pub source_revision: String,
    pub expires_at: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub next_cursor: Option<String>,
    truncated: bool,
    #[serde(deserialize_with = "rows")]
    pub rows: Vec<Service>,
}

fn rows<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Service>, D::Error> {
    Ok(Vec::<Object<Service>>::deserialize(d)?
        .into_iter()
        .map(|o| o.0)
        .collect())
}

// Core accepts integral decimal and exponent spellings as well as integer tokens.
fn count<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    match Option::<f64>::deserialize(d)? {
        None => Ok(None),
        Some(v) if v.fract() == 0.0 && (0.0..=1_000_000.0).contains(&v) => Ok(Some(v as u32)),
        _ => Err(serde::de::Error::custom("invalid count")),
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Service {
    pub service_id: String,
    pub display_name: String,
    pub description: String,
    pub definition_revision: String,
    pub generation: String,
    pub model_epoch: String,
    pub installed: String,
    pub configured: String,
    pub running: String,
    pub health_status: String,
    pub update_status: String,
    #[serde(deserialize_with = "count")]
    pub inbox_unread: Option<u32>,
    #[serde(deserialize_with = "count")]
    pub queue_pending: Option<u32>,
    pub capability_ids: Vec<String>,
}

fn text(s: &str, limit: usize) -> bool {
    s.len() <= limit
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn id(s: &str) -> bool {
    !s.is_empty() && text(s, 128)
}
fn service_id(raw: &str) -> bool {
    let s = raw.strip_prefix('@').unwrap_or(raw);
    let base = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    id(raw)
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && !s.ends_with('.')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        && !matches!(
            base.as_bytes(),
            b"CON"
                | b"PRN"
                | b"AUX"
                | b"NUL"
                | [b'C', b'O', b'M', b'1'..=b'9']
                | [b'L', b'P', b'T', b'1'..=b'9']
        )
}

// Keep aligned with internal/api/operator_types.go OperatorCapabilityIDs.
const CAPABILITIES: &[&str] = &[
    "read_overview",
    "read_detail",
    "read_graph",
    "read_variables",
    "read_endpoints",
    "read_health_history",
    "read_inbox",
    "read_queue",
    "read_audit",
    "read_logs",
    "config_patch",
    "setup_step_run",
    "declared_action_run",
    "update_check",
    "update_download",
    "update_install",
    "service_start",
    "service_stop",
    "service_restart",
    "service_install",
    "service_configure",
    "service_remove_retain_data",
    "inbox_mark_read",
    "inbox_set_visibility",
    "queue_acknowledge",
    "queue_defer",
    "queue_plan_execute",
    "service_meta_read",
    "service_meta_patch",
    "service_reload",
    "runtime_start_all",
    "runtime_stop_all",
    "runtime_reload",
    "runtime_set_autostart",
    "service_recovery_doctor",
];

impl Service {
    fn valid(&self) -> bool {
        let mut seen = HashSet::new();
        service_id(&self.service_id)
            && text(&self.display_name, 256)
            && text(&self.description, 1024)
            && [
                &self.definition_revision,
                &self.generation,
                &self.model_epoch,
            ]
            .iter()
            .all(|v| id(v))
            && [&self.installed, &self.configured, &self.running]
                .iter()
                .all(|v| matches!(v.as_str(), "yes" | "no" | "unknown"))
            && matches!(
                self.health_status.as_str(),
                "healthy" | "unhealthy" | "unknown" | "not_configured"
            )
            && matches!(
                self.update_status.as_str(),
                "pinned"
                    | "latest"
                    | "update_available"
                    | "unavailable"
                    | "check_failed"
                    | "not_checked"
                    | "installing"
                    | "installed"
                    | "install_failed"
                    | "unknown"
            )
            && self
                .capability_ids
                .iter()
                .all(|c| CAPABILITIES.contains(&c.as_str()) && seen.insert(c))
    }
}

fn timestamp(s: &str) -> Result<DateTime<Utc>, Error> {
    const FMT: &str = "%Y-%m-%dT%H:%M:%S%.3fZ";
    let dt = NaiveDateTime::parse_from_str(s, FMT).map_err(|_| Error::InvalidResponse)?;
    if s.len() != 24
        || dt.format(FMT).to_string() != s
        || dt.and_utc().timestamp_subsec_millis() >= 1000
    {
        return Err(Error::InvalidResponse);
    }
    Ok(dt.and_utc())
}

pub(super) fn decode(body: &[u8]) -> Result<Page, Error> {
    let Object(envelope) =
        serde_json::from_slice::<Object<Envelope>>(body).map_err(|_| Error::InvalidResponse)?;
    let Object(page) = envelope.data;
    if envelope.contract_version != "service-lasso-operator.v2"
        || !id(&envelope.request_id)
        || !id(&page.snapshot_id)
        || !id(&page.source_revision)
        || page.next_cursor.as_deref().is_some_and(|v| !id(v))
        || !page.rows.iter().all(Service::valid)
    {
        return Err(Error::InvalidResponse);
    }
    let expires = timestamp(&page.expires_at)?;
    if expires <= timestamp(&envelope.generated_at)?
        || expires <= DateTime::<Utc>::from(SystemTime::now())
        || page.truncated
        || page.rows.is_empty() && page.next_cursor.is_some()
    {
        return Err(Error::Incomplete);
    }
    Ok(page)
}
