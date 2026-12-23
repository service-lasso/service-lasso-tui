//! One blocking transport worker. The UI holds the newest intent while a read drains.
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
    Browse(crate::browse::BrowsePage),
    Records(Collection),
    Dock(String),
    Op(Command),
    Stack,
    Dashboard,
    Graph,
    Detail(String),
    Logs {
        id: String,
        stream: &'static str,
        search: String,
        cursor: Option<String>,
    },
}
pub enum Data {
    Stack(DashboardData, bool),
    Records(Vec<Record>),
    Dock(String, Result<LogPage, Error>),
    Op(Reply),
    Dashboard(DashboardData, bool),
    Graph(GraphData),
    Detail(Box<Detail>),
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
        Data::Stack(data, partial)
    } else {
        Data::Dashboard(data, partial)
    })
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

fn fetch(c: &Client, q: Query) -> ResultSet {
    match q {
        Query::Stack => dashboard(c, true),
        Query::Dashboard => dashboard(c, false),
        Query::Records(kind) => Ok(Data::Records(c.records(kind)?)),
        Query::Browse(crate::browse::BrowsePage::Runtime) => runtime_records(c),
        Query::Browse(page) => {
            let kind = page.collection().ok_or(Error::Unsupported)?;
            Ok(Data::Records(
                c.records(kind)?
                    .into_iter()
                    .filter(|row| page.includes(row))
                    .collect(),
            ))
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
pub struct Reader {
    request: SyncSender<Query>,
    result: Receiver<ResultSet>,
    active: Option<u64>,
}
impl Reader {
    pub fn demo() -> Result<Self, &'static str> {
        Self::spawn(fixture::load)
    }
    pub fn live(client: Client) -> Result<Self, &'static str> {
        let mut session: Option<Connection> = None;
        Self::spawn(move |q| {
            if let Query::Op(command) = q {
                let result = client
                    .connect()
                    .map_err(LifecycleError::Core)
                    .and_then(|now| {
                        if !session.as_ref().is_some_and(|s| s.same_context(&now)) {
                            return Err(LifecycleError::Stale);
                        }
                        command.run(&client)
                    });
                if matches!(result, Err(LifecycleError::Core(Error::Authentication))) {
                    session = None;
                }
                return Ok(Data::Op(result));
            }
            if session.is_none() {
                session = Some(client.connect()?)
            }
            let result = fetch(&client, q);
            if matches!(result, Err(Error::Authentication | Error::PermissionDenied)) {
                session = None
            }
            result
        })
    }
    pub fn idle(&self) -> bool {
        self.active.is_none()
    }
    fn spawn(
        mut read: impl FnMut(Query) -> ResultSet + Send + 'static,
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
        })
    }
    pub fn request(&mut self, epoch: u64, q: Query) -> Result<bool, &'static str> {
        if self.active.is_some() {
            return Ok(false);
        }
        self.request
            .try_send(q)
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
pub fn retain(e: Error) -> bool {
    matches!(e, Error::Timeout | Error::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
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
