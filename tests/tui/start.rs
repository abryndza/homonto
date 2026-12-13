//! Starting homonto without a usable provider config. The binary runs without a terminal
//! here: it must stop before it takes the terminal over.

use std::process::{Command, Output};

#[test]
fn a_missing_endpoint_stops_homonto_before_the_terminal_ui() {
    let output = run_homonto_without("AZURE_OPENAI_ENDPOINT");

    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("AZURE_OPENAI_ENDPOINT"),
        "{output:?}"
    );
    // The terminal UI starts by switching to the alternate screen on stdout.
    assert!(output.stdout.is_empty(), "{output:?}");
}

#[expect(
    clippy::disallowed_types,
    reason = "the test thread only waits for the program to end; no async runtime runs here"
)]
fn run_homonto_without(variable: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_homonto"))
        .env_remove(variable)
        .env("AZURE_OPENAI_KEY", "fake-key")
        .output()
        .expect("homonto did not run")
}
