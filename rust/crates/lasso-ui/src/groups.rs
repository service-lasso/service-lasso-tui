//! Live groups are predicates on the current inventory, never positional Lab membership.
use super::{Row, Stack};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Edge,
    Application,
    Data,
    Observability,
    Running,
    Stopped,
    Unhealthy,
    Unrated,
}
impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Self::Edge => "Edge",
            Self::Application => "Application",
            Self::Data => "Data",
            Self::Observability => "Observability",
            Self::Running => "Running",
            Self::Stopped => "Stopped",
            Self::Unhealthy => "Unhealthy",
            Self::Unrated => "Unrated",
        }
    }
    pub(super) fn contains(self, row: &Row) -> bool {
        match self {
            Self::Edge => matches!(row.service_id.as_str(), "traefik" | "web"),
            Self::Application => matches!(
                row.service_id.as_str(),
                "api" | "auth" | "scheduler" | "worker"
            ),
            Self::Data => matches!(
                row.service_id.as_str(),
                "postgres" | "redis" | "mongo" | "nats"
            ),
            Self::Observability => matches!(row.service_id.as_str(), "collector" | "grafana"),
            Self::Running => row.running == "yes",
            Self::Stopped => row.running == "no",
            Self::Unhealthy => row.health_status == "unhealthy",
            Self::Unrated => {
                row.running != "no"
                    && !matches!(row.health_status.as_str(), "healthy" | "unhealthy")
            }
        }
    }
}
impl Stack {
    pub fn groups(&self) -> [Group; 4] {
        use Group::*;
        if self.demo {
            [Edge, Application, Data, Observability]
        } else {
            [Running, Stopped, Unhealthy, Unrated]
        }
    }
    pub fn members(&self, g: Group) -> impl Iterator<Item = &Row> {
        let mut members: Vec<_> = self
            .rows
            .iter()
            .filter(|row| self.groups().contains(&g) && g.contains(row))
            .collect();
        if self.demo {
            let order: &[&str] = match g {
                Group::Edge => &["traefik", "web"],
                Group::Application => &["api", "auth", "scheduler", "worker"],
                Group::Data => &["postgres", "redis", "mongo", "nats"],
                Group::Observability => &["collector", "grafana"],
                _ => &[],
            };
            members.sort_by_key(|r| {
                order
                    .iter()
                    .position(|id| *id == r.service_id)
                    .unwrap_or(usize::MAX)
            });
        }
        members.into_iter()
    }
    /// Only measurements attached to a currently admitted inventory identity.
    pub fn group_usage(&self, id: &str) -> Option<&super::visual::Consumer> {
        self.rows
            .iter()
            .any(|r| r.service_id == id)
            .then(|| self.consumers.get(id))
            .flatten()
    }
    pub fn group_port(&self, id: &str) -> Option<u16> {
        if !self.rows.iter().any(|r| r.service_id == id) {
            return None;
        }
        self.ports
            .get(id)
            .copied()
            .or_else(|| self.consumers.get(id).and_then(|r| r.port))
    }
    pub fn group_history(&self, id: &str) -> Option<&[f64]> {
        if !self.rows.iter().any(|r| r.service_id == id) {
            return None;
        }
        self.samples
            .get(id)
            .filter(|s| !s.is_empty() && s.iter().all(|v| v.is_finite() && *v >= 0.))
            .map(Vec::as_slice)
    }
    pub fn group(&mut self, g: Option<Group>) {
        let anchor = self.selected().map(|r| r.service_id.clone());
        self.group = g.filter(|v| self.groups().contains(v));
        if self.group.is_some() {
            self.query.clear();
        }
        self.reindex(if self.group.is_none() {
            anchor.as_deref()
        } else {
            None
        });
    }
}

#[test]
fn core_membership_tracks_refresh_and_clears_on_denial() {
    let mut stack = Stack::new("core", false);
    let mut row = Row {
        service_id: "api".into(),
        running: "yes".into(),
        ..Default::default()
    };
    stack.loaded(vec![row.clone()], "t1");
    assert_eq!(stack.members(Group::Application).count(), 0);
    stack.group(Some(Group::Running));
    assert!(stack.selected().is_some());
    row.running = "no".into();
    stack.loaded(vec![row], "t2");
    assert!(stack.selected().is_none());
    stack.failed("denied", false);
    assert!(stack.filter_label().is_none());
}

#[test]
fn offline_members_follow_lab_order_and_live_readings_never_fill_missing() {
    let mut demo = Stack::new("fixture", true);
    demo.loaded(
        ["traefik", "api", "worker", "scheduler", "auth"]
            .into_iter()
            .map(|id| Row {
                service_id: id.into(),
                running: "yes".into(),
                ..Default::default()
            })
            .collect(),
        "t1",
    );
    assert_eq!(
        demo.members(Group::Application)
            .map(|r| r.service_id.as_str())
            .collect::<Vec<_>>(),
        ["api", "auth", "scheduler", "worker"]
    );
    demo.select_service("api");
    demo.group(None);
    assert_eq!(demo.selected().unwrap().service_id, "api");
    let mut live = Stack::new("Core", false);
    live.loaded(
        vec![Row {
            service_id: "api".into(),
            running: "yes".into(),
            ..Default::default()
        }],
        "t1",
    );
    assert!(live.group_usage("api").is_none());
    assert!(live.group_history("api").is_none());
    let resources = super::visual::Resources {
        rows: std::collections::HashMap::from([(
            "api".into(),
            super::visual::Consumer {
                cpu: Some(0.),
                mib: None,
                port: None,
            },
        )]),
        ..Default::default()
    };
    live.observe_resources(Some(&resources));
    assert_eq!(live.group_usage("api").unwrap().cpu, Some(0.));
    assert_eq!(live.group_usage("api").unwrap().mib, None);
    live.failed("denied", false);
    assert!(live.group_usage("api").is_none());
    assert!(live.group_history("api").is_none());
}
