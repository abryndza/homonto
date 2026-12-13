mod app;
mod banner;
mod chat_input;
mod event_loop;
mod history;
mod keymap;
mod terminal;
#[cfg(test)]
mod test_support;

use std::{io, process::ExitCode};

use ratatui::DefaultTerminal;

use crate::terminal::{BracketedPaste, KeyboardEnhancement, MouseCapture};

#[tokio::main]
async fn main() -> ExitCode {
    let mut terminal = ratatui::init();
    let result = run(&mut terminal).await;
    ratatui::restore();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report(&error),
    }
}

async fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let _keyboard_enhancement = KeyboardEnhancement::enable()?;
    let _bracketed_paste = BracketedPaste::enable()?;
    let _mouse_capture = MouseCapture::enable()?;
    event_loop::run(terminal).await
}

#[expect(
    clippy::print_stderr,
    reason = "the terminal is restored, so stderr is the only place left to tell the user"
)]
fn report(error: &io::Error) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}
