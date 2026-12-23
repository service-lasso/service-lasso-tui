//! A selected-service retained log snapshot, never a fleet or rate projection.
use crossterm::event::KeyCode;
use lasso_core::Record;
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph},
};

pub(super) struct LogView<'a> {
    pub rows: &'a [Record],
    pub visible: &'a [usize],
    pub cursor: usize,
    pub offset: usize,
    pub scope: Option<&'a str>,
}
pub(super) struct LogRender {
    pub hits: Vec<(Rect, usize)>,
    pub actions: Vec<(Rect, KeyCode)>,
    pub inspector: Rect,
    pub limit: usize,
}
const PANEL: Color = Color::Rgb(14, 23, 34);
const INK: Color = Color::Rgb(223, 235, 245);
const DIM: Color = Color::Rgb(145, 167, 189);
const CYAN: Color = Color::Rgb(85, 228, 214);
const LAV: Color = Color::Rgb(179, 161, 255);
const LINE: Color = Color::Rgb(54, 76, 96);
const FOCUS: Color = Color::Rgb(21, 56, 63);
fn safe(s: &str) -> String {
    s.replace(
        |c: char| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'),
        " ",
    )
}
fn field<'a>(row: &'a Record, key: &str) -> Option<&'a str> {
    row.fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}
fn stream(row: &Record) -> &str {
    field(row, "stream").unwrap_or(&row.state)
}
fn color(row: &Record) -> Color {
    if stream(row) == "stderr" { LAV } else { DIM }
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
fn text(f: &mut Frame<'_>, r: Rect, s: &str, c: Color) {
    if r.width > 0 && r.height > 0 {
        f.render_widget(Paragraph::new(ellipsize(s, r.width)).fg(c), r);
    }
}
fn pane(f: &mut Frame<'_>, r: Rect, title: &str, accent: Color) {
    f.render_widget(
        Block::bordered()
            .title(Line::styled(
                format!("─ {} ", safe(title)),
                Style::new().fg(accent),
            ))
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(accent)
            .bg(PANEL),
        r,
    );
}
pub(super) fn draw(f: &mut Frame<'_>, area: Rect, view: LogView<'_>) -> LogRender {
    let mut out = LogRender {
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
        .filter_map(|(slot, &index)| {
            view.rows
                .get(index)
                .filter(|row| row.service.as_deref() == view.scope && view.scope.is_some())
                .map(|row| (slot, row))
        })
        .collect::<Vec<_>>();
    let stdout = items.iter().filter(|(_, r)| stream(r) == "stdout").count();
    let stderr = items.iter().filter(|(_, r)| stream(r) == "stderr").count();
    let name = |row: &Record| {
        format!(
            "{} {}",
            field(row, "time")
                .map(|t| t
                    .split_once('T')
                    .map(|(_, t)| t.trim_end_matches('Z'))
                    .unwrap_or(t))
                .unwrap_or("—"),
            view.scope.unwrap_or("unreported")
        )
    };
    let split = (area.width - 1) * 57 / 100;
    let list = Rect::new(area.x, area.y, split, area.height);
    let context = Rect::new(
        list.right() + 1,
        area.y,
        area.width - split - 1,
        area.height,
    );
    pane(f, list, "Live logs", CYAN);
    pane(f, context, "Inspector", LINE);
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
    let left = (list.width - 6) * 40 / 100;
    let right = ((list.width - 6) * 29 / 100).min(18);
    let middle = list.width - 6 - left - right;
    let x = list.x + 3;
    let y = list.y + 1;
    for (dx, w, label) in [
        (0, left, "Item"),
        (left, middle, "Value"),
        (left + middle, right, "State"),
    ] {
        text(f, Rect::new(x + dx, y, w, 1), label, DIM);
    }
    let capacity = usize::from(list.height - 3);
    let first = selected_pos.saturating_sub(capacity.saturating_sub(1));
    for (j, (slot, row)) in items.iter().skip(first).take(capacity).enumerate() {
        let yy = y + 1 + j as u16;
        let hit = Rect::new(list.x + 1, yy, list.width - 2, 1);
        let active = *slot == view.cursor;
        if active {
            f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
            text(f, Rect::new(hit.x, yy, 1, 1), "›", CYAN);
        }
        text(
            f,
            Rect::new(x, yy, left - 1, 1),
            &name(row),
            if active { CYAN } else { INK },
        );
        text(
            f,
            Rect::new(x + left, yy, middle - 1, 1),
            field(row, "text").unwrap_or(&row.summary),
            DIM,
        );
        text(
            f,
            Rect::new(x + left + middle, yy, right, 1),
            stream(row),
            color(row),
        );
        out.hits.push((hit, *slot));
    }
    let Some(row) = selected else {
        text(
            f,
            Rect::new(context.x + 2, context.y + 2, context.width - 4, 1),
            &view
                .scope
                .map(|scope| format!("Service: {scope}"))
                .unwrap_or_else(|| "No running service".into()),
            DIM,
        );
        if view.scope.is_some() {
            text(
                f,
                Rect::new(context.x + 2, context.y + 3, context.width - 4, 1),
                "No retained records",
                DIM,
            );
        }
        return out;
    };
    let x = context.x + 2;
    let y = context.y + 2;
    let width = context.width - 4;
    text(f, Rect::new(x, y, width, 1), &name(row), CYAN);
    text(
        f,
        Rect::new(x, y + 1, width, 1),
        &format!(
            "{}  ·  {}",
            field(row, "text").unwrap_or(&row.summary),
            stream(row)
        ),
        color(row),
    );
    text(
        f,
        Rect::new(x, y + 2, width, 1),
        &"─".repeat(usize::from(width)),
        LINE,
    );
    let lines = vec![
        Line::raw(format!(
            "Service: {}  ·  {}",
            view.scope.unwrap_or("unreported"),
            stream(row)
        )),
        Line::raw(field(row, "time").unwrap_or("Timestamps unreported")),
        Line::default(),
        Line::raw(safe(field(row, "text").unwrap_or(&row.summary))),
        Line::raw(format!("stdout {stdout} · stderr {stderr}")),
        Line::raw("bounded retained snapshot · levels unreported"),
        Line::raw(format!(
            "Run: {}",
            field(row, "runId").unwrap_or("unreported")
        )),
        Line::raw(format!(
            "Truncated: {}",
            field(row, "truncated").unwrap_or("unreported")
        )),
    ];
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
    let hit = Rect::new(x, context.bottom() - 2, width, 1);
    f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
    text(f, hit, "l Open logs", CYAN);
    out.actions.push((hit, KeyCode::Char('l')));
    out
}
