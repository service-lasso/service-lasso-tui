mod app;
mod browse;
mod fixture;
mod host;
mod logs;
mod operations;
mod options;
mod palette;
mod panels;
mod ports;
mod setup;
mod source;

use app::App;
use crossterm::{
    cursor::Show,
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use options::{Command, Options};
use ratatui::{Terminal, backend::CrosstermBackend};
use source::Reader;
use std::{
    io::{self, IsTerminal},
    process::ExitCode,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const POLL: Duration = Duration::from_millis(80);

// Own only the modes enabled here. A failed setup or unwind also runs Drop.
struct Screen {
    mouse: bool,
}
impl Screen {
    fn enter(mouse: bool) -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self { mouse };
        execute!(io::stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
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
        let _ = execute!(
            io::stdout(),
            DisableBracketedPaste,
            Show,
            LeaveAlternateScreen
        );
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
    let mut setup = setup::Setup::new(&o);
    let mut reader = if o.demo {
        Some(Reader::demo()?)
    } else if o.connect {
        None
    } else {
        match setup.open(&o) {
            Ok(r) => Some(r),
            Err(e) => {
                setup.error = Some(e);
                None
            }
        }
    };
    let mut connecting = reader.is_none();
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("An interactive terminal is required.");
    }
    let mut app = App::new(if o.demo { "local-dev" } else { &o.api }, o.demo);
    app.start_view(o.view, o.focus, o.still);
    let _guard = Screen::enter(o.mouse).map_err(|_| "Cannot initialize terminal.")?;
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))
        .map_err(|_| "Cannot access terminal.")?;
    let mut next = None;
    let mut redraw = true;
    let mut animation = Instant::now();
    let mut phase = 0_u64;
    loop {
        if let Some(reader) = &mut reader {
            if let Some((epoch, result)) = reader.poll()? {
                // Background dock and receipt reads must not postpone inventory refresh.
                if !matches!(
                    result,
                    Ok(source::Data::AllLogs(..)
                        | source::Data::Dock(..)
                        | source::Data::Op(_)
                        | source::Data::HealthStrip(_))
                ) {
                    next = Some(Instant::now() + app.refresh_interval());
                }
                app.receive(epoch, result);
                redraw = true;
            }
            if reader.idle()
                && let Some(command) = app.ops.take()
            {
                reader.request(app.epoch, source::Query::Op(command))?;
                redraw = true
            }
            if app.following() && next.is_some_and(|t| Instant::now() >= t) {
                app.pending = true;
            }
            if !connecting
                && !app.ops.open
                && app.pending
                && reader.idle()
                && reader.request(app.epoch, app.query())?
            {
                next = None;
                app.started();
                redraw = true;
            }
            if !connecting
                && reader.idle()
                && let Some(query) = app.dock_query()
            {
                reader.request(app.epoch, query)?;
            }
        }
        if !connecting && app.animated() && Instant::now() >= animation {
            redraw = true;
            phase = phase.wrapping_add(1);
            app.set_phase(phase);
            animation = Instant::now() + Duration::from_micros(1_000_000 / 12);
        }
        if redraw {
            term.draw(|frame| {
                if connecting {
                    setup.draw(frame, &o);
                    if frame.area().width < 80 || frame.area().height < 24 {
                        frame.render_widget("Resize to 80 × 24 · Ctrl+C exits", frame.area())
                    }
                } else {
                    app.draw(frame)
                }
            })
            .map_err(|_| "Cannot draw terminal.")?;
            redraw = false;
        }
        let wait = if !connecting && app.animated() {
            animation
                .saturating_duration_since(Instant::now())
                .min(POLL)
        } else {
            POLL
        };
        if event::poll(wait).map_err(|_| "Terminal input unavailable.")? {
            let input = event::read().map_err(|_| "Cannot read terminal input.")?;
            if interrupt(&input) {
                break;
            }
            if connecting {
                let size = term.size().map_err(|_| "Terminal size unavailable.")?;
                if size.width >= 80 && size.height >= 24 {
                    match setup.input(input) {
                        setup::Decision::Cancel => {
                            if reader.is_none() {
                                break;
                            }
                            connecting = false;
                            setup = setup::Setup::new(&o)
                        }
                        setup::Decision::Stay => {}
                        setup::Decision::Submit => match setup.open(&o) {
                            Ok(r) => {
                                reader = Some(r);
                                app = App::new(&setup.endpoint, false);
                                app.start_view(o.view, o.focus, o.still);
                                next = None;
                                connecting = false;
                                setup = setup::Setup::new(&o)
                            }
                            Err(e) => setup.error = Some(e),
                        },
                    }
                }
            } else {
                if app.input(input) {
                    break;
                }
                if app.setup {
                    app.setup = false;
                    connecting = true;
                    setup = setup::Setup::new(&o);
                    if !o.demo && app.endpoint != o.api {
                        setup.endpoint = app.endpoint.clone()
                    }
                }
            }
            redraw = true;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let result = Command::parse(std::env::args_os().skip(1)).and_then(|o| match o {
        Command::Run(opts) => run(opts),
        Command::Version => {
            println!("{}", options::VERSION);
            Ok(())
        }
        Command::Help => {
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
