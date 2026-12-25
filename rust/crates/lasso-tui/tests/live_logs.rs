#[path = "../src/live_logs.rs"]
mod live_logs;
use lasso_core::Record;
use live_logs::*;
use ratatui::{Terminal, backend::TestBackend};
fn record(i: usize, service: &str, stream: &str, time: Option<&str>) -> Record {
    let mut fields = vec![
        ("stream".into(), stream.into()),
        ("text".into(), format!("Actual log {i}")),
        ("runId".into(), "run-1".into()),
        ("truncated".into(), "false".into()),
    ];
    if let Some(time) = time {
        fields.push(("time".into(), time.into()));
    }
    Record {
        id: i.to_string(),
        service: Some(service.into()),
        name: service.into(),
        state: stream.into(),
        summary: format!("Actual log {i}"),
        fields,
    }
}
#[test]
fn bounded_table_and_streams_never_infer_severity_or_fleet_scope() {
    let rows = vec![
        record(0, "api", "stdout", Some("2026-12-23T12:00:00.000Z")),
        record(1, "api", "stderr", Some("2026-12-23T12:00:01.000Z")),
        record(2, "other", "stderr", Some("2026-12-23T12:00:02.000Z")),
    ];
    for (w, h) in [(80, 24), (128, 39), (240, 54)] {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|f| {
                let out = draw(
                    f,
                    f.area(),
                    LogView {
                        rows: &rows,
                        visible: &[0, 1, 2],
                        cursor: 1,
                        offset: 0,
                        scope: Some("api"),
                    },
                );
                assert_eq!(out.hits.len(), 2);
                assert_eq!(out.actions.len(), 1);
                assert!(out.inspector.width > 0);
                assert_eq!(out.limit, 0);
            })
            .unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        for label in [
            "Service: api",
            "stdout 1",
            "stderr 1",
            "Actual log 1",
            "bounded retained snapshot",
        ] {
            assert!(text.contains(label), "{label}");
        }
        assert!(!text.contains("ERROR") && !text.contains("Actual log 2"));
    }
}
#[test]
fn absent_scope_missing_time_and_unbound_selection_remain_explicit() {
    let rows = vec![record(0, "api", "stderr", None)];
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| {
            assert!(
                draw(
                    f,
                    f.area(),
                    LogView {
                        rows: &rows,
                        visible: &[0],
                        cursor: 0,
                        offset: 0,
                        scope: None
                    }
                )
                .hits
                .is_empty()
            )
        })
        .unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect::<String>();
    assert!(text.contains("No running service"));
    assert!(!text.contains("Actual log"));
    terminal
        .draw(|f| {
            draw(
                f,
                f.area(),
                LogView {
                    rows: &rows,
                    visible: &[0],
                    cursor: 0,
                    offset: usize::MAX,
                    scope: Some("api"),
                },
            );
        })
        .unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect::<String>();
    assert!(text.contains("Timestamps unreported"));
    assert!(!text.contains("ERROR"));
}

#[test]
fn filtering_a_foreign_selected_slot_never_creates_a_navigation_target() {
    let rows = vec![
        record(0, "api", "stdout", None),
        record(1, "foreign", "stderr", None),
    ];
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| {
            let out = draw(
                f,
                f.area(),
                LogView {
                    rows: &rows,
                    visible: &[0, 1],
                    cursor: 1,
                    offset: usize::MAX,
                    scope: Some("api"),
                },
            );
            assert_eq!(out.hits.len(), 1);
            assert!(out.actions.is_empty());
        })
        .unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect::<String>();
    assert!(text.contains("Service: api") && !text.contains("Actual log 1"));
}
