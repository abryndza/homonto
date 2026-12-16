mod agent;
mod app;
mod components;
mod event_loop;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the front end starts to use the framework in the next step"
    )
)]
mod framework;
mod terminal;
#[cfg(test)]
mod test_support;

use std::{error::Error, process::ExitCode};

use crate::{agent::Agent, terminal::Terminal};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report(&*error),
    }
}

/// The terminal is restored when this returns.
async fn run() -> Result<(), Box<dyn Error>> {
    let (mut agent, mut requests) = Agent::start()?;
    let mut terminal = Terminal::open()?;
    event_loop::run(&mut terminal, &mut agent, &mut requests).await
}

#[expect(
    clippy::print_stderr,
    reason = "the terminal is restored, so stderr is the only place left to tell the user"
)]
fn report(error: &dyn Error) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}
