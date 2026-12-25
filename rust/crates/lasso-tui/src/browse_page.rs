//! A view names its admitted source explicitly; absent sources never alias a feed.
use Collection::*;
use lasso_core::{Collection, Record};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowsePage {
    LiveLogs,
    Events,
    Operations,
    Inbox,
    Queue,
    History,
    Audit,
    Catalog,
    Installed,
    Updates,
    Register,
    Sources,
    Network,
    Routes,
    Ports,
    Storage,
    Certificates,
    Telemetry,
    Runtime,
    Instances,
    Security,
    Access,
    Broker,
    Mcp,
    Startup,
    Diagnostics,
}
use BrowsePage as P;
pub type Tab = (&'static str, char, BrowsePage);
pub fn tabs(section: u8) -> &'static [Tab] {
    match section {
        4 => &[
            ("Live logs", 'L', P::LiveLogs),
            ("Events", 'E', P::Events),
            ("Operations", 'O', P::Operations),
            ("Inbox", 'I', P::Inbox),
            ("Queue", 'Q', P::Queue),
            ("History", 'H', P::History),
            ("Audit", 'A', P::Audit),
        ],
        5 => &[
            ("Browse", 'B', P::Catalog),
            ("Installed", 'I', P::Installed),
            ("Available updates", 'U', P::Updates),
            ("Register", 'R', P::Register),
            ("Sources", 'S', P::Sources),
        ],
        6 => &[
            ("Network", 'N', P::Network),
            ("Routes", 'R', P::Routes),
            ("Ports", 'P', P::Ports),
            ("Storage", 'S', P::Storage),
            ("Certificates", 'C', P::Certificates),
            ("Telemetry", 'T', P::Telemetry),
        ],
        _ => &[
            ("Runtime", 'R', P::Runtime),
            ("Instances", 'I', P::Instances),
            ("Security", 'S', P::Security),
            ("Access control", 'A', P::Access),
            ("Secrets Broker", 'B', P::Broker),
            ("MCP", 'M', P::Mcp),
            ("Automatic startup", 'U', P::Startup),
            ("Diagnostics", 'D', P::Diagnostics),
        ],
    }
}
impl BrowsePage {
    pub fn collection(self) -> Option<Collection> {
        Some(match self {
            P::Inbox => Inbox,
            P::Queue => Queue,
            P::Audit => Audit,
            P::Catalog => Catalog,
            P::Installed => Installed,
            P::Network | P::Ports => Network,
            P::Routes => Routes,
            P::Telemetry => Telemetry,
            P::Security | P::Access => Security,
            P::Mcp => Mcp,
            P::Broker => Broker,
            P::Instances => Instances,
            _ => return None,
        })
    }
    pub fn includes(self, row: &Record) -> bool {
        match self {
            P::Ports => field(row, "port").is_some(),
            P::Access => {
                matches!(row.state.as_str(), "actor" | "permission" | "group")
                    || row.fields.iter().any(|(k, _)| {
                        matches!(k.as_str(), "actorKind" | "permissionId" | "groupId")
                    })
            }
            _ => true,
        }
    }
    pub fn unavailable(self) -> &'static str {
        match self {
            P::Storage => {
                "Core's admitted projection does not report storage capacity or snapshots."
            }
            P::Certificates => {
                "Core's admitted projection does not report certificate inventory or expiry."
            }
            P::Updates => {
                "Core update observations could not be admitted. Candidate versions are not reported by this inventory."
            }
            P::Register => {
                "A guarded package registration contract is not available in this client."
            }
            P::Sources => "An admitted catalog source inventory is not available in this client.",
            P::Runtime => {
                "Host CPU, memory and runtime component measurements are not reported by the admitted Core source."
            }
            P::Instances => {
                "A live instance inventory is not available. F6 opens the existing connection setup."
            }
            P::Broker => {
                "A Secrets Broker inventory contract is not admitted by this client. No secret values are requested."
            }
            P::Startup => "A guarded automatic-startup projection is not admitted by this client.",
            P::Diagnostics => {
                "Core service readiness and runtime observations could not be admitted."
            }
            P::Operations => {
                "F3 opens existing durable operations. This activity feed is not reported by Core."
            }
            P::LiveLogs | P::Events | P::History => {
                "This aggregate activity source is not reported by the admitted Core projection."
            }
            _ => "Core has not supplied an admitted snapshot for this view.",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            P::Catalog => "Locally cached releases · review before installing",
            P::Installed => "Package inventory · select a runtime for details",
            P::Updates => "Core update observations · candidate versions not reported",
            P::Register => "Approved releases · add to Browse",
            P::Sources => "Package feed metadata",
            P::Network => "Virtual bridges and shared traffic",
            P::Routes => "Local gateway routes and upstream targets",
            P::Ports => "Listening ports and service bindings",
            P::Storage => "Declared mounts and devices · capacity and snapshots not reported",
            P::Certificates => "Certificate inventory and expiry",
            P::Telemetry => "Telemetry collection and export",
            P::Runtime => "Runtime summary",
            P::Instances => "Instance connection metadata",
            P::Security => "Identity, transport and administrative safeguards",
            P::Access => "Actor roles and effective access",
            P::Broker => "Secret delivery metadata · values stay hidden",
            P::Mcp => "Model Context Protocol capabilities",
            P::Startup => "Automatic startup policy",
            P::Diagnostics => "Core service readiness and runtime observations",
            P::LiveLogs => "Bounded selected-service snapshot · Space pauses refresh",
            P::Events => "Runtime and service events",
            P::Operations => "Current lifecycle status · open a service to manage it",
            P::Inbox => "Notifications reported by Core",
            P::Queue => "Review suggested actions before execution",
            P::History => "Recent activity and operation history",
            P::Audit => "Operator decisions and receipts",
        }
    }
}
pub fn field<'a>(row: &'a Record, key: &str) -> Option<&'a str> {
    row.fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}
