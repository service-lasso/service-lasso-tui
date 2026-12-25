//! Rust Lab presentation over admitted records. Offline environment data is
//! available only when the caller explicitly loads the exported demo fixtures.
use super::*;
use ratatui::widgets::{Borders, Wrap};
use std::collections::HashMap;
#[path = "browse_lab_cards.rs"]
mod cards;
#[path = "browse_lab_fixture.rs"]
mod fixture;
#[path = "browse_lab_infra.rs"]
mod infra;
#[path = "browse_lab_operations.rs"]
mod operations;
use super::icons;
const FG: Color = Color::Rgb(194, 211, 224);
const GOLD: Color = Color::Rgb(255, 189, 86);
const RED: Color = Color::Rgb(255, 108, 118);
const SEL: Color = Color::Rgb(21, 56, 63);
#[derive(Default)]
struct Ui {
    columns: usize,
    page_size: usize,
    detail: usize,
    max_scroll: usize,
}
#[derive(Default)]
struct Service {
    id: &'static str,
    status: &'static str,
    port: u16,
    cpu: f64,
    mem: usize,
    points: Vec<f64>,
}
#[derive(Default)]
struct Sample {
    cpu: f64,
    net: f64,
    req: f64,
}
#[derive(Default)]
struct Log {
    time: String,
    id: String,
    level: String,
    text: String,
}
#[derive(Default)]
struct Env {
    services: Vec<Service>,
    history: Vec<Sample>,
    logs: Vec<Log>,
    data: HashMap<String, String>,
}
#[derive(Clone, Default)]
struct Item {
    name: String,
    value: String,
    state: String,
    detail: String,
    action: String,
    cmd: String,
    purpose: String,
    description: String,
    demo: bool,
}
struct App {
    view: usize,
    tab: &'static str,
    row: usize,
    scroll: usize,
    filter: String,
    mouse: (u16, u16),
    paused: bool,
    demo: bool,
    frozen: bool,
    ui: Ui,
    env: Env,
    records: Vec<Item>,
    hits: Vec<(Rect, String)>,
}
impl App {
    fn items(&self) -> Vec<Item> {
        self.records.clone()
    }
    fn hit(&mut self, r: Rect, key: impl Into<String>) {
        self.hits.push((r, key.into()));
    }
    fn frozen(&self) -> bool {
        self.frozen
    }
}
fn text(f: &mut Frame, x: u16, y: u16, w: u16, s: &str, c: Color, b: Color) {
    if w > 0 {
        f.buffer_mut()
            .set_stringn(x, y, s, usize::from(w), Style::default().fg(c).bg(b));
    }
}
#[allow(clippy::too_many_arguments)]
fn button(
    f: &mut Frame,
    a: &mut App,
    x: u16,
    y: u16,
    s: &str,
    key: &str,
    c: Color,
    b: Color,
) -> u16 {
    let w = Line::raw(s).width() as u16;
    text(f, x, y, w, s, c, b);
    a.hit(Rect::new(x, y, w, 1), key);
    x + w
}
fn panel(f: &mut Frame, r: Rect, title: &str, c: Color) {
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .title(format!(" {title} ").fg(c))
            .border_style(if c == CYAN { CYAN } else { LINE })
            .bg(PANEL),
        r,
    );
}
pub(super) fn records(page: BrowsePage) -> Vec<Record> {
    fixture::rows(page)
}
pub(super) fn draw(view: &mut Browse, f: &mut Frame, r: Rect, hits: &mut Hits) -> bool {
    if r.width < 78 || r.height < 15 || view.visible.is_empty() {
        return false;
    }
    let demo = view
        .rows
        .first()
        .is_some_and(|row| field(row, "labDemo") == Some("yes"));
    let mut records: Vec<Item> = view
        .visible
        .iter()
        .filter_map(|i| view.rows.get(*i))
        .map(|row| {
            let value = if view.page() == BrowsePage::LiveLogs && !demo {
                field(row, "text").unwrap_or(&row.summary)
            } else {
                primary(row)
            };
            let name = if view.page() == BrowsePage::LiveLogs && !demo {
                let stamp = field(row, "time").unwrap_or("—");
                let stamp = stamp
                    .split_once('T')
                    .map_or(stamp, |(_, s)| s.trim_end_matches('Z'));
                format!(
                    "{} {}",
                    stamp.chars().take(8).collect::<String>(),
                    row.service.as_deref().unwrap_or("unreported")
                )
            } else {
                row.name.clone()
            };
            Item {
                name,
                value: value.into(),
                state: row.state.clone(),
                detail: view.detail(row),
                action: if demo {
                    field(row, "action").unwrap_or("Read details").into()
                } else {
                    "Read details".into()
                },
                cmd: if demo {
                    field(row, "command").unwrap_or("").into()
                } else {
                    String::new()
                },
                purpose: field(row, "purpose").unwrap_or(&row.summary).into(),
                description: if !demo && row.id == "core-host-traffic" {
                    format!(
                        "Core host traffic · {}",
                        field(row, "scope").unwrap_or("scope not reported")
                    )
                } else {
                    row.summary.clone()
                },
                demo,
            }
        })
        .collect();
    let mut env = if demo {
        fixture::environment()
    } else {
        Env::default()
    };
    if !demo
        && let Some(host) = view
            .rows
            .iter()
            .find(|row| row.id == "core-host-traffic" && row.name == "Host traffic")
    {
        let samples = field(host, "history")
            .unwrap_or("")
            .split_whitespace()
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>();
        if let Ok(samples) = samples
            && samples.iter().all(|v| v.is_finite() && *v >= 0.)
        {
            env.history = samples
                .into_iter()
                .rev()
                .take(60)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(|net| Sample {
                    net,
                    ..Default::default()
                })
                .collect();
        }
    }
    if demo && matches!(view.page(), BrowsePage::Telemetry | BrowsePage::Diagnostics) {
        refresh_demo_observations(&mut env);
        if view.page() == BrowsePage::Telemetry {
            refresh_demo_telemetry(&mut records, &env);
        }
    }
    env.data
        .entry("env".into())
        .or_insert_with(|| "Core".into());
    let mut a = App {
        view: usize::from(view.section),
        tab: view.title(),
        row: view.cursor,
        scroll: 0,
        filter: view.filter.clone(),
        mouse: (u16::MAX, u16::MAX),
        paused: view.paused,
        demo,
        frozen: view.frozen,
        ui: Ui {
            detail: view.offset,
            ..Default::default()
        },
        env,
        records,
        hits: vec![],
    };
    match view.section {
        4 if demo
            && view.page() == BrowsePage::Operations
            && view.rows.first().is_some_and(|row| row.state == "idle") =>
        {
            idle_operations(f, &mut a, r)
        }
        5 if view.page() == BrowsePage::Sources => explorer(f, &mut a, r),
        5 => cards::draw(f, &mut a, r),
        6 => infra::draw(f, &mut a, r),
        _ => operations::draw(f, &mut a, r),
    }
    view.cols = a.ui.columns.max(1);
    view.limit = a.ui.max_scroll;
    view.offset = a.ui.detail;
    for (rect, key) in a.hits {
        if let Some(i) = key.strip_prefix("row:").and_then(|s| s.parse().ok()) {
            view.hits.push((rect, i));
        } else if let Some(i) = key.strip_prefix("activate:").and_then(|s| s.parse().ok()) {
            view.reads.push((rect, i));
        } else {
            let key = match key.as_str() {
                "enter" => Enter,
                "v" => Char('v'),
                "/" => Char('/'),
                "home" => Home,
                " " => Char(' '),
                "1" => Char('1'),
                _ => continue,
            };
            hits.push((rect, key));
        }
    }
    view.inspector = if view.page() == BrowsePage::Sources {
        let left = r.width * 54 / 100;
        Rect::new(r.x + left + 1, r.y, r.width - left - 1, r.height)
    } else if view.section == 5 {
        Rect::default()
    } else if view.section == 4 && view.page() == BrowsePage::LiveLogs {
        let dock = if r.height >= 27 { 8 } else { 6 };
        Rect::new(r.x, r.bottom() - dock, r.width, dock)
    } else {
        let pct = if view.section == 6 {
            63
        } else if view.section == 7 {
            59
        } else {
            61
        };
        let left = r.width * pct / 100;
        Rect::new(r.x + left + 1, r.y, r.width - left - 1, r.height)
    };
    true
}

