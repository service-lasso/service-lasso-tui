use super::{
    Action, Hit, Row, Sort, Stack, Viewport,
    visual::{RuntimeRow, uptime},
};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Clear, Paragraph},
};

const BG: Color = Color::Rgb(9, 16, 23);
const PANEL: Color = Color::Rgb(14, 24, 34);
const FOCUS: Color = Color::Rgb(21, 56, 63);
const LINE: Color = Color::Rgb(45, 67, 85);
const INK: Color = Color::Rgb(194, 211, 224);
const DIM: Color = Color::Rgb(132, 156, 178);
const CYAN: Color = Color::Rgb(77, 225, 210);
const GREEN: Color = Color::Rgb(99, 222, 159);
const AMBER: Color = Color::Rgb(255, 189, 86);
const RED: Color = Color::Rgb(255, 108, 118);
const LAV: Color = Color::Rgb(184, 156, 255);

fn state(value: &str) -> Color {
    match value {
        "yes" | "healthy" | "latest" | "installed" => GREEN,
        "unhealthy" | "check_failed" | "install_failed" => RED,
        "update_available" | "installing" | "no" => AMBER,
        "unknown" | "not_configured" | "not_checked" | "unavailable" => DIM,
        _ => LAV,
    }
}
fn clean(s: &str) -> String {
    s.replace(
        |c: char| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'),
        " ",
    )
}
fn text(f: &mut Frame<'_>, r: Rect, s: &str, color: Color) {
    if r.is_empty() {
        return;
    }
    let s = clean(s);
    let clipped = Line::raw(&s).width() > r.width as usize;
    let limit = r.width - u16::from(clipped);
    f.buffer_mut()
        .set_stringn(r.x, r.y, &s, limit as usize, Style::new().fg(color));
    if clipped {
        f.buffer_mut()[(r.right() - 1, r.y)]
            .set_symbol("…")
            .set_fg(color);
    }
}
fn pane(f: &mut Frame<'_>, r: Rect, title: &str, active: bool) {
    let c = if active { CYAN } else { LINE };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if active { CYAN } else { LINE })
        .bg(PANEL)
        .title(format!(" {title} ").fg(c));
    f.render_widget(block, r)
}
fn count(n: Option<u32>) -> String {
    n.map_or_else(|| "unknown".into(), |n| n.to_string())
}
fn field(lines: &mut Vec<(String, Color)>, width: u16, s: &str, color: Color) {
    let mut line = String::new();
    let mut current = 0;
    for c in clean(s).chars() {
        let next = Span::raw(c.encode_utf8(&mut [0; 4]) as &str).width();
        if current + next > width as usize {
            lines.push((std::mem::take(&mut line), color));
            current = 0
        }
        line.push(c);
        current += next;
    }
    lines.push((line, color));
}
fn inspector(
    row: &Row,
    width: u16,
    runtime: Option<&RuntimeRow>,
    port: Option<u16>,
    consumer: Option<&super::visual::Consumer>,
) -> Vec<(String, Color)> {
    let mut lines = Vec::new();
    if !row.display_name.is_empty() && row.display_name != row.service_id {
        field(&mut lines, width, &row.display_name, INK)
    }
    lines.push((String::new(), DIM));
    field(
        &mut lines,
        width,
        &format!(
            "Port alloc {}",
            port.map_or("—".into(), |port| port.to_string())
        ),
        DIM,
    );
    for (label, value) in [
        ("Host", None),
        (
            "CPU",
            consumer.and_then(|c| c.cpu).map(|v| format!("{v:.1}%")),
        ),
        (
            "Memory",
            consumer.and_then(|c| c.mib).map(|v| format!("{v} MiB")),
        ),
    ] {
        field(
            &mut lines,
            width,
            &format!("{label:<11}{}", value.as_deref().unwrap_or("—")),
            DIM,
        );
    }
    if let Some(rt) = runtime {
        field(
            &mut lines,
            width,
            &format!(
                "Uptime     {}",
                rt.uptime_ms.map_or("unknown".into(), uptime)
            ),
            CYAN,
        );
        field(
            &mut lines,
            width,
            &format!(
                "Restarts   {}",
                rt.restart_count.map_or("unknown".into(), |n| n.to_string())
            ),
            LAV,
        );
    }
    for (key, value) in [
        ("Installed", &row.installed),
        ("Configured", &row.configured),
        ("Running", &row.running),
        ("Health", &row.health_status),
        ("Update", &row.update_status),
    ] {
        field(
            &mut lines,
            width,
            &format!("{key:<11}{value}"),
            state(value),
        )
    }
    lines.push((String::new(), DIM));
    for (key, n) in [("Unread", row.inbox_unread), ("Pending", row.queue_pending)] {
        lines.push((
            format!("{key:<11}{}", count(n)),
            if n.is_some_and(|x| x > 0) { LAV } else { DIM },
        ))
    }
    if !row.description.is_empty() {
        lines.push((String::new(), DIM));
        field(&mut lines, width, &row.description, INK)
    }
    lines.push((String::new(), DIM));
    lines.push((format!("Capabilities · {}", row.capability_ids.len()), CYAN));
    for value in &row.capability_ids {
        field(&mut lines, width, value, DIM)
    }
    lines
}

