//! Explicit --demo examples. This module has no live transport or fallback path.
use super::BrowsePage as P;
use lasso_core::Record;
fn row(id: &str, name: &str, value: &str, state: &str, detail: &str) -> Record {
    Record {
        id: id.into(),
        service: None,
        name: name.into(),
        state: state.into(),
        summary: detail.into(),
        fields: vec![("value".into(), value.into())],
    }
}
fn fields(mut r: Record, values: &[(&str, &str)]) -> Record {
    r.fields
        .extend(values.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    r
}
pub fn records(page: P) -> Vec<Record> {
    match page {
        P::Catalog | P::Installed | P::Updates | P::Register => {
            let list = [
                ("prometheus", "Metrics storage", "3.2.1", "available", ""),
                ("minio", "Object storage", "2025.02.28", "available", ""),
                ("pgadmin", "Postgres console", "9.0", "available", ""),
                ("traefik", "Reverse proxy", "3.3.4", "installed", "443"),
                ("web", "Web dashboard", "2.8.1", "installed", "3000"),
                ("api", "Application API", "2.8.1", "installed", "8080"),
                ("worker", "Background jobs", "2.8.1", "installed", "8081"),
                ("auth", "Identity & access", "26.1.2", "installed", "8443"),
                ("scheduler", "Task scheduling", "1.9.0", "installed", "9091"),
                ("postgres", "SQL database", "16.6", "installed", "5432"),
                ("redis", "In-memory cache", "7.4.2", "installed", "6379"),
                ("mongo", "Document database", "8.0.4", "installed", "27017"),
                ("nats", "Message broker", "2.10.24", "installed", "4222"),
                (
                    "collector",
                    "Telemetry pipeline",
                    "0.117.0",
                    "installed",
                    "4317",
                ),
                (
                    "grafana",
                    "Monitoring dashboards",
                    "11.4.0",
                    "installed",
                    "3001",
                ),
            ];
            list.into_iter()
                .filter(|(_, _, _, state, _)| match page {
                    P::Installed => *state == "installed",
                    P::Register => *state == "available",
                    P::Updates => false,
                    _ => true,
                })
                .map(|(id, purpose, version, state, port)| {
                    fields(
                        row(id, id, version, state, purpose),
                        &[
                            ("packageId", id),
                            ("purpose", purpose),
                            ("version", version),
                            ("source", "stable"),
                            ("port", port),
                        ],
                    )
                })
                .collect::<Vec<_>>()
                .into_iter()
                .chain((page == P::Updates).then(|| {
                    fields(
                        row(
                            "up-to-date",
                            "Up to date",
                            "No changes",
                            "current",
                            "No pending updates in this offline example.",
                        ),
                        &[("purpose", "No pending updates")],
                    )
                }))
                .collect()
        }
        P::Sources => vec![
            row(
                "stable",
                "stable",
                "Signed releases",
                "enabled",
                "Index lab://stable/index.json · Local signing key",
            ),
            row(
                "community",
                "community",
                "Signed releases",
                "enabled",
                "Index lab://community/index.json · Local signing key",
            ),
        ],
        P::Network => vec![
            fields(
                row(
                    "host",
                    "Host traffic",
                    "7.9 MB/s",
                    "live",
                    "Host local-dev · 11 services online · 395 requests/s through the gateway",
                ),
                &[("history", "3,4,4,3,4,5,7,6,4,3,4,3,5,6,4,3,5,6,7,5,4,5,4,6")],
            ),
            fields(
                row(
                    "edge",
                    "edge",
                    "Bridge · 10.42.0.0/24",
                    "4/4 up",
                    "traefik, web, api, auth",
                ),
                &[("used", "4"), ("total", "4")],
            ),
            fields(
                row(
                    "backend",
                    "backend",
                    "Bridge · 10.43.0.0/24",
                    "8/8 up",
                    "api, worker, auth, scheduler, postgres, redis, mongo, nats",
                ),
                &[("used", "8"), ("total", "8")],
            ),
            fields(
                row(
                    "observability",
                    "observability",
                    "Bridge · 10.44.0.0/24",
                    "1/2 up",
                    "collector, grafana",
                ),
                &[("used", "1"), ("total", "2")],
            ),
        ],
        P::Routes => [
            ("web", "3000"),
            ("api", "8080"),
            ("auth", "8443"),
            ("grafana", "3001"),
        ]
        .into_iter()
        .map(|(id, port)| {
            fields(
                row(
                    id,
                    &format!("{id}.lasso.test"),
                    &format!("{id}:{port}"),
                    "healthy",
                    "HTTPS · traefik:443 → upstream · TLS + forwarded headers",
                ),
                &[("port", port), ("protocol", "https"), ("exposure", "local")],
            )
        })
        .collect(),
        P::Ports => [
            ("traefik", "443"),
            ("web", "3000"),
            ("api", "8080"),
            ("worker", "8081"),
            ("postgres", "5432"),
            ("redis", "6379"),
        ]
        .into_iter()
        .map(|(id, port)| {
            fields(
                row(
                    id,
                    id,
                    &format!(":{port} / tcp"),
                    "listening",
                    "Bound to loopback in this offline example",
                ),
                &[
                    ("port", port),
                    ("protocol", "tcp"),
                    ("exposure", "loopback"),
                ],
            )
        })
        .collect(),
        P::Storage => [
            (
                "postgres-data",
                "54.4 / 80 GiB",
                "54.4",
                "80",
                "/var/lib/postgresql/data",
            ),
            ("mongo-data", "23 / 50 GiB", "23", "50", "/data/db"),
            ("redis-data", "410 / 1024 MiB", "410", "1024", "/data"),
            (
                "grafana-data",
                "96 / 512 MiB",
                "96",
                "512",
                "/var/lib/grafana",
            ),
        ]
        .into_iter()
        .map(|(id, value, used, total, mount)| {
            fields(
                row(
                    id,
                    id,
                    value,
                    "mounted",
                    "Snapshot Yesterday 02:00 · offline example",
                ),
                &[("used", used), ("total", total), ("mount", mount)],
            )
        })
        .collect(),
        P::Certificates => [
            ("*.lasso.test", "8 days", "expiring"),
            ("auth.lasso.test", "47 days", "valid"),
            ("collector.local", "63 days", "valid"),
        ]
        .into_iter()
        .map(|(id, value, state)| {
            fields(
                row(
                    id,
                    id,
                    value,
                    state,
                    "Lasso Lab CA · public certificate metadata only",
                ),
                &[("issuer", "Lasso Lab CA"), ("algorithm", "ECDSA P-256")],
            )
        })
        .collect(),
        P::Telemetry => vec![
            row(
                "receiver",
                "OTLP receiver",
                "gRPC :4317",
                "healthy",
                "collector · trace and metric receiver",
            ),
            fields(
                row(
                    "host",
                    "Host metrics",
                    "12.4% CPU",
                    "live",
                    "Resident memory 204 MiB · Throughput 7.9 MB/s",
                ),
                &[(
                    "history",
                    "3,4,2,5,7,9,8,6,4,5,4,7,6,8,5,3,6,7,8,6,8,10,9,12",
                )],
            ),
            row(
                "trace",
                "Trace export",
                "Sampled spans",
                "configured",
                "Collector → backend; offline example",
            ),
            row(
                "diagnostics",
                "Collector diagnostics",
                "Ready",
                "healthy",
                "No failures in the offline sample",
            ),
        ],
        P::Runtime => vec![
            row(
                "core",
                "Core runtime",
                "local-dev",
                "running",
                "Local development workspace · offline example",
            ),
            row(
                "host",
                "Host process",
                "Rust",
                "healthy",
                "Portable terminal client and shared environment",
            ),
            row(
                "transport",
                "API transport",
                "loopback",
                "available",
                "Read-only example connection metadata",
            ),
        ],
        P::Instances => vec![
            row(
                "local",
                "local-dev",
                "127.0.0.1:17883",
                "current",
                "Current offline profile",
            ),
            row(
                "stage",
                "staging",
                "127.0.0.1:17884",
                "available",
                "Example profile · no live connection",
            ),
            row(
                "remote",
                "remote-lab",
                "Not connected",
                "offline",
                "Connection approval required",
            ),
        ],
        P::Security => vec![
            row(
                "policy",
                "Runtime policy",
                "local workspace",
                "protected",
                "Core owns authentication and grants",
            ),
            row(
                "auth",
                "Authentication",
                "local token",
                "configured",
                "Credentials remain hidden",
            ),
            row(
                "broker",
                "Secret delivery",
                "scoped leases",
                "enabled",
                "Only reference metadata is displayed",
            ),
        ],
        P::Access => [
            (
                "lab-observer",
                "viewer",
                "on",
                "Read events and runtime state.",
            ),
            (
                "ci-runner",
                "automation",
                "on",
                "Run approved lifecycle actions.",
            ),
            (
                "on-call",
                "operator",
                "on",
                "View logs and manage service recovery.",
            ),
            (
                "lab-operator",
                "operator",
                "current",
                "The active operator cannot be disabled from this session.",
            ),
        ]
        .into_iter()
        .map(|(id, role, state, detail)| {
            fields(row(id, id, role, state, detail), &[("actorKind", role)])
        })
        .collect(),
        P::Broker => vec![
            row(
                "binding",
                "Service binding",
                "TTL 15 min",
                "active",
                "services/api · masked reference metadata",
            ),
            row(
                "vault",
                "Vault",
                "local",
                "ready",
                "Private values are never shown",
            ),
        ],
        P::Mcp => vec![
            row(
                "inventory",
                "Read inventory",
                "service_lasso_list_services",
                "enabled",
                "Read-only capability",
            ),
            row(
                "lifecycle",
                "Lifecycle review",
                "service_lasso_start_service",
                "guarded",
                "Typed confirmation and durable readback required",
            ),
            row(
                "logs",
                "Read logs",
                "service_lasso_logs_summary",
                "enabled",
                "Allowlisted public fields only",
            ),
        ],
        P::Startup => vec![
            row(
                "startup",
                "Automatic startup",
                "workspace",
                "on",
                "Example policy only · no live settings changed",
            ),
            row(
                "restore",
                "Restore desired state",
                "Core custody",
                "enabled",
                "Core owns recovery and process lifetime",
            ),
        ],
        P::Diagnostics => vec![
            row(
                "api",
                "Application API",
                ":8080",
                "healthy",
                "Readiness check passed",
            ),
            row(
                "worker",
                "Background jobs",
                ":8081",
                "degraded",
                "A readiness observation needs attention",
            ),
            row(
                "postgres",
                "SQL database",
                ":5432",
                "healthy",
                "Readiness check passed",
            ),
        ],
        _ => vec![],
    }
}
