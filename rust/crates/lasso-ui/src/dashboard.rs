use super::*;
#[path = "dashboard_monitor.rs"]
mod monitor;
#[path = "overview.rs"]
mod overview;
pub use overview::{Consumer, Reading, Resources};

use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy)]
enum Hit {
    Section(usize),
    Range(usize),
    Sort(bool),
    Chart(usize),
    Device(usize),
    Sample(usize),
    Row(usize),
    Incident(usize),
    Metric,
    Open,
    Focus,
    Threshold,
    IncidentHistory,
    MonitorFilter,
}
#[derive(Default)]
pub struct Dashboard {
    overview: overview::Overview,
    navigation: Option<(&'static str, Option<String>)>,
    incident_history: bool,
    monitor_filter: String,
    monitor_edit: Option<String>,
    history: VecDeque<Sample>,
    inspection: Option<usize>,
    data: DashboardData,
    runtime: HashMap<String, RuntimeRow>,
    cursor: usize,
    incident: usize,
    incidents: bool,
    restarts: bool,
    hits: Vec<(Rect, Hit)>,
    list: Rect,
    feed: Rect,
    capacity: usize,
    feed_capacity: usize,
}
pub(crate) fn uptime(ms: u64) -> String {
    let secs = ms / 1000;
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m {}s", secs / 60, secs % 60),
        3600..=86399 => format!("{}h {}m", secs / 3600, secs / 60 % 60),
        _ => format!("{}d {}h", secs / 86400, secs / 3600 % 24),
    }
}
fn health(s: &str) -> (char, Color) {
    match s {
        "healthy" => ('●', GREEN),
        "unhealthy" => ('▲', RED),
        _ => ('○', DIM),
    }
}
// Keep the focus border, but reserve the selection fill for the current item.
fn pane(f: &mut Frame<'_>, area: Rect, title: &str, accent: Color, focused: bool) {
    panel(f, area, title, accent, focused);
    if focused {
        f.buffer_mut().set_style(area, Style::new().bg(PANEL));
    }
}

fn meter(f: &mut Frame<'_>, x: u16, y: u16, width: u16, value: u64, peak: u64, color: Color) {
    line(f, x, y, width, &"─".repeat(width as usize), LINE);
    if value > 0 && peak > 0 {
        let filled = (u128::from(value) * u128::from(width))
            .div_ceil(u128::from(peak))
            .min(u128::from(width)) as usize;
        line(f, x, y, width, &"━".repeat(filled), color);
    }
}

fn state(value: &str) -> (&'static str, Color) {
    match value {
        "yes" => ("Running", GREEN),
        "no" => ("Stopped", DIM),
        _ => ("Unknown", DIM),
    }
}

// All segments use the inventory denominator. Missing and negative readings
// stay distinct even when no services report health.
fn coverage_panel(f: &mut Frame<'_>, area: Rect, rows: &[Row]) {
    panel(f, area, "Service coverage", CYAN, false);
    let x = area.x + 2;
    let width = (area.width - 29).min(44);
    let n = rows.len();
    let mut yes = [0usize; 4];
    let mut no = [0usize; 4];
    for row in rows {
        for (index, value) in [
            &row.installed,
            &row.configured,
            &row.running,
            &row.health_status,
        ]
        .into_iter()
        .enumerate()
        {
            match (index, value.as_str()) {
                (3, "healthy") | (0..=2, "yes") => yes[index] += 1,
                (3, "unhealthy") | (0..=2, "no") => no[index] += 1,
                _ => {}
            }
        }
    }
    for (i, label) in ["Installed", "Configured", "Running", "Healthy"]
        .into_iter()
        .enumerate()
    {
        let y = area.y + 1 + i as u16;
        line(f, x, y, 11, label, INK);
        if yes[i] + no[i] == 0 {
            line(f, x + 12, y, area.width - 16, "No data", DIM);
            continue;
        }
        let end_yes = yes[i] * usize::from(width) / n;
        let end_no = (yes[i] + no[i]) * usize::from(width) / n;
        for j in 0..width {
            let (glyph, color) = if usize::from(j) < end_yes {
                ("▪", GREEN)
            } else if usize::from(j) < end_no {
                ("▪", if i == 3 { RED } else { AMBER })
            } else {
                ("·", DIM)
            };
            line(f, x + 12 + j, y, 1, glyph, color);
        }
        line(
            f,
            x + width + 14,
            y,
            area.width - width - 18,
            &format!("{} / {n}", yes[i]),
            INK,
        );
    }
    let y = area.y + 6;
    line(f, x, y, 7, "▪ Yes", GREEN);
    line(f, x + 8, y, 6, "▪ No", AMBER);
    line(f, x + 15, y, 12, "▪ Unhealthy", RED);
    line(f, x + 29, y, 10, "· Unknown", DIM);
}

