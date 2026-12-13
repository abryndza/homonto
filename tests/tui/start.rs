//! Starting without what homonto needs.

#[test]
fn missing_config_is_reported_before_the_terminal_opens() {
    #[expect(
        clippy::disallowed_types,
        reason = "the test is synchronous, so there is no runtime to block"
    )]
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_homonto"))
        .env_remove("AZURE_OPENAI_ENDPOINT")
        .output()
        .expect("homonto did not start");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("AZURE_OPENAI_ENDPOINT"), "{stderr}");
    assert!(output.stdout.is_empty(), "the terminal was opened");
}

#[test]
fn missing_key_is_reported_before_the_terminal_opens() {
    #[expect(
        clippy::disallowed_types,
        reason = "the test is synchronous, so there is no runtime to block"
    )]
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_homonto"))
        .env("AZURE_OPENAI_ENDPOINT", "http://127.0.0.1:1")
        .env_remove("AZURE_OPENAI_KEY")
        .output()
        .expect("homonto did not start");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("AZURE_OPENAI_KEY"), "{stderr}");
    assert!(output.stdout.is_empty(), "the terminal was opened");
}
