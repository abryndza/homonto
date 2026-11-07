use std::process::ExitCode;

fn main() -> ExitCode {
    load_dotenv();
    ExitCode::from(harness::run(std::env::args().skip(1)))
}

/// Loads `.env` if it exists; real environment variables work without it.
/// The error is not printed because it can quote lines of the file.
fn load_dotenv() {
    match dotenvy::dotenv() {
        Ok(_) => {}
        Err(dotenvy::Error::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => eprintln!("warning: could not read .env, ignoring it"),
    }
}
