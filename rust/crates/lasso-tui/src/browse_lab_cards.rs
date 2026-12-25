use super::icons;
use super::*;

const BLUE: Color = Color::Rgb(110, 183, 255);
const ACTIVE: Color = Color::Rgb(17, 39, 49);
const BRIGHT: Color = Color::Rgb(229, 244, 250);

fn frame(f: &mut Frame, r: Rect, selected: bool) -> Color {
    let bg = if selected { ACTIVE } else { PANEL };
    f.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(if selected { CYAN } else { LINE })
            .bg(bg),
        r,
    );
    bg
}

fn action(f: &mut Frame, a: &mut App, r: Rect, i: usize, it: &Item, bg: Color) {
    let label = if it.action.is_empty() {
        "Details"
    } else if it.action == "Open Summary" {
        "Inspect"
    } else {
        &it.action
    };
    let label = format!(" {label} › ");
    let x = r.right() - 2 - Line::raw(&label).width() as u16;
    let (fg, b) = if a.row == i { (BG, CYAN) } else { (CYAN, bg) };
    button(
        f,
        a,
        x,
        r.bottom() - 2,
        &label,
        &format!("activate:{i}"),
        fg,
        b,
    );
}
fn package(f: &mut Frame, a: &mut App, r: Rect, i: usize, it: &Item) {
    let selected = i == a.row;
    let bg = frame(f, r, selected);
    a.hit(r, format!("row:{i}"));
    let x = r.x + 12;
    let w = r.width - 14;
    let y = r.y + 1;
    let accent = icons::accent(&it.name);
    icons::draw(f, r.x + 2, y + (r.height - 6) / 2, &it.name, bg);
    let (symbol, color) = match it.state.as_str() {
        "available" => ("+", CYAN),
        "installed" | "registered" | "current" => ("✓", GREEN),
        "disabled" => ("×", RED),
        "update" => ("↑", GOLD),
        _ => ("◆", LAV),
    };
    let state = format!("{symbol} {}", it.state);
    let version = if it.value.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        format!("v{}", it.value)
    } else {
        it.value.clone()
    };
    let name = if it.name == "Up to date" {
        "All services"
    } else {
        &it.name
    };
    text(f, x, y, w, name, BRIGHT, bg);
    f.buffer_mut()
        .set_style(Rect::new(x, y, w, 1), Style::default().bold());
    let label = it.purpose.as_str();
    text(
        f,
        x,
        y + 1,
        w,
        if label.is_empty() {
            "No pending updates"
        } else {
            label
        },
        FG,
        bg,
    );
    text(f, x, y + 2, w, &version, accent, bg);
    if r.height >= 7 {
        text(f, x, y + 3, w, &state, color, bg);
        if r.height >= 8
            && let Some(s) = a.env.services.iter().find(|s| s.id == it.name)
            && it.state == "installed"
        {
            text(
                f,
                r.x + 2,
                r.bottom() - 2,
                12,
                &format!(":{}", s.port),
                DIM,
                bg,
            );
        }
    } else {
        text(f, r.x + 2, r.y, 16, &format!(" {state} "), color, bg);
    }
    if r.height >= 8 && it.state != "installed" && a.demo {
        let source = if it.detail.contains("Source    community") {
            "community"
        } else if it.state == "current" {
            ""
        } else {
            "stable"
        };
        text(f, r.x + 2, r.bottom() - 2, 10, source, DIM, bg);
    }
    action(f, a, r, i, it, bg);
}
fn spark(points: &[f64], w: usize) -> String {
    let peak = points.iter().copied().fold(0.1, f64::max);
    points
        .iter()
        .skip(points.len().saturating_sub(w))
        .map(|v| ['·', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(v / peak * 8.).round() as usize])
        .collect()
}
fn group_card(f: &mut Frame, a: &mut App, r: Rect, i: usize, it: &Item, column_width: u16) {
    let bg = frame(f, r, a.row == i);
    a.hit(r, format!("row:{i}"));
    let color = match it.name.split_whitespace().next().unwrap_or_default() {
        "Edge" => BLUE,
        "Application" => CYAN,
        "Data" => LAV,
        _ => GOLD,
    };
    let x = r.x + 2;
    let end = r.right() - 2;
    let members: Vec<_> = it
        .cmd
        .trim_start_matches("group:")
        .split_whitespace()
        .filter_map(|id| a.env.services.iter().position(|s| s.id == id))
        .collect();
    let n = members.len();
    let ready = members
        .iter()
        .filter(|&&j| a.env.services[j].status == "healthy")
        .count();
    let title = format!(" ◆ {} ", it.name);
    text(f, x, r.y, 20, &title, color, bg);
    let summary = format!(" {ready}/{n} ready ");
    text(
        f,
        end - summary.len() as u16,
        r.y,
        14,
        &summary,
        if ready == n { GREEN } else { GOLD },
        bg,
    );
    let roomy = r.height >= 12;
    let large = column_width >= 55;
    let cpu_x = end - if large { 17 } else { 6 };
    let col = x + 12;
    let mut y = r.y + 1;
    if r.height >= 10 {
        text(f, x, y, 10, "SERVICE", DIM, bg);
        text(f, col, y, 10, "HEALTH", DIM, bg);
        if large {
            text(f, end - 8, y, 8, "  MEMORY", DIM, bg);
        }
        text(f, cpu_x, y, 6, "   CPU", DIM, bg);
        if column_width >= 67 {
            text(f, col + 12, y, 10, "PORT", DIM, bg);
        }
        y += 1;
    }
    let mut history = [0.0; 60];
    let mut cpu = 0.;
    let mut mem = 0;
    for j in members {
        let s = &a.env.services[j];
        let (sym, c) = match s.status {
            "healthy" => ("●", GREEN),
            "degraded" => ("▲", GOLD),
            "starting" => ("◌", BLUE),
            _ => ("○", DIM),
        };
        let row = Rect::new(x - 1, y, r.width - 2, 1);
        let hover = row.contains(a.mouse.into());
        let b = if hover { SEL } else { bg };
        f.buffer_mut().set_style(row, Style::default().bg(b));
        text(f, x, y, 11, s.id, if hover { CYAN } else { BRIGHT }, b);
        text(f, col, y, 11, &format!("{sym} {}", s.status), c, b);
        if column_width >= 67 {
            text(f, col + 12, y, 6, &s.port.to_string(), DIM, b);
        }
        let sx = if column_width >= 67 {
            col + 19
        } else {
            col + 11
        };
        if cpu_x > sx + 4 {
            text(
                f,
                sx,
                y,
                cpu_x - sx - 1,
                &spark(&s.points, (cpu_x - sx - 1) as usize),
                color,
                b,
            );
        }
        let running = matches!(s.status, "healthy" | "degraded");
        text(
            f,
            cpu_x,
            y,
            6,
            &if running {
                format!("{:5.1}%", s.cpu)
            } else {
                "     —".into()
            },
            FG,
            b,
        );
        if large {
            text(
                f,
                end - 8,
                y,
                8,
                &if running {
                    format!("{:4} MiB", s.mem)
                } else {
                    "       —".into()
                },
                LAV,
                b,
            );
        }
        for (sum, v) in history.iter_mut().rev().zip(s.points.iter().rev()) {
            *sum += v;
        }
        cpu += s.cpu;
        mem += s.mem;
        let id = s.id;
        a.hit(row, format!("member:{i}:{id}"));
        y += 1;
    }
    if roomy {
        let line = r.y + 7;
        let inner = r.width - 4;
        text(f, x, line, inner, &"─".repeat(inner as usize), LINE, bg);
        text(f, x + 1, line, 18, " CPU · 2 min ", color, bg);
        let peak = history.iter().copied().fold(0.0, f64::max);
        if inner >= 34 {
            text(
                f,
                end - 14,
                line,
                14,
                &format!(" peak {peak:.1}% "),
                DIM,
                bg,
            );
        }
        let h = r.bottom() - 4 - line;
        // Aggregate samples by time across the entire group, then scale to the visible width.
        let values: Vec<u64> = (0..inner as usize)
            .map(|i| {
                let start = i * 60 / inner as usize;
                let stop = ((i + 1) * 60 / inner as usize).max(start + 1);
                (history[start..stop].iter().sum::<f64>() * 100.0 / (stop - start) as f64).round()
                    as u64
            })
            .collect();
        f.render_widget(
            ratatui::widgets::Sparkline::default()
                .data(&values)
                .max(((peak * 100.0).ceil() as u64).max(1))
                .style(Style::default().fg(color).bg(bg)),
            Rect::new(x, line + 1, inner, h),
        );
    }
    let totals = if column_width >= 49 {
        format!("{cpu:.1}% CPU  ·  {mem} MiB")
    } else {
        format!("{cpu:.1}% CPU")
    };
    text(f, x, r.bottom() - 2, r.width - 20, &totals, color, bg);
    action(f, a, r, i, it, bg);
}
pub(super) fn draw(f: &mut Frame, a: &mut App, r: Rect) {
    let groups = a.view == 1;
    let items = a.items();
    let count = items.len();
    a.row = a.row.min(count.saturating_sub(1));
    let cols = if groups {
        2
    } else {
        ((r.width + 1) / 38).clamp(2, 6)
    };
    let avail = r.height - 1;
    let rows = if groups {
        2
    } else {
        ((avail + 1) / if avail >= 26 { 9 } else { 7 }).max(1)
    };
    let height = if groups {
        (avail / 2).min(16)
    } else {
        ((avail + 1) / rows - 1).min(8)
    };
    let gap = if groups && avail < height * 2 + 1 {
        0
    } else {
        1
    };
    a.ui.columns = cols as usize;
    a.ui.page_size = (cols * rows) as usize;
    let selected_row = a.row / cols as usize;
    let max_start = count.div_ceil(cols as usize).saturating_sub(rows as usize);
    a.scroll = a
        .scroll
        .min(max_start)
        .min(selected_row)
        .max((selected_row + 1).saturating_sub(rows as usize));
    let start = a.scroll * cols as usize;
    let end = (start + a.ui.page_size).min(count);
    let title = if count == 0 {
        format!("{} · 0", a.tab)
    } else {
        format!("{} · {}–{} of {count}", a.tab, start + 1, end)
    };
    text(f, r.x + 1, r.y, 37, &title, FG, BG);
    if !a.filter.is_empty() {
        text(
            f,
            r.x + 38,
            r.y,
            r.width - 52,
            &format!("/ {}", a.filter),
            CYAN,
            BG,
        )
    } else if groups && r.width >= 94 {
        text(
            f,
            r.x + 30,
            r.y,
            r.width - 45,
            "Click a service to inspect  ·  Enter opens the group",
            DIM,
            BG,
        )
    } else if !groups && r.width >= 96 && a.tab == "Browse" {
        let available = items.iter().filter(|it| it.state == "available").count();
        let installed = items.iter().filter(|it| it.state == "installed").count();
        text(
            f,
            r.x + 30,
            r.y,
            45,
            &format!("{available} available   ·   {installed} installed"),
            DIM,
            BG,
        )
    }
    button(f, a, r.right() - 12, r.y, " / Filter ", "/", CYAN, SEL);
    if count == 0 {
        text(
            f,
            r.x + 2,
            r.y + 3,
            r.width - 4,
            "No matches · Esc clears filter",
            GOLD,
            BG,
        );
    }
    for (idx, it) in items[start..end].iter().enumerate() {
        let col = idx as u16 % cols;
        let row = idx as u16 / cols;
        let left = col * (r.width + 1) / cols;
        let right = (col + 1) * (r.width + 1) / cols - 1;
        let card = Rect::new(
            r.x + left,
            r.y + 1 + row * (height + gap),
            right - left,
            height,
        );
        if groups {
            group_card(f, a, card, start + idx, it, (r.width - 1) / 2)
        } else {
            package(f, a, card, start + idx, it)
        }
    }
}
