//! Activity streams and operator controls. A rendered hit always uses the index
//! in the same filtered list that the explorer dispatches.
use super::*;
use ratatui::widgets::Sparkline;

const ICE: Color = Color::Rgb(229, 241, 250);
const SKY: Color = Color::Rgb(111, 184, 255);
const SHADE: Color = Color::Rgb(18, 31, 44);

fn semantic(state: &str) -> Color {
    match state {
        "active" | "on" | "healthy" | "enabled" | "valid" | "online" | "done" | "resolved"
        | "0 degraded" | "0 warnings" => GREEN,
        "ERROR" | "failed" | "denied" | "offline" => RED,
        "WARN" | "expiring" | "degraded" | "pending" => GOLD,
        "unread" | "running" | "starting" | "current" => CYAN,
        "masked" | "local" | "recorded" | "ordered" => LAV,
        "INFO" | "available" => SKY,
        s if s.ends_with("warnings") || s.ends_with("degraded") => GOLD,
        _ => DIM,
    }
}
fn label(f: &mut Frame, r: Rect, s: &str, c: Color, bg: Color) {
    if r.width == 0 {
        return;
    }
    if Line::raw(s).width() > r.width as usize {
        text(f, r.x, r.y, r.width - 1, s, c, bg);
        text(f, r.right() - 1, r.y, 1, "…", c, bg);
    } else {
        text(f, r.x, r.y, r.width, s, c, bg)
    }
}
fn bar(f: &mut Frame, a: &mut App, r: Rect, n: usize) {
    panel(f, r, &format!("{} · {n}", a.tab), CYAN);
    let max = (r.width.saturating_sub(32) as usize).min(20);
    let q = if a.filter.is_empty() {
        "Filter".to_string()
    } else {
        a.filter.chars().take(max).collect()
    };
    let width = (Line::raw(&q).width() as u16 + 4).min(r.width - 24);
    let hit = Rect::new(r.right() - width - 2, r.y, width, 1);
    label(f, hit, &format!(" / {q} "), CYAN, PANEL);
    a.hit(hit, "/");
}
fn pagination(a: &mut App, n: usize, capacity: usize) -> std::ops::Range<usize> {
    a.ui.page_size = capacity.max(1);
    a.scroll = a
        .scroll
        .min(a.row)
        .min(n.saturating_sub(a.ui.page_size))
        .max((a.row + 1).saturating_sub(a.ui.page_size));
    a.scroll..(a.scroll + a.ui.page_size).min(n)
}
fn select_row(f: &mut Frame, a: &mut App, r: Rect, i: usize) -> Color {
    let bg = if a.row == i {
        SEL
    } else if r.contains(a.mouse.into()) {
        SHADE
    } else {
        PANEL
    };
    f.buffer_mut().set_style(r, Style::default().bg(bg));
    if a.row == i {
        for y in r.y..r.bottom() {
            text(f, r.x, y, 1, "▌", CYAN, bg)
        }
    }
    a.hit(r, format!("row:{i}"));
    bg
}
fn action(f: &mut Frame, a: &mut App, r: Rect, it: &Item) {
    let caption = if it.action.is_empty() {
        "Read details"
    } else {
        &it.action
    };
    let s = format!(
        " ↵ {} ",
        caption
            .chars()
            .take(r.width.saturating_sub(8) as usize)
            .collect::<String>()
    );
    button(f, a, r.x + 2, r.bottom() - 2, &s, "enter", BG, CYAN);
    button(f, a, r.right() - 10, r.y, " v Read ", "v", LAV, PANEL);
}
fn summary(f: &mut Frame, a: &mut App, r: Rect, it: &Item) {
    let (sym, name) = match a.tab {
        "Runtime" => ("◈", "Runtime"),
        "Instances" => ("◆", "Profile"),
        "Security" => ("◇", "Security"),
        "Access control" => ("●", "Identity"),
        "Secrets Broker" => ("◉", "Lease"),
        "MCP" => ("◇", "Tool"),
        "Automatic startup" => ("◷", "Startup"),
        _ => ("◎", "Probe"),
    };
    panel(f, r, name, LAV);
    let x = r.x + 2;
    let w = r.width - 4;
    label(
        f,
        Rect::new(x, r.y + 1, w, 1),
        &format!("{sym} {}", it.name),
        ICE,
        PANEL,
    );
    label(f, Rect::new(x, r.y + 2, w, 1), &it.value, LAV, PANEL);
    text(
        f,
        x,
        r.y + 3,
        w,
        &format!("● {}", it.state),
        semantic(&it.state),
        PANEL,
    );
    let detail = Rect::new(x, r.y + 5, w, r.height - 8);
    let body = it.detail.as_str();
    f.render_widget(
        Paragraph::new(body).fg(FG).wrap(Wrap { trim: false }),
        detail,
    );
    if r.height >= 22 && a.demo {
        let extra = match a.tab {
            "Access control" if it.state == "off" => {
                Some(("Access suspended", "Enable to restore the assigned role."))
            }
            "Access control" if it.state != "current" => Some((
                "Review required",
                "Changes affect this simulated instance only.",
            )),
            "Instances" => Some((
                "Session boundary",
                "Changes in other profiles are preserved.",
            )),
            "Secrets Broker" => Some(("Masked delivery", "Raw values are never displayed.")),
            "MCP" if it.value == "service.restart" => {
                Some(("Approval boundary", "A restart requires a separate review."))
            }
            "Automatic startup" => Some((
                "Activation",
                "Runtime changes take effect on a simulated launch.",
            )),
            _ => None,
        };
        if let Some((heading, info)) = extra {
            text(f, x, r.bottom() - 8, w, heading, LAV, PANEL);
            f.render_widget(
                Paragraph::new(info).fg(DIM).wrap(Wrap { trim: true }),
                Rect::new(x, r.bottom() - 7, w, 4),
            );
        }
        if a.tab == "Runtime"
            && let Some(sample) = a.env.history.last()
        {
            let w = w.min(60);
            let data: Vec<_> = a
                .env
                .history
                .iter()
                .rev()
                .take(w as usize)
                .rev()
                .map(|s| (s.cpu * 100.) as u64)
                .collect();
            text(
                f,
                x,
                r.bottom() - 11,
                w,
                &format!("Host CPU  {:.1}%", sample.cpu),
                LAV,
                PANEL,
            );
            f.render_widget(
                Sparkline::default()
                    .data(&data)
                    .style(Style::default().fg(CYAN)),
                Rect::new(x, r.bottom() - 10, w, 6),
            );
        }
        if a.tab == "Security" {
            text(f, x, r.bottom() - 11, w, "CERTIFICATE LIFETIME", DIM, PANEL);
            for (i, (host, initial)) in [
                ("*.lasso.test", 8),
                ("auth.lasso.test", 47),
                ("collector.local", 63),
            ]
            .iter()
            .enumerate()
            {
                let days = a
                    .env
                    .data
                    .get(&format!("cert:{host}"))
                    .and_then(|v| v.split_whitespace().next()?.parse::<u16>().ok())
                    .unwrap_or(*initial);
                let y = r.bottom() - 10 + i as u16 * 2;
                text(f, x, y, w, host, FG, PANEL);
                let c = if days < 14 { GOLD } else { GREEN };
                text(f, x + w - 5, y, 5, &format!("{days:>3} d"), c, PANEL);
                text(f, x, y + 1, w, &"━".repeat(w as usize), LINE, PANEL);
                text(
                    f,
                    x,
                    y + 1,
                    w,
                    &"━".repeat((days.min(90) * w / 90) as usize),
                    c,
                    PANEL,
                );
            }
        }
        if a.tab == "Diagnostics"
            && let Some(s) = a.env.services.iter().find(|s| s.id == it.name)
        {
            cpu(f, Rect::new(x, r.bottom() - 11, w, 7), s);
        }
    }
    action(f, a, r, it);
}
fn cpu(f: &mut Frame, r: Rect, s: &Service) {
    let data: Vec<_> = s
        .points
        .iter()
        .rev()
        .take(r.width as usize)
        .rev()
        .map(|v| (v * 100.).round() as u64)
        .collect();
    text(
        f,
        r.x,
        r.y,
        r.width,
        &format!("CPU  {:.1}% · {} MiB", s.cpu, s.mem),
        LAV,
        PANEL,
    );
    if r.height > 1 {
        f.render_widget(
            Sparkline::default()
                .data(&data)
                .style(Style::default().fg(CYAN)),
            Rect::new(r.x, r.y + 1, r.width, r.height - 1),
        );
    }
}
fn admin(f: &mut Frame, a: &mut App, r: Rect, items: &[Item]) {
    let [l, _, right] = Layout::horizontal([
        Constraint::Percentage(59),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(r);
    bar(f, a, l, items.len());
    let x = l.x + 2;
    let w = l.width - 4;
    let diag = a.tab == "Diagnostics";
    let stride = if diag {
        1
    } else if l.height >= 25 {
        4
    } else {
        2
    };
    let spec = match a.tab {
        "Runtime" => ("Component", "Context", "Runtime state"),
        "Access control" => ("Principal", "Role", "Access"),
        "Instances" => ("Instance", "Address", "Connection"),
        "Security" => ("Control", "Scope", "Protection"),
        "Secrets Broker" => ("Binding", "Lease", "Delivery"),
        "MCP" => ("Capability", "Tool", "Policy"),
        "Automatic startup" => ("Setting", "Scope", "Policy"),
        _ => ("Service", "Port", "Readiness"),
    };
    let first = if diag {
        (w / 3).clamp(15, 26)
    } else {
        (w * 40 / 100).clamp(18, 32)
    };
    let third = if w >= 51 { 15 } else { 11 };
    let second = w - first - third;
    text(f, x, l.y + 1, first - 1, spec.0, DIM, PANEL);
    text(f, x + first, l.y + 1, second - 1, spec.1, DIM, PANEL);
    text(f, x + first + second, l.y + 1, third, spec.2, DIM, PANEL);
    let page = pagination(a, items.len(), ((l.height - 4) / stride) as usize);
    for (j, i) in page.enumerate() {
        let it = &items[i];
        let y = l.y + 2 + j as u16 * stride;
        let row = Rect::new(l.x + 1, y, l.width - 2, stride);
        let bg = select_row(f, a, row, i);
        label(
            f,
            Rect::new(x, y, first - 1, 1),
            &it.name,
            if i == a.row { CYAN } else { ICE },
            bg,
        );
        label(
            f,
            Rect::new(x + first, y, second - 1, 1),
            &it.value,
            LAV,
            bg,
        );
        let state = match it.state.as_str() {
            "on" => "◉ ON".into(),
            "off" => "○ OFF".into(),
            s => format!("● {s}"),
        };
        label(
            f,
            Rect::new(x + first + second, y, third, 1),
            &state,
            semantic(&it.state),
            bg,
        );
        if stride > 1 {
            let context = match a.tab {
                "Instances" if a.demo => format!("{}  ·  isolated lab", it.value),
                "Secrets Broker" => {
                    if it.value.starts_with("TTL") {
                        format!("services/{}   ••••••••", it.name)
                    } else {
                        it.detail.clone()
                    }
                }
                "Access control" if it.state == "off" => "Disabled · no active grants".to_string(),
                _ => it.detail.lines().next().unwrap_or("").into(),
            };
            label(f, Rect::new(x, y + 1, w, 1), &context, DIM, bg);
            if stride >= 4 {
                let note = if it.state == "current" {
                    "Session in use".into()
                } else if it.cmd.is_empty() {
                    "Details".into()
                } else {
                    format!("↵ {}", it.action)
                };
                label(
                    f,
                    Rect::new(x, y + 2, w, 1),
                    &note,
                    if i == a.row { CYAN } else { DIM },
                    bg,
                );
                if note.starts_with('↵') {
                    a.hit(
                        Rect::new(x, y + 2, Line::raw(&note).width() as u16, 1),
                        format!("activate:{i}"),
                    );
                }
                text(f, x, y + 3, w, &"─".repeat(w as usize), LINE, bg);
            }
        } else if w > 63
            && let Some(s) = a.env.services.iter().find(|s| s.id == it.name)
        {
            let n = (second - 10).min(30);
            let data: Vec<_> = s
                .points
                .iter()
                .rev()
                .take(n as usize)
                .rev()
                .map(|v| (v * 100.) as u64)
                .collect();
            f.render_widget(
                Sparkline::default()
                    .data(&data)
                    .style(Style::default().bg(bg).fg(SKY)),
                Rect::new(x + first + 8, y, n, 1),
            );
        }
    }
    let status = if !a.demo {
        format!("{} admitted records", items.len())
    } else if diag {
        let n = a
            .env
            .services
            .iter()
            .filter(|s| s.status == "healthy")
            .count();
        format!(
            "{n}/{} healthy  ·  {} need attention",
            a.env.services.len(),
            a.env.services.len() - n
        )
    } else if a.tab == "Access control" {
        let active = items.iter().filter(|it| it.state != "off").count();
        format!("{active} enabled  ·  {} disabled", items.len() - active)
    } else {
        format!(
            "◆ {}  ·  {} of {}",
            a.env.data["env"],
            a.row + 1,
            items.len()
        )
    };
    label(f, Rect::new(x, l.bottom() - 2, w, 1), &status, DIM, PANEL);
    summary(f, a, right, &items[a.row]);
}

pub(super) fn draw(f: &mut Frame, a: &mut App, r: Rect) {
    let items = a.items();
    a.row = a.row.min(items.len().saturating_sub(1));
    if items.is_empty() {
        bar(f, a, r, 0);
        text(
            f,
            r.x + 2,
            r.y + 2,
            r.width - 4,
            "No matching records · Esc clears filter",
            GOLD,
            PANEL,
        );
        return;
    }
    match (a.view, a.tab) {
        (7, _) => admin(f, a, r, &items),
        (4, "Live logs") => logs(f, a, r, &items),
        _ => timeline(f, a, r, &items),
    }
}
fn source<'a>(tab: &str, it: &'a Item) -> &'a str {
    match tab {
        "Events" | "Live logs" => it.name.split_once(' ').map_or(&it.name, |p| p.1),
        "Queue" => it.name.split_whitespace().last().unwrap_or(""),
        "Inbox" => &it.value,
        _ => &it.name,
    }
}
fn stamp<'a>(tab: &str, it: &'a Item) -> &'a str {
    if it.cmd.starts_with("direct:receipt:") {
        return &it.value;
    }
    match tab {
        "Events" | "Live logs" => it.name.split_whitespace().next().unwrap_or("—"),
        "History" => &it.state,
        "Audit" => it.detail.split_whitespace().next().unwrap_or("—"),
        _ => "",
    }
}
fn logs(f: &mut Frame, a: &mut App, r: Rect, items: &[Item]) {
    let dock = if r.height >= 27 { 8 } else { 6 };
    let list = Rect::new(r.x, r.y, r.width, r.height - dock);
    let bottom = Rect::new(r.x, list.bottom(), r.width, dock);
    bar(f, a, list, items.len());
    let x = list.x + 2;
    let w = list.width - 4;
    let n = items
        .iter()
        .filter(|it| it.state == if a.demo { "WARN" } else { "stdout" })
        .count();
    let errors = items
        .iter()
        .filter(|it| it.state == if a.demo { "ERROR" } else { "stderr" })
        .count();
    let status = if a.frozen() {
        "◌ Frozen"
    } else if a.paused {
        "Ⅱ Paused"
    } else if a.row == 0 {
        if a.demo { "● Latest" } else { "● Retained" }
    } else {
        if a.demo { "Home Latest" } else { "Home First" }
    };
    button(
        f,
        a,
        x,
        list.y + 1,
        status,
        "home",
        if a.row == 0 { GREEN } else { GOLD },
        PANEL,
    );
    text(
        f,
        x + 14,
        list.y + 1,
        12,
        &format!("{n} {}", if a.demo { "warn" } else { "stdout" }),
        if a.demo { GOLD } else { DIM },
        PANEL,
    );
    text(
        f,
        x + 25,
        list.y + 1,
        12,
        &format!("{errors} {}", if a.demo { "error" } else { "stderr" }),
        if !a.demo {
            LAV
        } else if errors == 0 {
            DIM
        } else {
            RED
        },
        PANEL,
    );
    // The strip is chronological. For compact displays the highest severity wins its bucket.
    let bins = if a.demo {
        (w - 39).min(items.len() as u16) as usize
    } else {
        0
    };
    for j in 0..bins {
        let sample = &items[j * items.len() / bins..(j + 1) * items.len() / bins];
        let c = if sample.iter().any(|it| it.state == "ERROR") {
            RED
        } else if sample.iter().any(|it| it.state == "WARN") {
            GOLD
        } else {
            SKY
        };
        text(
            f,
            x + w - 1 - j as u16,
            list.y + 1,
            1,
            if c == SKY { "▃" } else { "█" },
            c,
            PANEL,
        );
    }
    let service_width = if w >= 97 { 20 } else { 13 };
    text(
        f,
        x,
        list.y + 2,
        w,
        if a.demo {
            "TIME      LEVEL   SERVICE"
        } else {
            "TIME      STREAM  SERVICE"
        },
        DIM,
        PANEL,
    );
    text(
        f,
        x + 18 + service_width,
        list.y + 2,
        14,
        "MESSAGE",
        DIM,
        PANEL,
    );
    let page = pagination(a, items.len(), (list.height - 4) as usize);
    let current = source(a.tab, &items[a.row]);
    for (j, i) in page.enumerate() {
        let it = &items[i];
        let y = list.y + 3 + j as u16;
        let bg = select_row(f, a, Rect::new(x - 1, y, w + 2, 1), i);
        let id = source(a.tab, it);
        text(f, x, y, 9, stamp(a.tab, it), DIM, bg);
        text(f, x + 10, y, 7, &it.state, semantic(&it.state), bg);
        label(
            f,
            Rect::new(x + 18, y, service_width - 1, 1),
            id,
            if current == id { CYAN } else { LAV },
            bg,
        );
        label(
            f,
            Rect::new(x + 18 + service_width, y, w - 18 - service_width, 1),
            &it.value,
            if it.state == "WARN" { GOLD } else { FG },
            bg,
        );
    }
    let it = &items[a.row];
    panel(
        f,
        bottom,
        &format!("{} · {}", current, stamp(a.tab, it)),
        LAV,
    );
    let sw = if w >= 96 { 32 } else { 24 };
    let detail = Rect::new(x, bottom.y + 1, w - sw - 2, dock - 3);
    f.render_widget(
        Paragraph::new(it.value.as_str())
            .fg(ICE)
            .wrap(Wrap { trim: true }),
        detail,
    );
    if let Some(s) = a.env.services.iter().find(|s| s.id == current) {
        cpu(f, Rect::new(x + w - sw, bottom.y + 1, sw, dock - 2), s)
    }
    action(f, a, bottom, it);
    if w >= 82 {
        button(
            f,
            a,
            x + 25,
            bottom.bottom() - 2,
            if a.paused {
                " ▶ Resume "
            } else {
                " Ⅱ Pause "
            },
            " ",
            CYAN,
            SHADE,
        );
    }
}
fn timeline(f: &mut Frame, a: &mut App, r: Rect, items: &[Item]) {
    let [l, _, side] = Layout::horizontal([
        Constraint::Percentage(61),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(r);
    bar(f, a, l, items.len());
    let x = l.x + 2;
    let w = l.width - 4;
    let temporal = matches!(a.tab, "Events" | "History" | "Audit");
    let stride = if a.tab == "Operations" && l.height < 30 {
        1
    } else {
        2
    };
    let active = &items[a.row];
    let current = source(a.tab, active);
    let page = pagination(a, items.len(), ((l.height - 3) / stride) as usize);
    for (j, i) in page.enumerate() {
        let it = &items[i];
        let y = l.y + 1 + j as u16 * stride;
        let bg = select_row(f, a, Rect::new(x - 1, y, w + 2, stride), i);
        let stamp = stamp(a.tab, it);
        let id = source(a.tab, it);
        let c = if a.tab == "History" {
            SKY
        } else {
            semantic(&it.state)
        };
        let marker = if i == a.row {
            "◆"
        } else if matches!(it.state.as_str(), "WARN" | "degraded") {
            "▲"
        } else {
            "●"
        };
        text(f, x, y, 1, marker, c, bg);
        if temporal {
            text(f, x + 2, y, 9, stamp, DIM, bg);
        }
        let off = if temporal { 12 } else { 2 };
        let heading = if temporal { id } else { &it.name };
        let tag = if a.tab == "History" && !it.cmd.starts_with("direct:receipt:") {
            "operation"
        } else {
            &it.state
        };
        let remaining = w - off - 12;
        label(
            f,
            Rect::new(x + off, y, remaining, 1),
            heading,
            if id == current { CYAN } else { ICE },
            bg,
        );
        text(f, x + w - 11, y, 11, tag, c, bg);
        if stride == 2 {
            text(f, x, y + 1, 1, "│", LINE, bg);
            let caption = if matches!(a.tab, "Inbox" | "Queue") {
                it.detail.lines().next().unwrap_or("")
            } else {
                &it.value
            };
            label(
                f,
                Rect::new(x + 2, y + 1, w - 2, 1),
                caption,
                if i == a.row { FG } else { DIM },
                bg,
            );
        }
    }
    let count = items
        .iter()
        .filter(|it| source(a.tab, it) == current)
        .count();
    label(
        f,
        Rect::new(x, l.bottom() - 2, w, 1),
        &format!(
            "{} / {}   ·   {count} for {current}",
            a.row + 1,
            items.len()
        ),
        DIM,
        PANEL,
    );
    panel(f, side, "Context", LAV);
    let x = side.x + 2;
    let w = side.width - 4;
    label(f, Rect::new(x, side.y + 1, w, 1), current, ICE, PANEL);
    let detail_h = (side.height / 3).clamp(5, 9);
    let info = Rect::new(x, side.y + 3, w, detail_h);
    f.render_widget(
        Paragraph::new(active.detail.as_str())
            .fg(FG)
            .wrap(Wrap { trim: true }),
        info,
    );
    let mut y = info.bottom() + 1;
    text(
        f,
        x,
        y,
        w,
        if a.demo {
            "RELATED LOGS"
        } else {
            "RELATED LOGS NOT REPORTED"
        },
        LAV,
        PANEL,
    );
    y += 1;
    let mut seen = 0;
    for log in
        a.env.logs.iter().rev().filter(|e| {
            e.id == current && (e.time != stamp(a.tab, active) || e.text != active.value)
        })
    {
        if y + 2 > side.bottom() - 3 {
            break;
        }
        text(f, x, y, 9, &log.time, DIM, PANEL);
        text(f, x + 10, y, 7, &log.level, semantic(&log.level), PANEL);
        label(f, Rect::new(x, y + 1, w, 1), &log.text, FG, PANEL);
        y += 2;
        seen += 1;
    }
    if seen == 0 {
        text(
            f,
            x,
            y,
            w,
            if a.demo {
                "No retained logs"
            } else {
                "Not reported"
            },
            DIM,
            PANEL,
        )
    }
    action(f, a, side, active);
}
