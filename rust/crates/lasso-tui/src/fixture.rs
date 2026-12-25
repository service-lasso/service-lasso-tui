//! Explicit offline examples. No transport errors can enter this module.
use crate::source::{Data, Query, ResultSet, project};
use lasso_core::{
    Availability, Detail, Endpoint, Error, LogPage, LogRow, Provider, Service, Variable,
};
use lasso_ui::visual::{DashboardData, Edge, GraphData, Incident, Node, RuntimeRow};

// The standalone lab's inventory is available only to the explicit offline reader.
const SERVICES: [(&str, &str, u16, f64, u64); 12] = [
    ("traefik", "Ingress proxy", 443, 2.7, 83),
    ("web", "Web frontend", 3000, 1.5, 149),
    ("api", "lasso/api:2.8.1", 8080, 7.4, 429),
    ("worker", "Background worker", 8081, 4.6, 277),
    ("auth", "Authentication", 8443, 3.9, 688),
    ("scheduler", "Scheduler", 9091, 0.5, 74),
    ("postgres", "Application database", 5432, 6.5, 1120),
    ("redis", "Shared cache", 6379, 7.8, 336),
    ("mongo", "Document store", 27017, 2.0, 627),
    ("nats", "Messaging", 4222, 0.6, 55),
    ("collector", "Telemetry collector", 4317, 1.2, 105),
    ("grafana", "Dashboards", 3001, 0., 0),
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
fn edges() -> Vec<Edge> {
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
        state: if src == "redis" {
            "unknown"
        } else {
            "satisfied"
        }
        .into(),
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
        Query::Browse(page) => {
            if matches!(
                page,
                crate::browse::BrowsePage::Inbox
                    | crate::browse::BrowsePage::Queue
                    | crate::browse::BrowsePage::Audit
            ) {
                return load(Query::Records(page.collection().unwrap()));
            }
            Data::Records(crate::browse::demo_records(page))
        }
        Query::ActivityLogs(anchor) => {
            let scope = anchor.or_else(|| {
                inventory()
                    .into_iter()
                    .find(|s| s.running == "yes")
                    .map(|s| s.service_id)
            });
            let logs = if let Some(id) = scope.as_ref() {
                let Data::Logs(page) = load(Query::Logs {
                    id: id.clone(),
                    stream: "combined",
                    search: String::new(),
                    cursor: None,
                })?
                else {
                    unreachable!()
                };
                crate::source::log_records(page)
            } else {
                vec![]
            };
            Data::ActivityLogs(scope, logs)
        }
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
            )
        }
        Query::Op(_) => return Err(Error::Unsupported),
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
        Query::Records(kind) => {
            use lasso_core::Collection::*;
            Data::Records(
                rows.into_iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let (state, summary) = match kind {
                            Inbox => ("unread", "Health observation"),
                            Queue => ("open", "Review service configuration"),
                            Audit => ("success", "Service inspected"),
                            Catalog | Installed => ("installed", "Local service"),
                            Network => ("allocated", "tcp · loopback"),
                            Routes => ("active", "http · local"),
                            Telemetry => ("api_status", "Workspace"),
                            Security => ("permission", "Service read"),
                            Mcp => ("tool", "Service inventory"),
                            Broker => ("present", "Secret reference metadata"),
                            Instances => ("active", "Local instance discovery"),
                        };
                        lasso_core::Record {
                            id: s.service_id.clone(),
                            service: Some(s.service_id),
                            name: s.display_name,
                            state: state.into(),
                            summary: summary.into(),
                            fields: vec![("Example".into(), (i + 1).to_string())],
                        }
                    })
                    .collect(),
            )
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
                        uptime_ms: (s.running == "yes").then_some(12000000 + i as u64 * 8800000),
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

fn demo_consumers() -> std::collections::HashMap<String, lasso_ui::visual::Consumer> {
    use lasso_ui::visual::Consumer;
    SERVICES
        .into_iter()
        .map(|(id, _, port, cpu, mem)| {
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
    let history = (0..=450)
        .map(|i| {
            let x = i as f64;
            let wave = (x * 0.31).sin() + 0.38 * (x * 1.67).cos();
            Reading {
                at: now - std::time::Duration::from_secs((450 - i) * 2),
                values: [
                    Some(40. + wave * 7.),
                    Some(3.86 + 0.08 * (x * 0.06).sin()),
                    Some(7. + wave * 1.8),
                    Some(350. + wave * 92.),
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
        assert_eq!(readings["api"].1.cpu, Some(7.4));
        assert_eq!(readings["api"].1.mib, Some(429));
        assert_eq!(readings["api"].1.port, Some(8080));
        assert_eq!(readings["redis"].0, "degraded");
        assert_eq!(readings["redis"].1.cpu, Some(7.8));
        assert_eq!(readings["grafana"].0, "stopped");
        assert_eq!(readings["grafana"].1.cpu, Some(0.));
    }
}
