//! Helpers of `Config`: reading environment variables and describing the machine.

use std::{env::VarError, path::Path};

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

/// Reads the positive whole number in the environment variable `name`.
/// A missing variable gives `default`; any other wrong value is an error.
pub fn read_positive_number(
    name: &'static str,
    default: usize,
) -> Result<usize, PositiveNumberError> {
    parse_positive_number(name, std::env::var(name), default)
}

fn parse_positive_number(
    name: &'static str,
    value: Result<String, VarError>,
    default: usize,
) -> Result<usize, PositiveNumberError> {
    let text = match value {
        Ok(text) => text,
        Err(VarError::NotPresent) => return Ok(default),
        Err(VarError::NotUnicode(raw)) => {
            return Err(PositiveNumberError {
                name,
                value: format!("{raw:?}"),
            });
        }
    };

    match text.parse::<usize>() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(PositiveNumberError {
            name,
            value: format!("{text:?}"),
        }),
    }
}

/// An environment variable is missing, empty or not valid unicode.
#[derive(Debug, thiserror::Error)]
#[error("{name}: {source}")]
pub struct Error {
    name: &'static str,
    source: VarError,
}

/// An environment variable does not hold a positive whole number.
#[derive(Debug, thiserror::Error)]
#[error("{name}: expected a positive whole number, got {value}")]
pub struct PositiveNumberError {
    name: &'static str,
    value: String,
}

/// The `<environment_context>` block: the working directory and the operating system.
pub fn context(cwd: &Path, os: &str) -> String {
    format!(
        "<environment_context>\n  <cwd>{}</cwd>\n  <os>{}</os>\n</environment_context>",
        escape(&cwd.to_string_lossy()),
        escape(os),
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
