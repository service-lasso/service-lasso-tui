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
