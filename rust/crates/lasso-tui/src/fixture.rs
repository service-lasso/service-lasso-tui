//! Explicit offline examples. No transport errors can enter this module.
use crate::source::{Data, Query, ResultSet, project};
use lasso_core::{
    Availability, Detail, Endpoint, Error, LogPage, LogRow, Provider, Service, Variable,
};
use lasso_ui::visual::{DashboardData, Edge, GraphData, Incident, Node, RuntimeRow};

// The standalone lab's inventory is available only to the explicit offline reader.
pub(super) const SERVICES: [(&str, &str, u16, f64, u64); 12] = [
    ("traefik", "Ingress proxy", 443, 2.1, 87),
    ("web", "Web frontend", 3000, 1.6, 146),
    ("api", "lasso/api:2.8.1", 8080, 8.2, 426),
    ("worker", "Background worker", 8081, 4.7, 292),
    ("auth", "Authentication", 8443, 3.2, 704),
    ("scheduler", "Scheduler", 9091, 0.6, 72),
    ("postgres", "Application database", 5432, 6.4, 1136),
    ("redis", "Shared cache", 6379, 3.8, 355),
    ("mongo", "Document store", 27017, 1.8, 627),
    ("nats", "Messaging", 4222, 0.7, 54),
    ("collector", "Telemetry collector", 4317, 1.1, 109),
    ("grafana", "Dashboards", 3001, 2.3, 185),
];

fn inventory() -> Vec<Service> {
    SERVICES
        .into_iter()
        .map(|(id, name, ..)| {
            let (running, health) = match id {
                "redis" => ("yes", "unhealthy"),
                "grafana" => ("no", "not_configured"),
                _ => ("yes", "healthy"),
            };
            Service {
                service_id: id.into(),
                display_name: name.into(),
                description: format!("Example {name} in the offline Stack fixture."),
                installed: "yes".into(),
                configured: if running == "no" { "no" } else { "yes" }.into(),
                running: running.into(),
                health_status: health.into(),
                update_status: "not_checked".into(),
                inbox_unread: Some(u32::from(health == "unhealthy")),
                queue_pending: None,
                capability_ids: vec![
                    "read_overview".into(),
                    "read_detail".into(),
                    "read_logs".into(),
                ],
                definition_revision: "demo-r1".into(),
                generation: "demo-g1".into(),
                model_epoch: "demo-e1".into(),
            }
        })
        .collect()
}
fn available() -> Availability {
    Availability {
        available: true,
        supported: true,
        reason_code: None,
    }
}
pub fn edges() -> Vec<Edge> {
    [
        ("web", "traefik"),
        ("api", "traefik"),
        ("auth", "traefik"),
        ("api", "web"),
        ("postgres", "api"),
        ("redis", "api"),
        ("nats", "api"),
        ("nats", "worker"),
        ("mongo", "worker"),
        ("postgres", "auth"),
        ("nats", "scheduler"),
        ("collector", "grafana"),
    ]
    .into_iter()
    .map(|(src, dst)| Edge {
        from_service_id: src.into(),
        to_service_id: dst.into(),
        kind: "service".into(),
        state: "satisfied".into(),
    })
    .collect()
}
/// Shared explicit offline measurements. Live readers must never call this as
/// a fallback or infer measurements from an identically named graph node.
pub fn graph_readings() -> std::collections::HashMap<String, (String, lasso_ui::visual::Consumer)> {
    let mut rows = demo_consumers();
    inventory()
        .into_iter()
        .filter_map(|service| {
            let status = match (service.running.as_str(), service.health_status.as_str()) {
                ("no", _) => "stopped",
                (_, "healthy") => "healthy",
                (_, "unhealthy") => "degraded",
                _ => "unknown",
            };
            rows.remove(&service.service_id)
                .map(|reading| (service.service_id, (status.into(), reading)))
        })
        .collect()
}

