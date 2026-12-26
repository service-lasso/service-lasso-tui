//! Source-bound metadata CAS. Session pins are not Core preferences.
use crate::{
    Availability, Client, Connection, Error, LifecycleError,
    wire::{self, object},
};
use serde::{Deserialize, Deserializer};
use serde_json::json;
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    #[serde(deserialize_with = "coordinate")]
    x: i32,
    #[serde(deserialize_with = "coordinate")]
    y: i32,
}
fn coordinate<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<i32, D::Error> {
    let n = serde_json::Number::deserialize(d)?
        .as_f64()
        .ok_or_else(|| serde::de::Error::custom("coordinate"))?;
    if n.fract() != 0.0 || !(-100000.0..=100000.0).contains(&n) {
        return Err(serde::de::Error::custom("coordinate"));
    }
    Ok(n as i32)
}
impl Position {
    pub fn new(x: i32, y: i32) -> Result<Self> {
        if (-100000..=100000).contains(&x) && (-100000..=100000).contains(&y) {
            Ok(Self { x, y })
        } else {
            Err(Error::Configuration)
        }
    }
    pub fn coordinates(self) -> (i32, i32) {
        (self.x, self.y)
    }
}
fn position<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<Position>, D::Error> {
    Ok(Option::<wire::Object<Position>>::deserialize(d)?.map(|v| v.0))
}
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceMeta {
    #[serde(skip)]
    identity: Option<(String, String, String)>,
    service_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    source_revision: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    favorite: Option<bool>,
    #[serde(deserialize_with = "position")]
    position: Option<Position>,
    #[serde(deserialize_with = "object")]
    availability: Availability,
}
impl ServiceMeta {
    pub fn decode(bytes: &[u8], service: &str) -> Result<Self> {
        if bytes.len() > 262144 {
            return Err(Error::InvalidResponse);
        }
        let v = wire::envelope::<Self>(bytes)?.0;
        let valid = if v.availability.available {
            v.source_revision.as_deref().is_some_and(wire::id)
                && v.favorite.is_some()
                && v.position.is_none_or(|p| Position::new(p.x, p.y).is_ok())
        } else {
            v.availability.supported
                && matches!(
                    v.availability.reason_code.as_deref(),
                    Some("source_unavailable" | "source_corrupt")
                )
                && v.source_revision.is_none()
                && v.favorite.is_none()
                && v.position.is_none()
        };
        if !wire::service_id(service) || v.service_id != service || !valid {
            return Err(Error::InvalidResponse);
        }
        Ok(v)
    }
    fn same_projection(&self, other: &Self) -> bool {
        self.service_id == other.service_id
            && self.source_revision == other.source_revision
            && self.favorite == other.favorite
            && self.position == other.position
            && self.availability == other.availability
    }
    pub fn service_id(&self) -> &str {
        &self.service_id
    }
    pub fn favorite(&self) -> Option<bool> {
        self.favorite
    }
    pub fn position(&self) -> Option<Position> {
        self.position
    }
    pub fn availability(&self) -> &Availability {
        &self.availability
    }
    pub fn edit(
        &self,
        favorite: Option<bool>,
        position: Option<Option<Position>>,
    ) -> Result<MetaEdit> {
        if self.identity.is_none()
            || !self.availability.available
            || favorite.is_none() && position.is_none()
            || position
                .flatten()
                .is_some_and(|p| Position::new(p.x, p.y).is_err())
        {
            return Err(Error::Configuration);
        }
        Ok(MetaEdit {
            source: self.clone(),
            favorite,
            position,
        })
    }
}
pub struct MetaEdit {
    source: ServiceMeta,
    favorite: Option<bool>,
    position: Option<Option<Position>>,
}
pub struct MetaPlan {
    endpoint: String,
    context: Connection,
    edit: MetaEdit,
}
impl MetaPlan {
    pub fn service_id(&self) -> &str {
        self.edit.source.service_id()
    }
    pub fn targets(&self) -> &[String] {
        std::slice::from_ref(&self.edit.source.service_id)
    }
    pub fn review_lines(&self) -> Vec<String> {
        let mut lines = vec![];
        if let Some(v) = self.edit.favorite {
            lines.push(format!("Core favorite {v}"))
        }
        if let Some(v) = self.edit.position {
            lines.push(match v {
                Some(p) => format!("Core layout {},{}", p.x, p.y),
                None => "Clear Core layout preference".into(),
            })
        }
        lines.push("Session pins stay independent".into());
        lines
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetaReadback {
    Verified,
    Changed,
    Unavailable,
}
#[derive(Clone)]
pub struct MetaReceipt {
    source: ServiceMeta,
    readback: MetaReadback,
}
impl MetaReceipt {
    pub fn service_id(&self) -> &str {
        self.source.service_id()
    }
    pub fn targets(&self) -> &[String] {
        std::slice::from_ref(&self.source.service_id)
    }
    pub fn readback(&self) -> MetaReadback {
        self.readback
    }
    pub fn metadata(&self) -> &ServiceMeta {
        &self.source
    }
}
impl Client {
    pub fn service_meta(&self, service: &str) -> Result<ServiceMeta> {
        self.bounded(async {
            let before = self.reconciliation_context().await?;
            let detail = self.service_detail(service).await?;
            let mut value = self
                .mutation_form(service, "meta", ServiceMeta::decode)
                .await?;
            if self.reconciliation_context().await? != before {
                return Err(Error::Incomplete);
            }
            value.identity = Some((
                detail.summary.definition_revision,
                detail.summary.generation,
                detail.summary.model_epoch,
            ));
            Ok(value)
        })
    }
    pub fn meta_preview(&self, edit: MetaEdit) -> std::result::Result<MetaPlan, LifecycleError> {
        let before = self.connect()?;
        if !before.allows("service_meta_patch") {
            return Err(LifecycleError::Denied("Core metadata write not advertised"));
        }
        let fresh = self.service_meta(edit.source.service_id())?;
        let after = self.connect()?;
        if fresh != edit.source
            || !before.same_context(&after)
            || !after.allows("service_meta_patch")
        {
            return Err(LifecycleError::Stale);
        }
        Ok(MetaPlan {
            endpoint: self.endpoint.clone(),
            context: after,
            edit,
        })
    }
    pub fn meta_execute(&self, plan: MetaPlan) -> std::result::Result<MetaReceipt, LifecycleError> {
        if plan.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        let before = self.connect()?;
        if !before.same_context(&plan.context) || !before.allows("service_meta_patch") {
            return Err(LifecycleError::Stale);
        }
        let fresh = self.service_meta(plan.service_id())?;
        if fresh != plan.edit.source {
            return Err(LifecycleError::Stale);
        }
        let after = self.connect()?;
        if !after.same_context(&plan.context) || !after.allows("service_meta_patch") {
            return Err(LifecycleError::Stale);
        }
        let mut body = json!({"expectedRevision":plan.edit.source.source_revision});
        if let Some(v) = plan.edit.favorite {
            body["favorite"] = json!(v)
        }
        if let Some(v) = plan.edit.position {
            body["position"] = v
                .map(|p| json!({"x":p.x,"y":p.y}))
                .unwrap_or(serde_json::Value::Null)
        }
        let request = self.authorize(
            self.http
                .patch(format!(
                    "{}/services/{}/meta",
                    self.endpoint,
                    plan.service_id()
                ))
                .header("content-type", "application/json")
                .body(body.to_string()),
        );
        let mut observed = self
            .bounded(async { ServiceMeta::decode(&self.fetch(request).await?, plan.service_id()) })
            .map_err(|_| LifecycleError::Uncertain)?;
        let favorite = plan.edit.favorite.or(plan.edit.source.favorite);
        let position = plan.edit.position.unwrap_or(plan.edit.source.position);
        if !observed.availability.available
            || observed.favorite != favorite
            || observed.position != position
            || ((favorite != plan.edit.source.favorite || position != plan.edit.source.position)
                && observed.source_revision == plan.edit.source.source_revision)
        {
            return Err(LifecycleError::Uncertain);
        }
        observed.identity = plan.edit.source.identity.clone();
        let current = self.service_meta(plan.service_id()).ok();
        let context = self.connect().ok();
        let readback = if context.is_none_or(|c| !c.same_context(&plan.context)) {
            MetaReadback::Unavailable
        } else {
            match current {
                Some(v) if v.same_projection(&observed) => MetaReadback::Verified,
                Some(_) => MetaReadback::Changed,
                None => MetaReadback::Unavailable,
            }
        };
        Ok(MetaReceipt {
            source: observed,
            readback,
        })
    }
}
