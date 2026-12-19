mod options;
mod source;

use crossterm::{
    cursor::Show,
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use lasso_ui::{Action, Stack};
use options::Options;
use ratatui::{Terminal, backend::CrosstermBackend};
use source::Reader;
use std::{
    io::{self, IsTerminal},
    process::ExitCode,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const REFRESH: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(80);

// Own only the modes enabled here. A failed setup or unwind also runs Drop.
struct Screen {
    mouse: bool,
}
impl Screen {
    fn enter(mouse: bool) -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self { mouse };
        execute!(io::stdout(), EnterAlternateScreen)?;
        if mouse {
            execute!(io::stdout(), EnableMouseCapture)?;
        }
        Ok(guard)
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        if self.mouse {
            let _ = execute!(io::stdout(), DisableMouseCapture);
        }
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

fn utc_now() -> String {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{:02}:{:02}:{:02} UTC", t / 3600 % 24, t / 60 % 60, t % 60)
}
fn interrupt(event: &Event) -> bool {
    matches!(event, Event::Key(k) if k.kind!=KeyEventKind::Release && k.modifiers.contains(KeyModifiers::CONTROL) && matches!(k.code,KeyCode::Char('c'|'C')))
}

fn run(o: Options) -> Result<(), &'static str> {
    let mut reader = Reader::start(&o)?;
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("An interactive terminal is required.");
    }
    let mut stack = Stack::new(if o.demo { "Offline fixture" } else { &o.api }, o.demo);
    let _guard = Screen::enter(o.mouse).map_err(|_| "Cannot initialize terminal.")?;
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))
        .map_err(|_| "Cannot access terminal.")?;
    let mut paused = false;
    let mut refresh = true;
    let mut next = None;
    let mut redraw = true;
    loop {
        if let Some(result) = reader.poll()? {
            match result {
                Ok(rows) => stack.loaded(rows, &utc_now()),
                Err(err) => stack.failed(&err.to_string(), source::retain(err)),
            }
            next = Some(Instant::now() + REFRESH);
            redraw = true;
        }
        if refresh || (!paused && next.is_some_and(|t| Instant::now() >= t)) {
            refresh = false;
            if reader.refresh()? {
                next = None;
                stack.loading();
                redraw = true;
            }
        }
        if redraw {
            term.draw(|frame| stack.draw(frame))
                .map_err(|_| "Cannot draw terminal.")?;
            redraw = false;
        }
        if event::poll(POLL).map_err(|_| "Terminal input unavailable.")? {
            let input = event::read().map_err(|_| "Cannot read terminal input.")?;
            if interrupt(&input) {
                break;
            }
            match stack.input(input) {
                Some(Action::Quit) => break,
                Some(Action::Pause) => {
                    paused = !paused;
                    stack.set_paused(paused);
                    refresh = !paused;
                }
                Some(Action::Refresh) => refresh = true,
                None => {}
            }
            redraw = true;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let result = Options::parse(std::env::args_os().skip(1)).and_then(|o| match o {
        Some(opts) => run(opts),
        None => {
            println!("{}", options::USAGE);
            Ok(())
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
