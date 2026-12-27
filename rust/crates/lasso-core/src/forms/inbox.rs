//! Complete-page Inbox custody. Display rows cannot manufacture a projection grant.
use crate::{
    Client, Connection, Error, LifecycleError,
    wire::{self, Page},
};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InboxFilter {
    All,
    Unread,
    Updates,
    System,
    Workflow,
    Service,
    Errors,
    Hidden,
}
impl InboxFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Unread => "unread",
            Self::Updates => "updates",
            Self::System => "system",
            Self::Workflow => "workflow",
            Self::Service => "service",
            Self::Errors => "errors",
            Self::Hidden => "hidden",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Hidden,
}
impl Visibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::Hidden => "hidden",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InboxChange {
    MarkRead,
    Visibility(Visibility),
}
impl InboxChange {
    fn capability(self) -> &'static str {
        match self {
            Self::MarkRead => "inbox_mark_read",
            Self::Visibility(_) => "inbox_set_visibility",
        }
    }
}
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InboxRow {
    row_id: String,
    service_id: String,
    kind: String,
    source: String,
    severity: String,
    status: String,
    visibility: String,
    created_at: String,
    summary: String,
    capability_ids: Vec<String>,
}
impl InboxRow {
    fn valid(&self, service: Option<&str>) -> bool {
        let mut seen = HashSet::new();
        wire::id(&self.row_id)
            && wire::service_id(&self.service_id)
            && service.is_none_or(|s| s == self.service_id)
            && matches!(
                self.kind.as_str(),
                "system" | "workflow" | "service" | "update" | "security" | "help" | "error"
            )
            && matches!(
                self.source.as_str(),
                "runtime" | "service" | "workflow" | "updater" | "broker" | "admin-ui" | "system"
            )
            && matches!(
                self.severity.as_str(),
                "info" | "success" | "warning" | "error" | "critical"
            )
            && matches!(self.status.as_str(), "unread" | "read")
            && matches!(self.visibility.as_str(), "visible" | "hidden")
            && wire::timestamp(&self.created_at).is_ok()
            && wire::text(&self.summary, 512)
            && self.capability_ids.len() <= 128
            && self
                .capability_ids
                .iter()
                .all(|c| wire::CAPABILITIES.contains(&c.as_str()) && seen.insert(c))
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
    pub fn visibility(&self) -> &str {
        &self.visibility
    }
    pub fn summary(&self) -> &str {
        &self.summary
    }
    pub fn allows(&self, change: InboxChange) -> bool {
        self.capability_ids.iter().any(|c| c == change.capability())
    }
}
pub struct InboxPage {
    page: Page<InboxRow>,
    generated: chrono::DateTime<chrono::Utc>,
}
impl InboxPage {
    pub fn decode(bytes: &[u8], service: Option<&str>) -> Result<Self> {
        if bytes.len() > 262144 || service.is_some_and(|s| !wire::service_id(s)) {
            return Err(Error::InvalidResponse);
        }
        let (page, generated) = wire::envelope::<Page<InboxRow>>(bytes)?;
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
    pub fn rows(&self) -> &[InboxRow] {
        &self.page.rows
    }
}
struct Binding {
    endpoint: String,
    context: Connection,
    service: Option<String>,
    filter: InboxFilter,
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
pub struct InboxSnapshot {
    binding: Binding,
    rows: Vec<InboxRow>,
}
impl InboxSnapshot {
    pub fn rows(&self) -> &[InboxRow] {
        &self.rows
    }
    pub fn filter(&self) -> InboxFilter {
        self.binding.filter
    }
    pub fn service_scope(&self) -> Option<&str> {
        self.binding.service.as_deref()
    }
    pub fn select(&self, id: &str, change: InboxChange) -> Result<InboxSelection> {
        self.binding.fresh()?;
        let row = self
            .rows
            .iter()
            .find(|r| r.id() == id && r.allows(change))
            .ok_or(Error::Configuration)?;
        if !self.binding.context.allows(change.capability()) {
            return Err(Error::PermissionDenied);
        }
        segment(id)?;
        Ok(InboxSelection {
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
pub struct InboxSelection {
    binding: Binding,
    row: InboxRow,
    change: InboxChange,
}
pub struct InboxPlan {
    selection: InboxSelection,
}
impl InboxPlan {
    pub fn service_id(&self) -> &str {
        self.selection.row.service_id()
    }
    pub fn targets(&self) -> &[String] {
        std::slice::from_ref(&self.selection.row.service_id)
    }
    pub fn review_lines(&self) -> Vec<String> {
        vec![
            format!(
                "Inbox {} · {}",
                self.selection.row.service_id, self.selection.row.summary
            ),
            format!("Original filter {}", self.selection.binding.filter.as_str()),
            match self.selection.change {
                InboxChange::MarkRead => "Mark this Inbox item read".into(),
                InboxChange::Visibility(v) => format!("Set Inbox visibility {}", v.as_str()),
            },
        ]
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReviewReadback {
    Verified,
    Changed,
    Unavailable,
}
#[derive(Clone)]
pub struct InboxReceipt {
    service: String,
    status: String,
    visibility: String,
    readback: ReviewReadback,
}
impl InboxReceipt {
    pub fn service_id(&self) -> &str {
        &self.service
    }
    pub fn targets(&self) -> &[String] {
        std::slice::from_ref(&self.service)
    }
    pub fn status(&self) -> &str {
        &self.status
    }
    pub fn visibility(&self) -> &str {
        &self.visibility
    }
    pub fn readback(&self) -> ReviewReadback {
        self.readback
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Mutation {
    row_id: String,
    source_revision: String,
    status: String,
    visibility: String,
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
    pub fn inbox(&self, service: Option<&str>, filter: InboxFilter) -> Result<InboxSnapshot> {
        if service.is_some_and(|s| !wire::service_id(s)) {
            return Err(Error::Configuration);
        }
        let before = self.connect()?;
        if !before.allows("read_inbox") {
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
                query.push(("filter", filter.as_str()));
                query.push(("limit", "25"));
                if let Some(s) = service {
                    query.push(("serviceId", s))
                }
                let raw = self.fetch(self.get("/inbox").query(&query)).await?;
                let decoded = InboxPage::decode(&raw, service)?;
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
        if !before.same_context(&after) || !after.allows("read_inbox") {
            return Err(Error::Incomplete);
        }
        Ok(InboxSnapshot {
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
    fn fresh_inbox(&self, selection: &InboxSelection) -> std::result::Result<(), LifecycleError> {
        selection.binding.fresh()?;
        if selection.binding.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let fresh = self.inbox(
            selection.binding.service.as_deref(),
            selection.binding.filter,
        )?;
        if !fresh
            .binding
            .context
            .same_context(&selection.binding.context)
            || !fresh.binding.context.allows(selection.change.capability())
            || fresh.binding.revision != selection.binding.revision
            || !fresh
                .rows
                .iter()
                .any(|r| r == &selection.row && r.allows(selection.change))
        {
            return Err(LifecycleError::Stale);
        }
        selection.binding.fresh()?;
        Ok(())
    }
    pub fn inbox_preview(
        &self,
        selection: InboxSelection,
    ) -> std::result::Result<InboxPlan, LifecycleError> {
        self.fresh_inbox(&selection)?;
        Ok(InboxPlan { selection })
    }
    pub fn inbox_execute(
        &self,
        plan: InboxPlan,
    ) -> std::result::Result<InboxReceipt, LifecycleError> {
        let s = plan.selection;
        self.fresh_inbox(&s)?;
        let mut body = json!({"expectedRevision":s.binding.revision,"op":match s.change{InboxChange::MarkRead=>"mark_read",InboxChange::Visibility(_)=>"set_visibility"}});
        if let InboxChange::Visibility(v) = s.change {
            body["visibility"] = json!(v.as_str())
        }
        let request = self.authorize(
            self.http
                .patch(format!("{}/inbox/{}", self.endpoint, segment(s.row.id())?))
                .header("content-type", "application/json")
                .body(body.to_string()),
        );
        let response = self
            .bounded(async { wire::envelope::<Mutation>(&self.fetch(request).await?).map(|v| v.0) })
            .map_err(|_| LifecycleError::Uncertain)?;
        let status = if s.change == InboxChange::MarkRead {
            "read"
        } else {
            s.row.status()
        };
        let visibility = match s.change {
            InboxChange::Visibility(v) => v.as_str(),
            _ => s.row.visibility(),
        };
        if response.row_id != s.row.row_id
            || !wire::id(&response.source_revision)
            || response.status != status
            || response.visibility != visibility
        {
            return Err(LifecycleError::Uncertain);
        }
        let read = self.inbox(
            s.binding.service.as_deref(),
            if visibility == "hidden" {
                InboxFilter::Hidden
            } else {
                InboxFilter::All
            },
        );
        let readback = match read {
            Ok(p) if p.binding.context.same_context(&s.binding.context) => {
                if p.rows.iter().any(|r| {
                    r.row_id == s.row.row_id
                        && r.service_id == s.row.service_id
                        && r.status == status
                        && r.visibility == visibility
                }) {
                    ReviewReadback::Verified
                } else {
                    ReviewReadback::Changed
                }
            }
            _ => ReviewReadback::Unavailable,
        };
        Ok(InboxReceipt {
            service: s.row.service_id,
            status: response.status,
            visibility: response.visibility,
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
