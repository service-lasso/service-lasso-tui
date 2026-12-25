//! Reference rows captured from the supplied Go lasso-lab through a PTY.
//! Each record is width|tab|row|text followed by one style per cell.
//! Omit the source badge, changing status data and invisible space foregrounds.
use super::*;
use ratatui::{Terminal, backend::TestBackend};

fn frame(w: u16, tab: char) -> Buffer {
    let h = match w {
        80 => 24,
        128 => 39,
        240 => 54,
        _ => unreachable!(),
    };
    let mut a = App::new("local-dev", true);
    a.input(Event::Key(crossterm::event::KeyEvent::new(
        Char(tab),
        KeyModifiers::NONE,
    )));
    a.started();
    a.receive(a.epoch, crate::fixture::load(a.query()));
    assert!(a.loaded);
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| a.draw(f)).unwrap();
    term.backend().buffer().clone()
}

#[test]
fn lab_shell_cells_on_all_seven_tabs() {
    let mut rows = include_str!("lab_cells.txt").lines();
    let mut mismatches = Vec::new();
    for w in [80, 128, 240] {
        for tab in '1'..='7' {
            let buf = frame(w, tab);
            for _ in 0..4 {
                let mut fields = rows.next().unwrap().splitn(4, '|');
                assert_eq!(fields.next().unwrap(), w.to_string());
                assert_eq!(fields.next().unwrap(), tab.to_string());
                let y: u16 = fields.next().unwrap().parse().unwrap();

                let mut text = fields.next().unwrap().chars();
                for (i, style) in rows.next().unwrap().chars().enumerate() {
                    let (fg, bg) = match style {
                        'P' => (INK, PANEL),
                        'A' => (BG, CYAN),
                        'D' => (DIM, PANEL),
                        '.' => (INK, BG),
                        'H' => (CYAN, PANEL),
                        'K' => (CYAN, FOCUS),
                        'S' => (INK, FOCUS),
                        'd' => (DIM, BG),
                        'k' => (CYAN, BG),
                        _ => unreachable!(),
                    };
                    let expected = text.next().unwrap_or(' ').to_string();
                    let col = i as u16;
                    let c = &buf[(col, y)];
                    if c.symbol() != expected
                        || (expected != " " && c.fg != fg)
                        || c.bg != bg
                        || c.modifier.contains(ratatui::style::Modifier::BOLD)
                    {
                        mismatches.push(format!("{w} tab {tab} ({col},{y}) {expected:?} {style} got {:?} {:?} {:?} {:?}",c.symbol(),c.fg,c.bg,c.modifier));
                        break;
                    }
                }
            }
        }
    }
    assert!(rows.next().is_none());
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

// Every exterior panel corner in the reference, including its literal RGB
// value. Graph nodes inside its canvas move with the dependency inventory.
#[test]
fn lab_panel_bounds_and_focus() {
    let mut mismatches = Vec::new();
    let mut reference = include_str!("lab_panes.txt").lines();
    for w in [80, 128, 240] {
        for tab in '1'..='7' {
            let buf = frame(w, tab);
            let mut fields = reference.next().unwrap().split_whitespace();
            assert_eq!(fields.next().unwrap(), w.to_string());
            assert_eq!(fields.next().unwrap(), tab.to_string());
            for mark in fields {
                let mut parts = mark.split(',');
                let x: u16 = parts.next().unwrap().parse().unwrap();
                let y: u16 = parts.next().unwrap().parse().unwrap();
                let symbol = parts.next().unwrap();
                let color = u32::from_str_radix(parts.next().unwrap(), 16).unwrap();
                let background = parts
                    .next()
                    .map(|s| Color::from_u32(u32::from_str_radix(s, 16).unwrap()))
                    .unwrap_or(Color::Rgb(14, 23, 34));
                let c = &buf[(x, y)];
                if c.symbol() != symbol || c.fg != Color::from_u32(color) || c.bg != background {
                    mismatches.push(format!(
                        "{w} tab {tab} expected {mark}, got {:?} {:?} {:?}",
                        c.symbol(),
                        c.fg,
                        c.bg
                    ));
                    break;
                }
            }
        }
    }
    assert!(reference.next().is_none());
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn dashboard_and_graph_controls_match_lab() {
    let dashboard = frame(128, '2');
    let row = |buf: &Buffer, y: u16| (0..128).map(|x| buf[(x, y)].symbol()).collect::<String>();
    let ranges = row(&dashboard, 3);
    for (label, color) in [("1m", DIM), ("5m", BG), ("15m", DIM)] {
        let x = ranges.chars().count() - ranges[ranges.find(label).unwrap()..].chars().count();
        assert_eq!(dashboard[(x as u16, 3)].fg, color);
    }
    assert!(row(&dashboard, 28).contains("▲ degraded"));
    assert!(row(&frame(128, '3'), 3).contains(" Impact ─ − ─100%─ + ─ Fit ─ Reset "));
}
