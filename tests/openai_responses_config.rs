use harness::provider::openai_responses::OpenAiResponsesConfig;

#[test]
fn valid_endpoint_gives_the_v1_api_root_and_the_key() {
    let config = OpenAiResponsesConfig::new(
        "https://example.openai.azure.com".to_owned(),
        "secret".into(),
    );

    let Ok(config) = config else {
        panic!("expected a config from a valid endpoint");
    };
    assert_eq!(
        config.base_url,
        "https://example.openai.azure.com/openai/v1"
    );
    assert_eq!(config.api_key, "secret");
}

#[test]
fn trailing_slash_of_the_endpoint_is_not_doubled_in_the_api_root() {
    let config = OpenAiResponsesConfig::new(
        "https://example.openai.azure.com/".to_owned(),
        "secret".into(),
    );

    let Ok(config) = config else {
        panic!("expected a config from a valid endpoint");
    };
    assert_eq!(
        config.base_url,
        "https://example.openai.azure.com/openai/v1"
    );
}

#[test]
fn endpoint_that_is_not_an_http_url_is_named_in_the_error() {
    let config = OpenAiResponsesConfig::new("example.openai.azure.com".to_owned(), "secret".into());

    let Err(error) = config else {
        panic!("expected an error for the endpoint");
    };
    assert!(
        error
            .to_string()
            .starts_with("AZURE_OPENAI_ENDPOINT: not an http(s) URL"),
        "{error}"
    );
}
