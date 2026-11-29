//! The one place that knows where configuration values come from. Today that is only the
//! environment; a config file can be added here without changing the callers.

use std::env::{self, VarError};

/// `key` is in snake case, e.g. `azure_openai_endpoint`, so it fits any format. It is read
/// from the environment variable `AZURE_OPENAI_ENDPOINT`.
pub fn value(key: &str) -> Result<String, ValueError> {
    let variable = environment_variable(key);
    env::var(&variable).map_err(|source| ValueError { variable, source })
}

fn environment_variable(key: &str) -> String {
    key.to_uppercase()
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
    fn key_maps_to_an_upper_case_variable() {
        assert_eq!(
            environment_variable("azure_openai_endpoint"),
            "AZURE_OPENAI_ENDPOINT"
        );
    }
}
