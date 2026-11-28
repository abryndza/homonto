mod app;
mod chat_input;
mod event_loop;
mod history;
mod keymap;
#[cfg(test)]
mod test_support;

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let mut terminal = ratatui::init();
    let result = event_loop::run(&mut terminal).await;
    ratatui::restore();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report(&error),
    }
}

#[expect(
    clippy::print_stderr,
    reason = "the terminal is restored, so stderr is the only place left to tell the user"
)]
fn report(error: &std::io::Error) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}
