use std::env::VarError;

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
fn empty_endpoint_is_reported_as_missing() {
    let error = config_error(&[
        ("AZURE_OPENAI_ENDPOINT", ""),
        ("AZURE_OPENAI_KEY", "secret"),
    ]);

    assert_eq!(
        error,
        "AZURE_OPENAI_ENDPOINT: environment variable not found"
    );
}

#[test]
fn empty_key_is_reported_as_missing() {
    let error = config_error(&[
        ("AZURE_OPENAI_ENDPOINT", "https://example.openai.azure.com"),
        ("AZURE_OPENAI_KEY", ""),
    ]);

    assert_eq!(error, "AZURE_OPENAI_KEY: environment variable not found");
}

#[test]
fn endpoint_that_is_not_an_http_url_is_named_in_the_error() {
    let error = config_error(&[
        ("AZURE_OPENAI_ENDPOINT", "example.openai.azure.com"),
        ("AZURE_OPENAI_KEY", "secret"),
    ]);

    assert!(
        error.starts_with("AZURE_OPENAI_ENDPOINT: not an http(s) URL"),
        "{error}"
    );
}

#[test]
fn complete_env_gives_the_v1_api_root_and_the_key() {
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
}

#[test]
fn trailing_slash_of_the_endpoint_is_not_doubled_in_the_api_root() {
    let config = OpenAiResponsesConfig::from_vars(env(&[
        ("AZURE_OPENAI_ENDPOINT", "https://example.openai.azure.com/"),
        ("AZURE_OPENAI_KEY", "secret"),
    ]));

    let Ok(config) = config else {
        panic!("expected a config from a complete env");
    };
    assert_eq!(
        config.base_url,
        "https://example.openai.azure.com/openai/v1"
    );
}

/// The message of the error that `from_vars` returns for `vars`.
fn config_error(vars: &[(&str, &str)]) -> String {
    match OpenAiResponsesConfig::from_vars(env(vars)) {
        Ok(_) => panic!("expected a config error"),
        Err(error) => error.to_string(),
    }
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
