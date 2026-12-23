use super::*;
use std::time::Instant;

#[derive(Default, Clone, Debug)]
pub struct Resources {
    pub disks: Vec<(String, Option<(f64, f64)>)>,
    pub history: Vec<Reading>,
    pub rows: HashMap<String, Consumer>,
    pub capacity: Option<f64>,
    pub demo: bool,
}
#[derive(Clone, Debug)]
pub struct Reading {
    pub at: Instant,
    pub values: [Option<f64>; 4],
}
#[derive(Clone, Default, Debug)]
pub struct Consumer {
    pub cpu: Option<f64>,
    pub mib: Option<u64>,
    pub port: Option<u16>,
}
#[derive(Default)]
pub(super) struct Overview {
    pub(super) section: usize,
    range: usize,
    device: usize,
    memory: bool,
    samples: VecDeque<Reading>,
    inspect: Option<u64>,
    pub(super) plots: Vec<Rect>,
}
const RANGES: [u64; 3] = [300, 900, 60];
const TITLES: [&str; 4] = ["CPU", "Memory", "Network", "Requests"];
const COLORS: [Color; 4] = [CYAN, LAV, GREEN, AMBER];
const TABS: [&str; 8] = [
    "Overview",
    "CPU",
    "Memory",
    "Disk",
    "Network",
    "Service health",
    "Resource consumers",
    "Alerts",
];
impl Overview {
    pub(super) fn append(&mut self, resources: &mut Resources) {
        self.plots.clear();
        if resources.demo {
            self.samples.clear()
        }
        for point in resources.history.drain(..) {
            if self.samples.back().is_some_and(|p| p.at >= point.at) {
                continue;
            }
            while self.samples.len() >= 901
                || self
                    .samples
                    .front()
                    .is_some_and(|p| point.at.duration_since(p.at).as_secs() > 900)
            {
                self.samples.pop_front();
            }
            self.samples.push_back(point);
        }
    }
}
impl Dashboard {
    fn change_page(&mut self, n: usize) {
        self.overview.section = n;
        self.overview.plots.clear();
        self.incidents = n == 7 && !self.events().is_empty();
        self.hits.clear();
        self.list = Rect::default();
        self.feed = Rect::default();
    }
    fn ranked(&self) -> Vec<usize> {
        let resources = self.data.resources.as_ref().unwrap();
        let mut ids: Vec<_> = (0..self.data.rows.len()).collect();
        let score = |i: usize| {
            let row = &self.data.rows[i];
            let usage = resources.rows.get(&row.service_id);
            let value = if self.overview.memory {
                usage.and_then(|u| u.mib)
            } else {
                usage.and_then(|u| u.cpu).map(|x| (x * 1000.) as u64)
            };
            std::cmp::Reverse((value, row.running == "yes"))
        };
        ids.sort_by_key(|i| score(*i));
        ids
    }
    pub(super) fn overview_input(&mut self, event: &Event) -> bool {
        use KeyCode::*;
        let page = self.overview.section;
        let duration = RANGES[self.overview.range];
        let mut k = key(event);
        if let Event::Mouse(m) = event {
            if m.kind == MouseEventKind::Moved {
                self.overview.inspect = self
                    .overview
                    .plots
                    .iter()
                    .find(|r| r.contains((m.column, m.row).into()))
                    .map(|r| {
                        u64::from(r.right() - 1 - m.column) * duration / u64::from(r.width - 1)
                    });
                return true;
            }
            match pointer(event, &self.hits) {
                Some(Hit::Device(n)) => {
                    self.overview.device = n;
                    self.hits.clear();
                    return true;
                }
                Some(Hit::Section(n)) => {
                    self.change_page(n);
                    return true;
                }
                Some(Hit::Chart(i)) => {
                    self.change_page(if page == 0 { [1, 2, 4, 4][i] } else { 0 });
                    return true;
                }
                Some(Hit::Range(i)) => {
                    self.overview.range = i;
                    self.overview.inspect = None;
                    return true;
                }
                Some(Hit::Sort(memory)) => {
                    self.overview.memory = memory;
                    self.hits.clear();
                    return true;
                }
                _ => {}
            }
            if self.list.contains((m.column, m.row).into()) {
                match m.kind {
                    MouseEventKind::ScrollDown => k = Some(Down),
                    MouseEventKind::ScrollUp => k = Some(Up),
                    _ => {}
                }
            }
        }
        if let Some(Char(c)) = k
            && let Some(page) = "OCMDNHRA".find(c)
        {
            self.change_page(page);
            return true;
        }
        match k {
            Some(Tab | BackTab) => {
                self.change_page((page + if k == Some(Tab) { 1 } else { 7 }) % 8)
            }
            Some(Char('v')) => self.change_page(0),
            Some(Char('h')) => self.change_page(5),
            Some(Char('a')) => self.change_page(7),
            Some(key) if page == 3 => {
                self.overview.device = moved(
                    self.overview.device,
                    key,
                    self.data.resources.as_ref().unwrap().disks.len(),
                    self.capacity,
                );
            }
            Some(Enter) if page == 7 && self.events().is_empty() => return true,
            Some(Char('i')) if page == 5 => {
                self.incidents = !self.incidents && !self.events().is_empty()
            }
            _ if matches!(page, 5 | 7) => return false,
            Some(Char('t')) => {
                self.overview.range = (self.overview.range + 1) % 3;
                self.overview.inspect = None;
            }
            Some(Char('o')) => {
                self.overview.memory = !self.overview.memory;
                self.hits.clear();
            }
            Some(Left | Char('[')) => {
                self.overview.inspect = Some((self.overview.inspect.unwrap_or(0) + 2).min(duration))
            }
            Some(Right | Char(']')) => {
                self.overview.inspect = self
                    .overview
                    .inspect
                    .and_then(|t| t.checked_sub(2))
                    .filter(|t| *t > 0)
            }
            Some(code @ (Up | Down | PageUp | PageDown | Home | End | Char('j' | 'k'))) => {
                let ids = self.ranked();
                let idx = ids.iter().position(|i| *i == self.cursor).unwrap_or(0);
                if let Some(id) = ids.get(moved(idx, code, ids.len(), self.capacity)) {
                    self.cursor = *id
                }
                self.hits.clear();
            }
            _ => return false,
        }
        true
    }
    pub(super) fn sections(&mut self, f: &mut Frame, r: Rect) -> Rect {
        let mut x = r.x + 1;
        for (n, label) in TABS.iter().enumerate() {
            let label = if r.width < 100 {
                [
                    "Overview",
                    "CPU",
                    "Mem",
                    "Disk",
                    "Net",
                    "Health",
                    "Consumers",
                    "Alerts",
                ][n]
            } else {
                label
            };
            let b = button(f, x, r.y, &format!(" {label} "), self.overview.section == n);
            self.hits.push((b, Hit::Section(n)));
            x = b.right() + 1;
        }
        Rect::new(r.x, r.y + 1, r.width, r.height - 1)
    }
    pub(super) fn draw_overview(&mut self, f: &mut Frame, r: Rect) {
        let res = self.data.resources.as_ref().unwrap();
        let page = self.overview.section;
        let title = if page == 0 {
            "System overview"
        } else {
            TABS[page]
        };
        let scope = if res.demo {
            "simulated host"
        } else {
            "terminal host"
        };
        let cap = res
            .capacity
            .map(|x| format!(" · {x:.1} GiB"))
            .unwrap_or_default();
        line(f, r.x + 2, r.y, 18, title, INK);
        line(
            f,
            r.x + 22,
            r.y,
            r.width - 52,
            &format!(
                "· {scope}{cap}{}",
                if r.width >= 103 {
                    " · Core API requests"
                } else {
                    ""
                }
            ),
            DIM,
        );
        if page == 3 {
            let area = Rect::new(r.x + 1, r.y + 1, r.width - 2, r.height - 2);
            self.list = area;
            self.capacity = (area.height - 3) as usize;
            panel(f, area, "Disk · device throughput", CYAN, false);
            let x = area.x + 2;
            line(
                f,
                x,
                area.y + 1,
                area.width - 4,
                "Device                  Read                     Write",
                DIM,
            );
            self.overview.device = self.overview.device.min(res.disks.len().saturating_sub(1));
            let start = window(self.overview.device, res.disks.len(), self.capacity);
            for (j, (name, rates)) in res.disks.iter().enumerate().skip(start).take(self.capacity) {
                let y = area.y + 2 + (j - start) as u16;
                self.hits
                    .push((Rect::new(x - 1, y, area.width - 2, 1), Hit::Device(j)));
                if j == self.overview.device {
                    line(f, x - 1, y, 1, "›", CYAN);
                    f.buffer_mut().set_style(
                        Rect::new(x - 1, y, area.width - 2, 1),
                        Style::new().bg(FOCUS),
                    );
                }
                line(f, x, y, 22, name, INK);
                if let Some((read, write)) = rates {
                    line(f, x + 24, y, 22, &format!("↓ {read:.2} MiB/s"), CYAN);
                    line(f, x + 49, y, 22, &format!("↑ {write:.2} MiB/s"), LAV);
                } else {
                    line(f, x + 24, y, 35, "Awaiting consecutive samples", DIM)
                }
            }
            if res.disks.is_empty() {
                line(
                    f,
                    x,
                    area.y + 2,
                    area.width - 4,
                    "No device measurements available",
                    DIM,
                )
            }
            line(
                f,
                r.x + 1,
                r.bottom() - 1,
                r.width - 2,
                "Tab Next   ↑ ↓ Device   v Overview   Rates include partitions",
                DIM,
            );
            return;
        }
        let mut x = r.right() - 28;
        line(f, x, r.y, 9, "[t] Range", DIM);
        x += 10;
        for i in [2, 0, 1] {
            let b = button(
                f,
                x,
                r.y,
                &format!(" {}m ", RANGES[i] / 60),
                self.overview.range == i,
            );
            self.hits.push((b, Hit::Range(i)));
            x = b.right() + 1;
        }
        let h = if page == 6 { 0 } else { (r.height - 2) * 2 / 3 };
        let grid = Rect::new(r.x + 1, r.y + 1, r.width - 2, h);
        self.overview.plots.clear();
        let charts: &[usize] = match page {
            0 => &[0, 1, 2, 3],
            1 => &[0],
            2 => &[1],
            4 => &[2, 3],
            _ => &[],
        };
        for &i in charts {
            let mut box_ = grid;
            if charts.len() > 1 {
                box_.width = (grid.width - 1) / 2;
                box_.x += (i as u16 % 2) * (box_.width + 1)
            }
            if charts.len() == 4 {
                box_.height = h / 2;
                box_.y += i as u16 / 2 * box_.height;
                if i >= 2 {
                    box_.height += h % 2
                }
            }
            let plot = self.overview.chart(f, box_, i, res.capacity);
            self.overview.plots.push(plot);
            self.hits.push((box_, Hit::Chart(i)));
        }
        self.consumers(
            f,
            Rect::new(grid.x, grid.bottom(), grid.width, r.height - h - 2),
        );
        line(
            f,
            r.x + 1,
            r.bottom() - 1,
            r.width - 2,
            "Tab Next   t Range   ← → Inspect   o Sort   h Health   a Alerts   v Overview   ↵ Details",
            DIM,
        );
    }
}

