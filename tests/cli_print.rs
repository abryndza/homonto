//! `--print` mode and argument parsing, run against the fake OpenAI server.

mod common;

use std::io::{self, Write};
use std::time::{Duration, Instant};

use common::fake_openai::{FakeOpenAi, Script, Step, pieces};
use harness::cli::{self, Command};
use harness::provider::openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider};

const ANSWER: &str = "17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)";

fn provider_for(server: &FakeOpenAi) -> OpenAiResponsesProvider {
    OpenAiResponsesProvider::new(OpenAiResponsesConfig {
        base_url: server.base_url().to_string(),
        api_key: "test-key".to_string(),
        idle_timeout: Duration::from_secs(5),
    })
}

fn sse(json: &str) -> Step {
    Step::Send(format!("data: {json}\n\n").into_bytes())
}

/// A writer whose bytes count as delivered only once flushed.
#[derive(Default)]
struct Terminal {
    pending: Vec<u8>,
    flushed: Vec<(Instant, Vec<u8>)>,
}

impl Terminal {
    fn text(&self) -> String {
        let bytes: Vec<u8> = self.flushed.iter().flat_map(|(_, b)| b.clone()).collect();
        String::from_utf8(bytes).expect("utf-8")
    }
}

impl Write for Terminal {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.pending.is_empty() {
            self.flushed
                .push((Instant::now(), std::mem::take(&mut self.pending)));
        }
        Ok(())
    }
}

#[tokio::test]
async fn print_writes_answer_to_stdout_and_usage_to_stderr() {
    let sse = common::stream_answer_sse();
    let server = FakeOpenAi::start(Script::ok(pieces(&sse, 97, Duration::from_millis(1)))).await;
    let (mut out, mut err) = (Terminal::default(), Terminal::default());

    let code = cli::run_print(&provider_for(&server), "Ile to 17*23?", &mut out, &mut err).await;

    assert_eq!(code, 0);
    assert_eq!(out.text(), ANSWER);
    let usage = err.text();
    assert_eq!(usage.lines().count(), 1, "{usage:?}");
    assert!(usage.contains("input_tokens=14"), "{usage:?}");
    assert!(usage.contains("output_tokens=108"), "{usage:?}");
    assert!(usage.contains("reasoning_tokens=64"), "{usage:?}");
}

#[tokio::test]
async fn print_sends_the_prompt_as_one_user_message() {
    let sse = common::stream_answer_sse();
    let server = FakeOpenAi::start(Script::ok(pieces(&sse, 1000, Duration::ZERO))).await;
    let (mut out, mut err) = (Terminal::default(), Terminal::default());

    cli::run_print(&provider_for(&server), "Ile to 17*23?", &mut out, &mut err).await;

    let requests = server.requests();
    let input = requests[0].body["input"].as_array().expect("input");
    let last = input.last().expect("an item");
    assert_eq!(last["role"], "user");
    assert!(last.to_string().contains("Ile to 17*23?"), "{last}");
    assert_eq!(input.len(), 2, "developer message + one user message");
}

#[tokio::test]
async fn print_flushes_text_as_it_arrives() {
    let delta = |t: &str| {
        sse(&format!(
            r#"{{"type":"response.output_text.delta","delta":"{t}"}}"#
        ))
    };
    let server = FakeOpenAi::start(Script::ok(vec![
        delta("first "),
        Step::Wait(Duration::from_millis(400)),
        delta("second"),
        sse(
            r#"{"type":"response.completed","response":{"usage":{"input_tokens":1,"output_tokens":2,"output_tokens_details":{"reasoning_tokens":0}}}}"#,
        ),
    ]))
    .await;
    let (mut out, mut err) = (Terminal::default(), Terminal::default());

    let code = cli::run_print(&provider_for(&server), "hi", &mut out, &mut err).await;

    assert_eq!(code, 0);
    assert_eq!(out.text(), "first second");
    let first = out.flushed.first().expect("a write");
    let last = out.flushed.last().expect("a write");
    assert!(
        last.0.duration_since(first.0) >= Duration::from_millis(300),
        "first chunk was held back until the end"
    );
}

#[tokio::test]
async fn print_reports_error_before_stream_and_exits_non_zero() {
    let server = FakeOpenAi::start(Script {
        status: 401,
        steps: vec![Step::Send(
            br#"{"error":{"code":"401","message":"Access denied: wrong key"}}"#.to_vec(),
        )],
    })
    .await;
    let (mut out, mut err) = (Terminal::default(), Terminal::default());

    let code = cli::run_print(&provider_for(&server), "hi", &mut out, &mut err).await;

    assert_ne!(code, 0);
    assert_eq!(out.text(), "");
    assert!(
        err.text().contains("authentication failed"),
        "{}",
        err.text()
    );
}

#[tokio::test]
async fn print_reports_error_in_stream_after_partial_text() {
    let server = FakeOpenAi::start(Script::ok(vec![
        sse(r#"{"type":"response.output_text.delta","delta":"partial"}"#),
        sse(
            r#"{"type":"response.failed","response":{"error":{"code":"rate_limit_exceeded","message":"slow down"}}}"#,
        ),
    ]))
    .await;
    let (mut out, mut err) = (Terminal::default(), Terminal::default());

    let code = cli::run_print(&provider_for(&server), "hi", &mut out, &mut err).await;

    assert_ne!(code, 0);
    assert_eq!(out.text(), "partial");
    assert!(err.text().contains("rate limited"), "{}", err.text());
    assert!(!err.text().contains("input_tokens"), "no usage after error");
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn no_arguments_means_default_mode() {
    assert_eq!(cli::parse_args(args(&[])), Ok(Command::Default));
}

#[test]
fn print_flag_takes_the_prompt() {
    assert_eq!(
        cli::parse_args(args(&["--print", "Ile to 17*23?"])),
        Ok(Command::Print {
            prompt: "Ile to 17*23?".to_string()
        })
    );
}

#[test]
fn print_flag_without_prompt_is_a_usage_error() {
    let error = cli::parse_args(args(&["--print"])).unwrap_err();
    assert!(error.to_string().contains("--print"), "{error}");
}
