use super::*;
use crossterm::event::{KeyEvent, KeyModifiers};
use ratatui::style::Modifier;
use ratatui::{Terminal, backend::TestBackend};
fn color(c: Color) -> String {
    match c {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => "inherit".into(),
    }
}
fn frame(view: &mut Browse, width: u16, height: u16, loaded: bool) -> ratatui::buffer::Buffer {
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    term.draw(|f| {
        f.render_widget(Block::default().bg(BG), f.area());
        view.draw(f, Rect::new(0, 2, width, height - 4), &mut vec![], loaded);
    })
    .unwrap();
    term.backend().buffer().clone()
}
fn text_row(b: &ratatui::buffer::Buffer, y: u16) -> String {
    (0..b.area.width).map(|x| b[(x, y)].symbol()).collect()
}
#[test]
fn lab_browse_geometry_and_real_selection_at_all_reference_sizes() {
    for section in 4..=7 {
        for &(name, key, page) in tabs(section) {
            let mut view = Browse::new(section);
            view.input(
                Some(Char(key)),
                Event::Key(KeyEvent::new(Char(key), KeyModifiers::NONE)),
            );
            if section == 4 {
                let rows = (0..24)
                    .map(|i| Record {
                        id: format!("record-{i}"),
                        service: Some("api".into()),
                        name: format!("Admitted test record {i}"),
                        state: if page == BrowsePage::LiveLogs {
                            "stdout".into()
                        } else {
                            "complete".into()
                        },
                        summary: format!("Actual retained message {i}"),
                        fields: vec![
                            ("time".into(), format!("2026-12-25T12:00:{i:02}Z")),
                            ("stream".into(), "stdout".into()),
                        ],
                    })
                    .collect();
                if page == BrowsePage::LiveLogs {
                    view.load_logs(Some("api".into()), rows);
                } else {
                    view.load(rows);
                }
            } else {
                view.load(demo_records(page));
            }
            for (width, height) in [(80, 24), (128, 39), (240, 54)] {
                let buffer = frame(&mut view, width, height, true);
                assert!(
                    text_row(&buffer, 2).contains(name),
                    "{section} {name} {width}"
                );
                assert_eq!(buffer[(0, 3)].symbol(), " ");
                assert!(view.hits.iter().all(|(r, _)| r.x >= 1
                    && r.right() < width
                    && r.y >= 3
                    && r.bottom() <= height - 2));
                assert!(
                    view.reads
                        .iter()
                        .all(|(r, _)| r.x >= 1 && r.right() < width && r.bottom() <= height - 2)
                );
                if section == 6 {
                    assert!(text_row(&buffer, 3).contains("Inspector"));
                }
                if !view.visible.is_empty() {
                    assert!(
                        view.hits[0].0.height
                            >= if section == 5 && page != BrowsePage::Sources {
                                5
                            } else if section == 6 {
                                4
                            } else {
                                1
                            }
                    );
                }
                if let Ok(dir) = std::env::var("SL352_FRAMES") {
                    std::fs::create_dir_all(&dir).unwrap();
                    let mut html = String::from(
                        "<meta charset=utf-8><style>body{background:#091017;margin:0;font:14px/18px 'DejaVu Sans Mono';white-space:pre}span{display:inline-block;text-align:center;width:8.5px;height:18px;vertical-align:top}</style><body>",
                    );
                    for y in 0..height {
                        for x in 0..width {
                            let c = &buffer[(x, y)];
                            let symbol = c
                                .symbol()
                                .replace('&', "&amp;")
                                .replace('<', "&lt;")
                                .replace('>', "&gt;");
                            html.push_str(&format!("<span style='color:{};background:{};font-weight:{};text-decoration:{}'>{symbol}</span>",color(c.fg),color(c.bg),if c.modifier.contains(Modifier::BOLD){700}else{400},if c.modifier.contains(Modifier::UNDERLINED){"underline"}else{"none"}));
                        }
                        html.push('\n');
                    }
                    std::fs::write(format!("{dir}/browse-{section}-{key}-{width}.html"), html)
                        .unwrap();
                }
                view.input(
                    Some(End),
                    Event::Key(KeyEvent::new(End, KeyModifiers::NONE)),
                );
                frame(&mut view, width, height, true);
                assert!(view.hits.iter().any(|(_, pos)| *pos == view.cursor));
                view.input(
                    Some(Home),
                    Event::Key(KeyEvent::new(Home, KeyModifiers::NONE)),
                );
            }
        }
    }
}
#[test]
fn missing_live_source_never_uses_offline_examples() {
    let mut view = Browse::new(6);
    view.input(
        Some(Char('S')),
        Event::Key(KeyEvent::new(Char('S'), KeyModifiers::NONE)),
    );
    let buffer = frame(&mut view, 80, 24, false);
    let screen = (0..24)
        .map(|y| text_row(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(screen.contains("Not reported by Core"));
    assert!(!screen.contains("postgres-data"));
    assert!(view.hits.is_empty());
}

#[test]
fn selection_filter_refresh_and_modal_keep_record_scope() {
    let key = |view: &mut Browse, k: KeyCode| {
        view.input(Some(k), Event::Key(KeyEvent::new(k, KeyModifiers::NONE)))
    };
    let mut view = Browse::new(5);
    view.load(demo_records(view.page()));
    key(&mut view, Down);
    let id = view.record().unwrap().id.clone();
    let mut rows = demo_records(view.page());
    rows.reverse();
    view.load(rows);
    assert_eq!(view.record().unwrap().id, id);
    key(&mut view, Char('/'));
    key(&mut view, Char('S'));
    assert_eq!(view.page(), BrowsePage::Catalog);
    key(&mut view, Enter);
    assert!(view.filtered());
    key(&mut view, Esc);
    assert!(!view.filtered());
    key(&mut view, Char('v'));
    assert!(view.reading());
    let selected = view.record().unwrap().id.clone();
    frame(&mut view, 80, 24, true);
    key(&mut view, Down);
    assert_eq!(view.record().unwrap().id, selected);
    key(&mut view, Esc);
    assert!(!view.reading());
}
#[test]
fn go_wrapping_keeps_words_and_bounded_wide_characters() {
    assert_eq!(go_wrap("alpha beta gamma", 10), vec!["alpha beta", "gamma"]);
    assert_eq!(go_wrap("alpha\n\nbeta", 10), vec!["alpha", "", "beta"]);
    assert!(!go_wrap("界界界", 1).is_empty());
}

#[test]
fn lab_catalog_grid_keys_and_mouse_read_bind_the_selected_identity() {
    use crossterm::event::MouseEvent;
    let key = |view: &mut Browse, k: KeyCode| {
        view.input(Some(k), Event::Key(KeyEvent::new(k, KeyModifiers::NONE)))
    };
    for (w, h) in [(80, 24), (128, 39), (240, 54)] {
        let mut view = Browse::new(5);
        view.load(demo_records(view.page()));
        frame(&mut view, w, h, true);
        let columns = view.cols;
        key(&mut view, Down);
        assert_eq!(view.cursor, columns);
        key(&mut view, Right);
        assert_eq!(view.cursor, columns + 1);
        frame(&mut view, w, h, true);
        let (button, slot) = view
            .reads
            .iter()
            .find(|(_, n)| *n == view.cursor)
            .copied()
            .unwrap();
        let id = view.rows[view.visible[slot]].id.clone();
        view.input(
            None,
            Event::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: button.x,
                row: button.y,
                modifiers: KeyModifiers::NONE,
            }),
        );
        assert!(view.reading());
        assert_eq!(view.record().unwrap().id, id);
        let rendered = frame(&mut view, w, h, true);
        assert!(
            (0..h)
                .map(|y| text_row(&rendered, y))
                .collect::<String>()
                .contains("Close")
        );
        key(&mut view, Esc);
        assert!(!view.reading());
    }
}

