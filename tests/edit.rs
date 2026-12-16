//! The `edit` tool on real files.

use homonto::tool::{Output, PreparedExecution, Preview, ToolError, ToolOutput, tools_factory};
use serde_json::json;

#[tokio::test]
async fn the_text_is_replaced() {
    let path = file("replaced.txt", "one\ntwo\nthree\n").await;

    let edit = prepare(&path, "two", "2\n2").await.unwrap();
    execute(edit).await.unwrap();

    assert_eq!(text_of(&path).await, "one\n2\n2\nthree\n");
}

#[tokio::test]
async fn the_model_hears_which_file_was_edited() {
    let path = file("told.txt", "one\n").await;

    let edit = prepare(&path, "one", "1").await.unwrap();

    assert_eq!(
        execute(edit).await,
        Ok(ToolOutput(format!("edited {path}")))
    );
}

#[tokio::test]
async fn preparing_changes_nothing() {
    let path = file("only_prepared.txt", "one\ntwo\n").await;

    let edit = prepare(&path, "two", "2").await.unwrap();

    assert_eq!(text_of(&path).await, "one\ntwo\n");
    assert_eq!(edit.name(), "edit");
    assert!(!edit.is_read_only());
    assert_eq!(
        edit.preview(),
        Preview::Diff {
            before: "two".to_owned(),
            after: "2".to_owned(),
        }
    );
}

#[tokio::test]
async fn a_text_that_is_not_in_the_file_is_an_error() {
    let path = file("without_the_text.txt", "one\ntwo\n").await;

    assert_fails_about(&path, prepare(&path, "three", "3").await);
}

#[tokio::test]
async fn a_text_that_is_in_the_file_twice_is_an_error() {
    let cases = [
        ("twice.txt", "two, two", "two"),
        ("overlapping.txt", "twotwotwo", "twotwo"),
    ];
    for (name, text, old_text) in cases {
        let path = file(name, text).await;

        assert_fails_about(&path, prepare(&path, old_text, "2").await);
    }
}

#[tokio::test]
async fn a_missing_file_is_an_error() {
    assert_fails_about(
        "no/such/file.rs",
        prepare("no/such/file.rs", "a", "b").await,
    );
}

#[tokio::test]
async fn a_file_changed_after_the_question_is_left_alone() {
    let path = file("changed.txt", "one\ntwo\n").await;
    let edit = prepare(&path, "two", "2").await.unwrap();
    tokio::fs::write(&path, "zero\none\ntwo\n").await.unwrap();

    let result = execute(edit).await;

    assert_fails_about(&path, result);
    assert_eq!(text_of(&path).await, "zero\none\ntwo\n");
}

#[tokio::test]
async fn a_file_over_10_mb_is_an_error() {
    let mut text = "one".to_owned() + &" ".repeat(10 * 1024 * 1024 - 3);
    let path = file("huge.txt", &text).await;
    assert!(prepare(&path, "one", "two").await.is_ok());

    text.push(' ');
    let path = file("huge.txt", &text).await;
    assert_fails_about(&path, prepare(&path, "one", "two").await);
}

async fn prepare(
    path: &str,
    old_text: &str,
    new_text: &str,
) -> Result<Box<dyn PreparedExecution>, ToolError> {
    let arguments = json!({"path": path, "old_text": old_text, "new_text": new_text});
    tools_factory::create("edit", &arguments)?.prepare().await
}

async fn execute(edit: Box<dyn PreparedExecution>) -> Result<ToolOutput, ToolError> {
    let mut output = Output::default();
    edit.execute(&mut output).await?;
    Ok(output.finish())
}

/// Creates a file of its own for a test, so the tests can run at the same time.
async fn file(name: &str, text: &str) -> String {
    let path = format!("{}/edit_{name}", env!("CARGO_TARGET_TMPDIR"));
    tokio::fs::write(&path, text).await.unwrap();
    path
}

async fn text_of(path: &str) -> String {
    tokio::fs::read_to_string(path).await.unwrap()
}

fn assert_fails_about<T>(path: &str, result: Result<T, ToolError>) {
    let Err(ToolError::Failed(message)) = result else {
        panic!("the edit did not fail");
    };
    assert!(message.contains(path), "{message}");
}
