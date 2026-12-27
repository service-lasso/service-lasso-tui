mod app;
mod browse;
mod config_editor;
mod durable;
mod external_editor;
mod fixture;
mod fleet_view;
mod history_view;
mod host;
mod log_viewer;

mod inbox_view;
mod logs;
#[allow(dead_code)] // Staged private terminal owner; native adapter/UI gates remain.
mod managed_terminal;
mod meta_editor;
mod operations;
mod options;
mod palette;
mod panels;
mod ports;
mod queue_view;
mod service_forms;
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

fn run(mut o: Options) -> Result<(), &'static str> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("An interactive terminal is required.");
    }
    let store = (!o.demo).then(durable::Shared::open);
    let mut setup = setup::Setup::new(&o);
    setup.store = store.clone();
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
    let mut connected_setup = setup.metadata();
    let mut connecting = reader.is_none();
    let mut login_pending = o.connect || o.profiles.as_ref().is_some_and(|p| p.stored());
    let mut app = App::new(if o.demo { "local-dev" } else { &o.api }, o.demo);
    app.start_view(o.view, o.focus, o.still);
    let mut guard = Some(Screen::enter(o.mouse).map_err(|_| "Cannot initialize terminal.")?);
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))
        .map_err(|_| "Cannot access terminal.")?;
    let mut next = None;
    let mut redraw = true;
    let mut animation = Instant::now();
    let mut phase = 0_u64;
    loop {
        app.ops.store = store.clone();
        let (terminal_changed, terminal_auth) = app.poll_terminal();
        redraw |= terminal_changed;
        let mut authentication_refused = terminal_auth;
        if let Some(reader) = &mut reader {
            if let Some((epoch, result)) = reader.poll()? {
                authentication_refused |=
                    login_pending && matches!(result, Err(lasso_core::Error::Authentication));
                if app.terminal_active() && matches!(result, Err(lasso_core::Error::Authentication))
                {
                    authentication_refused = true;
                }
                if authentication_refused {
                    reader.retire();
                }
                if result.is_ok() && !matches!(result, Ok(source::Data::TerminalStarted)) {
                    login_pending = false;
                }
                // Background dock and receipt reads must not postpone inventory refresh.
                if !matches!(
                    result,
                    Ok(source::Data::TerminalStarted
                        | source::Data::AllLogs(..)
                        | source::Data::Dock(..)
                        | source::Data::Op(_)
                        | source::Data::HealthStrip(_))
                ) {
                    next = Some(Instant::now() + app.refresh_interval());
                }
                app.receive(epoch, result);
                redraw = true;
            }
            if !connecting
                && reader.idle()
                && let Some(pending) = app.terminal_request()
            {
                if reader.terminal(app.epoch, pending)? {
                    app.terminal_requested();
                }
                redraw = true;
            }
            if !app.terminal_active()
                && reader.idle()
                && !connecting
                && let Some(request) = app.ops.take_external()
            {
                drop(guard.take());
                let result = request.run();
                guard = Some(
                    Screen::enter(o.mouse).map_err(|_| "Cannot restore terminal after EDITOR.")?,
                );
                term.clear()
                    .map_err(|_| "Cannot redraw terminal after EDITOR.")?;
                app.ops.external_result(result);
                redraw = true;
            }
            if !connecting
                && !app.terminal_active()
                && reader.idle()
                && let Some(command) = app.ops.take_for_epoch(app.epoch)
            {
                reader.request(app.epoch, source::Query::Op(command))?;
                redraw = true
            }
            if !app.terminal_active()
                && app.following()
                && next.is_some_and(|t| Instant::now() >= t)
            {
                app.pending = true;
            }
            if !connecting
                && !app.terminal_active()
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
                && !app.terminal_active()
                && reader.idle()
                && let Some(query) = app.dock_query()
            {
                reader.request(app.epoch, query)?;
            }
        }
        if authentication_refused {
            let endpoint = app.endpoint.clone();
            reader = None;
            next = None;
            app = App::new(&endpoint, false);
            setup = connected_setup.metadata();
            setup.endpoint = endpoint;
            setup.retire();
            connected_setup = setup.metadata();
            setup.error =
                Some("Authentication refused. Enter a fresh credential or choose local access.");
            connecting = true;
            redraw = true;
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
            // Admission sees the geometry of the completed frame, including
            // the minimum-size refusal, immediately before the consumed write.
            if !connecting && app.emit_log_copy(&mut std::io::stdout()) {
                redraw = true;
            }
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
                app.close_terminal();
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
                            setup = connected_setup.metadata()
                        }
                        setup::Decision::Stay => {}
                        setup::Decision::Submit => match setup.open(&o) {
                            Ok(r) => {
                                o.profiles = setup.profiles.clone();
                                login_pending = true;
                                reader = Some(r);
                                app = App::new(&setup.endpoint, false);
                                app.start_view(o.view, o.focus, o.still);
                                next = None;
                                connecting = false;
                                setup.connected();
                                connected_setup = setup.metadata()
                            }
                            Err(e) => setup.error = Some(e),
                        },
                    }
                }
            } else {
                if app.input(input) {
                    break;
                }
                if app.logout {
                    let endpoint = app.endpoint.clone();
                    reader = None;
                    next = None;
                    setup = connected_setup.metadata();
                    setup.endpoint = endpoint.clone();
                    setup.retire();
                    connected_setup = setup.metadata();
                    app = App::new(&endpoint, false);
                    connecting = true;
                } else if app.cycle_profile {
                    app.cycle_profile = false;
                    setup = connected_setup.metadata();
                    setup.next_profile();
                    match setup.error.map_or_else(|| setup.open(&o), Err) {
                        Ok(r) => {
                            o.profiles = setup.profiles.clone();
                            login_pending = true;
                            reader = Some(r);
                            next = None;
                            app = App::new(&setup.endpoint, false);
                            app.start_view('1', false, o.still);
                            setup.connected();
                            connected_setup = setup.metadata();
                        }
                        Err(e) => {
                            setup.error = Some(e);
                            connecting = true;
                        }
                    }
                } else if app.setup {
                    app.setup = false;
                    connecting = true;
                    setup = connected_setup.metadata();
                    setup.endpoint = app.endpoint.clone();
                }
            }
            redraw = true;
        }
    }
    app.close_terminal();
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

#[cfg(test)]
#[allow(dead_code)]
#[path = "../../lasso-core/tests/terminal_support/mod.rs"]
mod terminal_fixtures;
