#[path = "../../lasso-ui/tests/support/lab_frame.rs"]
mod lab_frame;
#[path = "../src/live_logs.rs"]
mod live_logs;
use lasso_core::Record;
use live_logs::*;
use ratatui::{Terminal, backend::TestBackend, layout::Rect};

#[test]
fn retained_logs_match_go_lab_table_and_inspector_bounds() {
    let rows = (0..25)
        .map(|i| Record {
            id: i.to_string(),
            service: Some("api".into()),
            name: "api".into(),
            state: "stdout".into(),
            summary: format!("Actual message {i}"),
            fields: vec![
                ("time".into(), format!("2026-12-24T12:00:{i:02}Z")),
                ("stream".into(), "stdout".into()),
            ],
        })
        .collect::<Vec<_>>();
    let visible = (0..25).collect::<Vec<_>>();
    for (w, h) in [(80, 24), (128, 39), (240, 54)] {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|f| {
                let area = Rect::new(1, 4, w - 2, h - 6);
                let out = draw(
                    f,
                    area,
                    LogView {
                        rows: &rows,
                        visible: &visible,
                        cursor: 0,
                        offset: 0,
                        scope: Some("api"),
                    },
                );
                let split = (area.width - 1) * 57 / 100;
                assert_eq!(
                    out.inspector,
                    Rect::new(
                        area.x + split + 1,
                        area.y,
                        area.width - split - 1,
                        area.height
                    )
                );
                assert_eq!(out.hits.len(), usize::from(area.height - 3).min(rows.len()));
                assert_eq!(out.hits[0].0.y, 6);
            })
            .unwrap();
        let b = terminal.backend().buffer();
        lab_frame::save(b, 4, w);
        assert_eq!(b[(1, 4)].symbol(), "╭");
        assert_eq!(b[(1, h - 3)].symbol(), "╰");
        let text = b.content.iter().map(|c| c.symbol()).collect::<String>();
        assert!(
            text.contains("Item")
                && text.contains("Value")
                && text.contains("State")
                && text.contains("Service: api")
        );
        assert!(!text.contains("WARN") && !text.contains("INFO") && !text.contains("CPU"));
    }
}
