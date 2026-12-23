use std::{fs, path::PathBuf};

use fake_responses_api::Scenario;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a plain test with no async runtime, so blocking reads block nothing"
)]
fn every_scenario_file_parses() {
    for path in scenario_files() {
        let text = fs::read_to_string(&path).expect("scenario file is readable");
        let parsed = serde_json::from_str::<Scenario>(&text);
        assert!(
            parsed.is_ok(),
            "{} does not parse: {:?}",
            path.display(),
            parsed.err()
        );
    }
}

/// The JSON files in `scenarios/`. Fails when there are none, so a wrong folder can't
/// make a test pass without checking anything.
#[expect(
    clippy::disallowed_methods,
    reason = "a plain test with no async runtime, so blocking reads block nothing"
)]
#[expect(
    clippy::expect_used,
    reason = "a failed setup fails the test; clippy counts only the root package's tests/ as tests"
)]
fn scenario_files() -> Vec<PathBuf> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    let files: Vec<PathBuf> = fs::read_dir(dir)
        .expect("scenarios folder is readable")
        .map(|entry| entry.expect("folder entry is readable").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    assert!(!files.is_empty(), "no scenario files in {dir}");
    files
}