impl Stack {
    fn button(&mut self, f: &mut Frame<'_>, x: u16, y: u16, label: &str, hit: Hit) {
        let rect = Rect::new(x, y, Line::raw(label).width() as u16, 1);
        text(f, rect, label, CYAN);
        self.viewport.hits.push((rect, hit));
    }

    fn header(&self, f: &mut Frame<'_>, r: Rect) {
        let x = r.x;
        let y = r.y;
        let w = r.width;
        f.buffer_mut()
            .set_style(Rect::new(x, y, w, 1), Style::new().bg(PANEL));
        f.render_widget(
            Paragraph::new(" SL ").fg(BG).bg(CYAN).bold(),
            Rect::new(x + 1, y, 4, 1),
        );
        text(f, Rect::new(x + 6, y, 15, 1), "Service Lasso", INK);
        text(f, Rect::new(x + 22, y, 17, 1), "Stack › Services", CYAN);
        let (badge, color) = if self.demo {
            ("[ DEMO · READ ONLY ]", LAV)
        } else {
            ("[ CORE · READ ONLY ]", DIM)
        };
        text(f, Rect::new(r.right() - 21, y, 20, 1), badge, color);
        let (status, color) = if self.failure.is_some() {
            if self.rows.is_empty() {
                ("Unavailable", RED)
            } else {
                ("Stale", AMBER)
            }
        } else if self.fetching {
            if self.last_success.is_some() {
                ("Refreshing", CYAN)
            } else {
                ("Loading", CYAN)
            }
        } else if self.rows.is_empty() {
            ("Empty", DIM)
        } else if self.partial {
            ("Partial", AMBER)
        } else if self.demo {
            ("Fixture", LAV)
        } else if self.paused {
            ("Snapshot", AMBER)
        } else {
            ("Current", GREEN)
        };
        let suffix = if self.paused {
            " · Paused"
        } else if self.fetching && self.failure.is_some() {
            " · Retry"
        } else {
            ""
        };
        text(
            f,
            Rect::new(x + 1, y + 1, 22, 1),
            &format!("● {status}{suffix}"),
            color,
        );
        let last = self.last_success.as_deref().unwrap_or("—");
        let time = format!("Last success  {last}");
        let tw = (Line::raw(&time).width() as u16).min(w - 38);
        text(
            f,
            Rect::new(x + 24, y + 1, w - 26 - tw, 1),
            &self.endpoint,
            INK,
        );
        text(f, Rect::new(r.right() - tw - 1, y + 1, tw, 1), &time, DIM);
        if let Some(error) = &self.failure {
            text(f, Rect::new(x + 1, y + 2, w - 2, 1), error, AMBER);
        } else {
            let n = self.rows.len();
            let running = self.rows.iter().filter(|s| s.running == "yes").count();
            let ok = self
                .rows
                .iter()
                .filter(|s| s.health_status == "healthy")
                .count();
            let bad = self
                .rows
                .iter()
                .filter(|s| s.health_status == "unhealthy")
                .count();
            let unknown = n - ok - bad;
            let mut at = x + 1;
            for (label, c) in [
                (format!("{n} total"), DIM),
                (format!("{running} running"), INK),
                (format!("● {ok} healthy"), GREEN),
                (format!("▲ {bad} unhealthy"), RED),
                (format!("○ {unknown} unrated"), DIM),
            ] {
                if at >= r.right() - 1 {
                    break;
                }
                text(f, Rect::new(at, y + 2, r.right() - at - 1, 1), &label, c);
                at += Line::raw(label).width() as u16 + 2;
            }
        }
    }