pub fn load(q: Query) -> ResultSet {
    if let Query::DetailPage(id, tab) = q {
        let Data::Detail(detail) = load(Query::Detail(id.clone()))? else {
            return Err(Error::Unsupported);
        };
        let rows = match tab {
            "Logs" => vec![("12:00:00Z · stdout".into(), "Request processed".into())],
            "Metrics" => vec![
                ("Uptime".into(), "7200000 ms".into()),
                ("Restarts".into(), "0".into()),
            ],
            "Health history" => vec![("Latest result".into(), "Passed".into())],
            _ => vec![],
        };
        return Ok(Data::DetailPage(detail, tab, rows));
    }

    let rows = inventory();
    Ok(match q {
        Query::HealthStrip => Data::HealthStrip(Some(rows.into_iter().map(project).collect())),
        Query::Browse(page) => Data::Records(crate::browse::demo_records(page)),
        Query::ActivityLogs(_anchor) => Data::ActivityLogs(
            Some("redis".into()),
            crate::browse::demo_records(crate::browse::BrowsePage::LiveLogs),
        ),
        Query::Stack => {
            let Data::Dashboard(data, partial) = load(Query::Dashboard)? else {
                unreachable!()
            };
            Data::Stack(
                data,
                partial,
                SERVICES
                    .into_iter()
                    .map(|(id, _, port, ..)| (id.into(), port))
                    .collect(),
                edges(),
            )
        }
        Query::Op(_) => return Err(Error::Unsupported),
        Query::AllLogs(id, _) => Data::AllLogs(id, Ok(recent())),
        Query::Dock(id) => {
            let Data::Logs(page) = load(Query::Logs {
                id: id.clone(),
                stream: "combined",
                search: String::new(),
                cursor: None,
            })?
            else {
                unreachable!()
            };
            Data::Dock(id, Ok(page))
        }
        Query::Dashboard => Data::Dashboard(
            DashboardData {
                checks: vec![],
                resources: Some(Box::new(demo_resources())),
                runtime: rows
                    .iter()
                    .enumerate()
                    .map(|(i, s)| RuntimeRow {
                        service_id: s.service_id.clone(),
                        uptime_ms: (s.running == "yes").then_some(demo_age(i)),
                        restart_count: Some(match s.service_id.as_str() {
                            "api" => 1,
                            "worker" => 7,
                            "redis" => 2,
                            _ => 0,
                        }),
                    })
                    .collect(),
                rows: rows.into_iter().map(project).collect(),
                observed_at: "2026-01-01T12:00:00.000Z".into(),
                active_operations: Some(0),
                core_uptime_ms: Some(86400000),
                incidents: Some(vec![Incident {
                    service_id: "worker".into(),
                    at: "2026-01-01T11:59:00.000Z".into(),
                    kind: "health_failed".into(),
                }]),
            },
            false,
        ),
        Query::Graph => Data::Graph(GraphData {
            nodes: rows
                .into_iter()
                .map(|s| Node {
                    service_id: s.service_id,
                    role: "service".into(),
                    presence: "present".into(),
                    available: true,
                })
                .collect(),
            edges: edges(),
        }),
        Query::DetailPage(..) => unreachable!("handled above"),
        Query::Detail(id) => {
            let summary = rows
                .into_iter()
                .find(|s| s.service_id == id)
                .ok_or(Error::Unsupported)?;
            let port = SERVICES
                .iter()
                .find(|s| s.0 == id)
                .ok_or(Error::Unsupported)?
                .2;
            Data::Detail(Box::new(Detail {
                summary,
                provider: Provider {
                    role: "service".into(),
                    availability: available(),
                },
                dependencies: edges()
                    .into_iter()
                    .filter(|e| e.to_service_id == id)
                    .map(|e| lasso_core::Edge {
                        from_service_id: e.from_service_id,
                        to_service_id: e.to_service_id,
                        kind: e.kind,
                        state: e.state,
                    })
                    .collect(),
                endpoints: if port == 0 {
                    vec![]
                } else {
                    vec![Endpoint {
                        label: "public".into(),
                        protocol: "tcp".into(),
                        port: Some(port),
                        availability: available(),
                    }]
                },
                variable_metadata: vec![Variable {
                    name: "SERVICE_TOKEN".into(),
                    scope: "runtime".into(),
                    resolution: "masked".into(),
                }],
                setup_metadata: vec![],
                action_metadata: vec![],
            }))
        }
        Query::Logs {
            id,
            stream,
            search,
            cursor,
        } => {
            let mut events: Vec<_> = (0..60)
                .filter_map(|n| {
                    let (kind, msg) = if n % 7 == 0 {
                        ("stderr", "Health probe delayed")
                    } else {
                        ("stdout", "Request processed")
                    };
                    let text = format!("{id} · {msg} · event {n}");
                    if stream != "combined" && kind != stream
                        || !text.to_lowercase().contains(&search.to_lowercase())
                    {
                        return None;
                    }
                    Some(LogRow {
                        row_id: format!("record-{n}"),
                        service_id: id.clone(),
                        stream: kind.into(),
                        run_id: "demo-run".into(),
                        time: format!("2026-01-01T11:59:{n:02}.000Z"),
                        text,
                        truncated: false,
                    })
                })
                .collect();
            if let Some(c) = cursor {
                events.truncate(c.parse().map_err(|_| Error::Incomplete)?)
            }
            let start = events.len().saturating_sub(25);
            Data::Logs(LogPage {
                snapshot_id: "demo".into(),
                source_revision: "fixture".into(),
                expires_at: "2099-01-01T00:00:00.000Z".into(),
                next_cursor: (start > 0).then(|| start.to_string()),
                truncated: false,
                rows: events.split_off(start),
            })
        }
    })
}

