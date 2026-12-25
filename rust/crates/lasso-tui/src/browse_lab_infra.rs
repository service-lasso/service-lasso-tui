//! Inventory tables share the explorer's ordered, filtered actions and row identities.
use super::*;

fn field<'a>(it: &'a Item, key: &str) -> &'a str {
    it.detail
        .lines()
        .find_map(|s| s.strip_prefix(key))
        .map(str::trim)
        .unwrap_or("—")
}
fn ratio(s: &str, sep: char) -> Option<f64> {
    let (used, total) = s.split_once(sep)?;
    let n = used.trim().parse::<f64>().ok()?;
    let d = total.split_whitespace().next()?.parse::<f64>().ok()?;
    (d > 0.).then_some(n / d)
}
fn badge(state: &str, demo: bool) -> (char, Color) {
    match state {
        "stopped" | "off" | "unbound" => ('○', DIM),
        "offline" | "expired" => ('×', RED),
        "expiring" | "pending" | "degraded" => ('▲', GOLD),
        "summary" => ('◇', LAV),
        "starting" => ('◌', LAV),
        s if ratio(s, '/').is_some_and(|v| v < 1.) => ('◐', GOLD),
        _ => (
            '●',
            if demo
                || matches!(
                    state,
                    "healthy"
                        | "active"
                        | "allocated"
                        | "listening"
                        | "running"
                        | "ready"
                        | "valid"
                        | "online"
                        | "open"
                )
            {
                GREEN
            } else {
                DIM
            },
        ),
    }
}
fn service<'a>(a: &'a App, it: &Item) -> Option<&'a Service> {
    let id = match a.tab {
        "Ports" => it.name.as_str(),
        "Routes" => it.value.split(':').next()?,
        "Telemetry" if it.name == "OTLP receiver" => "collector",
        _ => return None,
    };
    a.env.services.iter().find(|s| s.id == id)
}
fn members(it: &Item) -> String {
    it.detail
        .lines()
        .skip_while(|s| *s != "Members")
        .skip(1)
        .filter_map(|s| s.split_whitespace().next())
        .collect::<Vec<_>>()
        .join(", ")
}
fn description(a: &App, it: &Item) -> String {
    if !a.demo {
        if a.tab == "Certificates" {
            return format!("{}  ·  {}", field(it, "Provider"), field(it, "Algorithm"));
        }
        return it.description.clone();
    }
    match a.tab {
        "Network" if it.name == "Host traffic" => format!(
            "{:.0} req/s  ·  {}",
            a.env.history.last().map_or(0., |h| h.req),
            a.env.data["env"]
        ),
        "Network" => members(it),
        "Ports" => format!(
            "{}  ·  v{}  ·  {}",
            field(it, "Bind"),
            field(it, "Version"),
            field(it, "Status")
        ),
        "Routes" => format!("HTTPS  ·  {}  →  {}", field(it, "Gateway"), it.value),
        "Storage" if it.state == "summary" => "View disk capacity".into(),
        "Storage" => format!(
            "{}  ·  Snapshot {}",
            field(it, "Mount"),
            it.detail.lines().last().unwrap_or("—")
        ),
        "Certificates" => format!("{}  ·  {}", field(it, "Issuer"), field(it, "Algorithm")),
        _ => match it.name.as_str() {
            "OTLP receiver" => format!("{} CPU  ·  {}", field(it, "CPU"), field(it, "Memory")),
            "Host metrics" => format!(
                "{}  ·  {}",
                field(it, "Resident memory"),
                field(it, "Throughput")
            ),
            "Trace export" => "Sampled spans → backend".into(),
            _ => "Collector diagnostics".into(),
        },
    }
}

