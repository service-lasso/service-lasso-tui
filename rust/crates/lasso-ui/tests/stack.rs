use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use lasso_ui::{Action, Row, Stack};
use ratatui::{Terminal, backend::TestBackend};

fn row(id: &str) -> Row {
    Row {
        service_id: id.into(),
        display_name: format!("{id} backend"),
        description: "Runtime worker".into(),
        installed: "yes".into(),
        configured: "unknown".into(),
        running: "yes".into(),
        health_status: "unhealthy".into(),
        update_status: "not_checked".into(),
        inbox_unread: None,
        queue_pending: Some(0),
        capability_ids: vec!["read_graph".into()],
    }
}

fn frame(s: &mut Stack, w: u16, h: u16) -> String {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| s.draw(f)).unwrap();
    let buf = term.backend().buffer();
    (0..h)
        .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}
fn press(s: &mut Stack, k: KeyCode) -> Option<Action> {
    s.input(Event::Key(KeyEvent::new(k, KeyModifiers::NONE)))
}
fn pointer(s: &mut Stack, x: u16, y: u16, kind: MouseEventKind) -> Option<Action> {
    s.input(Event::Mouse(MouseEvent {
        kind,
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }))
}
fn click(s: &mut Stack, x: u16, y: u16) -> Option<Action> {
    pointer(s, x, y, MouseEventKind::Down(MouseButton::Left))
}

#[test]
fn inventory_and_inspector_show_independent_observations() {
    for (w, h) in [(80, 24), (120, 36), (180, 52)] {
        let mut s = Stack::new("127.0.0.1:17883", false);
        s.loaded(vec![row("api"), row("worker")], "12:05");
        let screen = frame(&mut s, w, h);
        for label in [
            "CORE · READ ONLY",
            "127.0.0.1:17883",
            "Last success  12:05",
            "2 running",
            "2 unhealthy",
            "› api",
            "api backend",
            "Configured unknown",
            "Running    yes",
            "Health     unhealthy",
            "Update     not_checked",
            "Unread     unknown",
            "Pending    0",
        ] {
            assert!(screen.contains(label), "missing {label}\n{screen}")
        }
        for unavailable in ["CPU", "MiB", "Host       —", "Memory     —"] {
            assert!(
                screen.contains(unavailable),
                "missing {unavailable}\n{screen}"
            );
        }
        assert!(!screen.contains("0.0%"));
    }
}

#[test]
fn stale_retry_pause_and_removal_have_different_meanings() {
    let mut s = Stack::new("127.0.0.1", false);
    assert!(frame(&mut s, 80, 24).contains("Loading"));
    s.loaded(vec![], "10:00");
    assert!(frame(&mut s, 80, 24).contains("No services returned"));
    s.loaded(vec![row("private-api")], "10:01");
    s.loading();
    assert!(frame(&mut s, 80, 24).contains("Refreshing"));
    s.failed("Connection timed out", true);
    s.set_paused(true);
    let stale = frame(&mut s, 80, 24);
    for label in [
        "Stale",
        "Paused",
        "private-api",
        "Connection timed out",
        "Last success  10:01",
    ] {
        assert!(stale.contains(label))
    }
    s.set_paused(false);
    s.loading();
    assert!(frame(&mut s, 80, 24).contains("Stale · Retry"));
    for failure in ["Permission denied", "Invalid response"] {
        s.failed(failure, false);
        s.set_paused(true);
        for (w, h) in [(80, 24), (120, 30)] {
            assert!(frame(&mut s, w, h).contains("Unavailable · Paused 127.0.0.1"));
        }
        s.set_paused(false);
        let err = frame(&mut s, 80, 24);
        assert!(
            err.contains(failure) && err.contains("Unavailable") && !err.contains("private-api")
        );
        assert!(s.selected().is_none());
        s.loaded(vec![row("private-api")], "10:02");
        assert!(frame(&mut s, 80, 24).contains("Current"));
    }
}

#[test]
fn pointer_and_keyboard_follow_ids_across_refresh_and_resize() {
    let mut s = Stack::new("Fixtures", true);
    s.loaded(vec![row("web"), row("api"), row("logs")], "10:00");
    assert!(frame(&mut s, 80, 24).contains("DEMO · READ ONLY"));
    click(&mut s, 5, 6);
    assert_eq!(s.selected().unwrap().service_id, "api");
    frame(&mut s, 80, 24);
    s.loaded(vec![row("api"), row("web")], "10:01");
    click(&mut s, 5, 6); // old frame cannot activate web
    assert_eq!(s.selected().unwrap().service_id, "api");
    frame(&mut s, 80, 24);
    pointer(&mut s, 5, 6, MouseEventKind::ScrollDown);
    assert_eq!(s.selected().unwrap().service_id, "web");
    s.input(Event::Resize(70, 19));
    click(&mut s, 5, 5);
    assert!(frame(&mut s, 70, 19).contains("Resize"));
    assert_eq!(press(&mut s, KeyCode::F(5)), None);
    press(&mut s, KeyCode::Home);
    assert_eq!(s.selected().unwrap().service_id, "web");
    s.loaded(vec![row("api")], "10:02");
    assert_eq!(s.selected().unwrap().service_id, "api");
    assert!(!frame(&mut s, 80, 24).contains("web backend"));
}

