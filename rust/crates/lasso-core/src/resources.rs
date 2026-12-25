//! Optional operator/v2 resource counters. Only Core may attribute a process to a service.
use super::{
    Client, Error,
    wire::{self, Object, rows, service_id, timestamp},
};
use serde::{Deserialize, Deserializer};
use std::collections::HashSet;
fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Ok(Option::<Object<T>>::deserialize(d)?.map(|o| o.0))
}
fn devices<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Device>>, D::Error> {
    Ok(Option::<Vec<Object<Device>>>::deserialize(d)?
        .map(|ds| ds.into_iter().map(|o| o.0).collect()))
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ResourceFrame {
    pub epoch: String,
    pub observed_at: String,
    pub monotonic_ms: u64,
    #[serde(deserialize_with = "object")]
    pub cpu: Option<CpuTimes>,
    pub total_bytes: u64,
    pub free_bytes: u64,
    #[serde(deserialize_with = "devices")]
    pub network: Option<Vec<Device>>,
    #[serde(deserialize_with = "devices")]
    pub disks: Option<Vec<Device>>,
    #[serde(deserialize_with = "rows")]
    pub rows: Vec<RootRow>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CpuTimes {
    pub cores: u32,
    pub busy_ms: u64,
    pub total_ms: u64,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub name: String,
    pub read: u64,
    pub write: u64,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RootRow {
    /// Monotonic clock of this row's own response, retained when joining pages.
    #[serde(skip)]
    pub sampled_ms: u64,
    pub service_id: String,
    #[serde(deserialize_with = "object")]
    pub root: Option<RootCounters>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RootCounters {
    pub epoch: String,
    pub cpu_ms: u64,
    #[serde(rename = "rssKiB")]
    pub rss_kib: u64,
}

impl ResourceFrame {
    fn validate(&self, ids: &[String]) -> Result<(), Error> {
        timestamp(&self.observed_at)?;
        let epoch = |s: &str| {
            matches!(s.len(), 32 | 36) && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
        };
        if !epoch(&self.epoch)
            || self.total_bytes == 0
            || self.free_bytes > self.total_bytes
            || self
                .cpu
                .as_ref()
                .is_some_and(|c| c.cores == 0 || c.busy_ms > c.total_ms)
            || self.rows.len() != ids.len()
            || self.rows.iter().zip(ids).any(|(row, id)| {
                row.service_id != *id || row.root.as_ref().is_some_and(|r| !epoch(&r.epoch))
            })
        {
            return Err(Error::InvalidResponse);
        }
        for ds in [&self.network, &self.disks].into_iter().flatten() {
            let mut names = HashSet::new();
            if ds.is_empty()
                || ds.len() > 128
                || ds.iter().any(|d| {
                    d.name.is_empty()
                        || d.name.len() > 64
                        || !d
                            .name
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
                        || !names.insert(&d.name)
                })
            {
                return Err(Error::InvalidResponse);
            }
        }
        Ok(())
    }
}
impl Client {
    pub fn resource_samples(&self, ids: &[String]) -> Result<ResourceFrame, Error> {
        let mut seen = HashSet::new();
        if ids.len() > 25 || ids.iter().any(|id| !service_id(id) || !seen.insert(id)) {
            return Err(Error::InvalidResponse);
        }
        let mut req = self.get("/resource-samples");
        for id in ids {
            req = req.query(&[("serviceId", id)]);
        }
        self.bounded(async {
            let (mut frame, _) = wire::envelope::<ResourceFrame>(&self.fetch(req).await?)?;
            frame.validate(ids)?;
            for row in &mut frame.rows {
                row.sampled_ms = frame.monotonic_ms;
            }
            Ok(frame)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    fn frame() -> Value {
        json!({"epoch":"a123456789abcdef0123456789abcdef","observedAt":"2026-12-25T00:00:00.000Z","monotonicMs":1000,
    "cpu":{"busyMs":10,"totalMs":20,"cores":1},"totalBytes":1024,"freeBytes":23,"network":null,"disks":null,
    "rows":[{"serviceId":"api","root":{"epoch":"0123456789abcdef0123456789abcdef","cpuMs":24,"rssKiB":542}}]})
    }
    fn valid(v: Value) -> bool {
        serde_json::from_value::<ResourceFrame>(v)
            .is_ok_and(|f| f.validate(&["api".into()]).is_ok())
    }
    #[test]
    fn rejects_cross_service_invalid_and_private_samples() {
        assert!(valid(frame()));
        let mut v = frame();
        v["rows"][0]["serviceId"] = json!("wrong");
        assert!(!valid(v));
        let mut v = frame();
        v["rows"][0]["sampledMs"] = json!(17);
        assert!(!valid(v));
        let mut v = frame();
        v["rows"][0]["root"]["pid"] = json!(42);
        assert!(!valid(v));
        let mut v = frame();
        v["freeBytes"] = json!(2048);
        assert!(!valid(v));
        let mut v = frame();
        v["cpu"] = json!([1, 0, 10]);
        assert!(!valid(v));
        let mut v = frame();
        v["network"] = json!([{"name":"x\n","read":0,"write":0}]);
        assert!(!valid(v));
    }
}
