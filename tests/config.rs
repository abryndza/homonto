//! `OpenAiResponsesConfig` built from environment variables.

use std::collections::HashMap;
use std::time::Duration;

use harness::provider::openai_responses::OpenAiResponsesConfig;

fn config_from(vars: &[(&str, &str)]) -> Result<OpenAiResponsesConfig, String> {
    let vars: HashMap<String, String> = vars
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    OpenAiResponsesConfig::from_lookup(|name| vars.get(name).cloned()).map_err(|e| e.to_string())
}

#[test]
fn builds_config_from_endpoint_and_key() {
    let config = config_from(&[
        ("AZURE_OPENAI_ENDPOINT", "https://example.openai.azure.com"),
        ("AZURE_OPENAI_KEY", "secret"),
    ])
    .expect("config");

    assert_eq!(
        config.base_url,
        "https://example.openai.azure.com/openai/v1"
    );
    assert_eq!(config.api_key, "secret");
    assert_eq!(config.idle_timeout, Duration::from_secs(300));
}

#[test]
fn trailing_slash_of_endpoint_is_not_doubled() {
    let config = config_from(&[
        ("AZURE_OPENAI_ENDPOINT", "https://example.openai.azure.com/"),
        ("AZURE_OPENAI_KEY", "secret"),
    ])
    .expect("config");

    assert_eq!(
        config.base_url,
        "https://example.openai.azure.com/openai/v1"
    );
}

#[test]
fn missing_endpoint_error_names_the_variable() {
    let error = config_from(&[("AZURE_OPENAI_KEY", "secret")]).unwrap_err();
    assert!(error.contains("AZURE_OPENAI_ENDPOINT"), "{error}");
}

#[test]
fn missing_key_error_names_the_variable() {
    let error = config_from(&[("AZURE_OPENAI_ENDPOINT", "https://example.com")]).unwrap_err();
    assert!(error.contains("AZURE_OPENAI_KEY"), "{error}");
}

#[test]
fn empty_value_counts_as_missing() {
    let error = config_from(&[
        ("AZURE_OPENAI_ENDPOINT", "https://example.com"),
        ("AZURE_OPENAI_KEY", ""),
    ])
    .unwrap_err();
    assert!(error.contains("AZURE_OPENAI_KEY"), "{error}");
}