fn age(s: u64) -> String {
    match s {
        0 => "now".into(),
        1..60 => format!("-{s}s"),
        n if n.is_multiple_of(60) => format!("-{}m", n / 60),
        _ => format!("-{}m{:02}s", s / 60, s % 60),
    }
}
fn value(i: usize, v: f64) -> String {
    match i {
        0 => format!("{v:.1}%"),
        1 => format!("{v:.2} GiB"),
        2 => format!("{v:.2} MB/s"),
        _ => format!("{v:.1} req/s"),
    }
}
impl Overview {
    fn chart(&self, f: &mut Frame, r: Rect, i: usize, capacity: Option<f64>) -> Rect {
        let span = RANGES[self.range];
        let plot = Rect::new(r.x + 7, r.y + 1, r.width - 9, r.height - 3);
        let col = COLORS[i];
        let mut bins = vec![(0., 0usize); plot.width as usize];
        let mut high: f64 = match i {
            0 => 100.,
            1 => capacity.unwrap_or(1.),
            _ => 1.,
        };
        let mut stats = (0., 0usize, 0f64);
        let mut closest = f64::INFINITY;
        let mut current = None;
        if let Some(last) = self.samples.back() {
            // Connect adjacent observations only. A missed read or a pause
            // breaks the trace. Inspection always uses the original observations.
            let mut newer: Option<(usize, f64, f64)> = None;
            for p in self.samples.iter().rev() {
                let seconds = last.at.duration_since(p.at).as_secs_f64();
                if seconds > span as f64 {
                    break;
                }
                let delta = (seconds - self.inspect.unwrap_or(0) as f64).abs();
                if delta < closest {
                    closest = delta;
                    current = p.values[i]
                }
                if let Some(v) = p.values[i] {
                    stats.0 += v;
                    stats.1 += 1;
                    stats.2 = stats.2.max(v);
                    let index =
                        ((1. - seconds / span as f64) * f64::from(plot.width - 1)).round() as usize;
                    if let Some((end, to, at)) = newer
                        && seconds - at <= 7.5
                        && end > index + 1
                    {
                        for (j, bin) in bins.iter_mut().enumerate().take(end).skip(index + 1) {
                            *bin = (v + (to - v) * (j - index) as f64 / (end - index) as f64, 1);
                        }
                    }
                    newer = Some((index, v, seconds));
                    bins[index].0 += v;
                    bins[index].1 += 1;
                    if i >= 2 {
                        high = high.max((v * 1.12).ceil())
                    }
                } else {
                    newer = None;
                }
            }
        }
        if closest > 6. {
            current = None
        }
        let label = current.map(|v| value(i, v)).unwrap_or_else(|| "—".into());
        panel(f, r, &format!("{}  {label}", TITLES[i]), col, false);
        if self.inspect.is_none() && stats.1 > 0 && r.width >= 58 {
            let text = format!(
                " avg {}  max {} ",
                value(i, stats.0 / stats.1 as f64),
                value(i, stats.2)
            );
            let width = text.len() as u16;
            if width + label.len() as u16 + 18 < r.width {
                line(f, r.right() - width - 2, r.y, width, &text, DIM);
            }
        }
        for n in 0..3 {
            let y = plot.y + (plot.height - 1) * n / 2;
            let v = high * f64::from(2 - n) / 2.;
            let tag = match i {
                0 => format!("{v:.0}%"),
                1 => format!("{v:.0}G"),
                _ if high < 10. => format!("{v:.1}"),
                _ => format!("{v:.0}"),
            };
            line(f, r.x + 1, y, 5, &format!("{tag:>4}"), DIM);
            line(
                f,
                plot.x,
                y,
                plot.width,
                &"·".repeat(plot.width as usize),
                LINE,
            );
        }
        for n in (0..=4).step_by(if plot.width < 38 { 2 } else { 1 }) {
            let label = age(span * (4 - n) / 4);
            let x = plot.x + (u64::from(plot.width - 1) * n / 4) as u16;
            line(
                f,
                x.min(plot.right() - label.len() as u16),
                plot.bottom(),
                7,
                &label,
                DIM,
            );
        }
        if let Some(s) = self.inspect {
            line(f, r.right() - 11, r.y, 10, &format!("◆ {}", age(s)), DIM);
        }
        let mut prev = None;
        let mut drawn = false;
        for (j, (sum, n)) in bins.into_iter().enumerate() {
            if n == 0 {
                if i != 0 {
                    prev = None;
                }
                continue;
            }
            drawn = true;
            let t = (sum / n as f64 / high).clamp(0., 1.);
            let x = plot.x + j as u16;
            let y = (t * f64::from(plot.height * 4 - 1)).round() as u16;
            if i == 0 {
                for dy in 0..y.div_ceil(4) {
                    let ch = ["", "▂", "▄", "▆", "█"][(y - dy * 4).min(4) as usize];
                    line(f, x, plot.bottom() - 1 - dy, 1, ch, col);
                }
            } else {
                let start = prev.unwrap_or(y);
                for dy in start.min(y) / 4..=start.max(y) / 4 {
                    let mut mask = 0;
                    for dot in 0..4 {
                        if (start.min(y)..=start.max(y)).contains(&(dy * 4 + dot)) {
                            mask |= [192, 36, 18, 9][dot as usize]
                        }
                    }
                    let glyph = char::from_u32(0x2800 + mask).unwrap();
                    f.buffer_mut()[(x, plot.bottom() - 1 - dy)]
                        .set_char(glyph)
                        .set_fg(col);
                }
            }
            prev = Some(y);
        }
        if let Some(s) = self.inspect {
            let x = plot.right() - 1 - (s * u64::from(plot.width - 1) / span) as u16;
            let marker = current.map(|v| {
                plot.bottom()
                    - 1
                    - ((v / high).clamp(0., 1.) * f64::from(plot.height - 1)).round() as u16
            });
            for y in plot.y..plot.bottom() {
                let cell = &mut f.buffer_mut()[(x, y)];
                if marker == Some(y) {
                    cell.set_symbol("◆").set_fg(col);
                } else {
                    cell.set_symbol("┊").set_fg(DIM);
                }
            }
        }
        if !drawn {
            line(
                f,
                plot.x + 1,
                plot.y + plot.height / 2,
                plot.width - 2,
                "No samples",
                DIM,
            )
        }
        plot
    }
}
impl Dashboard {
    fn consumers(&mut self, f: &mut Frame, r: Rect) {
        let res = self.data.resources.as_ref().unwrap();
        self.list = r;
        self.capacity = (r.height - 3) as usize;
        let ids = self.ranked();
        let index = ids.iter().position(|i| *i == self.cursor).unwrap_or(0);
        let first = if index < self.capacity {
            0
        } else {
            window(index, ids.len(), self.capacity)
        };
        let title = if !res
            .rows
            .values()
            .any(|u| u.cpu.is_some() || u.mib.is_some())
        {
            "Top consumers · usage unavailable"
        } else {
            "Top consumers"
        };
        panel(f, r, title, INK, false);
        let right = r.right();
        line(f, right - 26, r.y, 9, "[o] Sort", DIM);
        for (x, label, mem) in [
            (right - 17, " CPU ↓ ", false),
            (right - 10, " Memory ", true),
        ] {
            let b = button(f, x, r.y, label, mem == self.overview.memory);
            self.hits.push((b, Hit::Sort(mem)));
        }
        let x = r.x + 2;
        let state_x = x + (r.width / 5).max(19);
        let port = state_x + (r.width / 7).max(11);
        let cpu = port + 7;
        let memory = cpu + (right - 2 - cpu) / 2;
        let y = r.y + 1;
        for (col, title) in [
            (x, "#   Service"),
            (state_x, "State"),
            (port, "Port"),
            (cpu, "CPU relative"),
            (memory, "Memory relative"),
        ] {
            line(f, col, y, 15, title, DIM);
        }
        let peak_cpu = res.rows.values().filter_map(|v| v.cpu).fold(0., f64::max);
        let peak_mem = res.rows.values().filter_map(|v| v.mib).max().unwrap_or(0);
        for (j, &id) in ids.iter().enumerate().skip(first).take(self.capacity) {
            let row = &self.data.rows[id];
            let y = y + 1 + (j - first) as u16;
            let hit = Rect::new(x - 1, y, r.width - 2, 1);
            self.hits.push((hit, Hit::Row(id)));
            let selected = id == self.cursor;
            if selected {
                f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
            }
            let rank = if selected {
                "›".into()
            } else {
                format!("{:02}", j + 1)
            };
            line(f, x, y, 3, &rank, DIM);
            line(
                f,
                x + 4,
                y,
                state_x - x - 5,
                &row.service_id,
                if selected { CYAN } else { INK },
            );
            let (status, c) = match (row.running.as_str(), row.health_status.as_str()) {
                ("no", _) => ("○ stopped", DIM),
                (_, "healthy") => ("● healthy", GREEN),
                (_, "unhealthy") => ("▲ unhealthy", AMBER),
                ("yes", _) => ("● running", CYAN),
                _ => ("○ unknown", DIM),
            };
            line(f, state_x, y, port - state_x - 1, status, c);
            let usage = res.rows.get(&row.service_id);
            let number = usage
                .and_then(|v| v.port)
                .map(|n| n.to_string())
                .unwrap_or("—".into());
            line(f, port, y, 6, &number, DIM);
            if let Some(v) = usage.and_then(|v| v.cpu) {
                line(f, cpu, y, 7, &format!("{v:4.1}%"), INK);
                meter(
                    f,
                    cpu + 7,
                    y,
                    memory - cpu - 9,
                    (v * 100.) as u64,
                    (peak_cpu * 100.) as u64,
                    CYAN,
                );
            } else {
                line(f, cpu, y, 1, "—", DIM)
            }
            if let Some(v) = usage.and_then(|v| v.mib) {
                line(f, memory, y, 9, &format!("{v:4} MiB"), INK);
                meter(f, memory + 10, y, right - memory - 12, v, peak_mem, LAV);
            } else {
                line(f, memory, y, 1, "—", DIM)
            }
        }
        if ids.is_empty() {
            line(f, x, y + 1, r.width - 4, "No services returned", DIM)
        }
    }
}