    fn table(&mut self, f: &mut Frame<'_>, r: Rect, embedded: bool) {
        let x = r.x + 2;
        let y = r.y + 1;
        let w = r.width - 4;
        let len = self.visible.len();
        let page = self.viewport.page;
        self.first = self
            .first
            .min(self.cursor)
            .min(len.saturating_sub(page))
            .max((self.cursor + 1).saturating_sub(page));
        let title = if !self.marked.is_empty() {
            format!("{} marked · b Review", self.marked.len())
        } else if embedded && len > page {
            format!(
                "{} {}–{}/{len}",
                if self.favorites_only {
                    "Favourites"
                } else {
                    "Services"
                },
                self.first + 1,
                self.first + page
            )
        } else if self.query.is_empty() {
            format!(
                "{} · {len}",
                if self.favorites_only {
                    "Favourites"
                } else {
                    "Services"
                }
            )
        } else {
            format!("Services · {len}/{}", self.rows.len())
        };
        pane(f, r, &title, !self.details);
        self.button(f, r.right() - 12, r.y, " / Filter ", Hit::Filter);
        if len == 0 {
            let msg = if self.favorites_only && self.query.is_empty() {
                "No session favourites · * pins a service"
            } else if !self.rows.is_empty() {
                "No matches · Esc clears filter"
            } else if self.failure.is_some() {
                "Inventory unavailable · F5 retry"
            } else if self.fetching {
                "Loading inventory…"
            } else {
                "No services returned"
            };
            text(f, Rect::new(x, r.y + r.height / 2, w, 1), msg, DIM);
            return;
        }
        // Match the lab's dense columns. The operator DTO does not report
        // process CPU, memory or a service listener: absence is never zero.
        let mut columns = vec![("Service", 12u16), ("Status", 12)];
        if r.width >= 57 {
            columns.push(("Port", 7));
        }
        columns.extend([("CPU", 7), ("MiB", 6)]);
        if r.width >= 49 {
            columns.push(("Uptime", 8));
        }
        let mut extra = w.saturating_sub(columns.iter().map(|c| c.1).sum::<u16>());
        for (name, width) in &mut columns {
            let add = match *name {
                "CPU" if extra >= 6 => extra.min(13),
                "MiB" if extra >= 5 => extra.min(10),
                _ => 0,
            };
            *width += add;
            extra -= add;
        }
        let count = columns.len();
        for (i, (_, width)) in columns.iter_mut().enumerate() {
            let add = extra / (count - i) as u16;
            *width += add;
            extra -= add;
        }
        let mut dx = x;
        for &(label, width) in &columns {
            let sort = match label {
                "Service" => Sort::Name,
                "Status" => Sort::Health,
                "Port" => Sort::Port,
                "CPU" => Sort::Cpu,
                "MiB" => Sort::Memory,
                _ => Sort::Uptime,
            };
            let active = self.sort == sort;
            let title = format!(
                "{label}{}",
                if active && self.descending {
                    " ↓"
                } else if active {
                    " ↑"
                } else {
                    ""
                }
            );
            let rect = Rect::new(dx, y, width, 1);
            text(f, rect, &title, if active { CYAN } else { DIM });
            self.viewport.hits.push((rect, Hit::SortColumn(sort)));
            dx += width;
        }
        for (i, &idx) in self.visible.iter().enumerate().skip(self.first).take(page) {
            let row = &self.rows[idx];
            let dy = y + 1 + (i - self.first) as u16;
            let hit = Rect::new(x - 1, dy, r.width - 2, 1);
            self.viewport.hits.push((hit, Hit::Select(i)));
            self.viewport
                .hits
                .push((Rect::new(hit.x, hit.y, 2, 1), Hit::Mark(i)));
            let active = i == self.cursor;
            if active {
                f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
            }
            let marker = if self.marked.contains(&row.service_id) {
                "✓"
            } else if active {
                "›"
            } else {
                " "
            };
            let name = format!(
                "{marker}{} {}",
                if !embedded && self.stars.contains(&row.service_id) {
                    "★"
                } else {
                    ""
                },
                row.service_id
            );
            let (status, color) = match (row.running.as_str(), row.health_status.as_str()) {
                ("no", _) => ("○ stopped", DIM),
                ("yes", "healthy") => ("● healthy", GREEN),
                ("yes", "unhealthy") if self.demo => ("▲ degraded", AMBER),
                ("yes", "unhealthy") => ("▲ unhealthy", AMBER),
                ("yes", _) => ("● running", CYAN),
                _ => ("◆ unknown", DIM),
            };
            let port = self
                .ports
                .get(&row.service_id)
                .map_or("—".into(), |port| port.to_string());
            let duration = self
                .runtime
                .get(&row.service_id)
                .and_then(|r| r.uptime_ms)
                .map_or("—".into(), uptime);
            let consumer = self.consumers.get(&row.service_id);
            let cpu = consumer.and_then(|r| r.cpu).map(|v| format!("{v:.1}%"));
            let memory = consumer.and_then(|r| r.mib);
            let mib = memory.map(|v| v.to_string());
            let fg = if active { CYAN } else { INK };
            let mut dx = x;
            for &(label, width) in &columns {
                let (value, c) = match label {
                    "Service" => (name.as_str(), if active { CYAN } else { INK }),
                    "CPU" => (
                        cpu.as_deref().unwrap_or("—"),
                        if cpu.is_some() { fg } else { DIM },
                    ),
                    "MiB" => (
                        mib.as_deref().unwrap_or("—"),
                        if mib.is_some() { fg } else { DIM },
                    ),
                    "Status" => (status, color),
                    "Port" => (port.as_str(), DIM),
                    "Uptime" => (duration.as_str(), DIM),
                    _ => ("—", DIM),
                };
                text(f, Rect::new(dx, dy, width.saturating_sub(1), 1), value, c);
                if label == "CPU"
                    && width >= 12
                    && let Some(points) = self.samples.get(&row.service_id)
                {
                    let n = (width - 8).min(20) as usize;
                    let values = &points[points.len().saturating_sub(n)..];
                    let lo = values.iter().copied().fold(f64::INFINITY, f64::min) * 0.94;
                    let scale = (values.iter().copied().fold(0., f64::max) - lo).max(0.01);
                    let spark: String = values
                        .iter()
                        .map(|v| {
                            ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
                                [(((v - lo) / scale * 7.).round() as usize).min(7)]
                        })
                        .collect();
                    text(f, Rect::new(dx + 7, dy, n as u16, 1), &spark, CYAN);
                }
                if label == "MiB"
                    && width >= 11
                    && let Some(m) = memory
                {
                    let n = (width - 6).min(14);
                    let r = Rect::new(dx + 5, dy, n, 1);
                    text(f, r, &"▏".repeat(n as usize), DIM);
                    text(
                        f,
                        r,
                        &"▌".repeat((m.min(1280) * u64::from(n)).div_ceil(1280) as usize),
                        LAV,
                    );
                }
                dx += width;
            }
        }
        if embedded {
            if len + 5 > usize::from(r.height) {
                return;
            }
            let total = self
                .visible
                .iter()
                .map(|&i| &self.rows[i])
                .filter(|s| s.running == "yes")
                .try_fold((0., 0u64), |(cpu, mem), row| {
                    let c = self.consumers.get(&row.service_id)?;
                    Some((cpu + c.cpu?, mem.checked_add(c.mib?)?))
                });
            let label = if let Some((cpu, memory)) =
                total.filter(|_| !self.consumers.is_empty() && !self.partial)
            {
                format!("Total · {cpu:.1}% CPU · {:.2} GiB", memory as f64 / 1024.)
            } else {
                format!("Total · {len} services · CPU / memory —")
            };
            let y = r.bottom() - 2;
            text(f, Rect::new(x, y, r.width - 18, 1), &label, DIM);
            self.button(
                f,
                r.right() - 15,
                y,
                "Dashboard ↗",
                Hit::Action(Action::Dashboard),
            );
            return;
        }
        let y = r.bottom() - 2;
        text(
            f,
            Rect::new(x, y, w - 27, 1),
            &format!("{} / {len}", self.cursor + 1),
            DIM,
        );
        let mode = match self.sort {
            Sort::Core => "Core",
            Sort::Name => "Name",
            Sort::Health => "Health",
            Sort::Port => "Port",
            Sort::Cpu => "CPU",
            Sort::Memory => "Memory",
            Sort::Uptime => "Uptime",
        };
        self.button(f, r.right() - 28, y, &format!(" o {mode} "), Hit::Sort);
        self.button(
            f,
            r.right() - 14,
            y,
            if self
                .selected()
                .is_some_and(|row| self.stars.contains(&row.service_id))
            {
                " * Unpin "
            } else {
                " * Pin "
            },
            Hit::Star,
        );
    }

