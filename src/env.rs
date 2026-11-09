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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(value: &str) -> Result<usize, PositiveNumberError> {
        parse_positive_number("LIMIT", Ok(value.to_string()), 4)
    }

    #[test]
    fn missing_variable_gives_the_default() {
        let result = parse_positive_number("LIMIT", Err(VarError::NotPresent), 4);

        assert_eq!(result.unwrap(), 4);
    }

    #[test]
    fn positive_number_is_returned_as_set() {
        assert_eq!(parse("7").unwrap(), 7);
    }

    #[test]
    fn wrong_values_give_an_error_naming_the_variable_and_the_value() {
        for value in ["", "0", "-3", "abc", "1.5"] {
            let message = parse(value).unwrap_err().to_string();

            assert!(message.contains("LIMIT"), "{message}");
            assert!(message.contains(&format!("{value:?}")), "{message}");
        }
    }

    #[test]
    fn value_that_is_not_unicode_gives_an_error_naming_the_variable() {
        let value = Err(VarError::NotUnicode("\u{fffd}".into()));

        let message = parse_positive_number("LIMIT", value, 4)
            .unwrap_err()
            .to_string();

        assert!(message.contains("LIMIT"), "{message}");
    }

    #[test]
    fn read_positive_number_gives_the_default_for_an_unset_variable() {
        let result = read_positive_number("HARNESS_TEST_UNSET_LIMIT", 9);

        assert_eq!(result.unwrap(), 9);
    }
}
