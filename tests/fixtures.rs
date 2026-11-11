#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers fail the test by panicking"
)]

mod support;

#[test]
fn streamed_answer_matches_recording_with_121_lf_terminated_events() -> std::io::Result<()> {
    let fixture = support::read_fixture("streamed_answer.sse")?;

    assert_eq!(
        fixture
            .split(|&byte| byte == b'\n')
            .filter(|line| line.starts_with(b"data:"))
            .count(),
        121
    );
    assert!(!fixture.contains(&b'\r'));
    assert!(fixture.ends_with(b"\n\n"));
    assert_eq!(
        fixture,
        support::recorded_response("## Transcript 1:", "```text\n")
    );

    Ok(())
}

#[test]
fn non_streamed_answer_matches_recording() -> std::io::Result<()> {
    let fixture = support::read_fixture("non_streamed_answer.json")?;

    assert_eq!(
        fixture,
        support::recorded_response("## Transcript 2:", "```json\n")
    );

    Ok(())
}

#[test]
fn function_call_matches_recording() -> std::io::Result<()> {
    let fixture = support::read_fixture("function_call.json")?;

    assert_eq!(
        fixture,
        support::recorded_response("## Transcript 3:", "```json\n")
    );

    Ok(())
}

#[test]
fn streamed_function_call_matches_recording_with_15_lf_terminated_events() -> std::io::Result<()> {
    let fixture = support::read_fixture("streamed_function_call.sse")?;

    assert_eq!(
        fixture
            .split(|&byte| byte == b'\n')
            .filter(|line| line.starts_with(b"data:"))
            .count(),
        15
    );
    assert!(!fixture.contains(&b'\r'));
    assert!(fixture.ends_with(b"\n\n"));
    assert_eq!(
        fixture,
        support::recorded_response("## Transcript 4:", "```text\n")
    );

    Ok(())
}
