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
