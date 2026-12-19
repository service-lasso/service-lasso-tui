use super::{
    Client, Error,
    wire::{self, Object, id, rows, service_id, text, timestamp},
};
use serde::{Deserialize, Deserializer};
use std::collections::HashSet;

pub type LogPage = wire::Page<LogRow>;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LogRow {
    pub row_id: String,
    pub service_id: String,
    pub stream: String,
    pub run_id: String,
    pub time: String,
    pub text: String,
    pub truncated: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeRow {
    pub service_id: String,
    pub stack_intent: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub uptime_ms: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub restart_count: Option<u64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Incident {
    pub service_id: String,
    pub at: String,
    pub kind: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Runtime {
    pub observed_at: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub core_uptime_ms: Option<u64>,
    #[serde(deserialize_with = "operations")]
    pub active_operations: Option<u64>,
    #[serde(deserialize_with = "rows")]
    pub rows: Vec<RuntimeRow>,
    #[serde(deserialize_with = "incidents")]
    pub incidents: Option<Vec<Incident>>,
}

fn operations<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Operations {
        scope: String,
        count: u64,
    }
    match Option::<Object<Operations>>::deserialize(d)? {
        None => Ok(None),
        Some(Object(ops)) if ops.scope == "workspace" => Ok(Some(ops.count)),
        _ => Err(serde::de::Error::custom("invalid operations scope")),
    }
}
fn incidents<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Incident>>, D::Error> {
    Ok(Option::<Vec<Object<Incident>>>::deserialize(d)?
        .map(|list| list.into_iter().map(|row| row.0).collect()))
}

impl Client {
    /// Fetch one log page. Bind continuations to the same query, snapshot, revision and expiry.
    pub fn logs(
        &self,
        service: &str,
        stream: &str,
        search: &str,
        cursor: Option<&str>,
    ) -> Result<LogPage, Error> {
        if !service_id(service)
            || !matches!(stream, "combined" | "stdout" | "stderr" | "declared")
            || !text(search, 256)
            || cursor.is_some_and(|c| !id(c))
        {
            return Err(Error::InvalidResponse);
        }
        let mut request = self
            .get(&format!("/services/{service}/logs"))
            .query(&[("limit", "25"), ("stream", stream)]);
        if !search.is_empty() {
            request = request.query(&[("search", search)]);
        }
        if let Some(c) = cursor {
            request = request.query(&[("cursor", c)]);
        }
        self.bounded(async {
            let page = wire::page::<LogRow>(&self.fetch(request).await?)?;
            let mut seen = HashSet::new();
            if page.rows.len() > 25
                || cursor.is_some() && cursor == page.next_cursor.as_deref()
                || !page.rows.iter().all(|row| {
                    row.service_id == service
                        && id(&row.row_id)
                        && seen.insert(&row.row_id)
                        && id(&row.run_id)
                        && timestamp(&row.time).is_ok()
                        && text(&row.text, 4096)
                        && (row.stream == stream
                            || stream == "combined"
                                && matches!(row.stream.as_str(), "stdout" | "stderr"))
                })
            {
                return Err(Error::InvalidResponse);
            }
            Ok(page)
        })
    }

    /// One bounded batch. Workspace counters repeat across batches and must not be summed.
    pub fn stack_runtime(&self, ids: &[String]) -> Result<Runtime, Error> {
        let mut requested = HashSet::new();
        if ids.len() > 25 || !ids.iter().all(|s| service_id(s) && requested.insert(s)) {
            return Err(Error::InvalidResponse);
        }
        let mut request = self.get("/stack-runtime");
        for service in ids {
            request = request.query(&[("serviceId", service)]);
        }
        self.bounded(async {
            let (frame, _) = wire::envelope::<Runtime>(&self.fetch(request).await?)?;
            let mut latest = timestamp(&frame.observed_at)?;
            let incidents = frame.incidents.as_deref().unwrap_or_default();
            if incidents.len() > 12 {
                return Err(Error::InvalidResponse);
            }
            for incident in incidents {
                let at = timestamp(&incident.at)?;
                if at > latest
                    || !requested.contains(&incident.service_id)
                    || !matches!(
                        incident.kind.as_str(),
                        "http_check_failed"
                            | "health_failed"
                            | "service_stopped"
                            | "operation_failed"
                            | "operation_active"
                    )
                {
                    return Err(Error::InvalidResponse);
                }
                latest = at;
            }
            if frame.rows.len() != requested.len()
                || !frame.rows.iter().all(|r| {
                    requested.remove(&r.service_id)
                        && matches!(
                            r.stack_intent.as_deref(),
                            None | Some(
                                "expected"
                                    | "gated"
                                    | "optional"
                                    | "disabled"
                                    | "unsupported"
                                    | "prepared"
                                    | "unprepared"
                            )
                        )
                })
            {
                return Err(Error::InvalidResponse);
            }
            Ok(frame)
        })
    }
}
