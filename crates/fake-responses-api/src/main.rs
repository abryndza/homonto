//! Runs the fake Responses API server until the process is stopped, e.g. with Ctrl+C.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::Parser;
use fake_responses_api::{API_KEY, FakeResponsesApi, Record, Scenario};

#[derive(Parser)]
#[command(
    about = "A fake Responses API server (Azure and OpenAI) for tests and manual runs of homonto"
)]
struct Args {
    /// JSON file with the replies, one per request.
    #[arg(long)]
    scenario: PathBuf,
    /// Port on 127.0.0.1; 0 picks a free one.
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// After the last reply, start again from the first one.
    #[arg(long = "loop")]
    repeat: bool,
    /// Print each request's body on stdout, one JSON Lines line per request.
    #[arg(long)]
    print_requests: bool,
}

#[derive(Debug, thiserror::Error)]
enum RunError {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("bad scenario in {path}: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error(transparent)]
    Serve(#[from] io::Error),
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // If stderr is gone too, the exit code is all that is left.
            writeln!(io::stderr(), "fake-responses-api: {error}").ok();
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> Result<(), RunError> {
    let mut scenario = read_scenario(&args.scenario)?;
    if args.repeat {
        scenario = scenario.repeating();
    }
    let record = if args.print_requests {
        Record::Stdout
    } else {
        Record::InMemory
    };
    let server = FakeResponsesApi::start_on(scenario, args.port, record)?;

    // On stderr, so stdout holds only the requests and `jq` can read it.
    let mut stderr = io::stderr().lock();
    writeln!(stderr, "listening on {}", server.url())?;
    writeln!(stderr, "api key: {API_KEY}")?;
    drop(stderr);

    Ok(server.wait()?)
}

#[expect(
    clippy::disallowed_methods,
    reason = "runs before any async runtime starts, so it blocks nothing"
)]
fn read_scenario(path: &Path) -> Result<Scenario, RunError> {
    let text = fs::read_to_string(path).map_err(|source| RunError::Read {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| RunError::Parse {
        path: path.to_owned(),
        source,
    })
}
