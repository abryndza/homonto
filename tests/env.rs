use harness::config::utils::{read, read_positive_number};

#[test]
fn read_returns_the_value_as_set() {
    set("HARNESS_TEST_READ_SET", "value");

    assert_eq!(read("HARNESS_TEST_READ_SET").unwrap(), "value");
}

#[test]
fn read_of_an_unset_or_empty_variable_fails_naming_the_variable() {
    set("HARNESS_TEST_READ_EMPTY", "");

    for name in ["HARNESS_TEST_READ_EMPTY", "HARNESS_TEST_READ_UNSET"] {
        let message = read(name).unwrap_err().to_string();

        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn unset_variable_gives_the_default() {
    let result = read_positive_number("HARNESS_TEST_NUMBER_UNSET", 9);

    assert_eq!(result.unwrap(), 9);
}

#[test]
fn positive_number_is_returned_as_set() {
    set("HARNESS_TEST_NUMBER_SET", "7");

    assert_eq!(
        read_positive_number("HARNESS_TEST_NUMBER_SET", 4).unwrap(),
        7
    );
}

#[test]
fn wrong_values_give_an_error_naming_the_variable_and_the_value() {
    for (index, value) in ["", "0", "-3", "abc", "1.5"].into_iter().enumerate() {
        let name = Box::leak(format!("HARNESS_TEST_NUMBER_WRONG_{index}").into_boxed_str());
        set(name, value);

        let message = read_positive_number(name, 4).unwrap_err().to_string();

        assert!(message.contains(&*name), "{message}");
        assert!(message.contains(&format!("{value:?}")), "{message}");
    }
}

#[cfg(unix)]
#[test]
fn value_that_is_not_unicode_gives_an_error_naming_the_variable() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    set(
        "HARNESS_TEST_NUMBER_BINARY",
        OsStr::from_bytes(&[0xff, 0xfe]),
    );

    let message = read_positive_number("HARNESS_TEST_NUMBER_BINARY", 4)
        .unwrap_err()
        .to_string();

    assert!(message.contains("HARNESS_TEST_NUMBER_BINARY"), "{message}");
}

/// Every test sets its own variable, so tests can run in parallel.
fn set(name: &str, value: impl AsRef<std::ffi::OsStr>) {
    // SAFETY: std guards the environment with a lock, and nothing here reads it from C code.
    unsafe { std::env::set_var(name, value) };
}
