//! Local Linux host counters. These are never attributed to a Core service.
use lasso_ui::visual::{Reading, Resources};
use std::time::Instant;
#[derive(Default)]
pub(super) struct Counters {
    cpu: Option<(u64, u64)>,
    net: Option<u64>,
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
fn network(s: &str) -> Option<u64> {
    let mut total = None;
    for line in s.lines().skip(2) {
        let (dev, row) = line.split_once(':')?;
        if dev.trim() == "lo" {
            continue;
        }
        let mut v = row.split_whitespace();
        let rx = v.next()?.parse::<u64>().ok()?;
        let tx = v.nth(7)?.parse::<u64>().ok()?;
        total = Some(total.unwrap_or(0u64).checked_add(rx)?.checked_add(tx)?);
    }
    total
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
            (dt > 0 && busy <= dt).then(|| 100. * busy as f64 / dt as f64)
        });
        let values = [
            usage,
            mem.map(|m| m.1),
            rate(current.net, self.net).map(|x| x / 1e6),
            rate(requests, self.requests),
        ];
        *self = current;
        Resources {
            history: vec![Reading { at, values }],
            capacity: mem.map(|m| m.0),
            ..Default::default()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_host_without_guests_or_loopback() {
        assert_eq!(cpu("cpu  5 2 3 10 1 0 0 1 500 300"), Some((22, 11)));
        assert_eq!(network("h\nh\nlo: 98\n eth0: 7 0 0 0 0 0 0 0 9"), Some(16));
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
