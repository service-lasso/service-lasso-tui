//! Read-only browse projections over admitted operator/v2 facts.
use lasso_core::{Client, Collection, Error, Record, Runtime, Service};
use std::collections::HashMap;

pub(super) fn updates(client: &Client) -> Result<Vec<Record>, Error> {
    Ok(update_rows(client.services()?))
}
fn update_rows(services: Vec<Service>) -> Vec<Record> {
    services.into_iter().filter(|s| !matches!(s.update_status.as_str(), "latest" | "pinned" | "installed")).map(|s| Record {
        id: format!("update-{}", s.service_id),
        service: Some(s.service_id.clone()),
        name: s.display_name,
        state: s.update_status.clone(),
        summary: s.description,
        fields: vec![
            ("value".into(), s.update_status),
            ("serviceId".into(), s.service_id),
            ("installed".into(), s.installed),
            ("definitionRevision".into(), s.definition_revision),
            ("pageHint".into(), "Core update observations · versions are not reported · inspect before acting".into()),
            ("detail".into(), "Core supplies the update status above. A candidate version, source and package-update action are not reported by this inventory. Not checked and failed checks do not imply an available update.".into()),
        ],
    }).collect()
}
pub(super) fn storage(client: &Client) -> Result<Vec<Record>, Error> {
    Ok(storage_rows(client.records(Collection::Network)?))
}
fn storage_rows(rows: Vec<Record>) -> Vec<Record> {
    rows.into_iter()
        .filter_map(|mut r| {
            let kind = r
                .fields
                .iter()
                .find(|(k, _)| k == "kind")
                .map(|(_, v)| v.clone())?;
            if !matches!(kind.as_str(), "mount" | "device") {
                return None;
            }
            r.state = "declared".into();
            r.summary = format!("Declared {kind} · capacity and snapshots not reported");
            r.fields
                .retain(|(k, _)| !matches!(k.as_str(), "allocated" | "port" | "protocol"));
            r.fields.push((
                "pageHint".into(),
                "Core mount/device declarations · no capacity, presence or snapshot measurement"
                    .into(),
            ));
            Some(r)
        })
        .collect()
}
pub(super) fn diagnostics(client: &Client) -> Result<Vec<Record>, Error> {
    let services = client.services()?;
    let ids = services
        .iter()
        .map(|s| s.service_id.clone())
        .collect::<Vec<_>>();
    let mut frames = vec![];
    for batch in ids.chunks(25) {
        frames.push(client.stack_runtime(batch)?);
    }
    Ok(diagnostic_rows(services, frames))
}
fn diagnostic_rows(services: Vec<Service>, frames: Vec<Runtime>) -> Vec<Record> {
    let mut observed = HashMap::new();
    for frame in frames {
        for row in frame.rows {
            observed.insert(row.service_id.clone(), (frame.observed_at.clone(), row));
        }
    }
    services
        .into_iter()
        .map(|s| {
            let mut fields = vec![
                ("installed".into(), s.installed.clone()),
                ("configured".into(), s.configured.clone()),
                ("running".into(), s.running.clone()),
                ("health".into(), s.health_status.clone()),
                ("updateStatus".into(), s.update_status),
                ("definitionRevision".into(), s.definition_revision),
                (
                    "pageHint".into(),
                    "Admitted service readiness and Core runtime observations · no synthetic probe"
                        .into(),
                ),
            ];
            if let Some((at, row)) = observed.remove(&s.service_id) {
                fields.push(("observedAt".into(), at));
                fields.push((
                    "uptimeMs".into(),
                    row.uptime_ms
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "Not reported".into()),
                ));
                fields.push((
                    "restartCount".into(),
                    row.restart_count
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "Not reported".into()),
                ));
                fields.push((
                    "stackIntent".into(),
                    row.stack_intent.unwrap_or_else(|| "Not reported".into()),
                ));
            }
            Record {
                id: format!("diagnostic-{}", s.service_id),
                service: Some(s.service_id),
                name: s.display_name,
                state: s.health_status,
                summary: format!(
                    "Installed {} · configured {} · running {}",
                    s.installed, s.configured, s.running
                ),
                fields,
            }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn service(id: &str, status: &str) -> Service {
        Service {
            service_id: id.into(),
            display_name: id.into(),
            description: "Core service".into(),
            definition_revision: "r1".into(),
            generation: "g1".into(),
            model_epoch: "m1".into(),
            installed: "yes".into(),
            configured: "unknown".into(),
            running: "no".into(),
            health_status: "unknown".into(),
            update_status: status.into(),
            inbox_unread: None,
            queue_pending: None,
            capability_ids: vec![],
        }
    }
    #[test]
    fn update_failures_and_unknowns_never_become_available_updates() {
        let rows = update_rows(vec![
            service("api", "update_available"),
            service("web", "not_checked"),
            service("db", "check_failed"),
            service("cache", "latest"),
        ]);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].state, "update_available");
        assert_eq!(rows[1].state, "not_checked");
        assert_eq!(rows[2].state, "check_failed");
        assert!(!format!("{rows:?}").contains("2.8.2"));
    }
    #[test]
    fn mount_declaration_never_claims_listener_allocation_is_disk_presence() {
        let mut row = Record {
            id: "mount".into(),
            service: Some("api".into()),
            name: "Data".into(),
            state: "unallocated".into(),
            summary: "mount".into(),
            fields: vec![
                ("kind".into(), "mount".into()),
                ("allocated".into(), "no".into()),
            ],
        };
        let rows = storage_rows(vec![row.clone()]);
        assert_eq!(rows[0].state, "declared");
        assert!(rows[0].summary.contains("not reported"));
        assert!(!rows[0].fields.iter().any(|(k, _)| k == "allocated"));
        row.fields[0].1 = "network".into();
        assert!(storage_rows(vec![row]).is_empty());
    }
    #[test]
    fn diagnostic_missing_measurements_remain_missing_and_inventory_health_remains_authoritative() {
        let frames = vec![Runtime {
            observed_at: "2026-12-25T00:00:00Z".into(),
            core_uptime_ms: None,
            active_operations: None,
            rows: vec![lasso_core::RuntimeRow {
                service_id: "api".into(),
                stack_intent: Some("expected".into()),
                uptime_ms: None,
                restart_count: Some(0),
            }],
            incidents: None,
        }];
        let rows = diagnostic_rows(vec![service("api", "not_checked")], frames);
        assert_eq!(rows[0].state, "unknown");
        assert!(
            rows[0]
                .fields
                .contains(&("uptimeMs".into(), "Not reported".into()))
        );
        assert!(
            rows[0]
                .fields
                .contains(&("restartCount".into(), "0".into()))
        );
        assert!(!format!("{rows:?}").contains("autostart"));
    }
}