#[test]
fn security_nested_tabs_only_show_admitted_kinds_and_explicit_gaps() {
    let key = |view: &mut Browse, k: KeyCode| {
        view.input(Some(k), Event::Key(KeyEvent::new(k, KeyModifiers::NONE)))
    };
    let mut view = Browse::new(7);
    key(&mut view, Char('S'));
    view.load(vec![
        Record {
            id: "actor-a".into(),
            service: None,
            name: "Actual actor".into(),
            state: "actor".into(),
            summary: "Core actor".into(),
            fields: vec![],
        },
        Record {
            id: "permission-a".into(),
            service: None,
            name: "Actual permission".into(),
            state: "permission".into(),
            summary: "Core permission".into(),
            fields: vec![],
        },
    ]);
    key(&mut view, Enter);
    assert!(view.security_reading());
    assert_eq!(view.security_rows()[0].id, "actor-a");
    key(&mut view, Tab);
    assert!(view.security_rows().is_empty());
    key(&mut view, Tab);
    assert_eq!(view.security_rows()[0].id, "permission-a");
    key(&mut view, Tab);
    let buf = frame(&mut view, 80, 24, true);
    let text = (0..24).map(|y| text_row(&buf, y)).collect::<String>();
    assert!(text.contains("Mappings") && text.contains("Not reported by Core"));
    key(&mut view, Esc);
    assert!(!view.reading());
}
