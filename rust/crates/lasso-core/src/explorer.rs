//! Bounded, display-only operator projections. Only explicitly selected public
//! fields cross into the UI. No links or actions are inferred from row IDs.
use crate::{Client, Error, MAX_PAGES, wire};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Inbox,
    Queue,
    Audit,
    Catalog,
    Installed,
    Network,
    Routes,
    Telemetry,
    Security,
    Mcp,
    Broker,
    Instances,
}
use Collection::*;
#[derive(Clone, Debug)]
pub struct Record {
    pub id: String,
    pub service: Option<String>,
    pub name: String,
    pub state: String,
    pub summary: String,
    pub fields: Vec<(String, String)>,
}
impl Collection {
    fn route(self) -> &'static str {
        match self {
            Inbox => "/inbox",
            Queue => "/queue",
            Audit => "/audit",
            Catalog => "/catalog",
            Installed => "/installed",
            Network => "/network",
            Routes => "/routes",
            Telemetry => "/telemetry",
            Security => "/security",
            Mcp => "/mcp",
            Broker => "/secrets-broker",
            Instances => "/instances",
        }
    }
    fn project(self, v: Value) -> Result<Record, Error> {
        let bad = Error::InvalidResponse;
        let string = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .filter(|x| {
                    wire::text(
                        x,
                        if self == Broker && matches!(k, "rowId" | "ref" | "namespace") {
                            1024
                        } else {
                            512
                        },
                    )
                })
                .ok_or(bad)
        };
        let boolean = |k: &str| v.get(k).and_then(Value::as_bool).ok_or(bad);
        let id = string(if self == Instances { "id" } else { "rowId" })?;
        if !(if self == Broker {
            !id.is_empty() && wire::text(id, 1024)
        } else {
            wire::id(id)
        }) {
            return Err(bad);
        }
        if self == Catalog
            && (id != string("packageId")?
                || !crate::catalog::package(id)
                || !boolean("approved")?
                || boolean("installed")? != !v["serviceId"].is_null()
                || !boolean("installed")? && !v["installedVersion"].is_null())
        {
            return Err(bad);
        }
        if self == Instances
            && let Some(base) = v["baseUrl"].as_str()
        {
            let url = reqwest::Url::parse(base).map_err(|_| bad)?;
            let local = url.host_str().is_some_and(|h| {
                h == "localhost"
                    || h == "[::1]"
                    || h.parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            });
            if !local
                || !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
                || url.path() != "/"
            {
                return Err(bad);
            }
        }
        let mut service = None;
        if matches!(self, Inbox | Queue | Audit | Installed | Network | Routes)
            || self == Catalog && !v["serviceId"].is_null()
        {
            let sid = string("serviceId")?;
            if !wire::service_id(sid) {
                return Err(bad);
            }
            service = Some(sid.to_string());
        }
        let sid = service.as_deref().unwrap_or_default();
        let (name, state, summary, keys) = match self {
            Inbox | Queue | Audit => (
                format!(
                    "{} · {}",
                    sid,
                    string(if self == Audit { "action" } else { "kind" })?
                ),
                string("status")?,
                string("summary")?.into(),
                "createdAt time severity visibility integrity source actor",
            ),
            Catalog => (
                string("displayName")?.into(),
                if boolean("installed")? {
                    "installed"
                } else if boolean("approved")? {
                    "available"
                } else {
                    "unapproved"
                },
                string("category")?.into(),
                "packageId category approved installed installedVersion",
            ),
            Installed => (
                string("name")?.into(),
                if boolean("running")? {
                    "running"
                } else if boolean("installed")? {
                    "stopped"
                } else {
                    "absent"
                },
                string("role")?.into(),
                "role declaredVersion installedVersion installed configured running",
            ),
            Network | Routes => {
                let port = match &v["port"] {
                    Value::Null => "—".into(),
                    n => n
                        .as_u64()
                        .filter(|p| (1..=65535).contains(p))
                        .ok_or(bad)?
                        .to_string(),
                };
                let proto = if v["protocol"].is_null() {
                    string("kind")?
                } else {
                    string("protocol")?
                };
                (
                    format!("{sid} · {}", string("label")?),
                    if self == Routes {
                        string("state")?
                    } else if boolean("allocated")? {
                        "allocated"
                    } else {
                        "unallocated"
                    },
                    format!("{}  {}  ·  {}", proto, port, string("exposure")?),
                    "endpointId kind protocol port exposure source allocated provider configSource runtimeRunning intentOnly",
                )
            }
            Telemetry => (
                string("kind")?.into(),
                v["status"]
                    .as_str()
                    .or(v["bucket"].as_str())
                    .unwrap_or("summary"),
                string("scope")?.into(),
                "observedAt count totalObservedCount retainedCount droppedCount mutatingCount serviceCount signalCount exportMode continuousStatus inFlight lastStatus",
            ),
            Security => (
                v["label"].as_str().unwrap_or(id).into(),
                string("kind")?,
                "Access policy".into(),
                "actorKind groupId permissionId providerKind remoteAuthRequired trustProxyHeaders ssoEnabled localTokenConfigured localOperatorConfigured forceSso firstRunPending credentialsAcknowledged requiredForRecovery permissions markers",
            ),
            Broker => (
                string("ref")?.into(),
                string("status")?,
                "Secret reference metadata · values stay hidden".into(),
                "provider namespace ref serviceIds",
            ),
            Instances => (
                string("name")?.into(),
                string("status")?,
                "Local instance discovery".into(),
                "baseUrl lastSeen",
            ),
            Mcp => (
                v["name"].as_str().unwrap_or(id).into(),
                string("kind")?,
                "Model Context Protocol".into(),
                "mode enabled guardedToolsAvailable durableOperationsAvailable",
            ),
        };
        if !wire::text(&name, if self == Broker { 1024 } else { 700 }) || !wire::text(state, 128) {
            return Err(bad);
        }
        let mut fields = vec![];
        for key in keys.split_whitespace() {
            let value = match &v[key] {
                Value::Null => continue,
                Value::String(s)
                    if wire::text(
                        s,
                        if self == Broker && matches!(key, "ref" | "namespace") {
                            1024
                        } else {
                            512
                        },
                    ) =>
                {
                    s.clone()
                }
                Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
                Value::Number(n) if n.is_u64() => n.to_string(),
                Value::Array(a)
                    if matches!(key, "permissions" | "markers" | "serviceIds")
                        && a.len() <= 128 =>
                {
                    a.iter()
                        .map(|x| x.as_str().filter(|s| wire::id(s)).ok_or(bad))
                        .collect::<Result<Vec<_>, _>>()?
                        .join(" · ")
                }
                _ => return Err(bad),
            };
            fields.push((key.into(), value))
        }
        Ok(Record {
            id: id.into(),
            service,
            name,
            state: state.into(),
            summary,
            fields,
        })
    }
}
impl Client {
    pub fn records(&self, kind: Collection) -> Result<Vec<Record>, Error> {
        self.bounded(async {
            let mut result = vec![];
            let mut ids = HashSet::new();
            let mut cursors = HashSet::new();
            let mut cursor: Option<String> = None;
            let mut binding = None;
            for _ in 0..MAX_PAGES {
                let mut req = self.get(kind.route()).query(&[("limit", "25")]);
                if let Some(ref c) = cursor {
                    req = req.query(&[("cursor", c)])
                }
                let p = wire::page::<Value>(&self.fetch(req).await?)?;
                let key = (p.snapshot_id, p.source_revision, p.expires_at);
                if p.truncated
                    || p.rows.len() > 25
                    || binding.get_or_insert_with(|| key.clone()) != &key
                {
                    return Err(Error::Incomplete);
                }
                for v in p.rows {
                    let row = kind.project(v)?;
                    if !ids.insert(row.id.clone()) {
                        return Err(Error::Incomplete);
                    }
                    result.push(row)
                }
                let Some(c) = p.next_cursor else {
                    return Ok(result);
                };
                if !cursors.insert(c.clone()) {
                    return Err(Error::Incomplete);
                }
                cursor = Some(c)
            }
            Err(Error::Incomplete)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn broker_and_instances_are_closed_metadata_projections() {
        let broker = Broker.project(serde_json::json!({"rowId":"services/api/session", "ref":"services/api/session", "status":"present", "provider":"vault", "namespace":"services/api", "serviceIds":["api"], "value":"PRIVATE", "token":"PRIVATE"})).unwrap();
        assert!(
            broker
                .fields
                .iter()
                .any(|(k, v)| k == "serviceIds" && v == "api")
        );
        assert!(!format!("{broker:?}").contains("PRIVATE"));
        let long_ref = format!("services/api/{}", "a".repeat(900));
        assert!(Broker.project(serde_json::json!({"rowId":long_ref,"ref":long_ref,"namespace":"services/api","status":"present","provider":"vault","serviceIds":[]})).is_ok());
        let instance = |base: &str| serde_json::json!({"id":"sl_0123456789abcdef", "name":"Local", "status":"active", "baseUrl":base,"lastSeen":"2026-12-25T00:00:00Z", "token":"PRIVATE"});
        assert!(
            !format!(
                "{:?}",
                Instances
                    .project(instance("http://127.0.0.1:5050"))
                    .unwrap()
            )
            .contains("PRIVATE")
        );
        for base in [
            "http://example.com",
            "http://user:secret@127.0.0.1",
            "http://127.0.0.1/?token=PRIVATE",
        ] {
            assert!(Instances.project(instance(base)).is_err());
        }
    }
    #[test]
    fn catalog_card_identity_must_be_approved_and_match_its_package() {
        let row = serde_json::json!({"rowId":"pkg","packageId":"pkg","displayName":"Package","category":"apps","approved":true,"installed":false,"serviceId":null,"installedVersion":null});
        assert!(Catalog.project(row.clone()).is_ok());
        for field in ["rowId", "approved", "serviceId"] {
            let mut bad = row.clone();
            bad[field] = match field {
                "rowId" => serde_json::json!("other"),
                "approved" => serde_json::json!(false),
                _ => serde_json::json!("app"),
            };
            assert!(Catalog.project(bad).is_err());
        }
    }
    #[test]
    fn only_declared_public_fields_reach_records() {
        let mut v = serde_json::json!({"rowId":"one","serviceId":"api","label":"Web","kind":"network","port":443,"protocol":"https","allocated":true,"exposure":"local","token":"PRIVATE"});
        let r = Network.project(v.clone()).unwrap();
        assert!(r.summary.contains("443"));
        assert!(!format!("{r:?}").contains("PRIVATE"));
        v["port"] = 0.into();
        assert!(Network.project(v.clone()).is_err());
        v["port"] = 80.into();
        v["serviceId"] = "../unsafe".into();
        assert!(Network.project(v).is_err());
    }
}
