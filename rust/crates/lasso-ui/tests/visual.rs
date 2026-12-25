use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use lasso_ui::{Row, visual::*};
use ratatui::{Frame, Terminal, backend::TestBackend, layout::Rect};

fn key(k: KeyCode) -> Event {
    Event::Key(KeyEvent::new(k, KeyModifiers::NONE))
}
fn click(x: u16, y: u16) -> Event {
    mouse(x, y, MouseEventKind::Down(MouseButton::Left))
}
fn mouse(x: u16, y: u16, kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        column: x,
        row: y,
        kind,
        modifiers: KeyModifiers::NONE,
    })
}
fn view(w: u16, h: u16, draw: impl FnOnce(&mut Frame<'_>, Rect)) -> String {
    let mut t = Terminal::new(TestBackend::new(w + 2, h + 3)).unwrap();
    let body = Rect::new(1, 2, w, h);
    t.draw(|f| draw(f, body)).unwrap();
    for y in 0..h + 3 {
        for x in 0..w + 2 {
            if !body.contains((x, y).into()) {
                assert_eq!(t.backend().buffer()[(x, y)].symbol(), " ");
            }
        }
    }
    t.backend()
        .buffer()
        .content
        .chunks((w + 2) as usize)
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}
fn sample() -> DashboardData {
    DashboardData {
        checks: vec![],
        resources: None,
        rows: ["db", "worker", "api"]
            .map(|id| Row {
                service_id: id.into(),
                running: "yes".into(),
                health_status: if id == "worker" {
                    "unhealthy"
                } else {
                    "healthy"
                }
                .into(),
                ..Row::default()
            })
            .into(),
        runtime: vec![
            RuntimeRow {
                service_id: "db".into(),
                uptime_ms: Some(61_000),
                restart_count: Some(0),
            },
            RuntimeRow {
                service_id: "worker".into(),
                uptime_ms: None,
                restart_count: Some(4),
            },
        ],
        incidents: Some(vec![Incident {
            service_id: "worker".into(),
            kind: "service_down".into(),
            at: "2026-12-19T12:00:30Z".into(),
        }]),
        core_uptime_ms: None,
        active_operations: Some(0),
        observed_at: "2026-12-19T13:00:30Z".into(),
    }
}
#[test]
fn observed_and_unknown_are_distinct() {
    let mut d = Dashboard::default();
    d.load(sample());
    for (w, h) in [(80, 21), (126, 40)] {
        let text = view(w, h, |f, r| d.draw(f, r));
        for expected in [
            "Runtime 2/3",
            "Partial",
            "3 / 3",
            "2 / 3",
            "1 unhealthy",
            "Restarts  0",
            "1m 1s",
            "Unknown",
            "━━━",
            "service down",
            "12:00:30",
        ] {
            assert!(text.contains(expected), "{expected}\n{text}");
        }
        assert!(!text.contains("CPU"));
    }
    d.input(key(KeyCode::Char('t')));
    d.input(key(KeyCode::Tab));
    assert_eq!(d.input(key(KeyCode::Enter)).as_deref(), Some("worker"));
    let mut next = sample();
    next.rows.reverse();
    d.load(next);
    let text = view(80, 21, |f, r| d.draw(f, r));
    assert!(
        text.contains("Restarts  4") && text.contains("Uptime    Unknown"),
        "{text}"
    );
    d.input(key(KeyCode::Tab));
    assert_eq!(d.selected(), Some("db"));
    d.load(DashboardData::default());
    let empty = view(80, 21, |f, r| d.draw(f, r));
    assert!(empty.contains("Not reported") && empty.contains("No services returned"));
    d.load(DashboardData {
        incidents: Some(vec![]),
        ..Default::default()
    });
    assert!(view(80, 21, |f, r| d.draw(f, r)).contains("None reported"));
}
#[test]
fn dashboard_mouse_and_paging_in_offset_body() {
    let mut d = Dashboard::default();
    let mut data = sample();
    data.rows.extend((0..100).map(|i| Row {
        service_id: format!("test{i}"),
        ..Row::default()
    }));
    d.load(data);
    view(80, 21, |f, r| d.draw(f, r));
    d.input(click(3, 10));
    assert_eq!(d.selected(), Some("worker"));
    d.input(mouse(8, 12, MouseEventKind::ScrollDown));
    assert_eq!(d.selected(), Some("api"));
    d.input(key(KeyCode::PageDown));
    assert_eq!(d.selected(), Some("test10"));
    d.input(key(KeyCode::End));
    let text = view(80, 21, |f, r| d.draw(f, r));
    assert!(text.contains("test99"), "{text}");
    assert_eq!(d.input(click(3, 22)).as_deref(), Some("test99"));
    d.input(Event::Resize(60, 14));
    assert!(d.input(click(3, 22)).is_none());
}
fn node(id: &str) -> Node {
    Node {
        service_id: id.into(),
        role: "service".into(),
        presence: "present".into(),
        available: true,
    }
}
fn edge(a: &str, b: &str) -> Edge {
    Edge {
        from_service_id: a.into(),
        to_service_id: b.into(),
        kind: "provider".into(),
        state: "satisfied".into(),
    }
}
fn network() -> GraphData {
    let mut missing = node("absent");
    missing.presence = "missing".into();
    missing.role = "unknown".into();
    missing.available = false;
    let mut blocked = edge("absent", "api");
    blocked.state = "blocked".into();
    GraphData {
        nodes: vec![
            node("api"),
            node("db"),
            node("worker"),
            missing,
            node("jobs"),
        ],
        edges: vec![
            edge("db", "api"),
            blocked,
            edge("api", "worker"),
            edge("worker", "jobs"),
            edge("jobs", "worker"),
        ],
    }
}
#[test]
fn directed_navigation_cycles_impact_and_blocked() {
    let mut g = Graph::default();
    g.load(network());
    for (w, h) in [(80, 21), (140, 42)] {
        let text = view(w, h, |f, r| g.draw(f, r));
        for s in [
            "1 blocked",
            "1 missing",
            "2 in cycles",
            "provider · blocked",
            "provider · satisfied",
            "─▶",
            "db",
            "worker",
        ] {
            assert!(text.contains(s), "{s}\n{text}");
        }
        assert!(!text.contains("jobs"));
    }
    g.input(key(KeyCode::Char('i')));
    let text = view(80, 21, |f, r| g.draw(f, r));
    assert!(
        text.contains("jobs") && text.contains("2 hops") && text.contains("┄▶"),
        "{text}"
    );
    g.input(key(KeyCode::Right));
    g.input(key(KeyCode::Down));
    g.input(key(KeyCode::Enter));
    assert_eq!(g.selected(), Some("jobs"));
    assert!(view(80, 21, |f, r| g.draw(f, r)).contains("In cycle"));
    g.select("api");
    g.input(key(KeyCode::Left));
    g.input(key(KeyCode::Down));
    let mut changed = network();
    changed.nodes.reverse();
    changed.edges.reverse();
    g.load(changed);
    g.input(key(KeyCode::Enter));
    assert_eq!(g.selected(), Some("absent"));
    assert!(g.input(key(KeyCode::Enter)).is_none());
    g.input(key(KeyCode::Char('w')));
    assert!(view(80, 21, |f, r| g.draw(f, r)).contains("Graph warnings"));
    g.input(key(KeyCode::Down));
    g.input(key(KeyCode::Down));
    g.input(key(KeyCode::Enter));
    assert_eq!(g.selected(), Some("worker"));
}
#[test]
fn graph_click_and_refresh_drop_stale_hit_targets() {
    let mut g = Graph::default();
    g.load(network());
    view(80, 21, |f, r| g.draw(f, r));
    g.input(click(64, 12));
    assert_eq!(g.selected(), Some("worker"));
    view(80, 21, |f, r| g.draw(f, r));
    assert_eq!(g.input(click(40, 12)).as_deref(), Some("worker"));
    g.load(GraphData::default());
    assert!(g.input(click(40, 12)).is_none());
    assert!(view(80, 21, |f, r| g.draw(f, r)).contains("No dependency nodes"));
}
#[test]
fn deep_chain_and_self_loop_paginate_without_recursion() {
    let mut data = GraphData {
        nodes: (0..4096).map(|i| node(&format!("n{i}"))).collect(),
        edges: (1..4096)
            .map(|i| edge(&format!("n{}", i - 1), &format!("n{i}")))
            .collect(),
    };
    data.edges.push(edge("n4095", "n4095"));
    let mut g = Graph::default();
    g.load(data);
    g.input(key(KeyCode::Char('i')));
    g.input(key(KeyCode::Right));
    g.input(key(KeyCode::End));
    let text = view(80, 21, |f, r| g.draw(f, r));
    assert!(
        text.contains("4095 hops") && text.contains("1 in cycles"),
        "{text}"
    );
    g.input(key(KeyCode::Enter));
    assert_eq!(g.selected(), Some("n4095"));
}

#[test]
fn history_preserves_missing_zero_and_receipt_identity() {
    let mut d = Dashboard::default();
    let mut data = sample();
    d.load(data.clone());
    d.observe(&data);
    data.observed_at = "2026-12-19T13:00:35Z".into();
    data.core_uptime_ms = Some(45000);
    data.active_operations = None;
    d.load(data);
    let screen = view(128, 40, |f, r| d.draw(f, r));
    assert!(
        screen.contains("2 reads") && !screen.contains("3 reads"),
        "{screen}"
    );
    d.input(key(KeyCode::Char('[')));
    let screen = view(128, 40, |f, r| d.draw(f, r));
    assert!(
        screen.contains("13:00:35  —") && screen.contains("13:00:35  45s"),
        "{screen}"
    );
    d.input(click(29, 7));
    let screen = view(128, 40, |f, r| d.draw(f, r));
    assert!(
        screen.contains("13:00:30  0") && screen.contains("13:00:30  —"),
        "{screen}"
    );
    d.input(key(KeyCode::Char(']')));
    d.input(key(KeyCode::Char(']')));
    assert!(view(128, 40, |f, r| d.draw(f, r)).contains("2 reads"));
}

#[test]
fn topology_uses_absolute_hits_zoom_drag_and_fit() {
    let mut g = Graph::default();
    g.set_topology(true);
    g.load(network());
    let original = view(128, 36, |f, r| g.draw(f, r));
    for label in [
        "Topology",
        "Inspector",
        "100%",
        "api",
        "db",
        "jobs",
        "◀",
        "1 blocked",
        "2 in cycles",
    ] {
        assert!(original.contains(label), "{label}\n{original}")
    }
    let (x, y) = original
        .lines()
        .enumerate()
        .find_map(|(y, s)| {
            s.find("jobs")
                .map(|i| (s[..i].chars().count() as u16, y as u16))
        })
        .unwrap();
    g.input(click(x, y));
    assert_eq!(g.selected(), Some("jobs"));
    let before = view(128, 36, |f, r| g.draw(f, r));
    g.input(click(3, 7));
    view(128, 36, |f, r| g.draw(f, r));
    g.input(mouse(9, 6, MouseEventKind::Drag(MouseButton::Left)));
    let after = view(128, 36, |f, r| g.draw(f, r));
    assert_ne!(before, after);
    g.input(mouse(22, 12, MouseEventKind::ScrollUp));
    let zoom = view(128, 36, |f, r| g.draw(f, r));
    assert!(zoom.contains("125%"), "{zoom}");
    g.input(key(KeyCode::Char('f')));
    let fitted = view(128, 36, |f, r| g.draw(f, r));
    for id in ["api", "db", "worker", "jobs", "absent"] {
        assert!(fitted.contains(id));
    }
    // Fit centers the current placement. Reset restores the default slots.
    g.input(key(KeyCode::Char('0')));
    assert_eq!(before, view(128, 36, |f, r| g.draw(f, r)));
    g.input(key(KeyCode::Char('g')));
    assert!(view(80, 21, |f, r| g.draw(f, r)).contains("Declared impact"));
    g.input(key(KeyCode::Char('i')));
    assert!(view(80, 21, |f, r| g.draw(f, r)).contains("Declared dependencies"));
    g.input(key(KeyCode::Char('g')));
    g.select("absent");
    assert!(g.input(key(KeyCode::Enter)).is_none());
    g.load(GraphData::default());
    assert!(g.input(click(x, y)).is_none() && g.selected().is_none());
}
#[test]
fn map_pages_bound_dense_cycles_and_show_external_links() {
    let mut g = Graph::default();
    g.set_topology(true);
    let mut data = GraphData {
        nodes: (0..25).map(|i| node(&format!("test-{i:02}"))).collect(),
        edges: vec![],
    };
    for i in 0..25 {
        data.edges.push(edge(
            &format!("test-{i:02}"),
            &format!("test-{:02}", (i + 1) % 25),
        ))
    }
    g.load(data);
    for (w, h) in [(80, 21), (116, 21), (160, 48)] {
        let text = view(w, h, |f, r| g.draw(f, r));
        assert!(text.contains("2 off-page links"), "{text}");
        for i in 0..12 {
            assert!(text.contains(&format!("test-{i:02}")), "{text}")
        }
    }
    g.input(key(KeyCode::PageDown));
    let next = view(80, 21, |f, r| g.draw(f, r));
    assert!(next.contains("Page 2 / 3") && next.contains("test-12"));
    g.input(key(KeyCode::End));
    assert_eq!(g.selected(), Some("test-24"));
    assert_eq!(g.input(key(KeyCode::Enter)).as_deref(), Some("test-24"));
}

#[test]
fn wide_dashboard_bounds_selection_and_keeps_adjacent_metrics_separate() {
    let mut d = Dashboard::default();
    let mut data = DashboardData {
        core_uptime_ms: Some(399_600_000),
        active_operations: Some(0),
        ..Default::default()
    };
    for i in 0..17 {
        let id = format!("service-{i}");
        data.rows.push(Row {
            service_id: id.clone(),
            display_name: format!("Service number {i}"),
            running: if i < 5 { "yes" } else { "no" }.into(),
            health_status: "unknown".into(),
            update_status: "not_checked".into(),
            ..Default::default()
        });
        data.runtime.push(RuntimeRow {
            service_id: id,
            uptime_ms: (i < 5).then_some(399_600_000),
            restart_count: Some(0),
        });
    }
    for second in 0..3 {
        data.observed_at = format!("2026-12-23T05:42:5{second}Z");
        d.load(data.clone());
    }
    let mut t = Terminal::new(TestBackend::new(240, 54)).unwrap();
    t.draw(|f| d.draw(f, f.area())).unwrap();
    let b = t.backend().buffer();
    let rows: Vec<String> = b
        .content
        .chunks(240)
        .map(|cells| cells.iter().map(|c| c.symbol()).collect())
        .collect();
    let text = rows.join("\n");
    for item in [
        "5 / 17",
        "17 unknown",
        "3 reads",
        "Stopped",
        "Health",
        "not checked",
        "Service number 16",
        "Service coverage",
    ] {
        assert!(text.contains(item), "{item}");
    }
    assert_eq!(text.matches("3 reads").count(), 1);
    assert_eq!(rows.iter().filter(|s| s.contains("━━━━")).count(), 5);
    assert!(!text.contains(&"━".repeat(25)));
    assert!(!text.contains(&"█".repeat(4)));
    assert_eq!(b[(3, 50)].bg, b[(3, 13)].bg);
    assert_ne!(b[(3, 9)].bg, b[(3, 50)].bg);
    d.input(click(10, 12));
    assert_eq!(d.selected(), Some("service-1"));
    d.input(key(KeyCode::Char('t')));
    let text = view(80, 21, |f, r| d.draw(f, r));
    assert!(text.contains("Restarts") && text.contains("service-1"));
    for w in 80..=250 {
        view(w, 29, |f, r| d.draw(f, r));
    }
}

#[test]
fn dashboard_passive_checks_do_not_invent_health() {
    let mut data = sample();
    for row in &mut data.rows {
        row.health_status = "unknown".into();
    }
    let mut buckets = [None; 30];
    buckets[0] = Some(false);
    buckets[28] = Some(true);
    data.checks.push(CheckHistory {
        service_id: "worker".into(),
        buckets,
        last_passed: true,
        last_ms: 231,
        age_seconds: 39,
    });
    let mut d = Dashboard::default();
    d.load(data.clone());
    for (w, h) in [(80, 21), (112, 30), (128, 36), (240, 52)] {
        let text = view(w, h, |f, r| d.draw(f, r));
        assert!(text.contains("No data"));
        assert!(text.contains("Recent incidents"));
        if w >= 112 {
            for part in [
                "HTTP checks",
                "15 min",
                "Last ms",
                "231",
                "×",
                "▪",
                "No sample",
            ] {
                assert!(text.contains(part), "{part} {text}");
            }
        }
        if w == 240 {
            assert!(
                text.contains("39s") && text.contains("Last HTTP") && text.contains("Pass 231ms")
            );
        }
    }
    data.checks.clear();
    d.load(data);
    let text = view(240, 52, |f, r| d.draw(f, r));
    assert!(!text.contains("HTTP checks"));
    assert!(!text.contains("0 / 3"));
}

#[test]
fn lab_overview_handles_ranges_zoom_and_real_missing_values() {
    let mut d = Dashboard::default();
    let mut data = sample();
    data.resources = Some(Box::new(Resources {
        history: vec![Reading {
            at: std::time::Instant::now(),
            values: [Some(30.), Some(2.), None, None],
        }],
        capacity: Some(8.),
        ..Default::default()
    }));
    d.load(data);
    for (w, h) in [(80, 21), (100, 27), (128, 36), (240, 51)] {
        let text = view(w, h, |f, r| d.draw(f, r));
        for title in [
            "System overview",
            "CPU  30.0%",
            "Memory  2.00 GiB",
            "Network  —",
            "Requests  —",
            "Top consumers",
            "usage unavailable",
        ] {
            assert!(text.contains(title), "{title} at {w} {text}");
        }
        d.input(click(9, 4));
        let zoom = view(w, h, |f, r| d.draw(f, r));
        assert!(!zoom.contains("Memory  2.00 GiB"));
        d.input(key(KeyCode::Char('v')));
        for _ in 0..8 {
            d.input(key(KeyCode::Tab));
            view(w, h, |f, r| d.draw(f, r));
        }
    }
    d.input(key(KeyCode::Char('t')));
    d.input(key(KeyCode::Left));
    let text = view(240, 51, |f, r| d.draw(f, r));
    assert_eq!(text.matches("◆ -2s").count(), 4);
    assert!(text.contains("-15m"));
    d.input(key(KeyCode::Char('h')));
    assert!(view(128, 36, |f, r| d.draw(f, r)).contains("Core health observation"));
}

#[test]
fn overview_connected_trace_preserves_missing_reads_and_gaps() {
    let now = std::time::Instant::now();
    for (gap, missing, connected) in [(5, false, true), (5, true, false), (20, false, false)] {
        let mut d = Dashboard::default();
        let mut data = sample();
        let point = |sec, v| Reading {
            at: now - std::time::Duration::from_secs(sec),
            values: [v, None, None, None],
        };
        let mut history = vec![point(gap, Some(100.))];
        if missing {
            history.push(point(2, None));
        }
        history.push(point(0, Some(100.)));
        data.resources = Some(Box::new(Resources {
            history,
            ..Default::default()
        }));
        d.load(data);
        d.input(key(KeyCode::Char('t')));
        d.input(key(KeyCode::Char('t')));
        let frame = view(240, 51, |f, r| d.draw(f, r));
        assert_eq!(
            frame
                .chars()
                .filter(|c| ('\u{2801}'..='\u{28ff}').contains(c))
                .count()
                > 4,
            connected
        );
        d.input(mouse(12, 6, MouseEventKind::Moved));
        assert_eq!(view(240, 51, |f, r| d.draw(f, r)).matches("◆ -").count(), 4);
    }
}

#[test]
fn lab_section_shortcuts_bind_devices_and_incidents_to_the_right_selection() {
    let mut d = Dashboard::default();
    let mut data = sample();
    data.resources = Some(Box::new(Resources {
        disks: vec![("sda".into(), Some((3., 1.))), ("sdb".into(), None)],
        ..Default::default()
    }));
    data.incidents = Some(vec![Incident {
        service_id: "worker".into(),
        kind: "health_failed".into(),
        at: "2026-12-23T01:02:03Z".into(),
    }]);
    d.load(data.clone());
    d.input(key(KeyCode::Char('D')));
    assert!(view(80, 21, |f, r| d.draw(f, r)).contains("3.00 MiB/s"));
    // The lab uses a row background for device focus. Locate both rows by
    // their rendered names to exercise hit testing independently of spacing.
    let selected_device = |d: &mut Dashboard, selected: &str| {
        let mut terminal = Terminal::new(TestBackend::new(82, 24)).unwrap();
        terminal
            .draw(|f| d.draw(f, Rect::new(1, 2, 80, 21)))
            .unwrap();
        let buf = terminal.backend().buffer();
        let mut next = None;
        for name in ["sda", "sdb"] {
            let offset = buf
                .content
                .windows(3)
                .position(|cells| cells.iter().map(|c| c.symbol()).collect::<String>() == name)
                .unwrap();
            assert_eq!(
                buf.content[offset].bg == ratatui::style::Color::Rgb(21, 56, 63),
                name == selected
            );
            if name == "sdb" {
                next = Some(click((offset % 82) as u16, (offset / 82) as u16));
            }
        }
        next.unwrap()
    };
    let second = selected_device(&mut d, "sda");
    d.input(second);
    selected_device(&mut d, "sdb");
    assert_eq!(d.selected(), None);
    assert_eq!(d.input(key(KeyCode::Enter)), None);
    d.input(key(KeyCode::Char('A')));
    d.input(key(KeyCode::Char('i')));
    d.load(data);
    assert!(view(80, 21, |f, r| d.draw(f, r)).contains("health failed"));
    assert_eq!(d.input(key(KeyCode::Enter)).as_deref(), Some("worker"));
    d.input(key(KeyCode::Char('O')));
    assert!(view(80, 21, |f, r| d.draw(f, r)).contains("System overview"));
}