#[test]
fn search_and_help_own_shortcuts() {
    let mut s = Stack::new("Fixtures", true);
    s.loaded(vec![row("api"), row("queue")], "10:00");
    frame(&mut s, 80, 24);
    press(&mut s, KeyCode::End);
    for k in "/q ?".chars() {
        assert_eq!(press(&mut s, KeyCode::Char(k)), None);
    }
    assert!(frame(&mut s, 80, 24).contains("No matches"));
    assert!(s.selected().is_none());
    press(&mut s, KeyCode::Esc);
    assert_eq!(s.selected().unwrap().service_id, "queue");
    for k in "/API".chars() {
        press(&mut s, KeyCode::Char(k));
    }
    press(&mut s, KeyCode::Enter);
    assert_eq!(s.selected().unwrap().service_id, "api");
    press(&mut s, KeyCode::Char('?'));
    assert!(frame(&mut s, 80, 24).contains("Keyboard and mouse"));
    assert_eq!(press(&mut s, KeyCode::Char('q')), None);
    assert_eq!(click(&mut s, 3, 23), None);
    press(&mut s, KeyCode::Esc);
    frame(&mut s, 80, 24);
    assert_eq!(click(&mut s, 3, 23), Some(Action::Refresh));
    assert_eq!(click(&mut s, 16, 23), Some(Action::Pause));
    assert_eq!(press(&mut s, KeyCode::Char('q')), Some(Action::Quit));
    assert_eq!(
        s.input(Event::Key(KeyEvent::new(
            KeyCode::Char('r'),
            KeyModifiers::CONTROL
        ))),
        Some(Action::Refresh)
    );
}

#[test]
fn long_text_and_large_inventories_remain_navigable() {
    let mut s = Stack::new("Fixtures", true);
    let mut rows = (0..1000)
        .map(|i| row(&format!("api-{i}")))
        .collect::<Vec<_>>();
    rows[999].description = "カタログ\x1b[2J\nwrapped".repeat(30);
    s.loaded(rows, "12:12");
    frame(&mut s, 80, 24);
    press(&mut s, KeyCode::PageDown);
    assert_eq!(s.selected().unwrap().service_id, "api-15");
    press(&mut s, KeyCode::End);
    let screen = frame(&mut s, 80, 24);
    assert!(screen.contains("› api-999") && !screen.contains('\x1b'));
    press(&mut s, KeyCode::Tab);
    press(&mut s, KeyCode::End);
    assert!(frame(&mut s, 80, 24).contains("read_graph"));
    assert_eq!(s.selected().unwrap().service_id, "api-999");
}

#[test]
fn docked_runtime_sort_and_pins_follow_service_ids() {
    use lasso_ui::visual::RuntimeRow;
    let mut s = Stack::new("fixture", true);
    s.loaded(vec![row("web"), row("api"), row("db")], "13:00");
    s.set_runtime(vec![
        RuntimeRow {
            service_id: "api".into(),
            uptime_ms: Some(61_000),
            restart_count: Some(0),
        },
        RuntimeRow {
            service_id: "db".into(),
            uptime_ms: Some(87_000),
            restart_count: None,
        },
    ]);
    let mut t = Terminal::new(TestBackend::new(142, 30)).unwrap();
    t.draw(|f| s.draw_in(f, ratatui::layout::Rect::new(2, 3, 138, 14)))
        .unwrap();
    let screen = t
        .backend()
        .buffer()
        .content
        .chunks(142)
        .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>();
    assert!(
        screen[9].contains("1m 1s") && screen[9].contains("—"),
        "{}",
        screen.join("\n")
    );
    assert!(screen[17..].iter().all(|s| s.trim().is_empty()));
    click(&mut s, 8, 9);
    assert_eq!(s.selected().unwrap().service_id, "api");
    press(&mut s, KeyCode::Char('*'));
    press(&mut s, KeyCode::Home);
    assert!(frame(&mut s, 142, 30).contains("›★ api"));
    press(&mut s, KeyCode::Char('*'));
    for _ in 0..3 {
        press(&mut s, KeyCode::Char('o'));
    }
    press(&mut s, KeyCode::Home);
    assert_eq!(s.selected().unwrap().service_id, "db");
    s.loaded(vec![row("api"), row("db")], "13:05");
    assert!(!frame(&mut s, 142, 30).contains("1m 1s"));
}

#[test]
fn allocated_ports_clear_on_refresh_and_favourites_never_invent_rows() {
    let mut s = Stack::new("fixture", false);
    s.loaded(vec![row("api"), row("db")], "10:00");
    s.set_ports(std::collections::HashMap::from([("api".into(), 8080)]));
    assert!(frame(&mut s, 120, 36).contains("8080"));
    s.loaded(vec![row("api"), row("db")], "10:01");
    assert!(!frame(&mut s, 120, 36).contains("8080"));
    press(&mut s, KeyCode::Char('*'));
    s.favourites(true);
    assert_eq!(s.selected().unwrap().service_id, "api");
    assert!(!frame(&mut s, 120, 36).contains("db backend"));
    s.set_partial(true);
    assert!(frame(&mut s, 120, 36).contains("Partial"));
    s.failed("Authentication required", false);
    assert!(s.selected().is_none());
    let screen = frame(&mut s, 120, 36);
    assert!(!screen.contains("8080") && !screen.contains("api backend"));
}
