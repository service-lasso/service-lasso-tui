use super::*;
use crate::{fixture, operations::Command};
use crossterm::event::{KeyEvent, KeyModifiers};
fn graph(demo: bool) -> App {
    let mut app = App::new("fixture", demo);
    app.view = Map;
    app.started();
    app.receive(app.epoch, fixture::load(app.query()));
    assert!(app.loaded);
    app
}
fn key(app: &mut App, c: char) {
    app.input(Event::Key(KeyEvent::new(Char(c), KeyModifiers::NONE)));
}
#[test]
fn graph_only_requests_identity_bound_preview_before_confirmation() {
    let mut app = graph(false);
    let id = app.graph.selected().unwrap().to_owned();
    key(&mut app, 'r');
    assert!(
        matches!(app.ops.take(),Some(Command::Preview(actual,LifecycleAction::Restart)) if actual==id)
    );
    assert!(app.ops.take().is_none());
}
#[test]
fn graph_error_loading_and_demo_never_queue_mutation() {
    let mut app = graph(false);
    app.error = Some("Unavailable".into());
    key(&mut app, 'r');
    assert!(app.ops.take().is_none());
    app.error = None;
    app.loaded = false;
    key(&mut app, 'x');
    assert!(app.ops.take().is_none());
    let mut demo = graph(true);
    key(&mut demo, 'r');
    assert!(demo.ops.take().is_none());
    assert!(demo.ops.open);
}

#[test]
fn api_inspector_matches_lab_without_leaking_simulation_into_live_nodes() {
    use ratatui::{Terminal, backend::TestBackend};
    fn inspector(app: &mut App, width: u16, height: u16, start: u16) -> Vec<String> {
        let mut t = Terminal::new(TestBackend::new(width, height)).unwrap();
        t.draw(|f| app.draw(f)).unwrap();
        let b = t.backend().buffer();
        (0..height)
            .map(|y| {
                (start..width - 2)
                    .map(|x| b[(x, y)].symbol())
                    .collect::<String>()
                    .trim()
                    .to_owned()
            })
            .collect()
    }
    for (w, h, x) in [(128, 39, 104), (240, 54, 207)] {
        let mut demo = graph(true);
        assert_eq!(demo.graph.selected(), Some("api"));
        let rows = inspector(&mut demo, w, h, x);
        let ram = if w == 128 { 12 } else { 15 };
        for (y, label) in [
            (4, "api ↗"),
            (5, "healthy :8080"),
            (7, "CPU  6.3%"),
            (ram, "RAM  429 MiB"),
            (ram + 2, "REQUIRES · 3"),
            (ram + 3, "● postgres"),
            (ram + 4, "▲ redis"),
            (ram + 5, "● nats"),
            (ram + 7, "STOP IMPACT · 2"),
            (ram + 8, "● traefik"),
            (ram + 9, "● web"),
        ] {
            assert!(
                rows[y].starts_with(label),
                "{w} row {y}, expected {label}, got {:?}",
                rows[y]
            );
        }
        demo.graph.select("postgres");
        let postgres = inspector(&mut demo, w, h, x);
        let affected = postgres
            .iter()
            .position(|line| line == "STOP IMPACT · 4")
            .unwrap();
        for (line, name) in postgres[affected + 1..]
            .iter()
            .zip(["traefik", "web", "api", "auth"])
        {
            assert!(line.starts_with(&format!("● {name} ")), "{line}");
        }
        demo.graph.select("grafana");
        let stopped = inspector(&mut demo, w, h, x);
        assert_eq!(stopped[h as usize - 4], "[s] Start");
        key(&mut demo, 's');
        assert!(demo.ops.open && demo.ops.take().is_none());
        demo.input(Event::Key(KeyEvent::new(Esc, KeyModifiers::NONE)));
        // Use the same identities on an ordinary connection. Neither a name
        // match nor a previous demo load may supply health or readings.
        let mut live = graph(false);
        live.graph.select("api");
        key(&mut live, 's');
        assert!(!live.ops.open && live.ops.take().is_none());
        let text = inspector(&mut live, w, h, x).join("\n");
        assert!(
            text.contains("Health: unreported")
                && text.contains("CPU —")
                && text.contains("RAM  —")
        );
        assert!(!text.contains(":8080") && !text.contains("429 MiB"));
        let Ok(Data::Graph(data)) = fixture::load(Query::Graph) else {
            panic!()
        };
        demo.graph.load(data);
        let cleared = inspector(&mut demo, w, h, x).join("\n");
        assert!(cleared.contains("Health: unreported") && !cleared.contains("429 MiB"));
    }
}
#[test]
fn graph_core_preferences_bind_selected_identity_and_refuse_paused_or_denied_source() {
    let mut app = graph(false);
    let id = app.graph.selected().unwrap().to_owned();
    key(&mut app, 'M');
    assert!(matches!(app.ops.take(),Some(Command::Meta(actual)) if actual==id));
    let mut app = graph(false);
    app.paused = true;
    key(&mut app, 'M');
    assert!(app.ops.take().is_none());
    let mut app = graph(false);
    app.error = Some("unavailable".into());
    key(&mut app, 'M');
    assert!(app.ops.take().is_none());
    let mut app = graph(true);
    key(&mut app, 'M');
    assert!(app.ops.open && app.ops.take().is_none());
}
