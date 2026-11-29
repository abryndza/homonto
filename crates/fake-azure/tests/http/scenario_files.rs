use fake_azure::Scenario;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a plain test with no async runtime, so blocking reads block nothing"
)]
fn every_scenario_file_parses() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    let mut found = 0;

    for entry in std::fs::read_dir(dir).expect("scenarios folder is readable") {
        let path = entry.expect("folder entry is readable").path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("scenario file is readable");
        let parsed = serde_json::from_str::<Scenario>(&text);
        assert!(
            parsed.is_ok(),
            "{} does not parse: {:?}",
            path.display(),
            parsed.err()
        );
        found += 1;
    }

    assert_eq!(found, 3, "expected 3 scenario files in {dir}");
}