    fn inspect(&mut self, f: &mut Frame<'_>, r: Rect, embedded: bool) {
        pane(f, r, "Inspector", self.details);
        self.viewport.hits.push((r, Hit::Details));
        let graph = Rect::new(r.right() - 10, r.y, 9, 1);
        text(f, graph, " Graph ↗", CYAN);
        self.viewport.hits.push((graph, Hit::Action(Action::Graph)));
        let width = r.width - 4;
        let Some(row) = self.selected().cloned() else {
            text(
                f,
                Rect::new(r.x + 2, r.y + 2, width, 1),
                "No service selected",
                DIM,
            );
            return;
        };
        let (label, c) = match (row.running.as_str(), row.health_status.as_str()) {
            ("no", _) => ("○ stopped", DIM),
            (_, "healthy") => ("● healthy", GREEN),
            (_, "unhealthy") if self.demo => ("▲ degraded", AMBER),
            (_, "unhealthy") => ("▲ unhealthy", AMBER),
            ("yes", _) => ("● running", CYAN),
            _ => ("○ unknown", DIM),
        };
        let n = Line::raw(label).width() as u16;
        let identity = Rect::new(r.x + 2, r.y + 1, width.saturating_sub(n + 1), 1);
        text(f, identity, &format!("{} ↗", row.service_id), CYAN);
        self.viewport
            .hits
            .push((identity, Hit::Action(Action::Details)));
        text(f, Rect::new(r.right() - 2 - n, r.y + 1, n, 1), label, c);
        if embedded && !self.details && self.detail_offset == 0 {
            let menu = Rect::new(r.right() - 4, r.bottom() - 2, 2, 1);
            text(f, menu, "… ", DIM);
            self.viewport.hits.push((menu, Hit::Menu));
            // Preserve the scrollable Core fields behind Tab. The summary uses
            // the same sparse field grid as the lab without inferring host names.
            let x = r.x + 2;
            let end = r.right() - 2;
            let mut y = r.y + 3 + u16::from(r.height >= 17);
            let bottom = r.bottom() - 2;
            text(f, Rect::new(x, r.y + 2, width, 1), &row.display_name, DIM);
            let consumer = self.consumers.get(&row.service_id);
            let runtime = self.runtime.get(&row.service_id);
            let fields = [
                (
                    if self.demo { "Host" } else { "Port" },
                    self.ports.get(&row.service_id).map(|p| {
                        if self.demo {
                            format!("localhost:{p}")
                        } else {
                            p.to_string()
                        }
                    }),
                    INK,
                ),
                ("Uptime", runtime.and_then(|s| s.uptime_ms).map(uptime), INK),
                (
                    "Memory",
                    consumer.and_then(|s| s.mib).map(|m| format!("{m} MiB")),
                    LAV,
                ),
            ];
            for (label, value, color) in fields {
                if y >= bottom {
                    break;
                }
                let value = value.as_deref().unwrap_or("—");
                let n = (Line::raw(value).width() as u16).min(width - 8);
                text(f, Rect::new(x, y, 8, 1), label, DIM);
                text(f, Rect::new(end - n, y, n, 1), value, color);
                y += 1;
            }
            if let Some(deps) = self
                .dependencies
                .get(&row.service_id)
                .filter(|d| !d.is_empty())
            {
                y += u16::from(r.height >= 17);
                if y < bottom {
                    text(f, Rect::new(x, y, 4, 1), "Deps", DIM);
                    let mut p = x + 5;
                    for dep in deps {
                        let n = Line::raw(dep.as_str()).width().min(width as usize) as u16;
                        if p + n > end {
                            p = x;
                            y += 1;
                        }
                        if y >= bottom {
                            break;
                        }
                        let rect = Rect::new(p, y, n, 1);
                        text(f, rect, dep, CYAN);
                        if let Some(i) = self
                            .visible
                            .iter()
                            .position(|&i| self.rows[i].service_id == *dep)
                        {
                            self.viewport.hits.push((rect, Hit::Select(i)));
                        }
                        p += n + 1;
                    }
                    y += 1;
                }
            }
            if let Some(series) = self.samples.get(&row.service_id).filter(|s| s.len() > 1) {
                y += u16::from(bottom >= y + 6);
                if bottom >= y + 3 {
                    let value = format!("{:.1}%", series[series.len() - 1]);
                    let n = value.len() as u16;
                    text(
                        f,
                        Rect::new(x, y, width - n, 1),
                        if self.demo { "CPU · 2 min" } else { "CPU" },
                        DIM,
                    );
                    text(f, Rect::new(end - n, y, n, 1), &value, CYAN);
                    y += 1;
                    let h = (bottom - y - 1).min(10);
                    let max = series.iter().copied().fold(0.01, f64::max);
                    for i in 0..width {
                        let sample =
                            series[usize::from(i) * (series.len() - 1) / usize::from(width - 1)];
                        let bars = (sample / max * f64::from(h) * 8.) as u16;
                        for j in 0..h {
                            let level = bars.saturating_sub(j * 8).min(8) as usize;
                            let ch = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][level];
                            let cell = &mut f.buffer_mut()[(x + i, y + h - j - 1)];
                            if level > 0 {
                                cell.set_char(ch).set_fg(CYAN);
                            } else if j % 2 == 0 {
                                cell.set_char('·').set_fg(LINE);
                            }
                        }
                    }
                }
            } else if y < bottom {
                let value = consumer
                    .and_then(|s| s.cpu)
                    .map_or_else(|| "—".to_owned(), |v| format!("{v:.1}%"));
                let n = (value.len() as u16).min(width - 4);
                text(f, Rect::new(x, y, 4, 1), "CPU", DIM);
                text(f, Rect::new(end - n, y, n, 1), &value, CYAN);
                if y + 2 < bottom {
                    text(f, Rect::new(x, y + 2, width, 1), "Tab · More details", DIM);
                }
            }
            return;
        }
        let lines = inspector(
            &row,
            width,
            self.runtime.get(&row.service_id),
            self.ports.get(&row.service_id).copied(),
            self.consumers.get(&row.service_id),
        );
        let page = (r.height - 4) as usize;
        self.viewport.detail_limit = lines.len().saturating_sub(page);
        self.detail_offset = self.detail_offset.min(self.viewport.detail_limit);
        for (i, (value, color)) in lines.iter().skip(self.detail_offset).take(page).enumerate() {
            text(
                f,
                Rect::new(r.x + 2, r.y + 2 + i as u16, width, 1),
                value,
                *color,
            );
        }
        if self.viewport.detail_limit > 0 {
            text(
                f,
                Rect::new(r.x + 2, r.bottom() - 2, width, 1),
                &format!(
                    "↕ Scroll   {}–{} / {}",
                    self.detail_offset + 1,
                    self.detail_offset + page,
                    lines.len()
                ),
                DIM,
            )
        }
    }

    fn footer(&mut self, f: &mut Frame<'_>, r: Rect) {
        let x = r.x + 1;
        let y = r.bottom() - 2;
        let active = self.editing.is_some();
        let prompt = if active {
            format!("/ {}▏", self.query)
        } else if !self.query.is_empty() {
            format!("Filter  {}   ·   Esc clear", self.query)
        } else if self.details {
            "Inspector   ↑ ↓ Scroll   Tab or Esc to return".into()
        } else {
            "↑ ↓ Select   Enter Inspect   / Filter   Home End".into()
        };
        text(
            f,
            Rect::new(x, y, r.width - 2, 1),
            &prompt,
            if active { CYAN } else { INK },
        );
        if active {
            text(
                f,
                Rect::new(x, y + 1, r.width - 2, 1),
                "Enter Apply    Esc Cancel",
                DIM,
            );
            return;
        }
        self.button(f, x, y + 1, "F5 Refresh", Hit::Action(Action::Refresh));
        self.button(
            f,
            x + 13,
            y + 1,
            if self.paused {
                "Space Resume"
            } else {
                "Space Pause"
            },
            Hit::Action(Action::Pause),
        );
        self.button(f, x + 28, y + 1, "Tab Focus", Hit::Toggle);
        self.button(f, r.right() - 17, y + 1, "? Help", Hit::Help);
        self.button(f, r.right() - 8, y + 1, "q Quit", Hit::Action(Action::Quit));
    }

    /// Draw the Stack and record hit regions for this frame only.
    pub fn draw(&mut self, f: &mut Frame<'_>) {
        self.draw_in(f, f.area());
    }

    /// The host can reserve part of a full-sized terminal for a separate log dock.
    pub fn draw_in(&mut self, f: &mut Frame<'_>, r: Rect) {
        let r = r.intersection(f.area());
        self.viewport = Viewport::default();
        f.render_widget(Clear, r);
        f.buffer_mut().set_style(r, Style::new().fg(INK).bg(BG));
        if r.width < 80 || r.height < 14 || f.area().height < 24 {
            f.render_widget(
                Paragraph::new("Resize to 80 × 24 · Ctrl+C exits")
                    .fg(AMBER)
                    .centered(),
                r,
            );
            return;
        }
        self.header(f, r);
        let side = (f64::from(r.width - 2) * self.side_fraction).round() as u16;
        let side = side.clamp(27, r.width - 50);
        let embedded = r != f.area();
        let reserve = if embedded { 4 } else { 5 };
        let left = Rect::new(r.x + 1, r.y + 3, r.width - side - 3, r.height - reserve);
        let right = Rect::new(left.right() + 1, left.y, side, left.height);
        self.viewport.bounds = r;
        self.viewport.divider = Rect::new(left.right(), left.y, 1, left.height);
        self.viewport.services = left;
        self.viewport.inspector = right;
        self.viewport.page = (left.height - if embedded { 3 } else { 4 }) as usize;
        self.table(f, left, embedded);
        self.inspect(f, right, embedded);
        if embedded {
            text(
                f,
                Rect::new(left.right(), left.y + left.height / 2, 1, 1),
                "┊",
                DIM,
            );
            text(
                f,
                Rect::new(r.x + r.width / 2 - 1, r.bottom() - 1, 3, 1),
                "┄┄┄",
                DIM,
            );
        } else {
            self.footer(f, r)
        }
        if self.help {
            self.viewport.hits.clear();
            let area = Rect::new(r.x + (r.width - 66) / 2, r.y + (r.height - 14) / 2, 66, 14);
            f.render_widget(Clear, area);
            pane(f, area, "Stack · Keyboard and mouse", true);
            for (i, line) in [
                "↑ ↓  j k            Select or scroll the focused panel",
                "Page Up/Down        Move one page",
                "Home / End          First / last    o Sort    * Pin",
                "Tab / Enter         Switch list and inspector",
                "/                   Filter by ID, name, health or update",
                "Esc                 Cancel, return or clear filter",
                "F5 / Ctrl+R         Request refresh",
                "Space               Pause or resume polling",
                "Click / wheel       Select or scroll a panel",
                "1–7 Views   d Details   l Logs   F3 Ops   F6 Core   q Quit",
            ]
            .iter()
            .enumerate()
            {
                text(
                    f,
                    Rect::new(area.x + 2, area.y + 1 + i as u16, 62, 1),
                    line,
                    INK,
                )
            }
            self.button(f, area.x + 2, area.bottom() - 2, " Esc Close ", Hit::Help);
        }
    }
}

impl Stack {
    pub fn modal(&self) -> bool {
        self.help || self.editing.is_some()
    }

    pub fn select_service(&mut self, id: &str) {
        if let Some(index) = self
            .visible
            .iter()
            .position(|&i| self.rows[i].service_id == id)
        {
            self.move_cursor(index);
        } else if self.rows.iter().any(|row| row.service_id == id) {
            self.query.clear();
            self.reindex(Some(id));
        }
    }
}
