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
    offset: usize,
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
            std::cmp::Reverse(value)
        };
        ids.sort_by(|a, b| {
            score(*a).cmp(&score(*b)).then_with(|| {
                self.data.rows[*a]
                    .service_id
                    .cmp(&self.data.rows[*b].service_id)
            })
        });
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
                self.incidents = !self.incidents && !self.events().is_empty();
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
        let mut end = r.right() - 1;
        let mut first = 0;
        if TABS.iter().map(|s| s.len() + 3).sum::<usize>() > usize::from(end - x) {
            end -= 7;
            for (at, label, page) in [
                (end + 1, " ‹ ", (self.overview.section + 7) % 8),
                (end + 4, " › ", (self.overview.section + 1) % 8),
            ] {
                f.buffer_mut()
                    .set_style(Rect::new(at, r.y, 3, 1), Style::new().bg(PANEL));
                let hit = choice(f, at, r.y, label, false, CYAN);
                self.hits.push((hit, Hit::Section(page)));
            }
            while first < self.overview.section
                && TABS[first..=self.overview.section]
                    .iter()
                    .map(|s| s.len() + 3)
                    .sum::<usize>()
                    > usize::from(end - x)
            {
                first += 1;
            }
        }
        for (n, label) in TABS.iter().enumerate().skip(first) {
            if x + label.len() as u16 + 2 > end {
                break;
            }
            let text = format!(" {label} ");
            let hit = Rect::new(x, r.y, text.len() as u16, 1);
            f.buffer_mut().set_style(
                hit,
                Style::new()
                    .fg(if n == self.overview.section { INK } else { DIM })
                    .bg(if n == self.overview.section {
                        FOCUS
                    } else {
                        BG
                    }),
            );
            line(
                f,
                x,
                r.y,
                hit.width,
                &text,
                if n == self.overview.section { INK } else { DIM },
            );
            let key = "OCMDNHRA".as_bytes()[n] as char;
            if let Some(j) = label.to_ascii_lowercase().find(key.to_ascii_lowercase()) {
                f.buffer_mut()[(x + 1 + j as u16, r.y)]
                    .set_style(Style::new().fg(CYAN).underlined());
            }
            self.hits.push((hit, Hit::Section(n)));
            x = hit.right() + 1;
        }
        Rect::new(r.x + 1, r.y + 1, r.width - 2, r.height - 1)
    }
    pub(super) fn draw_overview(&mut self, f: &mut Frame, r: Rect) {
        let res = self.data.resources.as_ref().unwrap();
        let page = self.overview.section;
        let title = if page == 0 {
            "System overview"
        } else {
            TABS[page]
        };
        line(f, r.x + 1, r.y, 22, title, INK);
        if r.width >= 92 {
            let cap = res
                .capacity
                .map(|x| {
                    if x.fract() == 0. {
                        format!("{x:.0}")
                    } else {
                        format!("{x:.1}")
                    }
                })
                .unwrap_or_else(|| "—".into());
            let text = if res.demo {
                format!("· simulated host · {cap} GiB · 2s samples")
            } else {
                format!("· terminal host · {cap} GiB · Core API requests")
            };
            line(f, r.x + 22, r.y, r.width.saturating_sub(50), &text, DIM);
        }
        if page == 3 {
            let area = Rect::new(r.x, r.y + 1, r.width, r.height - 1);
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
            return;
        }
        if page == 6 {
            self.consumers(f, Rect::new(r.x, r.y + 1, r.width, r.height - 1));
            return;
        }
        let mut x = r.right() - 26;
        line(f, x, r.y, 9, "[t] Range", DIM);
        x += 10;
        for (i, label) in [(2, " 1m "), (0, " 5m "), (1, " 15m ")] {
            let hit = choice(
                f,
                x,
                r.y,
                label,
                self.overview.range == i,
                if self.overview.range == i { CYAN } else { DIM },
            );
            self.hits.push((hit, Hit::Range(i)));
            x = hit.right() + 1;
        }
        let h = r.height - 1;
        let rows = if page == 0 {
            (self.data.rows.len() as u16 + 3).min((h * 36 / 100).max(5))
        } else {
            h - h / 2
        };
        let top = h - rows;
        let width = (r.width - 1) / 2;
        let charts: &[usize] = match page {
            0 => &[0, 1, 2, 3],
            1 => &[0],
            2 => &[1],
            4 => &[2, 3],
            _ => &[],
        };
        self.overview.plots.clear();
        for &i in charts {
            let mut area = Rect::new(r.x, r.y + 1, r.width, top);
            if charts.len() > 1 {
                area.width = if i % 2 == 0 {
                    width
                } else {
                    r.width - width - 1
                };
                area.x += if i % 2 == 0 { 0 } else { width + 1 };
            }
            if charts.len() == 4 {
                let split = top / 2;
                area.y += if i < 2 { 0 } else { split };
                area.height = if i < 2 { split } else { top - split };
            }
            let plot = self.overview.chart(f, area, i, res.capacity);
            self.overview.plots.push(plot);
            self.hits.push((area, Hit::Chart(i)));
        }
        self.consumers(f, Rect::new(r.x, r.bottom() - rows, r.width, rows));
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
        2 => format!("{v:.1} MB/s"),
        _ => format!("{v:.0} req/s"),
    }
}
impl Overview {
    fn chart(&self, f: &mut Frame, r: Rect, i: usize, capacity: Option<f64>) -> Rect {
        let span = RANGES[self.range];
        let plot = Rect::new(r.x + 7, r.y + 1, r.width - 9, r.height - 3);
        let col = COLORS[i];
        let mut bins = vec![(0., 0usize); usize::from(plot.width) * 2];
        let mut peaks = vec![None; usize::from(plot.width)];
        let mut stats = (0., 0usize, 0f64);
        let mut closest = f64::INFINITY;
        let mut current = None;
        if let Some(last) = self.samples.back() {
            let mut newer: Option<(usize, f64, f64)> = None;
            for p in self.samples.iter().rev() {
                let seconds = last.at.duration_since(p.at).as_secs_f64();
                if seconds > span as f64 {
                    break;
                }
                let reading = p.values[i].filter(|v| v.is_finite() && *v >= 0.);
                let delta = (seconds - self.inspect.unwrap_or(0) as f64).abs();
                if delta < closest {
                    closest = delta;
                    current = reading;
                }
                if let Some(v) = reading {
                    stats.0 += v;
                    stats.1 += 1;
                    stats.2 = stats.2.max(v);
                    let index =
                        ((1. - seconds / span as f64) * (bins.len() - 1) as f64).round() as usize;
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
                    let column =
                        ((1. - seconds / span as f64) * f64::from(plot.width - 1)).round() as usize;
                    peaks[column] = Some(peaks[column].unwrap_or(0f64).max(v));
                } else {
                    newer = None;
                }
            }
        }
        if closest > 6. {
            current = None;
        }
        let samples: Vec<_> = bins
            .into_iter()
            .map(|(sum, n)| (n > 0).then(|| sum / n as f64))
            .collect();
        let scale = match i {
            0 => 100.,
            1 => capacity.filter(|v| v.is_finite() && *v > 0.).unwrap_or(8.),
            2 => (stats.2 * 1.08 / 2.).ceil().max(1.) * 2.,
            _ => (stats.2 * 1.08 / 100.).ceil().max(1.) * 100.,
        };
        let label = format!(
            "{}  {}",
            TITLES[i],
            current.map(|v| value(i, v)).unwrap_or_else(|| "—".into())
        );
        f.render_widget(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(LINE)
                .bg(PANEL),
            r,
        );
        line(f, r.x + 2, r.y, r.width - 3, &format!(" {label} "), LINE);
        line(f, r.x + 3, r.y, r.width - 4, &label, col);
        let meta = if let Some(s) = self.inspect {
            format!("◆ {}", age(s))
        } else if stats.1 > 0 {
            format!(
                "avg {}  max {}",
                value(i, stats.0 / stats.1 as f64),
                value(i, stats.2)
            )
        } else {
            String::new()
        };
        if !meta.is_empty()
            && meta.chars().count() + label.chars().count() + 7 <= usize::from(r.width)
        {
            let x = r.right() - 3 - meta.chars().count() as u16;
            let text = format!(" {meta} ");
            f.buffer_mut().set_style(
                Rect::new(x, r.y, text.chars().count() as u16, 1),
                Style::new().bg(PANEL),
            );
            line(f, x, r.y, text.chars().count() as u16, &text, DIM);
        }
        for y in [0, plot.height / 2, plot.height - 1] {
            if plot.height < 3 && y != 0 {
                continue;
            }
            let v = if y == plot.height - 1 {
                0.
            } else if y == 0 {
                scale
            } else {
                scale / 2.
            };
            let tag = match i {
                0 => format!("{v:.0}%"),
                1 => format!("{v:.0}G"),
                _ => format!("{v:.0}"),
            };
            line(
                f,
                plot.x - 1 - tag.len() as u16,
                plot.y + y,
                tag.len() as u16,
                &tag,
                DIM,
            );
            line(
                f,
                plot.x,
                plot.y + y,
                plot.width,
                &"·".repeat(usize::from(plot.width)),
                LINE,
            );
        }
        let ticks = if plot.width >= 44 { 4 } else { 2 };
        for j in 0..=ticks {
            let text = age(span * (ticks - j) / ticks);
            let x = ((u64::from(plot.width) - 1) * j / ticks)
                .saturating_sub(text.len() as u64 / 2)
                .min(u64::from(plot.width) - text.len() as u64);
            line(
                f,
                plot.x + x as u16,
                plot.bottom(),
                text.len() as u16,
                &text,
                DIM,
            );
        }
        if i == 0 {
            for x in 0..plot.width {
                let values = &samples[usize::from(x) * 2..usize::from(x) * 2 + 2];
                let v = values
                    .iter()
                    .flatten()
                    .copied()
                    .chain(peaks[usize::from(x)])
                    .reduce(f64::max);
                let Some(v) = v else { continue };
                let units = (v * f64::from(plot.height * 8) / scale)
                    .round()
                    .clamp(0., f64::from(plot.height * 8)) as u16;
                for k in 0..units.div_ceil(8) {
                    let glyph =
                        char::from_u32('▁' as u32 + u32::from((units - 8 * k).min(8) - 1)).unwrap();
                    f.buffer_mut()[(plot.x + x, plot.bottom() - 1 - k)]
                        .set_char(glyph)
                        .set_fg(col);
                }
            }
        } else {
            let dots = [[1u8, 2, 4, 64], [8, 16, 32, 128]];
            let mut masks = vec![0u8; usize::from(plot.width * plot.height)];
            let mut previous = None;
            for (x, v) in samples.iter().enumerate() {
                let Some(v) = v else {
                    previous = None;
                    continue;
                };
                let y = ((1. - v / scale) * f64::from(plot.height * 4 - 1))
                    .round()
                    .clamp(0., f64::from(plot.height * 4 - 1)) as usize;
                let old = previous.unwrap_or(y);
                for k in old.min(y)..=old.max(y) {
                    masks[k / 4 * usize::from(plot.width) + x / 2] |= dots[x % 2][k % 4];
                }
                previous = Some(y);
            }
            for (k, mask) in masks.into_iter().enumerate() {
                if mask != 0 {
                    f.buffer_mut()[(
                        plot.x + (k % usize::from(plot.width)) as u16,
                        plot.y + (k / usize::from(plot.width)) as u16,
                    )]
                        .set_char(char::from_u32(0x2800 + u32::from(mask)).unwrap())
                        .set_fg(col);
                }
            }
        }
        if let Some(s) = self.inspect {
            let x = plot.right() - 1 - (s * u64::from(plot.width - 1) / span) as u16;
            for y in plot.y..plot.bottom() {
                f.buffer_mut()[(x, y)].set_symbol("┊").set_fg(INK);
            }
            if let Some(v) = current {
                let y = ((1. - v / scale) * f64::from(plot.height - 1))
                    .round()
                    .clamp(0., f64::from(plot.height - 1)) as u16;
                f.buffer_mut()[(x, plot.y + y)]
                    .set_symbol("◆")
                    .set_fg(BG)
                    .set_bg(col);
            }
        }
        if stats.1 == 0 {
            line(
                f,
                plot.x + 1,
                plot.y + plot.height / 2,
                plot.width - 2,
                "No samples",
                DIM,
            );
        }
        plot
    }
}
fn choice(f: &mut Frame, x: u16, y: u16, label: &str, active: bool, color: Color) -> Rect {
    let r = Rect::new(x, y, label.chars().count() as u16, 1);
    if active {
        f.buffer_mut().set_style(r, Style::new().bg(color));
    }
    line(f, x, y, r.width, label, if active { BG } else { color });
    r
}
fn gauge(f: &mut Frame, x: u16, y: u16, width: u16, share: f64, color: Color) {
    let n = (share * f64::from(width))
        .round()
        .clamp(0., f64::from(width)) as u16;
    for dx in 0..width {
        f.buffer_mut()[(x + dx, y)]
            .set_char('━')
            .set_fg(if dx < n { color } else { LINE });
    }
}
impl Dashboard {
    fn consumers(&mut self, f: &mut Frame, r: Rect) {
        let res = self.data.resources.as_ref().unwrap();
        self.list = r;
        self.capacity = usize::from(r.height - 3);
        let ids = self.ranked();
        let n = ids.len();
        let pos = ids.iter().position(|i| *i == self.cursor).unwrap_or(0);
        self.overview.offset = self
            .overview
            .offset
            .clamp((pos + 1).saturating_sub(self.capacity), pos)
            .min(n.saturating_sub(self.capacity));
        let first = self.overview.offset;
        f.render_widget(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(LINE)
                .bg(PANEL),
            r,
        );
        let unavailable = !res
            .rows
            .values()
            .any(|u| u.cpu.is_some() || u.mib.is_some());
        let title = if unavailable {
            "Top consumers · usage unavailable"
        } else {
            "Top consumers"
        };
        line(f, r.x + 2, r.y, r.width - 3, &format!(" {title} "), LINE);
        line(f, r.x + 3, r.y, r.width - 4, title, INK);
        if n > self.capacity && !unavailable {
            let text = format!(" {}–{} of {n} ", first + 1, first + self.capacity);
            line(f, r.x + 17, r.y, text.chars().count() as u16, &text, DIM);
        }
        let mut at = r.right() - 26;
        line(f, at, r.y, 10, " [o] Sort ", DIM);
        at += 10;
        for (key, memory) in [("CPU", false), ("Memory", true)] {
            let active = memory == self.overview.memory;
            let label = format!(" {key} {}", if active { "↓ " } else { "" });
            let hit = Rect::new(at, r.y, label.chars().count() as u16, 1);
            f.buffer_mut()
                .set_style(hit, Style::new().bg(if active { CYAN } else { PANEL }));
            line(f, at, r.y, hit.width, &label, if active { BG } else { DIM });
            self.hits.push((hit, Hit::Sort(memory)));
            at = hit.right();
        }
        let base = r.x + 2;
        let name = base + 4;
        let state = name + (r.width / 6).max(12);
        let port = state + (r.width / 7).max(12);
        let cpu = port + 7;
        let bars = r.right().saturating_sub(2 + cpu + 20) / 2;
        let mem = cpu + 8 + bars;
        let y = r.y + 1;
        for (x, text) in [
            (base, "#"),
            (name, "Service"),
            (state, "State"),
            (port, "Port"),
            (cpu, "   CPU"),
            (mem, "    Memory"),
        ] {
            line(f, x, y, r.right() - x - 1, text, DIM);
        }
        if bars >= 10 {
            line(f, cpu + 7, y, bars, "relative", DIM);
            line(f, mem + 11, y, bars, "relative", DIM);
        }
        self.hits
            .push((Rect::new(cpu, y, mem - cpu, 1), Hit::Sort(false)));
        self.hits
            .push((Rect::new(mem, y, r.right() - mem - 1, 1), Hit::Sort(true)));
        let peak_cpu = res
            .rows
            .values()
            .filter_map(|u| u.cpu)
            .filter(|v| v.is_finite() && *v >= 0.)
            .fold(1., f64::max);
        let peak_mem = res
            .rows
            .values()
            .filter_map(|u| u.mib)
            .max()
            .unwrap_or(1)
            .max(1);
        for (j, &id) in ids.iter().enumerate().skip(first).take(self.capacity) {
            let row = &self.data.rows[id];
            let yy = y + 1 + (j - first) as u16;
            let selected = id == self.cursor;
            let hit = Rect::new(r.x + 1, yy, r.width - 2, 1);
            self.hits.push((hit, Hit::Row(id)));
            if selected {
                f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
            }
            line(
                f,
                base,
                yy,
                3,
                &if selected {
                    "›".into()
                } else {
                    format!("{:02}", j + 1)
                },
                if selected { CYAN } else { DIM },
            );
            line(
                f,
                name,
                yy,
                state - name - 1,
                &row.service_id,
                if selected { CYAN } else { INK },
            );
            let (text, color) = consumer_state(row, res.demo);
            line(f, state, yy, port - state - 1, text, color);
            let usage = res.rows.get(&row.service_id);
            line(
                f,
                port,
                yy,
                6,
                &usage
                    .and_then(|u| u.port)
                    .map_or("—".into(), |p| p.to_string()),
                DIM,
            );
            if let Some(v) = usage
                .and_then(|u| u.cpu)
                .filter(|v| v.is_finite() && *v >= 0.)
            {
                line(f, cpu, yy, 7, &format!("{v:5.1}%"), INK);
                gauge(f, cpu + 7, yy, bars, v / peak_cpu, CYAN);
            } else {
                line(f, cpu, yy, 1, "—", DIM);
            }
            if let Some(v) = usage.and_then(|u| u.mib) {
                line(f, mem, yy, 10, &format!("{v:6} MiB"), INK);
                gauge(f, mem + 11, yy, bars, v as f64 / peak_mem as f64, LAV);
            } else {
                line(f, mem, yy, 1, "—", DIM);
            }
        }
        if ids.is_empty() {
            line(f, base, y + 1, r.width - 4, "No services returned", DIM);
        }
    }
}
fn consumer_state(row: &Row, demo: bool) -> (&'static str, Color) {
    match (row.running.as_str(), row.health_status.as_str()) {
        ("no", _) => ("○ stopped", DIM),
        (_, "healthy") => ("● healthy", GREEN),
        (_, "unhealthy") if demo => ("▲ degraded", AMBER),
        (_, "unhealthy") => ("▲ unhealthy", AMBER),
        ("yes", _) => ("● running", CYAN),
        _ => ("○ unknown", DIM),
    }
}

impl Dashboard {
    pub(super) fn draw_alerts(&mut self, f: &mut Frame, r: Rect) {
        let area = Rect::new(r.x, r.y, r.width, r.height);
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
    }
}
