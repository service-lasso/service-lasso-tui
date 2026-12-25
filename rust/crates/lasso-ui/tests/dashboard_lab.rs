use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use lasso_ui::{
    Row,
    visual::{Consumer, Dashboard, DashboardData, Reading, Resources},
};
use ratatui::{Terminal, backend::TestBackend, layout::Rect, style::Color};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
fn fixture(missing: bool) -> Dashboard {
    let now = Instant::now();
    let mut d = Dashboard::default();
    let mut rows = vec![Row {
        service_id: "api".into(),
        running: "yes".into(),
        health_status: "healthy".into(),
        ..Default::default()
    }];
    rows.extend((1..12).map(|i| Row {
        service_id: format!("service-{i}"),
        ..Default::default()
    }));
    d.load(DashboardData {
        rows,
        resources: Some(Box::new(Resources {
            capacity: Some(8.),
            history: (0..150)
                .map(|i| Reading {
                    at: now - Duration::from_secs((149 - i) * 2),
                    values: if missing {
                        [None; 4]
                    } else {
                        [
                            Some(30. + (i % 9) as f64),
                            Some(3.9 + (i % 5) as f64 / 100.),
                            Some(6. + (i % 4) as f64),
                            Some(300. + (i % 7) as f64 * 20.),
                        ]
                    },
                })
                .collect(),
            rows: HashMap::from([(
                "api".into(),
                Consumer {
                    cpu: Some(6.3),
                    mib: Some(429),
                    port: Some(8080),
                },
            )]),
            ..Default::default()
        })),
        ..Default::default()
    });
    d
}
fn render(d: &mut Dashboard, w: u16, h: u16) -> ratatui::buffer::Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| {
        for y in [h - 2, h - 1] {
            for x in 0..w {
                f.buffer_mut()[(x, y)].set_symbol("F");
            }
        }
        d.draw(f, Rect::new(0, 2, w, h - 4));
    })
    .unwrap();
    t.backend().buffer().clone()
}
fn row(b: &ratatui::buffer::Buffer, y: u16) -> String {
    (0..b.area.width).map(|x| b[(x, y)].symbol()).collect()
}
#[test]
fn lab_dashboard_geometry_and_shared_footer_are_exact_at_reference_sizes() {
    for (w, h, consumer_y) in [(80, 24, 16), (128, 39, 26), (240, 54, 37)] {
        let b = render(&mut fixture(false), w, h);
        assert_eq!(b[(1, 4)].symbol(), "╭");
        assert!(row(&b, 3).contains("System overview"));
        assert_eq!(b[(1, consumer_y)].symbol(), "╭");
        assert!(row(&b, consumer_y).contains("Top consumers"));
        assert_eq!(row(&b, h - 2), "F".repeat(w as usize));
        assert_eq!(row(&b, h - 1), "F".repeat(w as usize));
        assert!(row(&b, h - 3).contains('╰'));
        assert!(row(&b, 3).contains("[t] Range"));
        if w == 80 {
            for x in 73..79 {
                assert_eq!(b[(x, 2)].bg, Color::Rgb(14, 24, 34));
            }
        }
    }
}
#[test]
fn lab_shaded_dynamic_charts_keep_missing_distinct() {
    let mut d = fixture(false);
    let b = render(&mut d, 128, 39);
    let text = b.content.iter().map(|c| c.symbol()).collect::<String>();
    assert!(text.contains("3.90 GiB") || text.contains("3.94 GiB"));
    assert!(!text.contains("8G"));
    assert!(text.contains("3.85") || text.contains("3.95"));
    let shades: std::collections::HashSet<_> = b.content.iter().map(|c| c.bg).collect();
    assert!(shades.len() > 10);
    assert!(text.contains("CPU · 2m"));
    assert!(b.content.iter().any(|c| {
        c.symbol()
            .chars()
            .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
    }));
    assert!(
        b.content
            .iter()
            .any(|c| c.symbol() == "█" || c.symbol() == "▇" || c.symbol() == "▆")
    );
    assert!(b.content.iter().any(|c| c.symbol() == "▌"));
    let b = render(&mut fixture(true), 128, 39);
    let text = b.content.iter().map(|c| c.symbol()).collect::<String>();
    assert_eq!(text.matches("No samples").count(), 4);
    assert!(text.contains("CPU  —"));
    d.input(Event::Key(KeyEvent::new(
        KeyCode::Char('A'),
        KeyModifiers::NONE,
    )));
    let b = render(&mut d, 80, 24);
    assert!(
        b.content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>()
            .contains("No reported alerts")
    );
    d.input(Event::Key(KeyEvent::new(
        KeyCode::Char('i'),
        KeyModifiers::NONE,
    )));
    let b = render(&mut d, 80, 24);
    assert!(
        b.content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>()
            .contains("Incident history not reported")
    );
}

#[test]
fn comparison_threshold_and_focused_shell_remain_scoped() {
    let mut d = fixture(false);
    let key = |c| Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    d.input(key('c'));
    d.input(key('a'));
    assert_eq!(d.tab_label(), "Overview");
    let b = render(&mut d, 128, 39);
    let text: String = b.content.iter().map(|c| c.symbol()).collect();
    assert!(text.contains("CPU ≥ 35%"));
    assert!(text.contains("Previous window unavailable"));
    d.set_still(true);
    for (shortcut, label) in [
        ('O', "Overview"),
        ('C', "CPU"),
        ('M', "Memory"),
        ('D', "Disk"),
        ('N', "Network"),
        ('H', "Service health"),
        ('R', "Resource consumers"),
        ('A', "Alerts"),
    ] {
        d.input(key(shortcut));
        assert_eq!(d.tab_label(), label);
        for (w, h) in [(80, 24), (240, 54)] {
            let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
            t.draw(|f| d.draw_focused(f, Rect::new(0, 2, w, h - 4)))
                .unwrap();
        }
    }
}

