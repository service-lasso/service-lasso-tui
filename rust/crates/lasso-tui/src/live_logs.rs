//! A selected-service retained log snapshot, never a fleet or rate projection.
use chrono::DateTime;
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
const PANEL: Color = Color::Rgb(14, 24, 34);
const INK: Color = Color::Rgb(203, 219, 233);
const DIM: Color = Color::Rgb(144, 167, 188);
const CYAN: Color = Color::Rgb(77, 225, 210);
const LAV: Color = Color::Rgb(184, 156, 255);
const LINE: Color = Color::Rgb(45, 67, 85);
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
fn text(f: &mut Frame<'_>, r: Rect, s: &str, c: Color) {
    if r.width > 0 && r.height > 0 {
        f.render_widget(Paragraph::new(safe(s)).fg(c), r);
    }
}
fn pane(f: &mut Frame<'_>, r: Rect, title: &str) {
    f.render_widget(
        Block::bordered()
            .title(format!(" {} ", safe(title)))
            .border_style(LINE)
            .bg(PANEL),
        r,
    );
}
// Equal-duration bins over actual retained timestamps. Missing/invalid time is
// counted separately; the snapshot provides no continuous coverage guarantee.
fn distribution(rows: &[&Record]) -> ([usize; 24], usize) {
    let times = rows
        .iter()
        .filter_map(|r| {
            field(r, "time")
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|t| t.timestamp_millis())
        })
        .collect::<Vec<_>>();
    let mut bins = [0; 24];
    if let (Some(&lo), Some(&hi)) = (times.iter().min(), times.iter().max()) {
        let span = i128::from(hi) - i128::from(lo);
        for &time in &times {
            let index = if span == 0 {
                23
            } else {
                ((i128::from(time) - i128::from(lo)) * 24 / span).min(23) as usize
            };
            bins[index] += 1;
        }
    }
    (bins, rows.len() - times.len())
}
pub(super) fn draw(f: &mut Frame<'_>, area: Rect, view: LogView<'_>) -> LogRender {
    let mut out = LogRender {
        hits: vec![],
        actions: vec![],
        inspector: Rect::default(),
        limit: 0,
    };
    if area.width < 40 || area.height < 12 {
        return out;
    }
    pane(f, area, "Live logs");
    let x = area.x + 2;
    let width = area.width - 4;
    let Some(scope) = view.scope else {
        text(
            f,
            Rect::new(x, area.y + 2, width, 1),
            "No running service · select an available service to read logs",
            DIM,
        );
        return out;
    };
    text(
        f,
        Rect::new(x, area.y + 1, width, 1),
        &format!("Service: {scope} · bounded retained snapshot"),
        CYAN,
    );
    let records = view
        .visible
        .iter()
        .filter_map(|&i| view.rows.get(i))
        .filter(|r| r.service.as_deref() == Some(scope))
        .collect::<Vec<_>>();
    let stdout = records.iter().filter(|r| stream(r) == "stdout").count();
    let stderr = records.iter().filter(|r| stream(r) == "stderr").count();
    text(
        f,
        Rect::new(x, area.y + 2, width, 1),
        &format!(
            "{} visible records · stdout {stdout} · stderr {stderr} · other {} · levels unreported",
            records.len(),
            records.len() - stdout - stderr
        ),
        DIM,
    );
    let (bins, undated) = distribution(&records);
    let maximum = bins.iter().copied().max().unwrap_or(0);
    let histogram = if maximum == 0 {
        "Timestamps unreported".to_owned()
    } else {
        let glyphs = ['·', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        let marks = bins
            .iter()
            .map(|&n| {
                if n == 0 {
                    '·'
                } else {
                    glyphs[(n * 7 / maximum + 1).min(8)]
                }
            })
            .collect::<String>();
        format!("{marks}  retained time bins · {undated} undated · coverage unknown")
    };
    text(f, Rect::new(x, area.y + 3, width, 1), &histogram, CYAN);
    let time_w = 12;
    let stream_w = 8;
    let service_w = if width >= 100 { 22 } else { 14 };
    let message_x = x + time_w + stream_w + service_w;
    let columns = [
        (x, time_w, "TIME"),
        (x + time_w, stream_w, "STREAM"),
        (x + time_w + stream_w, service_w, "SERVICE"),
        (message_x, area.right() - 2 - message_x, "MESSAGE"),
    ];
    for (left, w, label) in columns {
        text(f, Rect::new(left, area.y + 5, w, 1), label, DIM);
    }
    let capacity = usize::from(area.height.saturating_sub(13));
    let first = view.cursor / capacity.max(1) * capacity;
    for (slot, &index) in view.visible.iter().enumerate().skip(first).take(capacity) {
        let Some(row) = view
            .rows
            .get(index)
            .filter(|r| r.service.as_deref() == Some(scope))
        else {
            continue;
        };
        let y = area.y + 6 + (slot - first) as u16;
        let hit = Rect::new(area.x + 1, y, area.width - 2, 1);
        if slot == view.cursor {
            f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
        }
        let time = field(row, "time").unwrap_or("—");
        let time = time
            .split_once('T')
            .map(|(_, t)| t.trim_end_matches('Z'))
            .unwrap_or(time);
        text(f, Rect::new(x, y, time_w - 1, 1), time, DIM);
        text(
            f,
            Rect::new(x + time_w, y, stream_w - 1, 1),
            stream(row),
            color(row),
        );
        text(
            f,
            Rect::new(x + time_w + stream_w, y, service_w - 1, 1),
            scope,
            if slot == view.cursor { CYAN } else { INK },
        );
        text(
            f,
            Rect::new(message_x, y, area.right() - 2 - message_x, 1),
            field(row, "text").unwrap_or(&row.summary),
            INK,
        );
        out.hits.push((hit, slot));
    }
    let context = Rect::new(area.x + 1, area.bottom() - 6, area.width - 2, 5);
    out.inspector = context;
    pane(f, context, "Selected message · [ ] horizontal scroll");
    if let Some(row) = view
        .visible
        .get(view.cursor)
        .and_then(|&i| view.rows.get(i))
        .filter(|r| r.service.as_deref() == Some(scope))
    {
        text(
            f,
            Rect::new(x, context.y + 1, width, 1),
            &format!(
                "{} · {} · run {}",
                scope,
                stream(row),
                field(row, "runId").unwrap_or("unreported")
            ),
            DIM,
        );
        let message = safe(field(row, "text").unwrap_or(&row.summary));
        out.limit = Line::raw(&message)
            .width()
            .saturating_sub(usize::from(width));
        f.render_widget(
            Paragraph::new(message).fg(INK).scroll((
                0,
                view.offset.min(out.limit).min(usize::from(u16::MAX)) as u16,
            )),
            Rect::new(x, context.y + 2, width, 1),
        );
        text(
            f,
            Rect::new(x, context.y + 3, width, 1),
            match field(row, "truncated") {
                Some("true") => "Source message truncated",
                Some("false") => "Source message not truncated",
                _ => "Source truncation unreported",
            },
            DIM,
        );
        // These route through the existing selected-service navigation owner.
        out.actions
            .push((Rect::new(x, area.bottom() - 1, 11, 1), KeyCode::Char('d')));
        text(f, Rect::new(x, area.bottom() - 1, 11, 1), "d Details", CYAN);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamp_bins_use_actual_instants_and_retain_undated_count() {
        let row = |time: &str| Record {
            id: time.into(),
            service: Some("api".into()),
            name: "api".into(),
            state: "stdout".into(),
            summary: "log".into(),
            fields: vec![("time".into(), time.into())],
        };
        let rows = [
            row("2026-12-23T12:00:00Z"),
            row("2026-12-23T13:00:00+01:00"),
            row("2026-12-23T12:00:10Z"),
            row("unknown"),
        ];
        let (bins, undated) = distribution(&rows.iter().collect::<Vec<_>>());
        assert_eq!(undated, 1);
        assert_eq!(bins.iter().sum::<usize>(), 3);
        assert_eq!(bins[0], 2);
        assert_eq!(bins[23], 1);
        let boundary_rows = [
            row("2026-12-23T12:00:00Z"),
            row("2026-12-23T12:00:05Z"),
            row("2026-12-23T12:00:09.900Z"),
            row("2026-12-23T12:00:10Z"),
        ];
        let (bins, undated) = distribution(&boundary_rows.iter().collect::<Vec<_>>());
        assert_eq!(undated, 0);
        assert_eq!(bins[0], 1);
        assert_eq!(bins[12], 1); // Exact midpoint starts the second half.
        assert_eq!(bins[23], 2); // Near-end values share the final interval.
        assert_eq!(bins.iter().sum::<usize>(), 4);
    }
}
