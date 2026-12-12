//! `config::value` against the real environment of the test process. Tests can't set
//! variables without `unsafe`, so they read ones cargo sets for every test run.

use homonto::config;

#[test]
fn a_key_reads_the_upper_case_environment_variable() {
    assert_eq!(config::value("cargo_pkg_name"), Ok("homonto".to_owned()));
}

#[test]
fn a_missing_variable_is_an_error() {
    assert!(config::value("homonto_variable_that_is_never_set").is_err());
}
