//! Local Linux host counters. These are never attributed to a Core service.
use lasso_ui::visual::{Reading, Resources};
use std::time::Instant;
#[derive(Default)]
pub(super) struct Counters {
    cpu: Option<(u64, u64)>,
    net: Option<Interfaces>,
    disks: Interfaces,
    requests: Option<u64>,
    at: Option<Instant>,
}
fn cpu(s: &str) -> Option<(u64, u64)> {
    let mut fields = s.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let v = fields
        .take(8)
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let total = v.iter().try_fold(0u64, |x, y| x.checked_add(*y))?;
    Some((
        total,
        total.checked_sub(v.get(3)?.checked_add(*v.get(4)?)?)?,
    ))
}
type Interfaces = std::collections::BTreeMap<String, (u64, u64)>;
fn network(s: &str) -> Option<Interfaces> {
    let mut devices = Interfaces::new();
    for line in s.lines().skip(2) {
        let (dev, row) = line.split_once(':')?;
        if dev.trim() == "lo" {
            continue;
        }
        let mut v = row.split_whitespace();
        let rx = v.next()?.parse::<u64>().ok()?;
        let tx = v.nth(7)?.parse::<u64>().ok()?;
        if devices.insert(dev.trim().to_owned(), (rx, tx)).is_some() {
            return None;
        }
    }
    (!devices.is_empty()).then_some(devices)
}
fn bytes(new: &Interfaces, old: &Interfaces) -> Option<u64> {
    if new.len() != old.len() {
        return None;
    }
    new.iter().try_fold(0u64, |sum, (name, (rx, tx))| {
        let (a, b) = old.get(name)?;
        sum.checked_add(rx.checked_sub(*a)?)?
            .checked_add(tx.checked_sub(*b)?)
    })
}
// Linux diskstats reports sectors in units of 512 bytes, including NVMe.
fn disks(s: &str) -> Interfaces {
    s.lines()
        .filter_map(|row| {
            let mut fields = row.split_whitespace();
            let name = fields.nth(2)?;
            if name.starts_with("loop") || name.starts_with("ram") {
                return None;
            }
            Some((
                name.to_owned(),
                (fields.nth(2)?.parse().ok()?, fields.nth(3)?.parse().ok()?),
            ))
        })
        .take(128)
        .collect()
}
fn memory(s: &str) -> Option<(f64, f64)> {
    let read = |key: &str| {
        s.lines()
            .find_map(|l| l.strip_prefix(key))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
    };
    let total = read("MemTotal:")?;
    let used = total.checked_sub(read("MemAvailable:")?)?;
    (total > 0).then_some((total as f64 / 1048576., used as f64 / 1048576.))
}
impl Counters {
    pub(super) fn sample(&mut self, requests: Option<u64>) -> Resources {
        let read = |path: &str| {
            if cfg!(target_os = "linux") {
                std::fs::read_to_string(path).unwrap_or_default()
            } else {
                String::new()
            }
        };
        let mem = memory(&read("/proc/meminfo"));
        let current = Self {
            cpu: cpu(&read("/proc/stat")),
            net: network(&read("/proc/net/dev")),
            disks: disks(&read("/proc/diskstats")),
            requests,
            at: Some(Instant::now()),
        };
        let at = current.at.unwrap();
        let elapsed = self
            .at
            .map(|old| at.duration_since(old).as_secs_f64())
            .filter(|s| (0.1..=15.).contains(s));
        let rate =
            |new: Option<u64>, old: Option<u64>| Some(new?.checked_sub(old?)? as f64 / elapsed?);
        let usage = current.cpu.zip(self.cpu).and_then(|((t, b), (t0, b0))| {
            elapsed?;
            let dt = t.checked_sub(t0)?;
            let busy = b.checked_sub(b0)?;
            if dt > 0 && busy <= dt {
                Some(100. * busy as f64 / dt as f64)
            } else {
                None
            }
        });
        let values = [
            usage,
            mem.map(|m| m.1),
            current
                .net
                .as_ref()
                .zip(self.net.as_ref())
                .and_then(|(new, old)| Some(bytes(new, old)? as f64 / elapsed? / 1e6)),
            rate(requests, self.requests),
        ];
        let disks = current
            .disks
            .iter()
            .map(|(name, (r, w))| {
                let rates = self.disks.get(name).and_then(|(a, b)| {
                    Some((
                        rate(Some(*r), Some(*a))? / 2048.,
                        rate(Some(*w), Some(*b))? / 2048.,
                    ))
                });
                (name.clone(), rates)
            })
            .collect();
        *self = current;
        Resources {
            history: vec![Reading { at, values }],
            disks,
            capacity: mem.map(|m| m.0),
            ..Default::default()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_device_sector_pairs_are_retained() {
        let rows =
            disks("7 1 loop0 2 1 39 0 0 0 22 5\n8 0 sda 7 10 2048 12 98 12 4096 1\n8 3 bad 2");
        assert_eq!(rows, Interfaces::from([("sda".to_owned(), (2048, 4096))]));
    }
    #[test]
    fn interface_changes_and_independent_resets_break_the_trace() {
        let original = Interfaces::from([("eth0".into(), (30, 100))]);
        for new in [
            Interfaces::from([("eth1".into(), (60, 200))]),
            Interfaces::from([("eth0".into(), (3, 500))]),
            Interfaces::from([("eth0".into(), (500, 1))]),
            Interfaces::from([("eth0".into(), (31, 110)), ("tun0".into(), (100, 200))]),
        ] {
            assert_eq!(bytes(&new, &original), None);
        }
        assert_eq!(
            bytes(&Interfaces::from([("eth0".into(), (40, 120))]), &original),
            Some(30)
        );
    }
    #[test]
    fn parses_host_without_guests_or_loopback() {
        assert_eq!(cpu("cpu  5 2 3 10 1 0 0 1 500 300"), Some((22, 11)));
        assert_eq!(
            network("h\nh\nlo: 98\n eth0: 7 0 0 0 0 0 0 0 9").unwrap(),
            Interfaces::from([("eth0".to_owned(), (7, 9))])
        );
        assert_eq!(
            memory("MemTotal: 8388608 kB\nMemAvailable: 3145728 kB"),
            Some((8., 5.))
        );
        assert_eq!(cpu("cpu 1"), None);
        assert_eq!(memory("MemTotal: 1\nMemAvailable: 2"), None);
        let mut c = Counters::default();
        assert_eq!(c.sample(Some(5)).history[0].values[3], None);
        c.at = Some(Instant::now() - std::time::Duration::from_secs(2));
        assert_eq!(c.sample(Some(1)).history[0].values[3], None);
    }
}
