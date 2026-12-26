//! Complete-page Queue custody. Display rows cannot manufacture a projection grant.
use crate::{
    Client, Connection, Error, LifecycleError,
    wire::{self, Page},
};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QueueFilter {
    All,
    Open,
    Acknowledged,
    Deferred,
}
impl QueueFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Open => "open",
            Self::Acknowledged => "acknowledged",
            Self::Deferred => "deferred",
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
pub enum QueueChange {
    Acknowledge,
    Defer(String),
}
impl QueueChange {
    fn capability(&self) -> &'static str {
        match self {
            Self::Acknowledge => "queue_acknowledge",
            Self::Defer(_) => "queue_defer",
        }
    }
    fn valid(&self) -> bool {
        match self {
            Self::Acknowledge => true,
            Self::Defer(v) => wire::timestamp(v).is_ok(),
        }
    }
}
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueueRow {
    row_id: String,
    service_id: String,
    kind: String,
    severity: String,
    status: String,
    created_at: String,
    summary: String,
    #[serde(deserialize_with = "Option::deserialize")]
    plan_id: Option<String>,
}
impl QueueRow {
    fn valid(&self, service: Option<&str>) -> bool {
        wire::id(&self.row_id)
            && wire::service_id(&self.service_id)
            && service.is_none_or(|s| s == self.service_id)
            && matches!(
                self.kind.as_str(),
                "update"
                    | "recovery"
                    | "diagnostic"
                    | "blocked_start"
                    | "failed_check"
                    | "config_drift"
                    | "manual"
            )
            && matches!(self.status.as_str(), "open" | "acknowledged" | "deferred")
            && matches!(self.severity.as_str(), "info" | "warning" | "critical")
            && wire::timestamp(&self.created_at).is_ok()
            && wire::text(&self.summary, 512)
            && self.plan_id.as_deref().is_none_or(wire::id)
    }