// Reproduce the Rust Lab's two-second offline profile. No live call path enters this module.
fn demo_age(i: usize) -> u64 {
    ((i as u64 * 19391 + 291742) % 595330 + 1800 + tick() as u64 * 2) * 1000
}
pub fn graph_metadata() -> std::collections::HashMap<String, (Option<u64>, Option<String>)> {
    let versions = [
        "3.3.4", "2.8.1", "2.8.1", "2.8.1", "26.1.2", "1.9.0", "16.6", "7.4.2", "8.0.4", "2.10.24",
        "0.117.0", "11.4.0",
    ];
    SERVICES
        .iter()
        .enumerate()
        .map(|(i, (id, ..))| {
            (
                id.to_string(),
                ((i != 11).then(|| demo_age(i)), Some(versions[i].to_owned())),
            )
        })
        .collect()
}
pub fn clock() -> String {
    clock_at(tick())
}
fn clock_at(n: i64) -> String {
    let t = (43200 + n * 2).rem_euclid(86400);
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}
const MESSAGES: [&str; 12] = [
    "GET /health  200 OK  4 ms",
    "GET /dashboard  200 OK  18 ms",
    "GET /v1/services  200 OK  14 ms",
    "Job sync_catalog completed in 241 ms",
    "Session validated · realm local",
    "Next run scheduled in 60 s",
    "Checkpoint complete · 148 buffers written",
    "Cache hit ratio 96.8%",
    "WiredTiger checkpoint completed",
    "Delivered 64 messages · queue drained",
    "Exported 128 spans to local sink",
    "Dashboard refreshed · 4 panels",
];
fn recent() -> Vec<LogRow> {
    let end = tick();
    (end - 59..=end)
        .map(|n| {
            let i = match (n + 487).rem_euclid(12) as usize {
                11 => 0,
                i => i,
            };
            let (stream, text) = if i == 7 {
                ("WARN", "Slow command · GET session:* took 86 ms")
            } else {
                ("INFO", MESSAGES[i])
            };
            LogRow {
                row_id: format!("offline-{n}"),
                service_id: SERVICES[i].0.into(),
                stream: stream.into(),
                run_id: "demo-run".into(),
                time: format!("2026-01-01T{}.000Z", clock_at(n)),
                text: text.into(),
                truncated: false,
            }
        })
        .collect()
}
#[cfg(test)]
fn tick() -> i64 {
    0
}
#[cfg(test)]
pub fn pause_clock(_: bool) {}
#[cfg(not(test))]
#[derive(Default)]
struct Clock {
    elapsed: std::time::Duration,
    since: Option<std::time::Instant>,
}
#[cfg(not(test))]
fn with_clock<T>(use_clock: impl FnOnce(&mut Clock) -> T) -> T {
    static CLOCK: std::sync::OnceLock<std::sync::Mutex<Clock>> = std::sync::OnceLock::new();
    let clock = CLOCK.get_or_init(|| {
        std::sync::Mutex::new(Clock {
            since: Some(std::time::Instant::now()),
            ..Default::default()
        })
    });
    use_clock(&mut clock.lock().unwrap_or_else(|e| e.into_inner()))
}
#[cfg(not(test))]
pub fn pause_clock(paused: bool) {
    with_clock(|c| {
        if paused {
            if let Some(start) = c.since.take() {
                c.elapsed += start.elapsed()
            }
        } else {
            c.since.get_or_insert_with(std::time::Instant::now);
        }
    })
}
#[cfg(not(test))]
fn tick() -> i64 {
    with_clock(|c| {
        ((c.elapsed
            + c.since
                .map_or_else(std::time::Duration::default, |start| start.elapsed()))
        .as_secs()
            / 2) as i64
    })
}
fn point(index: usize, step: i64) -> (f64, u64) {
    if index == 11 {
        return (0., 0);
    }
    let (_, _, _, base, mem) = SERVICES[index];
    let t = step as f64;
    let p = index as f64 * 1.7;
    let spike = if (step + 17 * index as i64) % 23 == 0 {
        0.72
    } else {
        0.
    };
    (
        base * (1.
            + 0.15 * (t * 0.29).sin()
            + 0.24 * (t * 0.87 + p).sin()
            + 0.18 * (t * 1.73 - p).cos()
            + spike),
        (mem as f64 * (1. + 0.042 * (t * 0.064 + p).sin() + 0.018 * (t * 0.14).cos())) as u64,
    )
}
pub fn demo_cpu_history() -> std::collections::HashMap<String, Vec<f64>> {
    demo_cpu_history_at(tick())
}
pub fn demo_cpu_history_at(end: i64) -> std::collections::HashMap<String, Vec<f64>> {
    SERVICES
        .iter()
        .enumerate()
        .map(|(i, (id, ..))| {
            (
                id.to_string(),
                (end - 59..=end).map(|n| point(i, n).0).collect(),
            )
        })
        .collect()
}
fn demo_consumers() -> std::collections::HashMap<String, lasso_ui::visual::Consumer> {
    use lasso_ui::visual::Consumer;
    let end = tick();
    SERVICES
        .into_iter()
        .enumerate()
        .map(|(i, (id, _, port, ..))| {
            let (cpu, mem) = point(i, end);
            (
                id.to_string(),
                Consumer {
                    cpu: Some(cpu),
                    mib: Some(mem),
                    port: Some(port),
                },
            )
        })
        .collect()
}