#[test]
fn offline_heatmap_seed_is_ignored_for_live_data() {
    let histories = HashMap::from([("api".into(), vec![25.; 61])]);
    let mut live = fixture(false);
    live.set_still(true);
    let before = render(&mut live, 128, 39);
    live.seed_demo_cpu_history(histories.clone());
    assert_eq!(before, render(&mut live, 128, 39));
    let mut data = DashboardData {
        rows: vec![Row {
            service_id: "api".into(),
            ..Default::default()
        }],
        resources: Some(Box::new(Resources {
            demo: true,
            ..Default::default()
        })),
        ..Default::default()
    };
    let mut demo = Dashboard::default();
    demo.load(data.clone());
    demo.set_still(true);
    demo.seed_demo_cpu_history(histories);
    let b = render(&mut demo, 128, 39);
    assert!(b.content.iter().filter(|c| c.symbol() == "▄").count() > 10);
    data.resources.as_mut().unwrap().demo = false;
    demo.load(data);
    let b = render(&mut demo, 128, 39);
    assert_eq!(b.content.iter().filter(|c| c.symbol() == "▄").count(), 0);
}

#[test]
fn monitors_bind_navigation_and_keep_real_incident_history() {
    use lasso_ui::visual::{CheckHistory, Incident};
    let key = |c| Event::Key(KeyEvent::new(c, KeyModifiers::NONE));
    let mut d = Dashboard::default();
    d.load(DashboardData {
        rows: vec![
            Row {
                service_id: "api".into(),
                running: "yes".into(),
                health_status: "healthy".into(),
                ..Default::default()
            },
            Row {
                service_id: "worker".into(),
                running: "yes".into(),
                health_status: "unhealthy".into(),
                ..Default::default()
            },
        ],
        resources: Some(Box::new(Resources {
            disks: vec![("sda".into(), Some((3., 1.)))],
            ..Default::default()
        })),
        checks: vec![CheckHistory {
            service_id: "api".into(),
            last_passed: true,
            last_ms: 12,
            age_seconds: 4,
            ..Default::default()
        }],
        incidents: Some(vec![Incident {
            service_id: "worker".into(),
            at: "2026-12-25T12:00:00Z".into(),
            kind: "health_failed".into(),
        }]),
        ..Default::default()
    });
    d.input(key(KeyCode::Char('H')));
    let b = render(&mut d, 128, 39);
    let text: String = b.content.iter().map(|c| c.symbol()).collect();
    assert!(text.contains("HTTP passed · 12 ms · 4s ago"));
    assert!(!text.contains("Readiness check passed"));
    assert!(!text.contains("86 ms"));
    d.input(key(KeyCode::Enter));
    assert_eq!(d.take_navigation(), Some(("health", Some("api".into()))));
    assert_eq!(d.take_navigation(), None);
    d.input(key(KeyCode::Char('/')));
    assert!(d.editing());
    for c in "worker".chars() {
        d.input(key(KeyCode::Char(c)));
    }
    d.input(key(KeyCode::Enter));
    assert!(!d.editing());
    assert!(d.filtered());
    let b = render(&mut d, 80, 24);
    let text: String = b.content.iter().map(|c| c.symbol()).collect();
    assert!(text.contains("worker"));
    assert!(!text.contains("HTTP passed"));
    d.input(key(KeyCode::Enter));
    assert_eq!(d.take_navigation(), Some(("health", Some("worker".into()))));
    d.input(key(KeyCode::Esc));
    assert!(!d.filtered());
    d.input(key(KeyCode::Char('A')));
    render(&mut d, 80, 24);
    assert_eq!(d.selected(), Some("worker"));
    d.input(key(KeyCode::Char('i')));
    let b = render(&mut d, 80, 24);
    assert!(
        b.content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>()
            .contains("health failed")
    );
    assert_eq!(d.input(key(KeyCode::Enter)).as_deref(), Some("worker"));
    d.input(key(KeyCode::Char('D')));
    let b = render(&mut d, 80, 24);
    let text: String = b.content.iter().map(|c| c.symbol()).collect();
    assert!(text.contains("Capacity / utilisation unreported"));
    assert!(text.contains("3.00 MiB/s"));
    assert!(!text.contains("80 GiB"));
    d.input(key(KeyCode::Enter));
    assert_eq!(d.take_navigation(), Some(("storage", None)));
}

#[test]
fn memory_and_cpu_shortcuts_select_the_corresponding_ranking() {
    let mut d = fixture(false);
    for (shortcut, label) in [('M', "Memory ↓"), ('N', "Memory ↓"), ('C', "CPU ↓")] {
        d.input(Event::Key(KeyEvent::new(
            KeyCode::Char(shortcut),
            KeyModifiers::NONE,
        )));
        let buffer = render(&mut d, 128, 39);
        let text: String = buffer.content.iter().map(|c| c.symbol()).collect();
        assert!(text.contains(label), "{shortcut} must select {label}");
    }
}

#[test]
fn health_header_uses_only_the_live_source_label() {
    let mut d = fixture(false);
    d.input(Event::Key(KeyEvent::new(
        KeyCode::Char('H'),
        KeyModifiers::NONE,
    )));
    let buffer = render(&mut d, 128, 39);
    let text: String = buffer.content.iter().map(|c| c.symbol()).collect();
    assert!(text.contains("Core health observation ") && !text.contains("interval"));
}
