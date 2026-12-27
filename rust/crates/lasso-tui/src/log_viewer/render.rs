//! Physical rows are generated only around the selected viewport, never all history.
use super::{
    focus::Focus,
    matching::{Query, display_text},
};
use crate::panels::{AMBER, BG, CYAN, DIM, FOCUS, INK, LAV, PANEL};
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph},
};
use unicode_segmentation::UnicodeSegmentation;
fn row_lines(
    text: &str,
    prefix: &str,
    width: usize,
    wrap: bool,
    selected: bool,
    stderr: bool,
    query: &Query,
) -> Vec<Line<'static>> {
    if width == 0 {
        return vec![];
    }
    let hits = query.matches(text);
    let severity = text.to_ascii_uppercase();
    let base = if stderr || severity.contains("ERROR") {
        Color::Rgb(255, 106, 137)
    } else if severity.contains("WARN") {
        AMBER
    } else {
        INK
    };
    let mut lines = Vec::new();
    let mut spans = vec![];
    let mut used = 0;
    for (source, highlight) in [(prefix, false), (text, true)] {
        for (offset, g) in source.grapheme_indices(true) {
            let size = Line::raw(g).width();
            if size > width {
                continue;
            }
            if used + size > width {
                if !wrap {
                    return vec![Line::from(spans)];
                }
                lines.push(Line::from(std::mem::take(&mut spans)));
                used = 0;
            }
            let hit = highlight
                && hits
                    .spans
                    .iter()
                    .any(|r| r.start < offset + g.len() && offset < r.end);
            let mut style = Style::default()
                .fg(if !highlight {
                    DIM
                } else if hit {
                    BG
                } else {
                    base
                })
                .bg(if hit {
                    CYAN
                } else if selected {
                    FOCUS
                } else {
                    PANEL
                });
            if selected {
                style = style.add_modifier(Modifier::BOLD);
            }
            spans.push(Span::styled(g.to_owned(), style));
            used += size;
        }
    }
    lines.push(Line::from(spans));
    lines
}
impl Focus {
    pub fn draw(&mut self, f: &mut Frame, r: Rect) {
        let block = Block::bordered()
            .title(" Focused Logs · Esc return ")
            .border_style(Style::default().fg(CYAN));
        let inner = block.inner(r);
        f.render_widget(block, r);
        if inner.height < 3 || inner.width < 8 {
            return;
        }
        let [tools, body, prompt] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        let label = format!(
            "{} · {} rows · {} matches{}\n f follow · / query · n/N match · w wrap · T time · s stream · y copy",
            if self.following {
                "Following"
            } else {
                "Paused"
            },
            self.cache.segment().rows().len(),
            self.cache.total(),
            if self.cache.segment().gap() {
                " · gap"
            } else {
                ""
            }
        );
        f.render_widget(
            Paragraph::new(label).style(Style::default().fg(CYAN)),
            tools,
        );
        let rows = self.cache.segment().rows();
        let height = body.height as usize;
        self.height = height;
        let query = Query::new(&self.query);
        let mut visible = Vec::new();
        let mut index = self.selected.min(rows.len().saturating_sub(1));
        if !rows.is_empty() {
            loop {
                let row = &rows[index].value;
                let text = display_text(&row.text);
                let prefix = if self.timestamps {
                    format!("{} {} ", display_text(&row.time), row.stream)
                } else {
                    format!("{} ", row.stream)
                };
                let mut lines = row_lines(
                    &text,
                    &prefix,
                    body.width as usize,
                    self.wrap,
                    index == self.selected,
                    row.stream == "stderr",
                    &query,
                );
                if index == self.selected {
                    let end = lines
                        .len()
                        .saturating_sub(self.offset.min(lines.len().saturating_sub(1)));
                    lines.truncate(end);
                }
                lines.extend(visible);
                visible = lines;
                if visible.len() >= height || index == 0 {
                    break;
                }
                index -= 1;
            }
        }
        if visible.len() > height {
            visible.drain(..visible.len() - height);
        }
        f.render_widget(Paragraph::new(visible), body);
        let message = if let Some(edit) = &self.edit {
            format!(
                " / {}",
                edit.visible(prompt.width.saturating_sub(3) as usize)
            )
        } else if let Some(status) = self.status {
            status.into()
        } else {
            format!(" / {}", display_text(&self.query))
        };
        f.render_widget(
            Paragraph::new(message).style(Style::default().fg(LAV)),
            prompt,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_wrap_never_splits_graphemes_or_exceeds_width() {
        let q = Query::new("é");
        for wrap in [false, true] {
            let lines = row_lines("é👩‍💻abcdef", "", 4, wrap, true, false, &q);
            assert!(lines.iter().all(|l| l.width() <= 4));
            assert!(
                lines
                    .iter()
                    .flat_map(|l| &l.spans)
                    .any(|s| s.content == "👩‍💻")
            );
            assert!(
                lines
                    .iter()
                    .flat_map(|l| &l.spans)
                    .any(|s| s.content == "é" && s.style.bg == Some(CYAN))
            );
        }
    }
}

#[cfg(test)]
mod viewport_proof {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    #[test]
    fn focused_frames_are_bounded_at_both_required_sizes() {
        let mut focus = Focus::default();
        let row=serde_json::from_value(serde_json::json!({"rowId":"a","serviceId":"demo","stream":"stderr","runId":"run1","time":"2026-12-27T00:00:00.000Z","text":"ERROR é👩‍💻\u{001b}]52;c;foreign\u{0007}","truncated":false})).unwrap();
        focus
            .cache
            .admit(
                crate::log_viewer::model::Scope {
                    epoch: 1,
                    service: "demo".into(),
                    stream: "combined".into(),
                    search: String::new(),
                },
                vec![row],
            )
            .unwrap();
        focus.query = "er".into();
        focus.refresh();
        focus.enter();
        for (width, height) in [(80, 24), (120, 36)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|f| focus.draw(f, f.area())).unwrap();
            let cells = &terminal.backend().buffer().content;
            assert_eq!(cells.len(), usize::from(width * height));
            assert!(
                cells
                    .iter()
                    .all(|c| !c.symbol().chars().any(char::is_control))
            );
            let text = cells.iter().map(|c| c.symbol()).collect::<String>();
            assert!(text.contains("Focused Logs"));
            assert!(text.contains("ERROR"));
            assert!(!text.contains("\x1b]52"));
        }
    }
}

#[cfg(test)]
mod frame_budget {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    #[test]
    #[ignore = "local optimized render timing; not native terminal or CI host credit"]
    fn ten_thousand_retained_rows_fit_the_release_frame_budget() {
        let mut focus = Focus::default();
        let rows = (0..10000)
            .map(|i| lasso_core::LogRow {
                row_id: format!("row-{i}"),
                service_id: "demo".into(),
                stream: if i % 2 == 0 {
                    "stdout".into()
                } else {
                    "stderr".into()
                },
                run_id: "run1".into(),
                time: "2026-12-27T00:00:00.000Z".into(),
                text: "WARN".repeat(1024),
                truncated: false,
            })
            .collect();
        focus
            .cache
            .admit(
                crate::log_viewer::Scope {
                    epoch: 1,
                    service: "demo".into(),
                    stream: "combined".into(),
                    search: String::new(),
                },
                rows,
            )
            .unwrap();
        focus.query = "warn".into();
        focus.refresh();
        focus.enter();
        assert_eq!(focus.cache.segment().rows().len(), 10000);
        let mut terminal = Terminal::new(TestBackend::new(120, 36)).unwrap();
        for _ in 0..3 {
            terminal.draw(|f| focus.draw(f, f.area())).unwrap();
        }
        let mut maximum = std::time::Duration::ZERO;
        for _ in 0..100 {
            let begin = std::time::Instant::now();
            focus.refresh();
            terminal.draw(|f| focus.draw(f, f.area())).unwrap();
            maximum = maximum.max(begin.elapsed());
        }
        eprintln!(
            "retained=10000 frames=100 width=120 height=36 maximumUs={}",
            maximum.as_micros()
        );
        assert!(
            maximum < std::time::Duration::from_millis(16),
            "release frame budget exceeded: {maximum:?}"
        );
    }
}
