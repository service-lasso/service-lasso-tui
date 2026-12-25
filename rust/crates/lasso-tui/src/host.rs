//! All rates come from matching snapshots on the Core host, never the terminal.
use lasso_core::{Client, Device, Error, ResourceFrame};
use lasso_ui::visual::{Consumer, Reading, Resources};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Counters {
    previous: Option<ResourceFrame>,
    requests: Option<(Instant, u64)>,
}
fn elapsed(now: u64, then: u64) -> Option<f64> {
    let ms = now.checked_sub(then)?;
    (100..=15_000).contains(&ms).then_some(ms as f64 / 1000.)
}
fn bytes(new: &[Device], old: &[Device]) -> Option<u64> {
    if new.len() != old.len() {
        return None;
    }
    new.iter().try_fold(0u64, |sum, n| {
        let o = old.iter().find(|o| o.name == n.name)?;
        sum.checked_add(n.read.checked_sub(o.read)?)?
            .checked_add(n.write.checked_sub(o.write)?)
    })
}
impl Counters {
    pub(super) fn read(
        &mut self,
        client: &Client,
        ids: &[String],
        requests: Option<u64>,
    ) -> Result<Resources, Error> {
        let mut snapshot: Option<ResourceFrame> = None;
        let start = Instant::now();
        for offset in (0..ids.len().max(1)).step_by(25) {
            if start.elapsed() > Duration::from_secs(4) {
                break;
            }
            match client.resource_samples(&ids[offset..(offset + 25).min(ids.len())]) {
                Ok(next) => {
                    if let Some(s) = snapshot.as_mut() {
                        if s.epoch != next.epoch {
                            *self = Self::default();
                            return Err(Error::Incomplete);
                        }
                        s.rows.extend(next.rows);
                    } else {
                        snapshot = Some(next)
                    }
                }
                Err(
                    e @ (Error::Authentication | Error::PermissionDenied | Error::InvalidResponse),
                ) => {
                    *self = Self::default();
                    return Err(e);
                }
                Err(_) => break,
            }
        }
        Ok(self.sample(snapshot, requests))
    }
    fn sample(&mut self, frame: Option<ResourceFrame>, requests: Option<u64>) -> Resources {
        let at = Instant::now();
        let mut out = Resources::default();
        let mut values = [None; 4];
        if let Some(n) = frame.as_ref() {
            let old = self.previous.as_ref().filter(|o| o.epoch == n.epoch);
            if old.is_none() {
                self.requests = None
            }
            let dt = old.and_then(|o| elapsed(n.monotonic_ms, o.monotonic_ms));
            out.capacity = Some(n.total_bytes as f64 / 1073741824.);
            values[1] = Some((n.total_bytes - n.free_bytes) as f64 / 1073741824.);
            values[0] = n
                .cpu
                .as_ref()
                .zip(old.and_then(|o| o.cpu.as_ref()))
                .and_then(|(a, b)| {
                    dt?;
                    let total = a.total_ms.checked_sub(b.total_ms)?;
                    let busy = a.busy_ms.checked_sub(b.busy_ms)?;
                    if a.cores == b.cores && total > 0 && busy <= total {
                        Some(100. * busy as f64 / total as f64)
                    } else {
                        None
                    }
                });
            values[2] = n
                .network
                .as_ref()
                .zip(old.and_then(|o| o.network.as_ref()))
                .and_then(|(a, b)| Some(bytes(a, b)? as f64 / dt? / 1e6));
            for disk in n.disks.iter().flatten() {
                let rates = old
                    .and_then(|o| o.disks.as_ref())
                    .and_then(|ds| ds.iter().find(|d| d.name == disk.name))
                    .and_then(|prev| {
                        Some((
                            disk.read.checked_sub(prev.read)? as f64 / dt? / 1048576.,
                            disk.write.checked_sub(prev.write)? as f64 / dt? / 1048576.,
                        ))
                    });
                out.disks.push((disk.name.clone(), rates));
            }
            let before: HashMap<_, _> = old
                .into_iter()
                .flat_map(|s| &s.rows)
                .filter_map(|r| Some((&r.service_id, (r.sampled_ms, r.root.as_ref()?))))
                .collect();
            for row in &n.rows {
                if let Some(root) = &row.root {
                    let cpu = before
                        .get(&row.service_id)
                        .filter(|(_, last)| last.epoch == root.epoch)
                        .and_then(|(then, prev)| {
                            let seconds = elapsed(row.sampled_ms, *then)?;
                            Some(root.cpu_ms.checked_sub(prev.cpu_ms)? as f64 / (10. * seconds))
                        });
                    out.rows.insert(
                        row.service_id.clone(),
                        Consumer {
                            cpu,
                            mib: Some(root.rss_kib / 1024),
                            port: None,
                        },
                    );
                }
            }
        }
        values[3] = self.requests.and_then(|(t, count)| {
            let seconds = at.duration_since(t).as_secs_f64();
            let delta = requests?.checked_sub(count)?;
            (0.1..=15.)
                .contains(&seconds)
                .then_some(delta as f64 / seconds)
        });
        self.requests = requests.map(|v| (at, v));
        self.previous = frame;
        out.history.push(Reading { at, values });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lasso_core::{CpuTimes, RootCounters, RootRow};
    fn frame(t: u64, root: &str) -> ResourceFrame {
        ResourceFrame {
            epoch: "core".into(),
            observed_at: String::new(),
            monotonic_ms: t,
            cpu: Some(CpuTimes {
                busy_ms: t,
                total_ms: 4 * t,
                cores: 4,
            }),
            total_bytes: 1 << 30,
            free_bytes: 1 << 29,
            network: Some(vec![Device {
                name: "eth".into(),
                read: t * 1000,
                write: 0,
            }]),
            disks: None,
            rows: vec![RootRow {
                sampled_ms: t,
                service_id: "api".into(),
                root: Some(RootCounters {
                    epoch: root.into(),
                    cpu_ms: t / 2,
                    rss_kib: 4096,
                }),
            }],
        }
    }
    #[test]
    fn joined_pages_retain_independent_service_sample_times() {
        let mut c = Counters::default();
        for (first, later, expected) in [
            (1000, 2000, None),
            (3000, 6000, Some(50.)),
            (5000, 6000, None),
        ] {
            let mut f = frame(first, "a");
            let mut row = frame(later, "b").rows.pop().unwrap();
            row.service_id = "late".into();
            f.rows.push(row);
            let out = c.sample(Some(f), None);
            assert_eq!(out.rows["late"].cpu, expected);
            if first > 1000 {
                assert_eq!(out.rows["api"].cpu, Some(50.));
            }
        }
    }
    #[test]
    fn rates_require_matching_core_and_root_epochs() {
        let mut c = Counters::default();
        let first = c.sample(Some(frame(1000, "a")), None);
        assert_eq!(first.rows["api"].cpu, None);
        assert_eq!(first.rows["api"].mib, Some(4));
        let second = c.sample(Some(frame(3000, "a")), None);
        assert_eq!(
            second.history[0].values,
            [Some(25.), Some(0.5), Some(1.), None]
        );
        assert_eq!(second.rows["api"].cpu, Some(50.));
        assert_eq!(c.sample(Some(frame(5000, "b")), None).rows["api"].cpu, None);
        let mut replaced = frame(7000, "b");
        replaced.epoch = "other".into();
        let reset = c.sample(Some(replaced), None);
        assert_eq!(reset.history[0].values[0], None);
        assert_eq!(reset.rows["api"].cpu, None);
        assert_eq!(c.sample(None, None).history[0].values, [None; 4]);
    }
    #[test]
    fn resets_and_device_changes_break_the_rate() {
        let dev = |s: &str, n| Device {
            name: s.into(),
            read: n,
            write: 0,
        };
        assert_eq!(bytes(&[dev("a", 3)], &[dev("a", 4)]), None);
        assert_eq!(bytes(&[dev("b", 4)], &[dev("a", 3)]), None);
        assert_eq!(elapsed(20000, 10), None);
    }
}
