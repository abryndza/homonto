use std::{env::VarError, time::Duration};

use harness::provider::openai_responses::OpenAiResponsesConfig;

#[test]
fn missing_endpoint_is_named_in_the_error() {
    let config = OpenAiResponsesConfig::from_vars(env(&[("AZURE_OPENAI_KEY", "secret")]));

    let Err(error) = config else {
        panic!("expected an error for the missing endpoint");
    };
    assert!(
        error.to_string().contains("AZURE_OPENAI_ENDPOINT"),
        "error does not name the variable: {error}"
    );
}

#[test]
fn missing_key_is_named_in_the_error() {
    let config = OpenAiResponsesConfig::from_vars(env(&[(
        "AZURE_OPENAI_ENDPOINT",
        "https://example.openai.azure.com",
    )]));

    let Err(error) = config else {
        panic!("expected an error for the missing key");
    };
    assert!(
        error.to_string().contains("AZURE_OPENAI_KEY"),
        "error does not name the variable: {error}"
    );
}

#[test]
fn complete_env_gives_the_v1_api_root_and_a_300_second_idle_timeout() {
    let config = OpenAiResponsesConfig::from_vars(env(&[
        ("AZURE_OPENAI_ENDPOINT", "https://example.openai.azure.com"),
        ("AZURE_OPENAI_KEY", "secret"),
    ]));

    let Ok(config) = config else {
        panic!("expected a config from a complete env");
    };
    assert_eq!(
        config.base_url,
        "https://example.openai.azure.com/openai/v1"
    );
    assert_eq!(config.api_key, "secret");
    assert_eq!(config.idle_timeout, Duration::from_secs(300));
}

/// A lookup over the given variables, in place of the process environment.
fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Result<String, VarError> {
    let vars: Vec<(String, String)> = vars
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    move |name| {
        vars.iter()
            .find(|(var, _)| var == name)
            .map(|(_, value)| value.clone())
            .ok_or(VarError::NotPresent)
    }
}