fn demo_resources() -> lasso_ui::visual::Resources {
    use lasso_ui::visual::{Reading, Resources};
    let now = std::time::Instant::now();
    let rows = demo_consumers();
    let end = tick();
    let history = (end - 899..=end)
        .map(|i| {
            let t = i as f64;
            let (cpu, mem) = (0..SERVICES.len())
                .map(|j| point(j, i))
                .fold((0., 0), |(a, b), (c, m)| (a + c, b + m));
            let requests =
                (340. + 65. * (t * 0.3).sin() + 35. * (t * 1.39).sin() + 55. * (t * 0.81).cos())
                    .round();
            Reading {
                at: now - std::time::Duration::from_secs(((end - i) * 2) as u64),
                values: [
                    Some(cpu),
                    Some(mem as f64 / 1024.),
                    Some(requests * 0.018 + cpu * 0.024),
                    Some(requests),
                ],
            }
        })
        .collect();
    Resources {
        history,
        rows,
        capacity: Some(8.),
        demo: true,
        disks: vec![
            ("demo-data".into(), Some((7., 3.))),
            ("demo-logs".into(), Some((1., 5.))),
        ],
    }
}

#[cfg(test)]
mod graph_fixture_tests {
    use super::*;
    #[test]
    fn go_lab_dependency_order_and_selected_api_relationships() {
        let expected = [
            ("web", "traefik"),
            ("api", "traefik"),
            ("auth", "traefik"),
            ("api", "web"),
            ("postgres", "api"),
            ("redis", "api"),
            ("nats", "api"),
            ("nats", "worker"),
            ("mongo", "worker"),
            ("postgres", "auth"),
            ("nats", "scheduler"),
            ("collector", "grafana"),
        ];
        let actual = edges();
        assert_eq!(
            actual
                .iter()
                .map(|edge| (edge.from_service_id.as_str(), edge.to_service_id.as_str()))
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            actual
                .iter()
                .filter(|edge| edge.to_service_id == "api")
                .map(|edge| edge.from_service_id.as_str())
                .collect::<Vec<_>>(),
            ["postgres", "redis", "nats"]
        );
        assert_eq!(
            actual
                .iter()
                .filter(|edge| edge.from_service_id == "api")
                .map(|edge| edge.to_service_id.as_str())
                .collect::<Vec<_>>(),
            ["traefik", "web"]
        );
        let Ok(Data::Graph(graph)) = load(Query::Graph) else {
            panic!("graph fixture required")
        };
        assert_eq!(
            graph
                .nodes
                .iter()
                .map(|node| node.service_id.as_str())
                .collect::<Vec<_>>(),
            [
                "traefik",
                "web",
                "api",
                "worker",
                "auth",
                "scheduler",
                "postgres",
                "redis",
                "mongo",
                "nats",
                "collector",
                "grafana"
            ]
        );
    }
    #[test]
    fn graph_reuses_the_existing_screenshot_measurements_and_explicit_health() {
        let readings = graph_readings();
        let resources = demo_resources();
        assert_eq!(readings.len(), SERVICES.len());
        assert!(
            readings
                .values()
                .all(|(status, _)| matches!(status.as_str(), "healthy" | "degraded" | "stopped"))
        );
        for (id, source) in &resources.rows {
            let actual = &readings[id].1;
            assert_eq!(actual.cpu, source.cpu);
            assert_eq!(actual.mib, source.mib);
            assert_eq!(actual.port, source.port);
        }
        assert_eq!(readings["api"].0, "healthy");
        assert_eq!(readings["api"].1.cpu, Some(point(2, tick()).0));
        assert_eq!(readings["api"].1.mib, Some(point(2, tick()).1));
        assert_eq!(readings["api"].1.port, Some(8080));
        assert_eq!(readings["redis"].0, "degraded");
        assert_eq!(readings["redis"].1.cpu, Some(point(7, tick()).0));
        assert_eq!(readings["grafana"].0, "stopped");
        assert_eq!(readings["grafana"].1.cpu, Some(0.));
    }
    #[test]
    fn activity_demo_views_use_their_lab_rows_without_generic_inventory_aliases() {
        use crate::browse::BrowsePage;
        for (page, count, name) in [
            (BrowsePage::Inbox, 4, "Latency alert"),
            (BrowsePage::Queue, 3, "restart redis"),
            (BrowsePage::Audit, 1, "grafana"),
        ] {
            let Data::Records(rows) = load(Query::Browse(page)).unwrap() else {
                panic!("wrong fixture data")
            };
            assert_eq!(rows.len(), count);
            assert_eq!(rows[0].name, name);
            assert!(
                rows.iter()
                    .all(|r| r.fields.iter().any(|(k, v)| k == "labDemo" && v == "yes"))
            );
            assert!(
                !rows
                    .iter()
                    .any(|r| r.fields.iter().any(|(k, _)| k == "Example"))
            );
        }
    }
}
