//! Runs the fake Azure `OpenAI` server until the process is stopped, e.g. with Ctrl+C.

use std::{
    io::{self, Write},
    process::ExitCode,
};

use clap::Parser;
use fake_azure::{API_KEY, FakeAzure};

#[derive(Parser)]
#[command(about = "A fake Azure OpenAI server for tests and manual runs of homonto")]
struct Args {
    /// Port on 127.0.0.1; 0 picks a free one.
    #[arg(long, default_value_t = 0)]
    port: u16,
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // If stderr is gone too, the exit code is all that is left.
            writeln!(io::stderr(), "fake-azure: {error}").ok();
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> io::Result<()> {
    let server = FakeAzure::start_on(args.port)?;
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "listening on {}", server.url())?;
    writeln!(stdout, "api key: {API_KEY}")?;
    stdout.flush()?;
    drop(stdout);
    server.wait()
}
