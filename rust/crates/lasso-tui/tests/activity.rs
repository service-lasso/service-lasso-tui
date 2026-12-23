#[path = "../src/activity.rs"]
mod activity;
use activity::*;
use lasso_core::Record;
use ratatui::{Terminal, backend::TestBackend};
fn records() -> Vec<Record> {
    (0..24)
        .map(|i| Record {
            id: format!("id-{i}"),
            service: Some(if i == 23 { "other" } else { "api" }.into()),
            name: format!("Event {i}"),
            state: "warning".into(),
            summary: format!("Actual event {i}"),
            fields: vec![("at".into(), "12:30:00Z".into())],
        })
        .collect()
}
#[test]
fn selection_paging_context_and_navigation_use_actual_records() {
    let rows = records();
    let visible = (0..24).collect::<Vec<_>>();
    for (w, h) in [(80, 21), (120, 34), (160, 48), (8, 5)] {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        let mut rendered = None;
        terminal
            .draw(|f| {
                rendered = Some(draw(
                    f,
                    f.area(),
                    ActivityView {
                        rows: &rows,
                        visible: &visible,
                        cursor: 16,
                        offset: 0,
                        title: "Inbox",
                    },
                ))
            })
            .unwrap();
        let output = rendered.unwrap();
        assert!(output.hits.iter().all(|(_, i)| visible.contains(i)));
        if w >= 100 {
            assert_eq!(output.actions.len(), 2);
            let text = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|c| c.symbol())
                .collect::<String>();
            assert!(
                text.contains("Event 16")
                    && text.contains("Inspector")
                    && text.contains("Actual event 16")
            );
            let inspector = output.inspector;
            let context = (inspector.y..inspector.bottom())
                .flat_map(|y| (inspector.x..inspector.right()).map(move |x| (x, y)))
                .map(|p| terminal.backend().buffer()[p].symbol())
                .collect::<String>();
            assert!(!context.contains("Actual event 23"));
        }
    }
}
#[test]
fn empty_and_unbound_records_never_offer_service_navigation() {
    let mut rows = records();
    rows[0].service = None;
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    terminal
        .draw(|f| {
            assert!(
                draw(
                    f,
                    f.area(),
                    ActivityView {
                        rows: &rows,
                        visible: &[0],
                        cursor: 0,
                        offset: usize::MAX,
                        title: "Audit"
                    }
                )
                .actions
                .is_empty()
            )
        })
        .unwrap();
    terminal
        .draw(|f| {
            assert!(
                draw(
                    f,
                    f.area(),
                    ActivityView {
                        rows: &[],
                        visible: &[],
                        cursor: 0,
                        offset: 0,
                        title: "Audit"
                    }
                )
                .hits
                .is_empty()
            )
        })
        .unwrap();
}

#[test]
fn filtered_slots_and_long_inspector_scroll_remain_bound_to_selected_record() {
    let mut rows = records();
    rows[16].summary = "Actual selected text ".repeat(160);
    rows[16]
        .fields
        .push(("lastField".into(), "actual-end".into()));
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| {
            let out = draw(
                f,
                f.area(),
                ActivityView {
                    rows: &rows,
                    visible: &[20, 2, 16],
                    cursor: 2,
                    offset: usize::MAX,
                    title: "Inbox",
                },
            );
            assert_eq!(
                out.hits.iter().map(|(_, slot)| *slot).collect::<Vec<_>>(),
                vec![0, 1, 2]
            );
            assert!(out.limit > 0 && out.actions.len() == 2);
        })
        .unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect::<String>();
    assert!(text.contains("Event 16") && text.contains("lastField: actual-end"));
    assert!(!text.contains("Actual event 23"));
}
