mod app;
mod store;
mod ui;

use std::{io, time::Duration};

use ratatui::{
    crossterm::event::{self, Event, KeyEventKind},
    DefaultTerminal,
};

use app::App;
use store::Store;

fn main() -> io::Result<()> {
    // Load before the terminal switches to the TUI, so a corrupt file
    // prints a readable error instead of being overwritten.
    let store = Store::load()?;
    let mut app = App::new(store);

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut app);
    ratatui::restore();

    // Runs on every exit path, including errors, so a live session is saved.
    app.shutdown();
    result
}

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.should_quit {
        terminal.draw(|f| ui::draw(f, app))?;
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    app.on_key(key);
                }
            }
        }
    }
    Ok(())
}