fn clipped(s: &str, width: u16) -> String {
    if Line::raw(s).width() <= usize::from(width) {
        return s.into();
    }
    let mut out = s
        .chars()
        .take(usize::from(width.saturating_sub(1)))
        .collect::<String>();
    out.push('…');
    out
}
fn meter(f: &mut Frame, r: Rect, it: &Item, tab: &str, bg: Color) {
    let (amount, c) = match tab {
        "Storage" => (ratio(&it.value, '/'), LAV),
        "Network" => (ratio(&it.state, '/'), badge(&it.state, it.demo).1),
        _ => (
            it.value
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .map(|d| d / 90.),
            badge(&it.state, it.demo).1,
        ),
    };
    let Some(amount) = amount else { return };
    let bars = (amount.clamp(0., 1.) * f64::from(r.width)).round() as usize;
    text(
        f,
        r.x,
        r.y,
        r.width,
        &"─".repeat(r.width as usize),
        LINE,
        bg,
    );
    text(f, r.x, r.y, r.width, &"▰".repeat(bars), c, bg);
}
fn paint_card(f: &mut Frame, a: &App, r: Rect, it: &Item, selected: bool) {
    let bg = if selected { SEL } else { PANEL };
    let border = if selected {
        CYAN
    } else if r.contains(a.mouse.into()) {
        DIM
    } else {
        LINE
    };
    let (sym, color) = badge(&it.state, it.demo);
    let status = format!(" {sym} {} ", it.state);
    let status_width = Line::raw(&status).width() as u16;
    let x = r.x + 2;
    let w = r.width - 4;
    let end = x + w;
    let y = r.y + 1;
    f.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(border)
            .bg(bg),
        r,
    );
    if selected {
        for yy in y..r.bottom() - 1 {
            text(f, r.x, yy, 1, "▌", CYAN, bg);
        }
    }
    let label = if a.demo && a.tab == "Network" && it.name != "Host traffic" {
        "Bridge"
    } else {
        ""
    };
    let title = format!("{}  ", it.name);
    text(f, x, y, 22, &title, if selected { CYAN } else { FG }, bg);
    f.buffer_mut().set_style(
        Rect::new(x, y, it.name.len() as u16, 1),
        Style::default().bold(),
    );
    let vx = x + if w >= 60 {
        22
    } else {
        it.name.len() as u16 + 2
    };
    let vw = (end - status_width).saturating_sub(vx);
    let value = if !label.is_empty() && vw >= 24 {
        format!("{label}  ·  {}", it.value)
    } else {
        it.value.clone()
    };
    text(f, vx, y, vw, &clipped(&value, vw), LAV, bg);
    text(f, end - status_width, y, status_width, &status, color, bg);
    let detail = description(a, it);
    let has_meter = matches!(a.tab, "Storage" | "Certificates" | "Network")
        && it.state != "summary"
        && it.name != "Host traffic";
    let history = trend(a, it);
    let has_meter = has_meter
        && (a.demo
            || match a.tab {
                "Certificates" => matches!(it.state.as_str(), "valid" | "expiring" | "expired"),
                "Storage" => ratio(&it.value, '/').is_some(),
                "Network" => ratio(&it.state, '/').is_some(),
                _ => false,
            });
    let graphic = has_meter || history.is_some();
    let inline = r.height == 4 && w >= 65 && graphic;
    let max_detail = if inline { w - 23 } else { w };
    text(
        f,
        x,
        y + 1,
        max_detail,
        &clipped(&detail, max_detail),
        if selected { FG } else { DIM },
        bg,
    );
    if !graphic || r.height == 4 && !inline {
        return;
    }
    let (gx, gy, gw, gh) = if inline {
        (end - 20, y + 1, 20, 1)
    } else {
        let caption = match a.tab {
            "Certificates" => "Validity · 90d".into(),
            "Storage" => format!(
                "Used {:.0}%",
                ratio(&it.value, '/').unwrap_or_default() * 100.
            ),
            "Network" if has_meter => "Availability".into(),
            _ => format!(
                "{} · {}",
                history.as_ref().unwrap().0,
                if a.demo { "2 min" } else { "samples" }
            ),
        };
        text(f, x, y + 2, 18, &caption, DIM, bg);
        (x + 19, y + 2, w - 19, r.height - 4)
    };
    if let Some((_, data)) = history {
        let values = sample_chart(&data, gw);
        f.render_widget(
            ratatui::widgets::Sparkline::default()
                .data(&values)
                .style(Style::default().fg(CYAN).bg(bg)),
            Rect::new(gx, gy, gw, gh),
        );
    } else {
        meter(f, Rect::new(gx, gy, gw, 1), it, a.tab, bg);
    }
}

