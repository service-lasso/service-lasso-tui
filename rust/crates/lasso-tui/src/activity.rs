//! Presentation only: admission, filtering and navigation remain with Browse.
use crossterm::event::KeyCode;
use lasso_core::Record;
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph},
};

pub(super) struct ActivityView<'a> {
    pub rows: &'a [Record],
    pub visible: &'a [usize],
    pub cursor: usize,
    pub offset: usize,
    pub title: &'a str,
}
pub(super) struct ActivityRender {
    pub hits: Vec<(Rect, usize)>,
    pub actions: Vec<(Rect, KeyCode)>,
    pub inspector: Rect,
    pub limit: usize,
}
const PANEL: Color = Color::Rgb(14, 24, 34);
const INK: Color = Color::Rgb(194, 211, 224);
const DIM: Color = Color::Rgb(132, 156, 178);
const CYAN: Color = Color::Rgb(77, 225, 210);
const LINE: Color = Color::Rgb(45, 67, 85);
const FOCUS: Color = Color::Rgb(21, 56, 63);

fn safe(s: &str) -> String {
    s.replace(
        |c: char| c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
        " ",
    )
}
fn ellipsize(s: &str, width: u16) -> String {
    let s = safe(s);
    if Line::raw(&s).width() <= usize::from(width) {
        return s;
    }
    let mut result = String::new();
    for ch in s.chars() {
        if Line::raw(format!("{result}{ch}")).width() + 1 > usize::from(width) {
            break;
        }
        result.push(ch);
    }
    result.push('…');
    result
}
fn wrap_lines(lines: Vec<Line<'_>>, width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width).max(1);
    let mut result = vec![];
    for line in lines {
        let text = line
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect::<String>();
        let text = safe(&text);
        let mut row = String::new();
        for word in text.split_whitespace() {
            if !row.is_empty() && Line::raw(format!("{row} {word}")).width() > width {
                result.push(Line::raw(std::mem::take(&mut row)));
            }
            if !row.is_empty() {
                row.push(' ');
            }
            for ch in word.chars() {
                if !row.is_empty() && Line::raw(format!("{row}{ch}")).width() > width {
                    result.push(Line::raw(std::mem::take(&mut row)));
                }
                row.push(ch);
            }
        }
        result.push(Line::raw(row));
    }
    result
}
fn text(f: &mut Frame<'_>, r: Rect, s: &str, color: Color) {
    if r.width > 0 && r.height > 0 {
        f.render_widget(
            Paragraph::new(ellipsize(s, r.width)).style(Style::new().fg(color)),
            r,
        );
    }
}
fn pane(f: &mut Frame<'_>, r: Rect, title: &str, accent: Color) {
    f.render_widget(
        Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(accent)
            .bg(PANEL)
            .title(Line::styled(format!("─ {title} "), Style::new().fg(accent))),
        r,
    );
}

fn field<'a>(row: &'a Record, key: &str) -> Option<&'a str> {
    row.fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}
fn severity(row: &Record) -> Color {
    match field(row, "severity").unwrap_or(&row.state) {
        "error" | "failed" | "critical" => Color::Rgb(255, 133, 136),
        "warning" | "blocked" => Color::Rgb(255, 197, 107),
        "success" | "completed" => Color::Rgb(108, 222, 163),
        _ => CYAN,
    }
}

