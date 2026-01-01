mod file_types;
mod scanner;
mod tui;

use anyhow::Result;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use tui::{App, AppEvent, EventHandler};

fn main() -> Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Initialize app
    let mut app = App::new()?;
    let event_handler = EventHandler::new();

    // Main event loop
    let result = run_app(&mut terminal, &mut app, &event_handler);

    // Cleanup terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    event_handler: &EventHandler,
) -> Result<()> {
    loop {
        // Render UI
        terminal.draw(|f| tui::ui::render(f, app))?;

        // Handle events
        match event_handler.next()? {
            AppEvent::Key(key) => {
                app.handle_key_event(key)?;
                if app.should_quit {
                    break;
                }
            }
            AppEvent::Mouse(mouse) => {
                app.handle_mouse_event(mouse)?;
            }
            AppEvent::Tick => {
                app.on_tick()?;
            }
            AppEvent::Resize(_, _) => {
                // Terminal will automatically handle resize on next draw
            }
        }
    }

    Ok(())
}
