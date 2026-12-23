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
const INK: Color = Color::Rgb(203, 219, 233);
const DIM: Color = Color::Rgb(144, 167, 188);
const CYAN: Color = Color::Rgb(77, 225, 210);
const LINE: Color = Color::Rgb(45, 67, 85);
const FOCUS: Color = Color::Rgb(21, 56, 63);

fn safe(s: &str) -> String {
    s.replace(
        |c: char| c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
        " ",
    )
}
fn text(f: &mut Frame<'_>, r: Rect, s: &str, color: Color) {
    if r.width > 0 && r.height > 0 {
        f.render_widget(Paragraph::new(safe(s)).style(Style::new().fg(color)), r);
    }
}
fn pane(f: &mut Frame<'_>, r: Rect, title: &str) {
    f.render_widget(
        Block::bordered()
            .title(format!(" {} ", safe(title)))
            .border_style(Style::new().fg(LINE))
            .bg(PANEL),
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
        "error" | "failed" | "critical" => Color::Rgb(255, 108, 118),
        "warning" | "blocked" => Color::Rgb(255, 189, 86),
        "success" | "completed" => Color::Rgb(99, 222, 159),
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
    if area.width < 8 || area.height < 5 {
        return out;
    }
    let wide = area.width >= 100;
    let split = if wide { area.width * 3 / 5 } else { area.width };
    let feed = Rect::new(area.x, area.y, split, area.height);
    pane(f, feed, view.title);
    let capacity = usize::from(feed.height.saturating_sub(3) / 3);
    let offset = view.cursor / capacity.max(1) * capacity;
    for (slot, (_index, row)) in view
        .visible
        .iter()
        .enumerate()
        .skip(offset)
        .take(capacity)
        .filter_map(|(slot, &index)| view.rows.get(index).map(|r| (slot, (index, r))))
    {
        let y = feed.y + 1 + ((slot - offset) * 3) as u16;
        let r = Rect::new(feed.x + 1, y, feed.width - 2, 2);
        let selected = slot == view.cursor;
        f.buffer_mut()
            .set_style(r, Style::new().bg(if selected { FOCUS } else { PANEL }));
        text(f, Rect::new(r.x + 1, y, 2, 1), "●", severity(row));
        let service = row.service.as_deref().unwrap_or(&row.name);
        let time = field(row, "createdAt").or_else(|| field(row, "time"));
        let label = match time {
            Some(time) => format!(
                "{}  {}",
                time.split_once('T')
                    .map(|(_, t)| t.trim_end_matches('Z'))
                    .unwrap_or(time),
                service
            ),
            None => service.to_owned(),
        };
        text(
            f,
            Rect::new(r.x + 4, y, r.width.saturating_sub(20), 1),
            &label,
            if selected { CYAN } else { INK },
        );
        if r.width > 22 {
            text(
                f,
                Rect::new(r.right() - 15, y, 14, 1),
                field(row, "severity").unwrap_or(&row.state),
                severity(row),
            );
        }
        text(
            f,
            Rect::new(r.x + 4, y + 1, r.width.saturating_sub(5), 1),
            &row.summary,
            DIM,
        );
        out.hits.push((r, slot));
    }
    text(
        f,
        Rect::new(feed.x + 2, feed.bottom() - 2, feed.width - 4, 1),
        &format!(
            "{} records · {}–{}",
            view.visible.len(),
            if view.visible.is_empty() {
                0
            } else {
                offset + 1
            },
            (offset + capacity).min(view.visible.len())
        ),
        DIM,
    );
    if !wide {
        return out;
    }
    let context = Rect::new(feed.right(), area.y, area.width - split, area.height);
    out.inspector = context;
    pane(f, context, "Context");
    let Some(row) = view
        .visible
        .get(view.cursor)
        .and_then(|&i| view.rows.get(i))
    else {
        text(
            f,
            Rect::new(context.x + 2, context.y + 2, context.width - 4, 1),
            "No selected record",
            DIM,
        );
        return out;
    };
    let inner = Rect::new(
        context.x + 2,
        context.y + 2,
        context.width - 4,
        context.height - 4,
    );
    let mut lines = vec![
        Line::styled(safe(&row.name), Style::new().fg(CYAN)),
        Line::styled(safe(&row.state), Style::new().fg(severity(row))),
        Line::default(),
        Line::raw(safe(&row.summary)),
        Line::default(),
    ];
    lines.extend(
        row.fields
            .iter()
            .map(|(k, v)| Line::styled(format!("{}: {}", safe(k), safe(v)), Style::new().fg(DIM))),
    );
    lines.push(Line::default());
    lines.push(Line::styled("Related records", Style::new().fg(CYAN)));
    if let Some(service) = row.service.as_deref() {
        lines.extend(
            view.rows
                .iter()
                .filter(|r| r.id != row.id && r.service.as_deref() == Some(service))
                .take(5)
                .map(|r| Line::raw(safe(&r.summary))),
        );
        let y = context.bottom() - 2;
        text(f, Rect::new(inner.x, y, 12, 1), "d Details", CYAN);
        text(f, Rect::new(inner.x + 13, y, 12, 1), "l Logs", CYAN);
        out.actions
            .push((Rect::new(inner.x, y, 12, 1), KeyCode::Char('d')));
        out.actions
            .push((Rect::new(inner.x + 13, y, 12, 1), KeyCode::Char('l')));
    }
    out.limit = lines
        .len()
        .saturating_sub(usize::from(inner.height.saturating_sub(1)));
    f.render_widget(
        Paragraph::new(lines).style(Style::new().fg(INK)).scroll((
            view.offset.min(out.limit).min(usize::from(u16::MAX)) as u16,
            0,
        )),
        Rect::new(
            inner.x,
            inner.y,
            inner.width,
            inner.height.saturating_sub(1),
        ),
    );
    out
}