pub(super) fn draw(f: &mut Frame<'_>, area: Rect, view: ActivityView<'_>) -> ActivityRender {
    let mut out = ActivityRender {
        hits: vec![],
        actions: vec![],
        inspector: Rect::default(),
        limit: 0,
    };
    if area.width < 40 || area.height < 8 {
        return out;
    }
    let items = view
        .visible
        .iter()
        .enumerate()
        .filter_map(|(slot, &index)| view.rows.get(index).map(|row| (slot, row)))
        .collect::<Vec<_>>();
    let split = area.width * 61 / 100;
    let list = Rect::new(area.x, area.y, split, area.height);
    let context = Rect::new(
        list.right() + 1,
        area.y,
        area.width - split - 1,
        area.height,
    );
    pane(f, list, view.title, CYAN);
    pane(f, context, "Context", LINE);
    out.inspector = context;
    let count = items.len();
    let selected = items
        .iter()
        .find(|(slot, _)| *slot == view.cursor)
        .map(|(_, row)| *row);
    let selected_pos = items
        .iter()
        .position(|(slot, _)| *slot == view.cursor)
        .unwrap_or(0);
    text(
        f,
        Rect::new(list.right() - 11, list.y, 10, 1),
        &format!(
            " {}/{} ",
            if count == 0 { 0 } else { selected_pos + 1 },
            count
        ),
        DIM,
    );
    let x = list.x + 2;
    let w = list.width - 4;
    let temporal = matches!(view.title, "Events" | "History" | "Audit");
    let stride = if view.title == "Operations" && list.height < 30 {
        1
    } else {
        2
    };
    let capacity = usize::from((list.height - 3) / stride).max(1);
    let first = selected_pos.saturating_sub(capacity - 1);
    for (j, (slot, row)) in items.iter().skip(first).take(capacity).enumerate() {
        let y = list.y + 1 + j as u16 * stride;
        let hit = Rect::new(list.x + 1, y, list.width - 2, stride);
        let active = *slot == view.cursor;
        if active {
            f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
        }
        text(
            f,
            Rect::new(x, y, 1, 1),
            if active { "◆" } else { "●" },
            severity(row),
        );
        let offset = if temporal { 12 } else { 2 };
        if temporal {
            let stamp = field(row, "time")
                .or_else(|| field(row, "createdAt"))
                .or_else(|| field(row, "at"))
                .unwrap_or("—");
            let stamp = stamp
                .split_once('T')
                .map_or(stamp, |(_, v)| v.trim_end_matches('Z'));
            text(f, Rect::new(x + 2, y, 9, 1), stamp, DIM);
        }
        text(
            f,
            Rect::new(x + offset, y, w.saturating_sub(offset + 12), 1),
            &row.name,
            if active { CYAN } else { INK },
        );
        text(
            f,
            Rect::new(x + w.saturating_sub(11), y, 11.min(w), 1),
            &row.state,
            severity(row),
        );
        if stride == 2 {
            text(f, Rect::new(x, y + 1, 1, 1), "│", LINE);
            text(
                f,
                Rect::new(x + 2, y + 1, w - 2, 1),
                &row.summary,
                if active { INK } else { DIM },
            );
        }
        out.hits.push((hit, *slot));
    }
    let Some(row) = selected else {
        text(
            f,
            Rect::new(context.x + 2, context.y + 2, context.width - 4, 1),
            "No selected record",
            DIM,
        );
        return out;
    };
    let x = context.x + 2;
    let y = context.y + 2;
    let width = context.width - 4;
    text(f, Rect::new(x, y, width, 1), &row.name.clone(), CYAN);
    text(
        f,
        Rect::new(x, y + 1, width, 1),
        &format!("{}  ·  {}", row.summary, row.state),
        severity(row),
    );
    text(
        f,
        Rect::new(x, y + 2, width, 1),
        &"─".repeat(usize::from(width)),
        LINE,
    );
    let lines = {
        let mut lines = vec![Line::raw(safe(&row.summary)), Line::default()];
        lines.extend(
            row.fields
                .iter()
                .map(|(k, v)| Line::raw(format!("{}: {}", safe(k), safe(v)))),
        );
        lines.push(Line::default());
        lines.push(Line::raw("RELATED RECORDS"));
        let related = view
            .rows
            .iter()
            .filter(|other| {
                row.service.is_some() && other.service == row.service && other.id != row.id
            })
            .take(8)
            .collect::<Vec<_>>();
        if related.is_empty() {
            lines.push(Line::raw("No retained related records"));
        }
        for other in related {
            lines.push(Line::raw(safe(&other.summary)));
        }
        lines
    };
    let capacity = usize::from(context.height.saturating_sub(9));
    let lines = wrap_lines(lines, width);
    out.limit = lines.len().saturating_sub(capacity);
    let wrapped = Paragraph::new(lines).fg(INK);
    f.render_widget(
        wrapped.scroll((
            view.offset.min(out.limit).min(usize::from(u16::MAX)) as u16,
            0,
        )),
        Rect::new(x, y + 4, width, capacity as u16),
    );
    if out.limit > 0 {
        text(
            f,
            Rect::new(x, context.bottom() - 3, width, 1),
            &format!(
                "PgUp/Dn  {}/{}",
                view.offset.min(out.limit) + capacity,
                out.limit + capacity
            ),
            DIM,
        );
    }
    if row.service.is_some() {
        let hit = Rect::new(x, context.bottom() - 2, 12, 1);
        text(f, hit, "d Details", CYAN);
        out.actions.push((hit, KeyCode::Char('d')));
        let hit = Rect::new(x + 13, context.bottom() - 2, width.saturating_sub(13), 1);
        text(f, hit, "l Logs", CYAN);
        out.actions.push((hit, KeyCode::Char('l')));
    }
    out
}
