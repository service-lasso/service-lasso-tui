//! Optional Core sources used by more than one Lab view.
use crate::source::{Data, Query, ResultSet};
use lasso_core::{Client, Collection, Error, Record};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
pub type Metadata = HashMap<String, (Option<u64>, Option<String>)>;

pub fn metadata(c: &Client, ids: &[String]) -> Result<Metadata, Error> {
    let mut map = Metadata::new();
    let started = Instant::now();
    for batch in ids.chunks(25) {
        if started.elapsed() > Duration::from_secs(4) {
            break;
        }
        match c.stack_runtime(batch) {
            Ok(frame) => {
                for row in frame.rows {
                    map.insert(row.service_id, (row.uptime_ms, None));
                }
            }
            Err(Error::Authentication) => return Err(Error::Authentication),
            Err(_) => break,
        }
    }
    match c.records(Collection::Installed) {
        Ok(rows) => {
            for r in rows {
                if let Some(id) = r.service
                    && ids.contains(&id)
                    && let Some((_, version)) = r
                        .fields
                        .into_iter()
                        .find(|(key, _)| key == "installedVersion")
                {
                    map.entry(id).or_default().1 = Some(version);
                }
            }
        }
        Err(Error::Authentication) => return Err(Error::Authentication),
        Err(_) => {}
    }
    Ok(map)
}

#[derive(Default)]
pub struct Traffic {
    counters: crate::host::Counters,
    rates: std::collections::VecDeque<f64>,
}
impl Traffic {
    pub fn read(&mut self, client: &Client, rows: Result<Vec<Record>, Error>) -> ResultSet {
        let (mut rows, scope) = match rows {
            Ok(v) => (v, "Core host · non-loopback traffic"),
            Err(Error::Unsupported) => (vec![], "Core host · endpoint inventory unsupported"),
            Err(e) => return Err(e),
        };
        let res = self.counters.read(client, &[], None)?;
        let speed = res.history.last().and_then(|r| r.values[2]);
        if let Some(v) = speed {
            if self.rates.len() >= 150 {
                self.rates.pop_front();
            }
            self.rates.push_back(v);
        } else {
            self.rates.clear();
        }
        let (state, summary) = if let Some(v) = speed {
            ("live", format!("{v:.1} MB/s"))
        } else if res.capacity.is_some() {
            ("sampling", "Awaiting consecutive samples".into())
        } else {
            ("unavailable", "Host metrics unavailable".into())
        };
        rows.insert(
            0,
            Record {
                id: "core-host-traffic".into(),
                name: "Host traffic".into(),
                service: None,
                state: state.into(),
                summary,
                fields: vec![
                    ("scope".into(), scope.into()),
                    (
                        "history".into(),
                        self.rates
                            .iter()
                            .map(|v| format!("{v:.6}"))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                ],
            },
        );
        Ok(Data::Records(rows))
    }
}
pub fn browse(c: &Client, q: Query, traffic: &mut Traffic) -> ResultSet {
    use crate::browse::BrowsePage as P;
    match q {
        Query::Browse(P::Events) => events(c, false),
        Query::Browse(P::Operations) => events(c, true),
        Query::Browse(P::History) => c.records(Collection::Audit).map(Data::Records),
        Query::Browse(P::Startup) => {
            let enabled = c.automatic_startup()?;
            Ok(Data::Records(vec![Record {
                id: "runtime-startup".into(),
                name: "Automatic startup".into(),
                service: None,
                state: if enabled { "enabled" } else { "disabled" }.into(),
                summary: "Runtime policy reported by Core".into(),
                fields: vec![("autostart".into(), enabled.to_string())],
            }]))
        }
        Query::Browse(page @ (P::Register | P::Sources)) => {
            let (available, repos) = c.approved_repositories()?;
            Ok(Data::Records(
                repos
                    .into_iter()
                    .map(|repo| Record {
                        id: repo.clone(),
                        name: repo,
                        service: None,
                        state: if page == P::Register && !available {
                            "unavailable"
                        } else {
                            "approved"
                        }
                        .into(),
                        summary: "Approved release repository".into(),
                        fields: vec![
                            ("registrationAvailable".into(), available.to_string()),
                            (
                                "scope".into(),
                                "Core registration policy · repository only".into(),
                            ),
                        ],
                    })
                    .collect(),
            ))
        }
        Query::Browse(P::Network) => traffic.read(c, c.records(Collection::Network)),
        Query::Browse(P::Catalog) => match c.records(Collection::Catalog) {
            Err(Error::Unsupported) => Ok(Data::Records(
                c.services()?
                    .into_iter()
                    .map(|s| Record {
                        id: s.service_id.clone(),
                        name: s.display_name,
                        state: "registered".into(),
                        service: Some(s.service_id),
                        summary: "Local registration · release catalog unsupported".into(),
                        fields: vec![
                            ("source".into(), "Core service inventory".into()),
                            ("description".into(), s.description),
                        ],
                    })
                    .collect(),
            )),
            rows => rows.map(Data::Records),
        },
        other => super::fetch(c, other),
    }
}

fn events(c: &Client, operations: bool) -> ResultSet {
    let ids: Vec<_> = c.services()?.into_iter().map(|s| s.service_id).collect();
    let mut rows = Vec::new();
    let start = Instant::now();
    for offset in (0..ids.len().max(1)).step_by(25) {
        if start.elapsed() > Duration::from_secs(8) {
            return Err(Error::Timeout);
        }
        let frame = c.stack_runtime(&ids[offset..(offset + 25).min(ids.len())])?;
        if operations
            && offset == 0
            && let Some(n) = frame.active_operations
        {
            rows.push(Record {
                id: "active".into(),
                name: "Active operations".into(),
                state: "observed".into(),
                summary: n.to_string(),
                service: None,
                fields: vec![("observedAt".into(), frame.observed_at.clone())],
            });
        }
        let Some(incidents) = frame.incidents else {
            if operations && !rows.is_empty() {
                continue;
            }
            return Err(Error::Unsupported);
        };
        for incident in incidents {
            if operations && !incident.kind.starts_with("operation_") {
                continue;
            }
            let label = incident.kind.replace('_', " ");
            rows.push(Record {
                id: format!("{}:{}:{}", incident.at, incident.service_id, incident.kind),
                name: format!(
                    "{} {}",
                    incident.at.get(11..19).unwrap_or("—"),
                    incident.service_id
                ),
                state: incident.kind,
                summary: label,
                service: Some(incident.service_id),
                fields: vec![("time".into(), incident.at)],
            });
        }
    }
    rows.sort_by(|a, b| b.id.cmp(&a.id));
    rows.dedup_by(|a, b| a.id == b.id);
    Ok(Data::Records(rows))
}