fn sample_chart(data: &[u64], width: u16) -> Vec<u64> {
    let n = width as usize;
    (0..n)
        .map(|i| {
            let start = i * data.len() / n;
            let end = ((i + 1) * data.len() / n).max(start + 1).min(data.len());
            data[start..end].iter().copied().max().unwrap_or_default()
        })
        .collect()
}
fn trend(a: &App, it: &Item) -> Option<(&'static str, Vec<u64>)> {
    if !a.demo && it.name != "Host traffic" {
        return None;
    }
    // A shared 60-sample window. The rightmost point is always the latest.
    let points = if let Some(s) = service(a, it) {
        ("CPU", s.points.clone())
    } else if matches!(it.name.as_str(), "Host traffic" | "Host metrics") {
        let net = it.name == "Host traffic";
        let history = &a.env.history[a.env.history.len().saturating_sub(60)..];
        (
            if net { "Throughput" } else { "Host CPU" },
            history
                .iter()
                .map(|s| if net { s.net } else { s.cpu })
                .collect(),
        )
    } else {
        return None;
    };
    if points.1.is_empty() {
        return None;
    }
    Some((
        points.0,
        points
            .1
            .into_iter()
            .map(|v| (v * 100.).round() as u64)
            .collect(),
    ))
}

fn selection(f: &mut Frame, a: &mut App, r: Rect, it: &Item) {
    let x = r.x + 2;
    let width = r.width - 4;
    let (symbol, color) = badge(&it.state, it.demo);
    text(f, x, r.y + 1, width, &it.name, FG, PANEL);
    f.buffer_mut()
        .set_style(Rect::new(x, r.y + 1, width, 1), Style::default().bold());
    text(f, x, r.y + 2, width, &it.value, LAV, PANEL);
    text(
        f,
        x,
        r.y + 3,
        width,
        &format!("{symbol} {}", it.state),
        color,
        PANEL,
    );
    let btn = if it.cmd.is_empty() {
        "Read details"
    } else {
        &it.action
    };
    button(
        f,
        a,
        x,
        r.bottom() - 2,
        &format!(" ↵ {btn} "),
        "enter",
        BG,
        CYAN,
    );
    button(f, a, r.right() - 11, r.y, " v Read ", "v", LAV, PANEL);
    let detail_y = r.y + 5;
    let bottom = r.bottom() - 3;
    let space = bottom - detail_y;
    let history = trend(a, it);
    // Reserve room for wrapped metadata before allocating the optional chart.
    let detail = if a.tab == "Network" && it.name != "Host traffic" {
        it.detail.replace("\n\nMembers", "\nMembers")
    } else {
        it.detail.clone()
    };
    let content = Paragraph::new(detail.as_str())
        .fg(FG)
        .wrap(Wrap { trim: false });
    let lines = detail
        .lines()
        .map(|line| Line::raw(line).width().div_ceil(width as usize).max(1))
        .sum::<usize>() as u16;
    let chart_height = if history.is_some() {
        space.saturating_sub(lines + 1).min(10)
    } else {
        0
    };
    let chart_height = if chart_height >= 3 { chart_height } else { 0 };
    f.render_widget(content, Rect::new(x, detail_y, width, space - chart_height));
    if let Some((name, data)) = history
        && chart_height > 0
        && !data.is_empty()
    {
        let y = detail_y + lines + 1;
        let current = *data.last().unwrap() as f64 / 100.;
        let unit = if name == "Throughput" { " MB/s" } else { "%" };
        let reading = format!("{current:.1}{unit}");
        text(
            f,
            x,
            y,
            width,
            &format!("{name} · {}", if a.demo { "2 min" } else { "samples" }),
            DIM,
            PANEL,
        );
        if width > name.len() as u16 + 10 + reading.len() as u16 {
            text(
                f,
                x + width - reading.len() as u16,
                y,
                width,
                &reading,
                CYAN,
                PANEL,
            );
        }
        let values = sample_chart(&data, width);
        f.render_widget(
            ratatui::widgets::Sparkline::default()
                .data(&values)
                .style(Style::default().fg(CYAN)),
            Rect::new(x, y + 1, width, chart_height - 1),
        );
        if bottom >= y + chart_height + 3
            && let Some(s) = service(a, it)
        {
            text(
                f,
                x,
                y + chart_height + 1,
                width,
                &format!("Memory   {} MiB", s.mem),
                LAV,
                PANEL,
            );
        }
    } else if lines + 3 <= space && matches!(a.tab, "Storage" | "Network" | "Certificates") {
        meter(
            f,
            Rect::new(x, detail_y + lines + 1, width, 1),
            it,
            a.tab,
            PANEL,
        );
    }
}

