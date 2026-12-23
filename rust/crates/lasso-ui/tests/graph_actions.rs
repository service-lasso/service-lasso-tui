use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use lasso_ui::visual::{Graph, GraphData, Node};
fn press(g: &mut Graph, c: char) {
    assert!(
        g.input(Event::Key(KeyEvent::new(
            KeyCode::Char(c),
            KeyModifiers::NONE
        )))
        .is_none()
    );
}
fn node(id: &str, role: &str, available: bool) -> Node {
    Node {
        service_id: id.into(),
        role: role.into(),
        presence: "present".into(),
        available,
    }
}
#[test]
fn action_intents_bind_exact_available_service_and_are_consumed_once() {
    let mut graph = Graph::default();
    graph.set_topology(true);
    graph.load(GraphData {
        nodes: vec![
            node("real/api", "service", true),
            node("broker", "provider", true),
            node("lost", "service", false),
        ],
        edges: vec![],
    });
    press(&mut graph, 'r');
    assert_eq!(
        graph.take_action(),
        Some(("real/api".into(), KeyCode::Char('r')))
    );
    assert!(graph.take_action().is_none());
    graph.select("broker");
    press(&mut graph, 'x');
    assert!(graph.take_action().is_none());
    graph.select("lost");
    press(&mut graph, 'r');
    assert!(graph.take_action().is_none());
    graph.select("real/api");
    press(&mut graph, 'x');
    graph.load(GraphData::default());
    assert!(graph.take_action().is_none());
}

#[test]
fn compact_subtabs_keep_selected_unavailable_projection_visible() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut graph = Graph::default();
    graph.set_topology(true);
    graph.load(GraphData {
        nodes: vec![node("api", "service", true)],
        edges: vec![],
    });
    for _ in 0..4 {
        graph.input(Event::Key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)));
    }
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|f| graph.draw(f, f.area())).unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect::<String>();
    assert!(text.contains("Health overlay") && text.contains("availability is not service health"));
    press(&mut graph, 'r');
    assert!(graph.take_action().is_none());
}

#[test]
fn focused_dependency_wing_never_redirects_service_action() {
    use lasso_ui::visual::Edge;
    let mut graph = Graph::default();
    graph.load(GraphData {
        nodes: vec![node("api", "service", true), node("db", "service", true)],
        edges: vec![Edge {
            from_service_id: "db".into(),
            to_service_id: "api".into(),
            kind: "requires".into(),
            state: "satisfied".into(),
        }],
    });
    graph.input(Event::Key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)));
    press(&mut graph, 'x');
    assert!(graph.take_action().is_none());
    assert_eq!(graph.selected(), Some("api"));
}