fn check_panel(f: &mut Frame<'_>, area: Rect, checks: &[CheckHistory]) {
    let count = usize::from(area.height - 4);
    let title = format!(
        "HTTP checks · 15 min · {}/{}",
        count.min(checks.len()),
        checks.len()
    );
    panel(f, area, &title, CYAN, false);
    let x = area.x + 2;
    let wide = area.width >= 63;
    let suffix = if wide { 18 } else { 9 };
    let bars = (area.width - 4 - suffix - 16).min(30);
    let start = area.right() - 2 - suffix - bars;
    line(f, x, area.y + 1, start - x - 1, "Service", DIM);
    line(f, start, area.y + 1, bars, "15m ago", DIM);
    line(f, start + bars - 3, area.y + 1, 3, "Now", DIM);
    line(
        f,
        start + bars + 1,
        area.y + 1,
        suffix - 1,
        if wide { "Last ms   Age" } else { "Last ms" },
        DIM,
    );
    for (i, row) in checks.iter().take(count).enumerate() {
        let y = area.y + 2 + i as u16;
        line(f, x, y, start - x - 1, &row.service_id, INK);
        for j in 0..bars {
            let bucket = &row.buckets[usize::from(j * 30 / bars)..usize::from((j + 1) * 30 / bars)];
            let (glyph, c) = if bucket.contains(&Some(false)) {
                ("×", RED)
            } else if bucket.contains(&Some(true)) {
                ("▪", GREEN)
            } else {
                ("·", DIM)
            };
            line(f, start + j, y, 1, glyph, c);
        }
        let ms = if row.last_ms > 9999999 {
            ">9999999".into()
        } else {
            format!("{:>7}", row.last_ms)
        };
        line(f, start + bars + 1, y, 8, &ms, INK);
        if wide {
            line(
                f,
                start + bars + 11,
                y,
                7,
                &format!("{}s", row.age_seconds),
                DIM,
            );
        }
    }
    let y = area.bottom() - 2;
    line(f, x, y, 8, "▪ Pass", GREEN);
    line(f, x + 9, y, 8, "× Fail", RED);
    line(f, x + 18, y, 14, "· No sample", DIM);
}

fn tile(f: &mut Frame<'_>, r: Rect, title: &str, value: String, caption: &str, c: Color) {
    panel(f, r, title, c, false);
    line(f, r.x + 2, r.y + 1, r.width - 4, &value, c);
    f.buffer_mut().set_style(
        Rect::new(r.x + 2, r.y + 1, r.width - 4, 1),
        Style::new().bold(),
    );
    line(f, r.x + 2, r.y + 2, r.width - 4, caption, DIM);
}
fn clock(at: &str) -> &str {
    at.get(11..19).unwrap_or(at)
}

struct Sample {
    at: String,
    services: u64,
    values: [Option<u64>; 4],
}

impl Dashboard {
    pub fn editing(&self) -> bool {
        self.monitor_edit.is_some()
    }
    pub fn filtered(&self) -> bool {
        !self.monitor_filter.is_empty()
    }
    /// Consumed once by the host: storage workspace or selected-service health history.
    pub fn take_navigation(&mut self) -> Option<(&'static str, Option<String>)> {
        self.navigation.take()
    }