    pub fn id(&self) -> &str {
        &self.row_id
    }
    pub fn service_id(&self) -> &str {
        &self.service_id
    }
    pub fn kind(&self) -> &str {
        &self.kind
    }
    pub fn severity(&self) -> &str {
        &self.severity
    }
    pub fn status(&self) -> &str {
        &self.status
    }
    pub fn summary(&self) -> &str {
        &self.summary
    }
    fn plan_effect(&self) -> Option<&'static str> {
        match self.kind.as_str() {
            "blocked_start" => Some("start_runtime"),
            "recovery" | "failed_check" => Some("restart_runtime"),
            "config_drift" => Some("materialize_config"),
            "update" => Some("check_update"),
            _ => None,
        }
    }
    pub fn has_plan(&self) -> bool {
        self.plan_id.is_some()
    }
}
pub struct QueuePage {
    page: Page<QueueRow>,
    generated: chrono::DateTime<chrono::Utc>,
}
impl QueuePage {
    pub fn decode(bytes: &[u8], service: Option<&str>) -> Result<Self> {
        if bytes.len() > 262144 || service.is_some_and(|s| !wire::service_id(s)) {
            return Err(Error::InvalidResponse);
        }
        let (page, generated) = wire::envelope::<Page<QueueRow>>(bytes)?;
        if !wire::id(&page.snapshot_id)
            || !wire::id(&page.source_revision)
            || wire::timestamp(&page.expires_at).is_err()
            || page.next_cursor.as_deref().is_some_and(|c| !wire::id(c))
            || page.rows.len() > 25
            || page.rows.iter().any(|r| !r.valid(service))
        {
            return Err(Error::InvalidResponse);
        }
        Ok(Self { page, generated })
    }
    pub fn rows(&self) -> &[QueueRow] {
        &self.page.rows
    }
}
struct Binding {
    endpoint: String,
    context: Connection,
    service: Option<String>,
    filter: QueueFilter,
    revision: String,
    expires: String,
}
impl Binding {
    fn fresh(&self) -> Result<()> {
        if wire::timestamp(&self.expires)?
            <= chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        {
            Err(Error::Incomplete)
        } else {
            Ok(())
        }
    }
}
pub struct QueueSnapshot {
    binding: Binding,
    rows: Vec<QueueRow>,
}
impl QueueSnapshot {
    pub fn rows(&self) -> &[QueueRow] {
        &self.rows
    }
    pub fn filter(&self) -> QueueFilter {
        self.binding.filter
    }
    pub fn service_scope(&self) -> Option<&str> {
        self.binding.service.as_deref()
    }
    pub fn select_plan(&self, id: &str) -> Result<QueuePlanChoice> {
        self.binding.fresh()?;
        let row = self
            .rows
            .iter()
            .find(|r| {
                r.id() == id && r.status() == "open" && r.has_plan() && r.plan_effect().is_some()
            })
            .ok_or(Error::Configuration)?;
        if !self.binding.context.allows("queue_plan_execute") {
            return Err(Error::PermissionDenied);
        }
        segment(id)?;
        Ok(QueuePlanChoice {
            binding: Binding {
                endpoint: self.binding.endpoint.clone(),
                context: self.binding.context.clone(),
                service: self.binding.service.clone(),
                filter: self.binding.filter,
                revision: self.binding.revision.clone(),
                expires: self.binding.expires.clone(),
            },
            row: row.clone(),
        })
    }
    pub fn select(&self, id: &str, change: QueueChange) -> Result<QueueSelection> {
        self.binding.fresh()?;
        if !change.valid() {
            return Err(Error::Configuration);
        }
        let row = self
            .rows
            .iter()
            .find(|r| r.id() == id)
            .ok_or(Error::Configuration)?;
        if !self.binding.context.allows(change.capability()) {
            return Err(Error::PermissionDenied);
        }
        segment(id)?;
        Ok(QueueSelection {
            binding: Binding {
                endpoint: self.binding.endpoint.clone(),
                context: self.binding.context.clone(),
                service: self.binding.service.clone(),
                filter: self.binding.filter,
                revision: self.binding.revision.clone(),
                expires: self.binding.expires.clone(),
            },
            row: row.clone(),
            change,
        })
    }
}
pub struct QueueSelection {
    binding: Binding,
    row: QueueRow,
    change: QueueChange,
}
pub struct QueueReview {
    selection: QueueSelection,
}
impl QueueReview {
    pub fn service_id(&self) -> &str {
        self.selection.row.service_id()
    }
    pub fn targets(&self) -> &[String] {
        std::slice::from_ref(&self.selection.row.service_id)
    }
    pub fn review_lines(&self) -> Vec<String> {
        vec![
            format!(
                "Queue {} · {}",
                self.selection.row.service_id, self.selection.row.summary
            ),
            format!("Original filter {}", self.selection.binding.filter.as_str()),
            match &self.selection.change {
                QueueChange::Acknowledge => "Acknowledge this Queue item".into(),
                QueueChange::Defer(v) => format!("Defer this Queue item until {v}"),
            },
        ]
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QueueReadback {
    Verified,
    Changed,
    Unavailable,
}
#[derive(Clone)]
pub struct QueueReceipt {
    service: String,
    status: String,
    readback: QueueReadback,
}
impl QueueReceipt {
    pub fn service_id(&self) -> &str {
        &self.service
    }
    pub fn targets(&self) -> &[String] {
        std::slice::from_ref(&self.service)
    }
    pub fn status(&self) -> &str {
        &self.status
    }
    pub fn readback(&self) -> QueueReadback {
        self.readback
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Mutation {
    row_id: String,
    source_revision: String,
    status: String,
}
fn segment(id: &str) -> Result<String> {
    if !wire::id(id) || matches!(id, "." | "..") {
        return Err(Error::Configuration);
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
impl Client {
    pub fn queue(&self, service: Option<&str>, filter: QueueFilter) -> Result<QueueSnapshot> {
        if service.is_some_and(|s| !wire::service_id(s)) {
            return Err(Error::Configuration);
        }
        let before = self.connect()?;
        if !before.allows("read_queue") {
            return Err(Error::PermissionDenied);
        }
        let (rows, revision, expires) = self.bounded(async {
            let mut rows = vec![];
            let mut seen = HashSet::new();
            let mut cursors = HashSet::new();
            let mut cursor: Option<String> = None;
            let mut binding = None;
            for _ in 0..128 {
                let mut query = vec![];
                if let Some(c) = &cursor {
                    query.push(("cursor", c.as_str()))
                }
                query.push(("status", filter.as_str()));
                query.push(("limit", "25"));
                if let Some(s) = service {
                    query.push(("serviceId", s))
                }
                let raw = self.fetch(self.get("/queue").query(&query)).await?;
                let decoded = QueuePage::decode(&raw, service)?;
                let p = decoded.page;
                let expiry = wire::timestamp(&p.expires_at)?;
                if p.truncated
                    || expiry <= decoded.generated
                    || expiry <= chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
                    || p.rows.is_empty() && p.next_cursor.is_some()
                {
                    return Err(Error::Incomplete);
                }
                let identity = (p.snapshot_id, p.source_revision, p.expires_at);
                if binding.get_or_insert_with(|| identity.clone()) != &identity {
                    return Err(Error::Incomplete);
                }
                for row in p.rows {
                    if !seen.insert(row.row_id.clone()) {
                        return Err(Error::Incomplete);
                    }
                    rows.push(row)
                }
                let Some(next) = p.next_cursor else {
                    return Ok((rows, identity.1, identity.2));
                };
                if !cursors.insert(next.clone()) {
                    return Err(Error::Incomplete);
                }
                cursor = Some(next);
            }
            Err(Error::Incomplete)
        })?;
        let after = self.connect()?;
        if !before.same_context(&after) || !after.allows("read_queue") {
            return Err(Error::Incomplete);
        }
        Ok(QueueSnapshot {
            binding: Binding {
                endpoint: self.endpoint.clone(),
                context: after,
                service: service.map(str::to_owned),
                filter,
                revision,
                expires,
            },
            rows,
        })
    }
    fn fresh_queue(&self, selection: &QueueSelection) -> std::result::Result<(), LifecycleError> {
        selection.binding.fresh()?;
        if selection.binding.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let fresh = self.queue(
            selection.binding.service.as_deref(),
            selection.binding.filter,
        )?;
        if !fresh
            .binding
            .context
            .same_context(&selection.binding.context)
            || !fresh.binding.context.allows(selection.change.capability())
            || fresh.binding.revision != selection.binding.revision
            || !fresh.rows.iter().any(|r| r == &selection.row)
        {
            return Err(LifecycleError::Stale);
        }
        selection.binding.fresh()?;
        Ok(())
    }
    pub fn queue_preview(
        &self,
        selection: QueueSelection,
    ) -> std::result::Result<QueueReview, LifecycleError> {
        self.fresh_queue(&selection)?;
        Ok(QueueReview { selection })
    }
    pub fn queue_execute(
        &self,
        plan: QueueReview,
    ) -> std::result::Result<QueueReceipt, LifecycleError> {
        let s = plan.selection;
        self.fresh_queue(&s)?;
        let mut body = json!({"expectedRevision":s.binding.revision});
        let route = match &s.change {
            QueueChange::Acknowledge => "acknowledge",
            QueueChange::Defer(v) => {
                body["deferredUntil"] = json!(v);
                "defer"
            }
        };
        let request = self.authorize(
            self.http
                .post(format!(
                    "{}/queue/{}/{route}",
                    self.endpoint,
                    segment(s.row.id())?
                ))
                .header("content-type", "application/json")
                .body(body.to_string()),
        );
        let response = self
            .bounded(async { wire::envelope::<Mutation>(&self.fetch(request).await?).map(|v| v.0) })
            .map_err(|_| LifecycleError::Uncertain)?;
        let status = match s.change {
            QueueChange::Acknowledge => "acknowledged",
            QueueChange::Defer(_) => "deferred",
        };
        if response.row_id != s.row.row_id
            || !wire::id(&response.source_revision)
            || response.status != status
        {
            return Err(LifecycleError::Uncertain);
        }
        let read = self.queue(s.binding.service.as_deref(), QueueFilter::All);
        let readback = match read {
            Ok(p) if p.binding.context.same_context(&s.binding.context) => {
                if p.rows.iter().any(|r| {
                    r.row_id == s.row.row_id
                        && r.service_id == s.row.service_id
                        && r.status == status
                }) {
                    QueueReadback::Verified
                } else {
                    QueueReadback::Changed
                }
            }
            _ => QueueReadback::Unavailable,
        };
        Ok(QueueReceipt {
            service: s.row.service_id,
            status: response.status,
            readback,
        })
    }
}

#[cfg(test)]
mod segment_tests {
    use super::segment;
    #[test]
    fn opaque_segment_matches_go_path_escape_reserved_characters() {
        assert_eq!(
            segment("action-demo:manual:29").unwrap(),
            "action-demo:manual:29"
        );
        assert_eq!(
            segment("a:$&+=@/;,?% #").unwrap(),
            "a:$&+=@%2F%3B%2C%3F%25%20%23"
        );
        assert!(segment("..").is_err());
    }
}

#[path = "queue_plan.rs"]
mod plan;
pub use plan::{QueueGuardedPlan, QueueGuardedReceipt};
pub struct QueuePlanChoice {
    binding: Binding,
    row: QueueRow,
}
impl Client {
    fn fresh_queue_choice(
        &self,
        choice: &QueuePlanChoice,
    ) -> std::result::Result<(), LifecycleError> {
        choice.binding.fresh()?;
        if choice.binding.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let fresh = self.queue(choice.binding.service.as_deref(), choice.binding.filter)?;
        if !fresh.binding.context.same_context(&choice.binding.context)
            || !fresh.binding.context.allows("queue_plan_execute")
            || fresh.binding.revision != choice.binding.revision
            || !fresh
                .rows
                .iter()
                .any(|r| r == &choice.row && r.status() == "open" && r.has_plan())
        {
            return Err(LifecycleError::Stale);
        }
        choice.binding.fresh()?;
        Ok(())
    }
}
