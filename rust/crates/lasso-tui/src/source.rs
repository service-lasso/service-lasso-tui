//! One blocking transport worker. The UI holds the newest intent while a read drains.
#[path = "browse_projection.rs"]
mod browse_projection;
use crate::{
    fixture,
    operations::{Command, Reply},
};
use lasso_core::{Client, Detail, Error, LogPage, Service};
use lasso_core::{Collection, Connection, LifecycleError, Record};
use lasso_ui::{
    Row,
    visual::{DashboardData, Edge, GraphData, Incident, Node, RuntimeRow},
};
use std::{
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

pub enum Query {
    HealthStrip,
    ActivityLogs(Option<String>),
    Browse(crate::browse::BrowsePage),
    Dock(String),
    AllLogs(String, Vec<String>),
    Op(Command),
    Stack,
    Dashboard,
    Graph,
    Detail(String),
    DetailPage(String, &'static str),
    Logs {
        id: String,
        stream: &'static str,
        search: String,
        cursor: Option<String>,
    },
}
#[path = "observed.rs"]
mod observed;
pub enum Data {
    TerminalStarted,
    HealthStrip(Option<Vec<Row>>),
    ActivityLogs(Option<String>, Vec<Record>),
    Stack(
        DashboardData,
        bool,
        std::collections::HashMap<String, u16>,
        Vec<Edge>,
    ),
    Records(Vec<Record>),
    Dock(String, Result<LogPage, Error>),
    AllLogs(String, Result<Vec<lasso_core::LogRow>, Error>),
    Op(Reply),
    Dashboard(DashboardData, bool),
    Graph(GraphData),
    LiveGraph(
        GraphData,
        Vec<Row>,
        Box<lasso_ui::visual::Resources>,
        observed::Metadata,
    ),
    Detail(Box<Detail>),
    DetailPage(Box<Detail>, &'static str, Vec<(String, String)>),
    Logs(LogPage),
}
pub type ResultSet = Result<Data, Error>;

pub fn project(s: Service) -> Row {
    Row {
        service_id: s.service_id,
        display_name: s.display_name,
        description: s.description,
        installed: s.installed,
        configured: s.configured,
        running: s.running,
        health_status: s.health_status,
        update_status: s.update_status,
        inbox_unread: s.inbox_unread,
        queue_pending: s.queue_pending,
        capability_ids: s.capability_ids,
    }
}

fn dashboard(c: &Client, stack: bool) -> ResultSet {
    let inventory = c.services()?;
    let ids: Vec<_> = inventory.iter().map(|s| s.service_id.clone()).collect();
    let mut data = DashboardData {
        rows: inventory.into_iter().map(project).collect(),
        ..Default::default()
    };
    let start = Instant::now();
    let mut partial = false;
    let mut have_incidents = true;
    let mut incidents = vec![];
    // The empty request still reports workspace observations.
    for offset in (0..ids.len().max(1)).step_by(25) {
        if start.elapsed() > Duration::from_secs(8) {
            partial = true;
            break;
        }
        let frame = match c.stack_runtime(&ids[offset..(offset + 25).min(ids.len())]) {
            Ok(frame) => frame,
            Err(Error::Timeout | Error::Unavailable | Error::Unsupported) => {
                partial = true;
                continue;
            }
            Err(e) => return Err(e),
        };
        // Workspace-wide values repeat per batch. Use one frame, never sums.
        if data.observed_at.is_empty() {
            data.observed_at = frame.observed_at;
            data.core_uptime_ms = frame.core_uptime_ms;
            data.active_operations = frame.active_operations;
        }
        data.runtime
            .extend(frame.rows.into_iter().map(|r| RuntimeRow {
                service_id: r.service_id,
                uptime_ms: r.uptime_ms,
                restart_count: r.restart_count,
            }));
        match frame.incidents {
            Some(rows) => incidents.extend(rows.into_iter().map(|r| Incident {
                service_id: r.service_id,
                kind: r.kind,
                at: r.at,
            })),
            None => have_incidents = false,
        }
    }
    // Optional, passive evidence. Never replace inventory health with a probe.
    // Runtime and incidents take priority over this extra read on older hosts.
    if !stack {
        for batch in ids.chunks(25) {
            if start.elapsed() >= Duration::from_secs(8) {
                break;
            }
            match c.http_history(batch) {
                Ok(rows) => {
                    data.checks
                        .extend(rows.into_iter().map(|row| lasso_ui::visual::CheckHistory {
                            service_id: row.service_id,
                            buckets: row.buckets,
                            last_passed: row.last_passed,
                            last_ms: row.last_ms,
                            age_seconds: row.age_seconds,
                        }))
                }
                Err(Error::Authentication) => return Err(Error::Authentication),
                Err(_) => break,
            }
        }
    }
    if have_incidents && !partial {
        incidents.sort_by(|a, b| b.at.cmp(&a.at));
        data.incidents = Some(incidents)
    }
    Ok(if stack {
        {
            let edges = match c.graph() {
                Ok(g) => g
                    .edges
                    .into_iter()
                    .map(|e| Edge {
                        from_service_id: e.from_service_id,
                        to_service_id: e.to_service_id,
                        kind: e.kind,
                        state: e.state,
                    })
                    .collect(),
                Err(Error::Authentication) => return Err(Error::Authentication),
                Err(_) => vec![],
            };
            Data::Stack(data, partial, crate::ports::allocated(c)?, edges)
        }
    } else {
        Data::Dashboard(data, partial)
    })
}

pub fn log_records(page: LogPage) -> Vec<Record> {
    page.rows
        .into_iter()
        .map(|row| Record {
            id: row.row_id,
            service: Some(row.service_id.clone()),
            name: row.service_id,
            state: row.stream.clone(),
            summary: row.text.clone(),
            fields: vec![
                ("time".into(), row.time),
                ("stream".into(), row.stream),
                ("text".into(), row.text),
                ("truncated".into(), row.truncated.to_string()),
                ("runId".into(), row.run_id),
            ],
        })
        .collect()
}
fn activity_logs(c: &Client, anchor: Option<String>) -> ResultSet {
    let scope = match anchor {
        Some(id) => Some(id),
        None => c
            .services()?
            .into_iter()
            .find(|s| s.running == "yes")
            .map(|s| s.service_id),
    };
    let rows = match scope.as_deref() {
        Some(id) => log_records(c.logs(id, "combined", "", None)?),
        None => vec![],
    };
    Ok(Data::ActivityLogs(scope, rows))
}

fn runtime_records(c: &Client) -> ResultSet {
    let services = c.services()?;
    let frame = c.stack_runtime(&[])?;
    let record = |id: &str, name: &str, value: String, summary: &str| Record {
        id: id.into(),
        name: name.into(),
        state: "observed".into(),
        summary: summary.into(),
        service: None,
        fields: vec![
            ("value".into(), value),
            ("observedAt".into(), frame.observed_at.clone()),
        ],
    };
    Ok(Data::Records(vec![
        record(
            "core-uptime",
            "Core uptime",
            frame
                .core_uptime_ms
                .map(|n| format!("{n} ms"))
                .unwrap_or_else(|| "Not reported".into()),
            "Measured by the connected Core runtime",
        ),
        record(
            "service-count",
            "Services",
            services.len().to_string(),
            "Current admitted service inventory",
        ),
        record(
            "active-operations",
            "Active operations",
            frame
                .active_operations
                .map(|n| n.to_string())
                .unwrap_or_else(|| "Not reported".into()),
            "Current Core runtime operation count",
        ),
    ]))
}

fn detail_page(c: &Client, id: &str, tab: &'static str) -> ResultSet {
    let detail = c.detail(id)?;
    let ids = [id.to_owned()];
    let rows = match tab {
        "Logs" => log_records(c.logs(id, "combined", "", None)?)
            .into_iter()
            .map(|r| {
                let field = |key: &str| {
                    r.fields
                        .iter()
                        .find(|(k, _)| k == key)
                        .map(|(_, v)| v.as_str())
                        .unwrap_or("—")
                };
                (
                    format!("{} · {}", field("time"), field("stream")),
                    r.summary,
                )
            })
            .collect(),
        "Metrics" => c
            .stack_runtime(&ids)?
            .rows
            .into_iter()
            .filter(|r| r.service_id == id)
            .flat_map(|r| {
                [
                    (
                        "Uptime".into(),
                        r.uptime_ms
                            .map(|v| format!("{v} ms"))
                            .unwrap_or_else(|| "Not reported".into()),
                    ),
                    (
                        "Restarts".into(),
                        r.restart_count
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "Not reported".into()),
                    ),
                ]
            })
            .collect(),
        "Health history" => c
            .http_history(&ids)?
            .into_iter()
            .filter(|r| r.service_id == id)
            .flat_map(|r| {
                [
                    (
                        "Latest result".into(),
                        if r.last_passed {
                            "Passed".into()
                        } else {
                            "Failed".into()
                        },
                    ),
                    ("Latency".into(), format!("{} ms", r.last_ms)),
                    ("Observed age".into(), format!("{} s", r.age_seconds)),
                    (
                        "History".into(),
                        r.buckets
                            .iter()
                            .map(|v| match v {
                                Some(true) => '●',
                                Some(false) => '▲',
                                None => '·',
                            })
                            .collect(),
                    ),
                ]
            })
            .collect(),
        "Operation history" => c
            .records(Collection::Audit)?
            .into_iter()
            .filter(|r| r.service.as_deref() == Some(id))
            .map(|r| (r.name, format!("{} · {}", r.state, r.summary)))
            .collect(),
        _ => vec![],
    };
    Ok(Data::DetailPage(Box::new(detail), tab, rows))
}

fn fetch(c: &Client, q: Query) -> ResultSet {
    match q {
        Query::ActivityLogs(anchor) => activity_logs(c, anchor),
        Query::HealthStrip => match c.services() {
            Ok(rows) => Ok(Data::HealthStrip(Some(
                rows.into_iter().map(project).collect(),
            ))),
            Err(e @ (Error::Authentication | Error::PermissionDenied)) => Err(e),
            Err(_) => Ok(Data::HealthStrip(None)),
        },
        Query::Stack => dashboard(c, true),
        Query::Dashboard => dashboard(c, false),
        Query::Browse(crate::browse::BrowsePage::Certificates) => {
            c.certificates().map(Data::Records)
        }
        Query::Browse(crate::browse::BrowsePage::Runtime) => runtime_records(c),
        Query::Browse(crate::browse::BrowsePage::Updates) => {
            Ok(Data::Records(browse_projection::updates(c)?))
        }
        Query::Browse(crate::browse::BrowsePage::Storage) => {
            Ok(Data::Records(browse_projection::storage(c)?))
        }
        Query::Browse(crate::browse::BrowsePage::Diagnostics) => {
            Ok(Data::Records(browse_projection::diagnostics(c)?))
        }
        Query::Browse(page) => {
            let kind = page.collection().ok_or(Error::Unsupported)?;
            Ok(Data::Records(
                c.records(kind)?
                    .into_iter()
                    .filter(|row| page.includes(row))
                    .collect(),
            ))
        }
        Query::AllLogs(anchor, ids) => {
            let start = Instant::now();
            let mut rows = Vec::new();
            if ids.len() > 25 {
                return Ok(Data::AllLogs(anchor, Err(Error::Incomplete)));
            }
            for id in ids {
                if start.elapsed() > Duration::from_secs(4) {
                    return Ok(Data::AllLogs(anchor, Err(Error::Timeout)));
                }
                match c.logs(&id, "combined", "", None) {
                    Ok(page) => rows.extend(page.rows),
                    Err(Error::Authentication) => return Err(Error::Authentication),
                    Err(e) => return Ok(Data::AllLogs(anchor, Err(e))),
                }
            }
            rows.sort_by(|a, b| a.time.cmp(&b.time));
            Ok(Data::AllLogs(anchor, Ok(rows)))
        }
        Query::Dock(id) => {
            let result = c.logs(&id, "combined", "", None);
            // A 401 revokes the whole session. A 403 may be specific to logs.
            if matches!(result, Err(Error::Authentication)) {
                return Err(Error::Authentication);
            }
            Ok(Data::Dock(id, result))
        }
        Query::Op(_) => unreachable!("operations require session binding"),
        Query::Detail(id) => Ok(Data::Detail(Box::new(c.detail(&id)?))),
        Query::DetailPage(id, tab) => detail_page(c, &id, tab),
        Query::Logs {
            id,
            stream,
            search,
            cursor,
        } => Ok(Data::Logs(c.logs(
            &id,
            stream,
            &search,
            cursor.as_deref(),
        )?)),
        Query::Graph => {
            let g = c.graph()?;
            Ok(Data::Graph(GraphData {
                nodes: g
                    .nodes
                    .into_iter()
                    .map(|n| Node {
                        service_id: n.service_id,
                        role: n.role,
                        presence: n.presence,
                        available: n.availability.available,
                    })
                    .collect(),
                edges: g
                    .edges
                    .into_iter()
                    .map(|e| Edge {
                        from_service_id: e.from_service_id,
                        to_service_id: e.to_service_id,
                        kind: e.kind,
                        state: e.state,
                    })
                    .collect(),
            }))
        }
    }
}
enum WorkerRequest {
    Read(Box<Query>),
    Terminal(crate::managed_terminal::pending::Pending),
}
pub struct Reader {
    request: SyncSender<WorkerRequest>,
    result: Receiver<ResultSet>,
    active: Option<u64>,
    retirement: Option<lasso_core::SessionRetirement>,
}
impl Reader {
    pub fn demo() -> Result<Self, &'static str> {
        Self::spawn(|request| match request {
            WorkerRequest::Read(q) => fixture::load(*q),
            WorkerRequest::Terminal(pending) => {
                pending.refuse(lasso_core::TerminalError::Core(Error::Unsupported));
                Ok(Data::TerminalStarted)
            }
        })
    }
    pub fn live(client: Client) -> Result<Self, &'static str> {
        Self::live_with_store(client, None, None)
    }
    pub fn live_with_store(
        client: Client,
        store: Option<crate::durable::Shared>,
        connection_name: Option<String>,
    ) -> Result<Self, &'static str> {
        let retirement = client.retirement();
        let mut session: Option<Connection> = None;
        let mut host = crate::host::Counters::default();
        let mut traffic = observed::Traffic::default();
        let mut reader = Self::spawn(move |request| {
            let q = match request {
                WorkerRequest::Read(q) => *q,
                WorkerRequest::Terminal(pending) => {
                    if let Some(binding) = &session {
                        pending.start(&client, binding);
                    } else {
                        pending.refuse(lasso_core::TerminalError::Stale);
                    }
                    return Ok(Data::TerminalStarted);
                }
            };
            if let Query::Op(command) = q {
                let legacy = command.legacy_read();
                let result = client
                    .connect()
                    .map_err(LifecycleError::Core)
                    .and_then(|now| {
                        if !session.as_ref().is_some_and(|s| s.same_context(&now)) {
                            return Err(LifecycleError::Stale);
                        }
                        command.run_with_store(&client, store.as_ref(), connection_name.as_deref())
                    });
                if matches!(result, Err(LifecycleError::Core(Error::Authentication))) {
                    session = None;
                }
                let result = match result {
                    Err(e) if legacy => Ok(crate::operations::Update::LegacyFailure(e)),
                    other => other,
                };
                return Ok(Data::Op(result));
            }
            if session.is_none() {
                session = Some(client.connect()?)
            }
            let result = observed::browse(&client, q, &mut traffic).and_then(|mut result| {
                match &mut result {
                    Data::Dashboard(data, _) | Data::Stack(data, ..) => {
                        let ids: Vec<_> = data.rows.iter().map(|r| r.service_id.clone()).collect();
                        let count = match client.records(Collection::Telemetry) {
                            Ok(rows) => rows
                                .iter()
                                .find(|r| r.name == "api_summary" && r.summary == "runtime")
                                .and_then(|r| {
                                    r.fields.iter().find(|(k, _)| k == "totalObservedCount")
                                })
                                .and_then(|(_, v)| v.parse::<u64>().ok()),
                            Err(Error::Authentication) => return Err(Error::Authentication),
                            Err(_) => None,
                        };
                        let mut resources = host.read(&client, &ids, count)?;
                        let ports = match &result {
                            Data::Stack(_, _, ports, _) => ports.clone(),
                            _ => crate::ports::allocated(&client)?,
                        };
                        for id in ids {
                            if let Some(port) = ports.get(&id) {
                                resources.rows.entry(id).or_default().port = Some(*port);
                            }
                        }
                        if let Data::Stack(data, ..) | Data::Dashboard(data, ..) = &mut result {
                            data.resources = Some(Box::new(resources));
                        }
                    }
                    Data::Graph(_) => {
                        let Data::Graph(graph) = result else {
                            unreachable!()
                        };
                        let rows: Vec<_> = client.services()?.into_iter().map(project).collect();
                        let ids: Vec<_> = rows.iter().map(|r| r.service_id.clone()).collect();
                        let metadata = observed::metadata(&client, &ids)?;
                        let mut resources = host.read(&client, &ids, None)?;
                        let ports = crate::ports::allocated(&client)?;
                        for id in ids {
                            if let Some(port) = ports.get(&id) {
                                resources.rows.entry(id).or_default().port = Some(*port);
                            }
                        }
                        return Ok(Data::LiveGraph(graph, rows, Box::new(resources), metadata));
                    }
                    _ => {}
                }
                Ok(result)
            });
            if matches!(result, Err(Error::Authentication | Error::PermissionDenied)) {
                session = None;
                host = Default::default();
                traffic = Default::default();
            }
            result
        })?;
        reader.retirement = Some(retirement);
        Ok(reader)
    }
    pub fn retire(&self) {
        if let Some(retirement) = &self.retirement {
            retirement.retire();
        }
    }
    pub fn idle(&self) -> bool {
        self.active.is_none()
    }
    fn spawn(
        mut read: impl FnMut(WorkerRequest) -> ResultSet + Send + 'static,
    ) -> Result<Self, &'static str> {
        let (request, rx) = mpsc::sync_channel(1);
        let (tx, result) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("operator-reads".into())
            .spawn(move || {
                while let Ok(q) = rx.recv() {
                    if tx.send(read(q)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| "Cannot start operator worker.")?;
        Ok(Self {
            request,
            result,
            active: None,
            retirement: None,
        })
    }
    pub fn request(&mut self, epoch: u64, q: Query) -> Result<bool, &'static str> {
        self.send(epoch, WorkerRequest::Read(Box::new(q)))
    }
    pub fn terminal(
        &mut self,
        epoch: u64,
        pending: crate::managed_terminal::pending::Pending,
    ) -> Result<bool, &'static str> {
        if pending.epoch() != epoch {
            pending.refuse(lasso_core::TerminalError::Stale);
            return Ok(false);
        }
        self.send(epoch, WorkerRequest::Terminal(pending))
    }
    fn send(&mut self, epoch: u64, request: WorkerRequest) -> Result<bool, &'static str> {
        if self.active.is_some() {
            return Ok(false);
        }
        self.request
            .try_send(request)
            .map_err(|_| "Operator worker unavailable.")?;
        self.active = Some(epoch);
        Ok(true)
    }
    pub fn poll(&mut self) -> Result<Option<(u64, ResultSet)>, &'static str> {
        match self.result.try_recv() {
            Ok(value) => Ok(Some((
                self.active.take().ok_or("Unexpected worker response.")?,
                value,
            ))),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err("Operator worker stopped."),
        }
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.retire();
    }
}
pub fn retain(e: Error) -> bool {
    matches!(e, Error::Timeout | Error::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_activity_reads_one_combined_page_without_fanout_or_fallback() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let row = |id: &str, running: &str| {
            format!(
                r#"{{"serviceId":"{id}","displayName":"Fixture","description":"Fixture","definitionRevision":"rev","generation":"gen","modelEpoch":"epoch","installed":"yes","configured":"yes","running":"{running}","healthStatus":"unknown","updateStatus":"not_checked","inboxUnread":null,"queuePending":null,"capabilityIds":[]}}"#
            )
        };
        for (anchor, inventory, selected, denied) in [
            (
                None,
                format!(
                    "{},{},{}",
                    row("stopped", "no"),
                    row("running-a", "yes"),
                    row("running-b", "yes")
                ),
                Some("running-a"),
                false,
            ),
            (
                Some("selected".to_string()),
                String::new(),
                Some("selected"),
                false,
            ),
            (None, row("stopped", "no"), None, false),
            (
                Some("selected".to_string()),
                String::new(),
                Some("selected"),
                true,
            ),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            listener.set_nonblocking(true).unwrap();
            let inventory_needed = anchor.is_none();
            let expected = usize::from(inventory_needed) + usize::from(selected.is_some());
            let worker = thread::spawn(move || {
                for request in 0..expected {
                    let deadline = Instant::now() + Duration::from_secs(3);
                    let mut socket = loop {
                        match listener.accept() {
                            Ok((s, _)) => break s,
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                assert!(
                                    Instant::now() < deadline,
                                    "missing bounded fixture request"
                                );
                                thread::sleep(Duration::from_millis(2));
                            }
                            Err(e) => panic!("{e}"),
                        }
                    };
                    // Windows accepted sockets inherit the listener's nonblocking mode.
                    socket.set_nonblocking(false).unwrap();
                    socket
                        .set_read_timeout(Some(Duration::from_secs(1)))
                        .unwrap();
                    socket
                        .set_write_timeout(Some(Duration::from_secs(1)))
                        .unwrap();
                    let mut input = Vec::new();
                    let mut buf = [0; 1024];
                    while !input.ends_with(b"\r\n\r\n") {
                        let n = socket.read(&mut buf).unwrap();
                        assert!(n > 0);
                        input.extend_from_slice(&buf[..n]);
                        assert!(input.len() < 8192);
                    }
                    let input = String::from_utf8(input).unwrap();
                    assert!(
                        input
                            .to_ascii_lowercase()
                            .contains("x-service-lasso-admin-token: fixture-token")
                    );
                    let inventory_request = inventory_needed && request == 0;
                    let (status, data) = if inventory_request {
                        assert!(
                            input.starts_with("GET /api/operator/v2/services?")
                                && input.lines().next().unwrap().contains(" HTTP/1.1")
                        );
                        (
                            200,
                            format!(
                                r#"{{"snapshotId":"snap","sourceRevision":"rev","expiresAt":"2099-01-01T00:00:00.000Z","nextCursor":null,"truncated":false,"rows":[{inventory}]}}"#
                            ),
                        )
                    } else {
                        let id = selected.unwrap();
                        assert!(input.starts_with(&format!(
                            "GET /api/operator/v2/services/{id}/logs?limit=25&stream=combined HTTP/1.1"
                        )));
                        if denied {
                            (401, "{}".into())
                        } else {
                            (
                                200,
                                format!(
                                    r#"{{"snapshotId":"snap","sourceRevision":"rev","expiresAt":"2099-01-01T00:00:00.000Z","nextCursor":"older","truncated":false,"rows":[{{"rowId":"line-1","serviceId":"{id}","stream":"stderr","runId":"run","time":"2026-01-01T00:00:00.000Z","text":"actual diagnostic","truncated":true}}]}}"#
                                ),
                            )
                        }
                    };
                    let body = format!(
                        r#"{{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-23T00:00:00.000Z","data":{data}}}"#
                    );
                    write!(socket,"HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
                }
            });
            let client = Client::new(&format!("http://{address}"), "fixture-token").unwrap();
            let result = activity_logs(&client, anchor);
            worker.join().unwrap();
            if denied {
                assert!(matches!(result, Err(Error::Authentication)));
                continue;
            }
            let Data::ActivityLogs(scope, rows) = result.unwrap() else {
                panic!("wrong data")
            };
            assert_eq!(scope.as_deref(), selected);
            if selected.is_some() {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].state, "stderr");
                assert_eq!(rows[0].summary, "actual diagnostic");
                assert!(
                    rows[0]
                        .fields
                        .contains(&("truncated".into(), "true".into()))
                );
            } else {
                assert!(rows.is_empty());
            }
        }
    }

    #[test]
    fn coalesces_while_busy_without_changing_owner() {
        let mut reader = Reader::spawn(|_| Err(Error::PermissionDenied)).unwrap();
        assert!(reader.request(9, Query::Stack).unwrap());
        assert!(!reader.request(10, Query::Graph).unwrap());
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some((epoch, value)) = reader.poll().unwrap() {
                assert_eq!(epoch, 9);
                assert!(matches!(value, Err(Error::PermissionDenied)));
                break;
            }
            assert!(Instant::now() < deadline);
            thread::yield_now()
        }
        assert!(reader.request(10, Query::Graph).unwrap());
        for e in [
            Error::Authentication,
            Error::PermissionDenied,
            Error::InvalidResponse,
            Error::Incomplete,
        ] {
            assert!(!retain(e));
        }
        assert!(retain(Error::Timeout));
    }
}