pub(super) fn draw(f: &mut Frame, a: &mut App, r: Rect) {
    let items = a.items();
    let count = items.len();
    a.row = a.row.min(count.saturating_sub(1));
    let left = (r.width * 63 / 100).clamp(49, r.width - 29);
    let table = Rect::new(r.x, r.y, left, r.height);
    let inspector = Rect::new(table.right() + 1, r.y, r.width - left - 1, r.height);
    panel(f, inspector, "Inspector", DIM);
    let r = table;
    let available = r.height - 2;
    let height = (available / count.max(1) as u16).clamp(4, if a.tab == "Network" { 6 } else { 5 });
    let capacity = usize::from(available / height);
    let gap = u16::from(available >= (height + 1) * count as u16 && count > 1);
    a.ui.page_size = capacity;
    a.scroll = a.scroll.min(a.row).min(count.saturating_sub(capacity));
    if a.row >= a.scroll + capacity {
        a.scroll = (a.row / capacity * capacity).min(count.saturating_sub(capacity));
    }
    let start = a.scroll;
    let end = (start + capacity).min(count);
    text(
        f,
        r.x + 1,
        r.y,
        25,
        &format!("{} · {count}", a.tab),
        CYAN,
        BG,
    );
    let filter = if a.filter.is_empty() {
        " / Filter ".to_owned()
    } else {
        format!(" / {} ", clipped(&a.filter, 20))
    };
    let fx = r.right() - 2 - Line::raw(&filter).width() as u16;
    button(f, a, fx, r.y, &filter, "/", CYAN, PANEL);
    let width = r.width - 4;
    for (j, it) in items[start..end].iter().enumerate() {
        let i = start + j;
        let card = Rect::new(r.x, r.y + 1 + j as u16 * (height + gap), r.width, height);
        paint_card(f, a, card, it, i == a.row);
        a.hit(card, format!("row:{i}"));
    }
    if let Some(it) = items.get(a.row) {
        selection(f, a, inspector, it);
        text(
            f,
            r.x + 2,
            r.bottom() - 1,
            r.width - 4,
            &format!("{} / {count}     {}–{end} visible", a.row + 1, start + 1),
            DIM,
            BG,
        );
    } else {
        text(
            f,
            inspector.x + 2,
            inspector.y + 2,
            inspector.width - 4,
            "No selection",
            DIM,
            PANEL,
        );
        text(
            f,
            r.x + 2,
            r.y + 2,
            width,
            "No matches · Esc clears filter",
            GOLD,
            PANEL,
        );
    }
}