    pub fn clear_inspection(&mut self) -> bool {
        self.overview.inspect.take().is_some() || self.inspection.take().is_some()
    }
    /// Seed only an explicitly offline fixture; live snapshots never accept this data.
    pub fn seed_demo_cpu_history(&mut self, histories: HashMap<String, Vec<f64>>) {
        if self.data.resources.as_ref().is_none_or(|r| !r.demo) {
            return;
        }
        self.overview.seed_demo_cpu_history(histories);
    }
    pub fn set_still(&mut self, still: bool) {
        self.overview.still = still;
    }
    pub fn tab_label(&self) -> &'static str {
        overview::TABS[self.overview.section]
    }
    pub fn draw_focused(&mut self, f: &mut Frame<'_>, r: Rect) {
        self.hits.clear();
        self.list = Rect::default();
        self.feed = Rect::default();
        if !ready(f, r) {
            return;
        }
        if self.data.resources.is_none() {
            self.draw_health(f, r);
        } else if self.incident_history {
            self.draw_alerts(f, r);
        } else if matches!(self.overview.section, 3 | 5 | 7) {
            self.draw_monitor(f, r);
        } else {
            self.draw_overview(f, r);
        }
    }

    /// Record workspace observations, including those obtained while on Stack.
    pub fn observe(&mut self, data: &DashboardData) {
        if data.observed_at.is_empty() || self.history.iter().any(|s| s.at == data.observed_at) {
            return;
        }
        if self.history.len() == 180 {
            self.history.pop_front();
            self.inspection = self.inspection.and_then(|i| i.checked_sub(1))
        }
        self.history.push_back(Sample {
            at: data.observed_at.clone(),
            services: data.rows.len() as u64,
            values: [
                Some(data.rows.iter().filter(|s| s.running == "yes").count() as u64),
                data.rows
                    .iter()
                    .any(|r| matches!(r.health_status.as_str(), "healthy" | "unhealthy"))
                    .then(|| {
                        data.rows
                            .iter()
                            .filter(|s| s.health_status == "healthy")
                            .count() as u64
                    }),
                data.core_uptime_ms,
                data.active_operations,
            ],
        });
        self.hits.clear();
    }
    fn plots(&mut self, f: &mut Frame<'_>, areas: [Rect; 4]) {
        let start = self
            .history
            .len()
            .saturating_sub((areas[0].width - 4) as usize);
        self.inspection = self.inspection.filter(|&i| i >= start);
        for (col, (r, c)) in areas.into_iter().zip([CYAN, GREEN, LAV, AMBER]).enumerate() {
            let y = r.y + 4;
            let len = (self.history.len() - start) as u16;
            let pad = r.width - 4 - len;
            line(f, r.x + 2, y, pad, &"·".repeat(pad as usize), LINE);
            let peak = self
                .history
                .iter()
                .skip(start)
                .filter_map(|s| s.values[col])
                .max()
                .unwrap_or(1)
                .max(1);
            for (i, sample) in self.history.iter().enumerate().skip(start) {
                let x = r.right() - 2 - (self.history.len() - i) as u16;
                let area = Rect::new(x, y, 1, 1);
                self.hits.push((area, Hit::Sample(i)));
                let selected = self.inspection == Some(i);
                if selected {
                    f.buffer_mut().set_style(area, Style::new().bg(c));
                }
                let scale = if col < 2 {
                    sample.services.max(1)
                } else {
                    peak
                };
                let (glyph, fg) = match sample.values[col] {
                    None => ("·", LINE),
                    Some(0) => ("─", c),
                    Some(v) => {
                        let level = (u128::from(v) * 8).div_ceil(u128::from(scale)) as usize;
                        (["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"][level - 1], c)
                    }
                };
                line(f, x, y, 1, glyph, if selected { BG } else { fg });
            }
            let caption = if let Some(i) = self.inspection {
                let s = &self.history[i];
                let value = s.values[col].map_or("—".into(), |n| {
                    if col == 2 { uptime(n) } else { n.to_string() }
                });
                format!("{}  {value}", clock(&s.at))
            } else if col == 0 {
                let count = self.history.len() - start;
                if count == 1 {
                    "1 read".into()
                } else {
                    format!("{count} reads · [ ] Inspect")
                }
            } else {
                String::new()
            };
            if !caption.is_empty() && (self.inspection.is_some() || r.width >= 28) {
                line(f, r.x + 2, y - 1, r.width - 4, &caption, DIM);
            }
        }
    }

    pub fn load(&mut self, mut data: DashboardData) {
        self.observe(&data);
        if let Some(resources) = data.resources.as_mut() {
            self.overview.append(resources);
        } else {
            self.overview = Default::default();
        }
        let id = self
            .data
            .rows
            .get(self.cursor)
            .map(|s| s.service_id.clone());
        let focused = self.incidents;
        let incident = self
            .incident_row()
            .map(|e| (e.service_id.clone(), e.at.clone(), e.kind.clone()));
        self.runtime = std::mem::take(&mut data.runtime)
            .into_iter()
            .map(|r| (r.service_id.clone(), r))
            .collect();
        self.data = data;
        self.cursor = 0;
        if let Some(s) = id {
            self.select(&s)
        }
        self.incident = self
            .events()
            .iter()
            .position(|e| {
                incident
                    .as_ref()
                    .is_some_and(|(s, t, k)| e.service_id == *s && e.at == *t && e.kind == *k)
            })
            .unwrap_or(0);
        self.incidents = (focused || self.overview.section == 7) && !self.events().is_empty();
        self.hits.clear();
    }
    fn events(&self) -> &[Incident] {
        self.data.incidents.as_deref().unwrap_or_default()
    }
    fn incident_row(&self) -> Option<&Incident> {
        self.events().get(self.incident)
    }
    pub fn select(&mut self, id: &str) {
        if let Some(i) = self.data.rows.iter().position(|s| s.service_id == id) {
            self.cursor = i;
            self.incidents = self.overview.section == 7 && !self.events().is_empty();
            self.hits.clear();
        }
    }
    pub fn selected(&self) -> Option<&str> {
        if self.data.resources.is_some()
            && !self.incident_history
            && matches!(self.overview.section, 5 | 7)
        {
            return self.monitor_selected();
        }
        if self.overview.section == 3 {
            return None;
        }
        if self.incidents || self.overview.section == 7 {
            return self.incident_row().map(|e| e.service_id.as_str());
        }
        self.data
            .rows
            .get(self.cursor)
            .map(|s| s.service_id.as_str())
    }
    fn value(&self, id: &str) -> Option<u64> {
        self.runtime.get(id).and_then(|v| {
            if self.restarts {
                v.restart_count
            } else {
                v.uptime_ms
            }
        })
    }
    /// Return shortcuts for the same mode that will handle the next key.
    pub fn controls(&self) -> &'static [(&'static str, KeyCode)] {
        use KeyCode::*;
        if self.data.resources.is_none() {
            return &[
                ("↓ Select", Down),
                ("↵ Inspect", Enter),
                ("t Metric", Char('t')),
                ("Tab Incidents", Tab),
            ];
        }
        match self.overview.section {
            3 => &[
                ("↓ Device", Down),
                ("↵ Storage", Enter),
                ("v Overview", Char('v')),
            ],
            5 => &[
                ("↓ Select", Down),
                ("↵ Inspect", Enter),
                ("v Overview", Char('v')),
            ],
            7 => &[
                ("↓ Select", Down),
                ("↵ Inspect", Enter),
                ("v Overview", Char('v')),
            ],
            _ => &[
                ("↓ Select", Down),
                ("↵ Inspect", Enter),
                ("t Range", Char('t')),
                ("o Sort", Char('o')),
            ],
        }
    }

    pub fn input(&mut self, event: Event) -> Option<String> {
        if matches!(event, Event::Resize(..)) {
            self.overview.plots.clear();
            self.hits.clear();
            self.list = Rect::default();
            self.feed = Rect::default();
            return None;
        }
        if self.data.resources.is_some() && self.monitor_input(&event) {
            return None;
        }
        if self.data.resources.is_some() && self.overview_input(&event) {
            return None;
        }
        let mut cmd = key(&event);
        if let Event::Mouse(m) = event {
            match m.kind {
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                    if self.feed.contains((m.column, m.row).into()) && !self.events().is_empty() {
                        self.incidents = true;
                    } else if self.list.contains((m.column, m.row).into()) {
                        self.incidents = false;
                    } else {
                        return None;
                    }
                    cmd = Some(if m.kind == MouseEventKind::ScrollUp {
                        KeyCode::Up
                    } else {
                        KeyCode::Down
                    });
                }
                _ => match pointer(&event, &self.hits)? {
                    Hit::MonitorFilter
                    | Hit::IncidentHistory
                    | Hit::Threshold
                    | Hit::Device(_)
                    | Hit::Section(_)
                    | Hit::Range(_)
                    | Hit::Sort(_)
                    | Hit::Chart(_) => return None,
                    Hit::Sample(i) => {
                        self.inspection = if self.inspection == Some(i) {
                            None
                        } else {
                            Some(i)
                        }
                    }
                    Hit::Row(i) => {
                        self.cursor = i;
                        self.incidents = false;
                    }
                    Hit::Incident(i) => {
                        self.incident = i;
                        self.incidents = true;
                    }
                    Hit::Open => cmd = Some(KeyCode::Enter),
                    Hit::Focus => cmd = Some(KeyCode::Tab),
                    Hit::Metric => cmd = Some(KeyCode::Char('t')),
                },
            }
        }
        if let Some(k) = cmd {
            use KeyCode::*;
            match k {
                Enter => {
                    return self
                        .selected()
                        .filter(|id| self.data.rows.iter().any(|s| s.service_id == *id))
                        .map(str::to_owned);
                }
                Tab | BackTab => self.incidents = !self.incidents && !self.events().is_empty(),
                Char('[') if !self.history.is_empty() => {
                    self.inspection = Some(
                        self.inspection
                            .unwrap_or(self.history.len())
                            .saturating_sub(1),
                    )
                }
                Char(']') => {
                    self.inspection = self
                        .inspection
                        .map(|i| i + 1)
                        .filter(|&i| i < self.history.len())
                }
                Char('t') | Left | Right => self.restarts = !self.restarts,
                _ if self.incidents => {
                    self.incident = moved(self.incident, k, self.events().len(), self.feed_capacity)
                }
                _ => self.cursor = moved(self.cursor, k, self.data.rows.len(), self.capacity),
            }
        }
        self.hits.clear();
        None
    }
    pub fn draw(&mut self, f: &mut Frame<'_>, r: Rect) {
        self.hits.clear();
        self.list = Rect::default();
        self.feed = Rect::default();
        if !ready(f, r) {
            return;
        }
        if self.data.resources.is_some() {
            let body = self.sections(f, r);
            if self.incident_history {
                self.draw_alerts(f, body);
            } else if matches!(self.overview.section, 3 | 5 | 7) {
                self.draw_monitor(f, body);
            } else {
                self.draw_overview(f, body);
            }
            return;
        }
        self.draw_health(f, r);
    }
    fn draw_health(&mut self, f: &mut Frame<'_>, r: Rect) {
        let d = &self.data;
        let n = d.rows.len();
        let up = d.rows.iter().filter(|s| s.running == "yes").count();
        let ok = d
            .rows
            .iter()
            .filter(|s| s.health_status == "healthy")
            .count();
        let bad = d
            .rows
            .iter()
            .filter(|s| s.health_status == "unhealthy")
            .count();
        let seen = d
            .rows
            .iter()
            .filter(|s| self.runtime.contains_key(&s.service_id))
            .count();
        let coverage = if seen < n { AMBER } else { CYAN };
        line(f, r.x + 1, r.y, 15, "Dashboard", CYAN);
        line(
            f,
            r.x + 15,
            r.y,
            r.width - 38,
            &format!(
                "Runtime {seen}/{n}  {}",
                if seen < n { "· Partial" } else { "" }
            ),
            coverage,
        );
        let time = if d.observed_at.is_empty() {
            "No observation".to_string()
        } else {
            format!("{} UTC", clock(&d.observed_at))
        };
        line(f, r.right() - 21, r.y, 20, &time, DIM);
        let height = if r.height >= 29 {
            6
        } else if r.height >= 26 {
            5
        } else {
            4
        };
        let w = r.width / 4;
        let areas: [Rect; 4] = std::array::from_fn(|i| {
            Rect::new(
                r.x + i as u16 * w,
                r.y + 1,
                if i == 3 { r.width - w * 3 } else { w },
                height,
            )
        });
        tile(
            f,
            areas[0],
            "Running",
            format!("{up} / {n}"),
            &format!(
                "{} stopped",
                d.rows.iter().filter(|s| s.running == "no").count()
            ),
            CYAN,
        );
        tile(
            f,
            areas[1],
            "Healthy",
            if ok + bad == 0 {
                "No data".into()
            } else {
                format!("{ok} / {n}")
            },
            &if ok + bad == 0 {
                format!("{n} unknown")
            } else if n > ok + bad && areas[1].width >= 32 {
                format!("{bad} unhealthy · {} unknown", n - ok - bad)
            } else if n > ok + bad && bad == 0 {
                format!("{} unknown", n - ok - bad)
            } else {
                format!("{bad} unhealthy")
            },
            if bad > 0 {
                AMBER
            } else if ok == 0 {
                DIM
            } else {
                GREEN
            },
        );
        tile(
            f,
            areas[2],
            "Core uptime",
            d.core_uptime_ms.map_or("Unknown".into(), uptime),
            "Workspace",
            LAV,
        );
        tile(
            f,
            areas[3],
            "Operations",
            d.active_operations
                .map_or("Unknown".into(), |n| n.to_string()),
            "Active",
            AMBER,
        );
        if height == 5 {
            for (i, count, c) in [(0, up, CYAN), (1, ok, GREEN)] {
                if i == 1 && ok + bad == 0 {
                    continue;
                }
                let a = areas[i];
                meter(
                    f,
                    a.x + 2,
                    a.y + 3,
                    (a.width - 4).min(24),
                    count as u64,
                    n as u64,
                    c,
                );
            }
        }
        let y = r.y + height + 1;
        let h = r.bottom() - y - 1;
        let left = (u32::from(r.width) * 3 / 5) as u16;
        self.list = Rect::new(r.x, y, left, h);
        let side = Rect::new(r.x + left + 1, y, r.width - left - 1, h);
        let sh = if h >= 24 {
            11
        } else if h >= 18 {
            8
        } else {
            6
        };
        let chart = if side.width >= 44 && h >= sh + 9 && !d.checks.is_empty() {
            (d.checks.len().min(25) as u16 + 4).min(h - sh - 4)
        } else {
            0
        };
        let summary = if h - chart >= 26 && side.width >= 46 && n > 0 {
            8
        } else {
            0
        };
        let feed_y = y + sh + summary + chart;
        self.feed = Rect::new(side.x, feed_y, side.width, side.bottom() - feed_y);
        if chart > 0 {
            check_panel(
                f,
                Rect::new(side.x, y + sh + summary, side.width, chart),
                &d.checks,
            );
        }
        if summary != 0 {
            let overview = Rect::new(side.x, y + sh, side.width, summary);
            coverage_panel(f, overview, &d.rows);
        }
        let first = Rect::new(side.x, y, side.width, sh);
        pane(
            f,
            self.list,
            &format!("Services · {n}"),
            CYAN,
            !self.incidents,
        );
        let metric = if self.restarts {
            " t Restarts ⇄ "
        } else {
            " t Uptime ⇄ "
        };
        self.hits.push((
            button(f, self.list.right() - 17, y + 1, metric, false),
            Hit::Metric,
        ));
        line(f, r.x + 2, y + 1, 19, "Service", DIM);
        let max = d
            .rows
            .iter()
            .filter_map(|s| self.value(&s.service_id))
            .max()
            .unwrap_or(0);
        let space = h - 4;
        let stride = if n > 0
            && n <= usize::from(space / 2)
            && d.rows
                .iter()
                .any(|s| !s.display_name.is_empty() && s.display_name != s.service_id)
        {
            2
        } else {
            1
        };
        let cap = usize::from(space / stride);
        self.capacity = cap;
        let start = window(self.cursor, n, cap);
        let state_col = left >= 58;
        let show_http = ok + bad == 0 && !d.checks.is_empty();
        let health_col = left >= 76;
        let update_col = left >= 106;
        let columns =
            12 * u16::from(state_col) + 14 * u16::from(health_col) + 18 * u16::from(update_col);
        let bars = (left - columns - 33).clamp(6, 24);
        let meter_x = self.list.right() - 14 - bars;
        let name_end = meter_x - columns;
        let state_x = name_end;
        let health_x = state_x + 12;
        let update_x = health_x + 14;
        if state_col {
            line(f, state_x, y + 1, 11, "State", DIM);
        }
        if health_col {
            line(
                f,
                health_x,
                y + 1,
                13,
                if show_http { "Last HTTP" } else { "Health" },
                DIM,
            );
        }
        if update_col {
            line(f, update_x, y + 1, 17, "Update", DIM);
        }
        if n == 0 {
            line(f, r.x + 2, y + 3, left - 4, "No services returned", DIM)
        }
        for (i, s) in d.rows.iter().enumerate().skip(start).take(cap) {
            let yy = y + 2 + (i - start) as u16 * stride;
            let area = Rect::new(r.x + 1, yy, left - 2, stride);
            self.hits.push((area, Hit::Row(i)));
            let active = self.selected() == Some(&s.service_id);
            if active {
                f.buffer_mut().set_style(area, Style::new().bg(FOCUS));
                line(f, r.x + 1, yy, 1, "▎", CYAN);
            }
            let (glyph, c) = health(&s.health_status);
            let (status, color) = state(&s.running);
            line(f, r.x + 2, yy, 1, &glyph.to_string(), c);
            let name_width = name_end - r.x - 5;
            line(
                f,
                r.x + 4,
                yy,
                name_width,
                &s.service_id,
                if active { CYAN } else { INK },
            );
            if active {
                f.buffer_mut()
                    .set_style(Rect::new(r.x + 4, yy, name_width, 1), Style::new().bold());
            }
            if stride == 2 && s.display_name != s.service_id {
                line(f, r.x + 4, yy + 1, name_width, &s.display_name, DIM);
            }
            if state_col {
                line(f, state_x, yy, 11, status, color);
            }
            if health_col && show_http {
                if let Some(check) = d.checks.iter().find(|row| row.service_id == s.service_id) {
                    let (label, color) = if check.last_passed {
                        ("Pass", GREEN)
                    } else {
                        ("Fail", RED)
                    };
                    line(
                        f,
                        health_x,
                        yy,
                        13,
                        &format!("{label} {}ms", check.last_ms),
                        color,
                    );
                } else {
                    line(f, health_x, yy, 13, "—", DIM);
                }
            } else if health_col {
                let label = match s.health_status.as_str() {
                    "healthy" => "Healthy",
                    "unhealthy" => "Unhealthy",
                    _ => "Unknown",
                };
                line(f, health_x, yy, 13, label, c);
            }
            if update_col {
                let label = s.update_status.replace('_', " ");
                line(
                    f,
                    update_x,
                    yy,
                    17,
                    if label.is_empty() { "Unknown" } else { &label },
                    DIM,
                );
            }
            if let Some(v) = self.value(&s.service_id) {
                meter(
                    f,
                    meter_x,
                    yy,
                    bars,
                    v,
                    max,
                    if self.restarts { LAV } else { CYAN },
                );
                let label = if self.restarts {
                    v.to_string()
                } else {
                    uptime(v)
                };
                line(f, meter_x + bars + 1, yy, 11, &format!("{label:>11}"), INK)
            } else {
                line(f, meter_x + bars + 1, yy, 11, "          —", DIM)
            }
        }
        let scale = if self.restarts { "Restarts" } else { "Uptime" };
        line(
            f,
            r.x + 2,
            self.list.bottom() - 2,
            left - 4,
            &format!(
                "{}–{} / {n}   ·   {scale} relative to peak",
                (start + 1).min(n),
                (start + cap).min(n)
            ),
            DIM,
        );
        panel(f, first, "Selected", LAV, false);
        let x = first.x + 2;
        let width = first.width - 4;
        if let Some(id) = self.selected() {
            line(f, x, y + 1, width, id, CYAN);
            f.buffer_mut()
                .set_style(Rect::new(x, y + 1, width, 1), Style::new().bold());
            if let Some(row) = d.rows.iter().find(|s| s.service_id == id) {
                line(
                    f,
                    x,
                    y + 2,
                    width,
                    &format!(
                        "{} · Health {}",
                        state(&row.running).0,
                        if row.health_status.is_empty() {
                            "unknown"
                        } else {
                            &row.health_status
                        }
                    ),
                    health(&row.health_status).1,
                );
            }
            let rt = self.runtime.get(id);
            let up = rt
                .and_then(|m| m.uptime_ms)
                .map_or("Unknown".into(), uptime);
            let restart = rt
                .and_then(|m| m.restart_count)
                .map_or("Unknown".into(), |n| n.to_string());
            line(f, x, y + 3, width, &format!("Uptime    {up}"), INK);
            line(f, x, y + 4, width, &format!("Restarts  {restart}"), INK);
            if sh >= 8
                && let Some(row) = d.rows.iter().find(|s| s.service_id == id)
            {
                let known = |v: &str| {
                    if v.is_empty() {
                        "Unknown".to_string()
                    } else {
                        v.replace('_', " ")
                    }
                };
                line(f, x, y + 5, width, &row.display_name, DIM);
                line(
                    f,
                    x,
                    y + 6,
                    width,
                    &format!("Update    {}", known(&row.update_status)),
                    DIM,
                );
                if sh >= 11 {
                    line(
                        f,
                        x,
                        y + 8,
                        width,
                        &format!("Installed    {}", known(&row.installed)),
                        INK,
                    );
                    line(
                        f,
                        x,
                        y + 9,
                        width,
                        &format!("Configured   {}", known(&row.configured)),
                        INK,
                    );
                }
            }
        } else {
            line(f, x, y + 2, width, "No selection", DIM);
        }
        let feed = self.feed;
        let events = self.data.incidents.as_deref().unwrap_or_default();
        pane(f, feed, "Recent incidents", CYAN, self.incidents);
        self.feed_capacity = ((feed.height - 2) / 2) as usize;
        if events.is_empty() {
            line(
                f,
                x,
                feed.y + 1,
                width,
                if d.incidents.is_none() {
                    "Not reported"
                } else {
                    "None reported"
                },
                DIM,
            );
        }
        let start = window(self.incident, events.len(), self.feed_capacity);
        for (i, e) in events
            .iter()
            .enumerate()
            .skip(start)
            .take(self.feed_capacity)
        {
            let yy = feed.y + 1 + 2 * (i - start) as u16;
            let area = Rect::new(x - 1, yy, width + 2, 2);
            f.buffer_mut().set_style(
                area,
                Style::new().bg(if self.incidents && i == self.incident {
                    FOCUS
                } else {
                    PANEL
                }),
            );
            line(
                f,
                x,
                yy,
                width,
                &format!("{}   {}", clock(&e.at), e.service_id),
                INK,
            );
            line(f, x, yy + 1, width, &e.kind.replace('_', " "), AMBER);
            self.hits.push((area, Hit::Incident(i)));
        }
        let y = r.bottom() - 1;
        self.hits
            .push((button(f, r.x + 1, y, " ↵ Open ", true), Hit::Open));
        self.hits
            .push((button(f, r.x + 11, y, " t Metric ", false), Hit::Metric));
        self.hits.push((
            button(
                f,
                r.x + 23,
                y,
                if self.data.resources.is_some() {
                    " i Incidents "
                } else {
                    " Tab Incidents "
                },
                false,
            ),
            Hit::Focus,
        ));
        line(
            f,
            r.x + 40,
            y,
            r.width - 41,
            "↑ ↓ Select   PgUp PgDn   ● Health",
            DIM,
        );
        if height > 5 && !self.history.is_empty() {
            self.plots(f, areas)
        }
    }
}