fn body_text(f: &mut Frame, r: Rect, s: &str, offset: &mut usize) -> usize {
    let mut lines = Vec::new();
    for line in s.lines() {
        let mut part = String::new();
        for word in line.split_inclusive(' ') {
            if Line::raw(&part).width() + Line::raw(word).width() > r.width as usize
                && !part.is_empty()
            {
                lines.push(std::mem::take(&mut part))
            }
            for ch in word.chars() {
                part.push(ch);
                if part.chars().count() == r.width as usize {
                    lines.push(std::mem::take(&mut part))
                }
            }
        }
        if !part.is_empty() || line.is_empty() {
            lines.push(part)
        }
    }
    let max = lines.len().saturating_sub(r.height as usize);
    *offset = (*offset).min(max);
    f.render_widget(Paragraph::new(lines[*offset..].join("\n")).fg(FG), r);
    max
}
fn explorer(f: &mut Frame, a: &mut App, r: Rect) {
    let items = a.items();
    a.row = a.row.min(items.len().saturating_sub(1));
    let [l, _, d] = Layout::horizontal([
        Constraint::Percentage(54),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(r);
    panel(f, l, &format!("{} · {}", a.tab, items.len()), CYAN);
    panel(f, d, "Inspector", DIM);
    button(f, a, l.right() - 12, l.y, " / Filter ", "/", CYAN, PANEL);
    let n = l.height as usize - 4;
    let start = (a.row + n / 3 + 1)
        .saturating_sub(n)
        .min(items.len().saturating_sub(n));
    let width = l.width - 4;
    let col = width * 45 / 100;
    let val = width * 28 / 100;
    for (i, it) in items.iter().enumerate().skip(start).take(n) {
        let y = l.y + 1 + (i - start) as u16;
        let bg = if a.row == i { SEL } else { PANEL };
        let x = l.x + 2;
        let line = Rect::new(x - 1, y, width + 2, 1);
        f.buffer_mut().set_style(line, Style::default().bg(bg));
        a.hit(line, format!("row:{i}"));
        if a.row == i {
            text(f, x - 1, y, 1, "›", CYAN, bg)
        }
        text(
            f,
            x,
            y,
            col - 1,
            &it.name,
            if a.row == i { CYAN } else { FG },
            bg,
        );
        text(f, x + col, y, val - 1, &it.value, DIM, bg);
        text(
            f,
            x + col + val,
            y,
            width - col - val,
            &it.state,
            match it.state.as_str() {
                "healthy" | "ready" | "active" | "enabled" | "INFO" | "installed" => GREEN,
                "error" | "failed" | "ERROR" => RED,
                "WARN" | "degraded" | "warning" => GOLD,
                _ => LAV,
            },
            bg,
        );
    }
    if let Some(it) = items.get(a.row) {
        text(f, d.x + 2, d.y + 1, d.width - 4, &it.name, CYAN, PANEL);
        text(
            f,
            d.x + 2,
            d.y + 2,
            d.width - 4,
            &format!("{}  ·  {}", it.value, it.state),
            LAV,
            PANEL,
        );
        a.ui.max_scroll = body_text(
            f,
            Rect::new(d.x + 2, d.y + 4, d.width - 4, d.height - 8),
            &it.detail,
            &mut a.ui.detail,
        );
        let label = if it.action.is_empty() {
            "Read details"
        } else {
            &it.action
        };
        button(
            f,
            a,
            d.x + 2,
            d.bottom() - 2,
            &format!(
                " ↵ {} ",
                label.chars().take(d.width as usize - 9).collect::<String>()
            ),
            "enter",
            BG,
            CYAN,
        );
        text(
            f,
            l.x + 2,
            l.bottom() - 2,
            width,
            &format!("{} / {}   {}", a.row + 1, items.len(), a.filter),
            DIM,
            PANEL,
        );
    } else {
        text(
            f,
            l.x + 2,
            l.y + 2,
            width,
            "No matches · Esc clears filter",
            GOLD,
            PANEL,
        )
    }
}

fn idle_operations(f: &mut Frame, a: &mut App, r: Rect) {
    let split = (r.width * 2 / 5).min(46);
    let rx = r.x + split + 1;
    let rw = r.width - split - 1;
    panel(
        f,
        Rect::new(r.x, r.y, split, r.height),
        "Operations · 0",
        CYAN,
    );
    panel(f, Rect::new(rx, r.y, rw, r.height), "Operation centre", DIM);
    text(
        f,
        r.x + 2,
        r.y + 2,
        split - 4,
        "No requests this session",
        FG,
        PANEL,
    );
    text(
        f,
        r.x + 2,
        r.y + 4,
        split - 4,
        "Select a service in Stack",
        DIM,
        PANEL,
    );
    button(f, a, r.x + 2, r.y + 6, " ↵ Open Stack ", "1", BG, CYAN);
    for (i, (name, description)) in [
        ("01   Preview", "Check targets and downstream impact."),
        ("02   Confirm", "Type the displayed phrase to queue once."),
        ("03   Observe", "Cancel queued work or track readiness."),
        ("04   Reconcile", "Recover results after a lost connection."),
    ]
    .iter()
    .enumerate()
    {
        text(f, rx + 2, r.y + 2 + i as u16 * 4, rw - 4, name, CYAN, PANEL);
        text(
            f,
            rx + 2,
            r.y + 3 + i as u16 * 4,
            rw - 4,
            description,
            DIM,
            PANEL,
        );
    }
}
// Explicit offline observations use the same deterministic profile as the Lab.
// Live records never enter this path or acquire a missing CPU/memory reading.
fn refresh_demo_observations(env: &mut Env) {
    let clock = crate::fixture::clock();
    let parts = clock
        .split(':')
        .filter_map(|s| s.parse::<i64>().ok())
        .collect::<Vec<_>>();
    let tick = if parts.len() == 3 {
        (parts[0] * 3600 + parts[1] * 60 + parts[2] - 43200).rem_euclid(86400) / 2
    } else {
        0
    };
    refresh_demo_observations_at(env, tick);
}
fn refresh_demo_observations_at(env: &mut Env, tick: i64) {
    let histories = crate::fixture::demo_cpu_history_at(tick);
    let memory = [
        87., 146., 426., 292., 704., 72., 1136., 355., 627., 54., 109., 185.,
    ];
    for (i, s) in env.services.iter_mut().enumerate() {
        if let Some(points) = histories.get(s.id) {
            s.points = points.clone();
            s.cpu = points.last().copied().unwrap_or_default();
        }
        s.mem = if matches!(s.status, "healthy" | "degraded") {
            (memory[i]
                * (1.
                    + 0.042 * (tick as f64 * 0.064 + i as f64 * 1.7).sin()
                    + 0.018 * (tick as f64 * 0.14).cos())) as usize
        } else {
            0
        };
    }
    env.history = (0..60)
        .map(|j| {
            let step = (tick - 59 + j as i64) as f64;
            let cpu = env
                .services
                .iter()
                .map(|s| s.points.get(j).copied().unwrap_or_default())
                .sum::<f64>();
            let req = (340.
                + 65. * (step * 0.3).sin()
                + 35. * (step * 1.39).sin()
                + 55. * (step * 0.81).cos())
            .round();
            Sample {
                cpu,
                req,
                net: req * 0.018 + cpu * 0.024,
            }
        })
        .collect();
}
fn refresh_demo_telemetry(items: &mut [Item], env: &Env) {
    let latest = env.history.last();
    for it in items {
        if it.name == "OTLP receiver"
            && let Some(s) = env.services.iter().find(|s| s.id == "collector")
        {
            it.detail = format!(
                "Receiver  collector:{}\nCPU       {:.1}%\nMemory    {} MiB\n\nReceives traces from the local stack.",
                s.port, s.cpu, s.mem
            );
        }
        if it.name == "Host metrics"
            && let Some(sample) = latest
        {
            it.value = format!("{:.1}% CPU", sample.cpu);
            it.detail = format!(
                "Resident memory  {} MiB\nThroughput       {:.1} MB/s\nSample window    15 min",
                env.services.iter().map(|s| s.mem).sum::<usize>(),
                sample.net
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    fn render(mut view: Browse) -> String {
        let mut term = Terminal::new(TestBackend::new(128, 39)).unwrap();
        term.draw(|f| {
            f.render_widget(Block::default().fg(INK).bg(BG), f.area());
            assert!(draw(&mut view, f, Rect::new(1, 3, 126, 34), &mut vec![]));
        })
        .unwrap();
        term.backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }
    fn host(history: &str) -> Browse {
        let mut v = Browse::new(6);
        v.load(vec![Record {
            id: "core-host-traffic".into(),
            service: None,
            name: "Host traffic".into(),
            state: "live".into(),
            summary: "3.0 MB/s".into(),
            fields: vec![
                ("scope".into(), "Core loopback fixture".into()),
                ("history".into(), history.into()),
            ],
        }]);
        v
    }
    #[test]
    fn real_host_history_is_rendered_without_invented_samples_or_cpu() {
        let text = render(host("1 2 3"));
        assert!(text.contains("Throughput · samples") && text.contains("3.0 MB/s"));
        assert!(!text.contains("Host CPU") && !text.contains("395 req/s"));
        for missing in ["", "1 NaN 3", "1 -1 3", "bad"] {
            let text = render(host(missing));
            assert!(!text.contains("Throughput · samples"));
        }
    }
    #[test]
    fn same_named_live_packages_never_inherit_the_offline_version_or_feed() {
        let mut demo = Browse::new(5);
        demo.load(records(BrowsePage::Catalog));
        assert!(render(demo).contains("v3.2.1"));
        let mut live = Browse::new(5);
        live.load(vec![Record {
            id: "package-live".into(),
            service: None,
            name: "prometheus".into(),
            state: "available".into(),
            summary: "Core category".into(),
            fields: vec![],
        }]);
        let text = render(live);
        assert!(text.contains("Core category") && text.contains("Read details"));
        assert!(
            !text.contains("v3.2.1")
                && !text.contains("stable")
                && !text.contains("Metrics storage")
        );
    }
    #[test]
    fn real_network_and_mount_declarations_never_inherit_bridge_or_capacity_claims() {
        let mut view = Browse::new(6);
        view.load(vec![Record {
            id: "endpoint-real".into(),
            service: Some("api".into()),
            name: "api endpoint".into(),
            state: "unallocated".into(),
            summary: "tcp 443 · local".into(),
            fields: vec![],
        }]);
        let text = render(view);
        assert!(!text.contains("Bridge") && !text.contains("Availability"));
        let mut view = Browse::new(6);
        view.tab = 3;
        view.load(vec![Record {
            id: "mount-real".into(),
            service: Some("api".into()),
            name: "Data".into(),
            state: "declared".into(),
            summary: "Declared mount · capacity not reported".into(),
            fields: vec![],
        }]);
        let text = render(view);
        assert!(!text.contains("Used 0%"));
    }
    #[test]
    fn demo_telemetry_moves_one_coherent_lab_tick_without_affecting_live_inputs() {
        let mut env = fixture::environment();
        refresh_demo_observations_at(&mut env, 1);
        assert_eq!(
            format!(
                "{:.1}",
                env.services
                    .iter()
                    .find(|s| s.id == "collector")
                    .unwrap()
                    .cpu
            ),
            "0.7"
        );
        assert_eq!(env.services.iter().map(|s| s.mem).sum::<usize>(), 4056);
        assert_eq!(format!("{:.1}", env.history.last().unwrap().cpu), "34.5");
        assert_eq!(format!("{:.1}", env.history.last().unwrap().net), "8.6");
    }
}
