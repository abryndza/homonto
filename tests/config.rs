use std::sync::Mutex;

use harness::{config::Config, environment};

#[test]
fn system_prompt_is_the_prompt_file_followed_by_the_environment_context() {
    let _environment = valid_environment();

    let config = Config::load().unwrap();

    let cwd = std::env::current_dir().unwrap();
    let prompt = config.system_prompt();
    assert!(
        prompt.starts_with("You are a coding assistant running in a terminal."),
        "{prompt}"
    );
    assert!(
        prompt.ends_with(&format!(
            "Match the language of the user's message.\n\n{}",
            environment::context(&cwd, std::env::consts::OS)
        )),
        "{prompt}"
    );
}

#[test]
fn missing_api_key_is_an_error_naming_the_variable() {
    let _environment = valid_environment();
    remove("AZURE_OPENAI_KEY");

    let Err(error) = Config::load() else {
        panic!("expected an error for the missing key");
    };

    assert!(error.to_string().contains("AZURE_OPENAI_KEY"), "{error}");
}

#[test]
fn endpoint_that_is_not_an_http_url_is_an_error() {
    let _environment = valid_environment();
    set("AZURE_OPENAI_ENDPOINT", "example.openai.azure.com");

    let Err(error) = Config::load() else {
        panic!("expected an error for the endpoint");
    };

    assert!(
        error.to_string().contains("AZURE_OPENAI_ENDPOINT"),
        "{error}"
    );
}

#[test]
fn wrong_tool_limit_is_an_error_naming_the_variable_and_the_value() {
    let _environment = valid_environment();
    set("HARNESS_MAX_TOOL_CONCURRENCY", "0");

    let Err(error) = Config::load() else {
        panic!("expected an error for the limit");
    };

    let message = error.to_string();
    assert!(
        message.contains("HARNESS_MAX_TOOL_CONCURRENCY"),
        "{message}"
    );
    assert!(message.contains("\"0\""), "{message}");
}

#[test]
fn wrong_request_limit_is_an_error_naming_the_variable() {
    let _environment = valid_environment();
    set("HARNESS_MAX_TURN_REQUESTS", "many");

    let Err(error) = Config::load() else {
        panic!("expected an error for the limit");
    };

    assert!(
        error.to_string().contains("HARNESS_MAX_TURN_REQUESTS"),
        "{error}"
    );
}

/// The tests read the same variables, so they take turns. The guard keeps the environment
/// to the calling test: a valid endpoint and key, and no limits.
fn valid_environment() -> std::sync::MutexGuard<'static, ()> {
    static ENVIRONMENT: Mutex<()> = Mutex::new(());
    let guard = ENVIRONMENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    set("AZURE_OPENAI_ENDPOINT", "https://example.openai.azure.com");
    set("AZURE_OPENAI_KEY", "secret");
    remove("HARNESS_MAX_TOOL_CONCURRENCY");
    remove("HARNESS_MAX_TURN_REQUESTS");
    guard
}

fn set(name: &str, value: &str) {
    // SAFETY: std guards the environment with a lock, and nothing here reads it from C code.
    unsafe { std::env::set_var(name, value) };
}

fn remove(name: &str) {
    // SAFETY: as in `set`.
    unsafe { std::env::remove_var(name) };
}
