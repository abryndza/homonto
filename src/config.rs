//! The one place that knows where configuration values come from. Today that is only the
//! environment; a config file can be added here without changing the callers.

use std::env::{self, VarError};

/// `key` has the form `section.name`, e.g. `azure_openai.endpoint`. It is read from the
/// environment variable `AZURE_OPENAI_ENDPOINT`.
pub fn value(key: &str) -> Result<String, ValueError> {
    let variable = environment_variable(key);
    env::var(&variable).map_err(|source| ValueError { variable, source })
}

fn environment_variable(key: &str) -> String {
    key.to_uppercase().replace('.', "_")
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{variable}: {source}")]
pub struct ValueError {
    variable: String,
    #[source]
    source: VarError,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_maps_to_an_upper_case_variable_with_underscores() {
        assert_eq!(
            environment_variable("azure_openai.endpoint"),
            "AZURE_OPENAI_ENDPOINT"
        );
    }
}
