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
