use std::env::VarError;

/// Reads the environment variable `name`. An empty value counts as missing.
pub fn read(name: &'static str) -> Result<String, Error> {
    match std::env::var(name) {
        Ok(value) if value.is_empty() => Err(Error {
            name,
            source: VarError::NotPresent,
        }),
        Ok(value) => Ok(value),
        Err(source) => Err(Error { name, source }),
    }
}

/// An environment variable is missing, empty or not valid unicode.
#[derive(Debug, thiserror::Error)]
#[error("{name}: {source}")]
pub struct Error {
    name: &'static str,
    source: VarError,
}
