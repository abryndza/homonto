//! The `bash` tool with real processes.

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use homonto::tool::{Output, ToolOutput, tools_factory};
use serde_json::json;
use tokio::fs;
use tokio::time::{sleep, timeout};

#[tokio::test]
async fn stdout_and_stderr_come_in_the_order_they_were_written() {
    let output = bash("echo 1; echo 2 >&2; echo 3; echo 4 >&2").await;

    assert_eq!(output, "1\n2\n3\n4\n");
}

#[tokio::test]
async fn a_command_that_fails_gives_its_output_and_status() {
    assert_eq!(bash("echo no; exit 3").await, "no\n[exit status: 3]");
}

#[tokio::test]
async fn a_command_that_reads_its_input_gets_none() {
    assert_eq!(bash("cat").await, "");
}

#[tokio::test]
async fn a_long_output_gives_its_beginning_and_goes_whole_to_a_file() {
    let output = bash("seq 5000; exit 1").await;

    let (beginning, notes) = output.split_once('[').unwrap();
    assert_eq!(beginning, numbers(2000));
    let path = path_in(notes);
    let expected = format!("cut: the full output is in {path}]\n[exit status: 1]");
    assert_eq!(notes, expected);
    assert_eq!(take_file(notes).await, numbers(5000).as_bytes());
}

#[tokio::test]
async fn the_file_of_an_endless_output_stops_growing() {
    const MEGABYTE: usize = 1024 * 1024;
    let output = bash("head -c 60M /dev/zero").await;

    let (_, notes) = output.split_once('[').unwrap();
    assert!(notes.contains("only the first 50 MB"), "{notes}");
    assert_eq!(take_file(notes).await.len(), 50 * MEGABYTE);
}

#[tokio::test]
async fn only_the_user_can_read_the_file() {
    let output = bash("seq 5000").await;

    let path = path_in(&output);
    let mode = fs::metadata(path).await.unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    fs::remove_file(path).await.unwrap();
}

#[tokio::test]
async fn what_runs_in_the_background_ends_with_the_shell() {
    let mark = Mark::new("background").await;

    let output = bash(&format!("({}) & echo started", mark.leave_later())).await;

    assert_eq!(output, "started\n");
    assert!(!mark.is_left().await);
}

#[tokio::test]
async fn a_call_out_of_time_keeps_the_output_and_kills_every_process() {
    let mark = Mark::new("timeout").await;
    let command = format!("echo started; ({}); true", mark.leave_later());
    let mut output = Output::default();

    let call = timeout(Duration::from_millis(200), run(&command, &mut output)).await;

    assert!(call.is_err(), "the command ended in time");
    assert_eq!(output.finish().0, "started\n");
    assert!(!mark.is_left().await);
}

/// A file that a process creates after a while, if it still lives.
struct Mark(String);

impl Mark {
    async fn new(name: &str) -> Self {
        let path = format!("{}/bash_{name}", env!("CARGO_TARGET_TMPDIR"));
        fs::remove_file(&path).await.ok();
        Self(path)
    }

    fn leave_later(&self) -> String {
        format!("sleep 0.5; touch '{}'", self.0)
    }

    async fn is_left(&self) -> bool {
        sleep(Duration::from_secs(1)).await;
        fs::try_exists(&self.0).await.unwrap()
    }
}

async fn bash(command: &str) -> String {
    let mut output = Output::default();
    run(command, &mut output).await;
    let ToolOutput(text) = output.finish();
    text
}

async fn run(command: &str, output: &mut Output) {
    let call = tools_factory::create("bash", &json!({ "command": command })).unwrap();
    let prepared = call.prepare().await.unwrap();
    prepared.execute(output).await.unwrap();
}

fn numbers(last: usize) -> String {
    (1..=last)
        .flat_map(|number| [number.to_string(), "\n".to_owned()])
        .collect()
}

fn path_in(notes: &str) -> &str {
    let (_, path) = notes.split_once("the full output is in ").unwrap();
    path.split_once(']').unwrap().0
}

async fn take_file(notes: &str) -> Vec<u8> {
    let path = path_in(notes);
    let bytes = fs::read(path).await.unwrap();
    fs::remove_file(path).await.unwrap();
    bytes
}
