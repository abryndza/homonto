mod common;

#[test]
fn sse_fixture_has_121_data_lines_and_ends_with_blank_line() {
    let text = String::from_utf8(common::stream_answer_sse()).expect("fixture is UTF-8");
    assert!(!text.contains('\r'), "fixture must use LF only");
    assert!(text.ends_with("\n\n"));
    assert_eq!(text.lines().filter(|l| l.starts_with("data:")).count(), 121);
}

#[test]
fn json_fixtures_are_objects() {
    for body in [
        common::response_answer_json(),
        common::response_function_call_json(),
    ] {
        assert!(body.trim_start().starts_with('{'));
        assert!(body.trim_end().ends_with('}'));
    }
}