impl Dashboard {
    pub(super) fn draw_alerts(&mut self, f: &mut Frame, r: Rect) {
        let area = Rect::new(r.x + 1, r.y, r.width - 2, r.height - 1);
        self.feed = area;
        self.feed_capacity = (area.height - 3) as usize;
        panel(f, area, "Alerts · Recent incidents", AMBER, false);
        let x = area.x + 2;
        let middle = area.x + area.width / 2;
        line(f, x, area.y + 1, 27, "Time UTC    Service", DIM);
        line(f, middle, area.y + 1, 24, "Observation", DIM);
        let Some(events) = self.data.incidents.as_ref() else {
            line(
                f,
                x,
                area.y + 2,
                area.width - 4,
                "Incident history not reported",
                DIM,
            );
            return;
        };
        if events.is_empty() {
            line(
                f,
                x,
                area.y + 2,
                area.width - 4,
                "No recent incidents reported",
                DIM,
            );
        }
        let start = window(self.incident, events.len(), self.feed_capacity);
        for (j, event) in events
            .iter()
            .enumerate()
            .skip(start)
            .take(self.feed_capacity)
        {
            let y = area.y + 2 + (j - start) as u16;
            let row = Rect::new(x - 1, y, area.width - 2, 1);
            if self.incident == j {
                f.buffer_mut().set_style(row, Style::new().bg(FOCUS));
            }
            line(f, x, y, 10, clock(&event.at), DIM);
            line(f, x + 12, y, middle - x - 13, &event.service_id, INK);
            line(
                f,
                middle,
                y,
                area.right() - middle - 2,
                &event.kind.replace('_', " "),
                AMBER,
            );
            self.hits.push((row, Hit::Incident(j)));
        }
        line(
            f,
            r.x + 1,
            r.bottom() - 1,
            r.width - 2,
            "Tab Next   ↑ ↓ Select   ↵ Service   h Service health   v Overview",
            DIM,
        );
    }
}
