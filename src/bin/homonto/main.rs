mod app;
mod components;
mod event_loop;
mod terminal;
#[cfg(test)]
mod test_support;

use std::{io, process::ExitCode};

use crate::terminal::Terminal;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report(&error),
    }
}

/// The terminal is restored when this returns.
async fn run() -> io::Result<()> {
    let mut terminal = Terminal::open()?;
    event_loop::run(&mut terminal).await
}

#[expect(
    clippy::print_stderr,
    reason = "the terminal is restored, so stderr is the only place left to tell the user"
)]
fn report(error: &io::Error) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}