#[cfg(test)]
mod terminal_dispatch_tests {
    use super::*;
    use crate::managed_terminal::pending::Pending;
    use crate::terminal_fixtures::*;
    fn reply(reader: &mut Reader) -> ResultSet {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some((_, value)) = reader.poll().unwrap() {
                return value;
            }
            assert!(Instant::now() < until, "terminal dispatch deadline");
            thread::sleep(Duration::from_millis(2));
        }
    }
    #[test]
    fn demo_and_unadmitted_live_reader_never_send_terminal_requests() {
        serve_at(vec![], |_, origin| {
            for live in [false, true] {
                let mut reader = if live {
                    Reader::live(Client::new(origin, "PRIVATE-ACTOR").unwrap()).unwrap()
                } else {
                    Reader::demo().unwrap()
                };
                let pending = Pending::new("demo", 70);
                assert!(reader.terminal(70, pending.clone()).unwrap());
                assert!(matches!(reply(&mut reader), Ok(Data::TerminalStarted)));
                assert!(reader.idle());
                drop(pending);
                drop(reader);
            }
        });
    }
    #[test]
    fn admitted_reader_starts_bound_owner_outside_generic_observations() {
        use serde_json::json;
        let (seen, wait) = mpsc::sync_channel(1);
        let mut steps = admitted();
        steps.push(raw_get("/services?filter=all&limit=25",envelope(json!({"snapshotId":"s1","sourceRevision":"rev1","expiresAt":time(600),"nextCursor":null,"truncated":false,"rows":[]}))));
        steps.extend([
            raw_get("/reconciliation-context", context()),
            get(),
            open(attach()),
            raw_get("/reconciliation-context", context()),
            delayed(
                page(0, output(0, b"PRIVATE READER OWNED OUTPUT")),
                move || {
                    seen.send(()).unwrap();
                },
            ),
            close(),
        ]);
        serve_at(steps, |_, origin| {
            let mut reader = Reader::live(Client::new(origin, "PRIVATE-ACTOR").unwrap()).unwrap();
            reader.request(71, Query::HealthStrip).unwrap();
            assert!(matches!(reply(&mut reader), Ok(Data::HealthStrip(_))));
            let pending = Pending::new("demo", 71);
            assert!(reader.terminal(71, pending.clone()).unwrap());
            assert!(matches!(reply(&mut reader), Ok(Data::TerminalStarted)));
            wait.recv_timeout(Duration::from_secs(3)).unwrap();
            drop(pending);
            drop(reader);
        });
    }
    #[test]
    fn stale_terminal_epoch_is_refused_before_reader_dispatch() {
        serve_at(vec![], |_, origin| {
            let mut reader = Reader::live(Client::new(origin, "PRIVATE-ACTOR").unwrap()).unwrap();
            let pending = Pending::new("demo", 74);
            assert!(!reader.terminal(75, pending).unwrap());
            assert!(reader.idle());
            assert!(reader.poll().unwrap().is_none());
        });
    }
    #[test]
    fn retired_reader_cannot_start_terminal_with_previous_credential() {
        use serde_json::json;
        let mut steps = admitted();
        steps.push(raw_get("/services?filter=all&limit=25",envelope(json!({"snapshotId":"s1","sourceRevision":"rev1","expiresAt":time(600),"nextCursor":null,"truncated":false,"rows":[]}))));
        serve_at(steps, |_, origin| {
            let mut reader = Reader::live(Client::new(origin, "PRIVATE-ACTOR").unwrap()).unwrap();
            reader.request(72, Query::HealthStrip).unwrap();
            assert!(matches!(reply(&mut reader), Ok(Data::HealthStrip(_))));
            reader.retire();
            let pending = Pending::new("demo", 72);
            reader.terminal(72, pending.clone()).unwrap();
            assert!(matches!(reply(&mut reader), Ok(Data::TerminalStarted)));
            drop(pending);
            drop(reader);
        });
    }
}
