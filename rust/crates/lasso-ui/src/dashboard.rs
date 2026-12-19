use super::*;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy)]
enum Hit {
    Sample(usize),
    Row(usize),
    Incident(usize),
    Metric,
    Open,
    Focus,
}
#[derive(Default)]
pub struct Dashboard {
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
fn tile(f: &mut Frame<'_>, r: Rect, title: &str, value: String, caption: &str, c: Color) {
    panel(f, r, title, c, false);
    line(f, r.x + 2, r.y + 1, r.width - 4, &value, c);
    line(f, r.x + 2, r.y + 2, r.width - 4, caption, DIM);
}
fn clock(at: &str) -> &str {
    at.get(11..19).unwrap_or(at)
}

struct Sample {
    at: String,
    values: [Option<u64>; 4],
}

impl Dashboard {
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
            values: [
                Some(data.rows.iter().filter(|s| s.running == "yes").count() as u64),
                Some(
                    data.rows
                        .iter()
                        .filter(|s| s.health_status == "healthy")
                        .count() as u64,
                ),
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
            let rows = r.height - 5;
            let end = r.bottom() - 3;
            let max = self
                .history
                .iter()
                .skip(start)
                .filter_map(|s| s.values[col])
                .max()
                .unwrap_or(0)
                .max(1);
            for y in r.y + 3..=end {
                line(
                    f,
                    r.x + 2,
                    y,
                    r.width - 4,
                    &"·".repeat((r.width - 4) as usize),
                    LINE,
                );
            }
            for (i, sample) in self.history.iter().enumerate().skip(start) {
                let x = r.right() - 2 - (self.history.len() - i) as u16;
                let area = Rect::new(x, r.y + 3, 1, rows);
                self.hits.push((area, Hit::Sample(i)));
                if self.inspection == Some(i) {
                    f.buffer_mut().set_style(area, Style::new().bg(FOCUS))
                }
                let Some(value) = sample.values[col] else {
                    line(f, x, end, 1, "?", DIM);
                    continue;
                };
                if value == 0 {
                    line(f, x, end, 1, "─", c);
                    continue;
                }
                let ticks = (value as u128 * rows as u128 * 8 / max as u128).max(1) as u16;
                for step in 0..ticks.div_ceil(8) {
                    let glyph = ["", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"]
                        [(ticks - step * 8).min(8) as usize];
                    line(
                        f,
                        x,
                        end - step,
                        1,
                        glyph,
                        if self.inspection == Some(i) { INK } else { c },
                    );
                }
            }
            let caption = if let Some(i) = self.inspection {
                let s = &self.history[i];
                let value = s.values[col].map_or("—".into(), |n| {
                    if col == 2 { uptime(n) } else { n.to_string() }
                });
                format!("{}  {value}", clock(&s.at))
            } else {
                format!("{} reads · [ ]", self.history.len() - start)
            };
            line(f, r.x + 2, end + 1, r.width - 4, &caption, DIM);
        }
    }

    pub fn load(&mut self, mut data: DashboardData) {
        self.observe(&data);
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
        self.incidents = focused && !self.events().is_empty();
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
            self.incidents = false;
            self.hits.clear();
        }
    }
    pub fn selected(&self) -> Option<&str> {
        if self.incidents {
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
    pub fn input(&mut self, event: Event) -> Option<String> {
        if matches!(event, Event::Resize(..)) {
            self.hits.clear();
            self.list = Rect::default();
            self.feed = Rect::default();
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
        let height = if r.height >= 29 && self.history.len() > 1 {
            (r.height / 3).min(13)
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
            "Services",
            CYAN,
        );
        tile(
            f,
            areas[1],
            "Healthy",
            format!("{ok} / {n}"),
            &format!("{bad} unhealthy"),
            if bad > 0 { AMBER } else { GREEN },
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
                let a = areas[i];
                bar(f, a.x + 2, a.y + 3, a.width - 4, count as u64, n as u64, c);
            }
        }
        let y = r.y + height + 1;
        let h = r.bottom() - y - 1;
        let left = (u32::from(r.width) * 3 / 5) as u16;
        self.list = Rect::new(r.x, y, left, h);
        let side = Rect::new(r.x + left + 1, y, r.width - left - 1, h);
        let sh = if h >= 18 { 8 } else { 6 };
        self.feed = Rect::new(side.x, y + sh, side.width, h - sh);
        let first = Rect::new(side.x, y, side.width, sh);
        panel(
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
        let cap = (h - 4) as usize;
        self.capacity = cap;
        let start = window(self.cursor, n, cap);
        let name_width = (left / 3).clamp(16, 35);
        let bars = left - name_width - 16;
        if n == 0 {
            line(f, r.x + 2, y + 3, left - 4, "No services returned", DIM)
        }
        for (i, s) in d.rows.iter().enumerate().skip(start).take(cap) {
            let yy = y + 2 + (i - start) as u16;
            let area = Rect::new(r.x + 1, yy, left - 2, 1);
            self.hits.push((area, Hit::Row(i)));
            let active = self.selected() == Some(&s.service_id);
            f.buffer_mut()
                .set_style(area, Style::new().bg(if active { FOCUS } else { PANEL }));
            let (glyph, c) = health(&s.health_status);
            line(f, r.x + 2, yy, 1, &glyph.to_string(), c);
            line(
                f,
                r.x + 4,
                yy,
                name_width - 2,
                &s.service_id,
                if active { CYAN } else { INK },
            );
            let x = r.x + name_width + 3;
            if let Some(v) = self.value(&s.service_id) {
                bar(
                    f,
                    x,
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
                line(f, x + bars + 1, yy, 10, &format!("{label:>10}"), INK)
            } else {
                line(f, x + bars + 1, yy, 10, "   Unknown", DIM)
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
            if let Some(row) = d.rows.iter().find(|s| s.service_id == id) {
                line(
                    f,
                    x,
                    y + 2,
                    width,
                    &format!("Running {} · {}", row.running, row.health_status),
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
                line(f, x, y + 5, width, &row.display_name, DIM);
                line(
                    f,
                    x,
                    y + 6,
                    width,
                    &format!("Update    {}", row.update_status),
                    DIM,
                )
            }
        } else {
            line(f, x, y + 2, width, "No selection", DIM);
        }
        let feed = self.feed;
        let events = self.data.incidents.as_deref().unwrap_or_default();
        panel(f, feed, "Recent incidents", CYAN, self.incidents);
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
        self.hits
            .push((button(f, r.x + 23, y, " Tab Incidents ", false), Hit::Focus));
        line(
            f,
            r.x + 40,
            y,
            r.width - 41,
            "↑ ↓ Select   PgUp PgDn   ● Health",
            DIM,
        );
        if height > 5 {
            self.plots(f, areas)
        }
    }
}
