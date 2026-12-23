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
    pub fn cards(self) -> bool {
        matches!(self, P::Catalog | P::Installed | P::Updates | P::Register)
    }
    pub fn unavailable(self) -> &'static str {
        match self {
            P::Storage => {
                "Core's admitted projection does not report storage capacity or snapshots."
            }
            P::Certificates => {
                "Core's admitted projection does not report certificate inventory or expiry."
            }
            P::Updates => "The admitted installed projection does not report update availability.",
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
            P::Diagnostics => "A diagnostic inventory is not admitted by this client.",
            P::Operations => {
                "F3 opens existing durable operations. This activity feed is not reported by Core."
            }
            P::LiveLogs | P::Events | P::History => {
                "This aggregate activity source is not reported by the admitted Core projection."
            }
            _ => "Core has not supplied an admitted snapshot for this view.",
        }
    }
    pub fn columns(self) -> (&'static str, &'static str, &'static str) {
        match self {
            P::Runtime => ("Component", "Context", "Runtime state"),
            P::Instances => ("Instance", "Address", "Connection"),
            P::Security => ("Control", "Scope", "Protection"),
            P::Access => ("Principal", "Role", "Access"),
            P::Broker => ("Binding", "Lease", "Delivery"),
            P::Mcp => ("Capability", "Tool", "Policy"),
            P::Startup => ("Setting", "Scope", "Policy"),
            _ => ("Service", "Context", "Status"),
        }
    }
}
pub fn field<'a>(row: &'a Record, key: &str) -> Option<&'a str> {
    row.fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}
