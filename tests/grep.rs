//! The `grep` tool on real files.

use std::path::Path;

use homonto::tool::{Output, ToolError, ToolOutput, ToolResult, tools_factory};
use serde_json::{Value, json};
use tokio::fs;

#[tokio::test]
async fn each_matching_line_comes_with_its_file_and_number() {
    let root = directory(
        "matching_lines",
        &[("a.txt", "one\ntwo\nthree\n"), ("b.txt", "two too\n")],
    )
    .await;

    assert_eq!(
        grep("two", &root).await,
        Ok(ToolOutput(format!(
            "{root}/a.txt:2:two\n{root}/b.txt:1:two too\n"
        )))
    );
}

#[tokio::test]
async fn a_glob_limits_the_search_to_the_files_it_matches() {
    let root = directory(
        "glob",
        &[
            ("a.rs", "fn a\n"),
            ("b.txt", "fn b\n"),
            ("sub/c.rs", "fn c\n"),
        ],
    )
    .await;

    let output = run(json!({ "pattern": "fn", "path": root, "glob": "*.rs" })).await;

    assert_eq!(
        output,
        Ok(ToolOutput(format!(
            "{root}/a.rs:1:fn a\n{root}/sub/c.rs:1:fn c\n"
        )))
    );
}

#[tokio::test]
async fn files_that_git_ignores_are_not_searched() {
    let root = directory(
        "gitignore",
        &[
            GIT_REPOSITORY,
            (".gitignore", "ignored.txt\n"),
            ("ignored.txt", "match\n"),
            ("kept.txt", "match\n"),
        ],
    )
    .await;

    assert_eq!(
        grep("match", &root).await,
        Ok(ToolOutput(format!("{root}/kept.txt:1:match\n")))
    );
}

#[tokio::test]
async fn a_glob_does_not_bring_back_ignored_or_hidden_files() {
    let root = directory(
        "glob_and_gitignore",
        &[
            GIT_REPOSITORY,
            (".gitignore", "ignored.txt\n"),
            (".hidden.txt", "match\n"),
            ("ignored.txt", "match\n"),
            ("kept.txt", "match\n"),
        ],
    )
    .await;

    let output = run(json!({ "pattern": "match", "path": root, "glob": "*.txt" })).await;

    assert_eq!(output, Ok(ToolOutput(format!("{root}/kept.txt:1:match\n"))));
}

#[tokio::test]
async fn a_glob_with_an_exclamation_mark_leaves_out_the_files_it_matches() {
    let root = directory("negated_glob", &[("a.rs", "fn a\n"), ("b.txt", "fn b\n")]).await;

    let output = run(json!({ "pattern": "fn", "path": root, "glob": "!*.txt" })).await;

    assert_eq!(output, Ok(ToolOutput(format!("{root}/a.rs:1:fn a\n"))));
}

#[tokio::test]
async fn a_pattern_that_is_not_a_regex_is_an_error() {
    let root = directory("invalid_regex", &[("a.txt", "text\n")]).await;

    let error = grep("(", &root).await.err();

    assert!(
        matches!(error, Some(ToolError::InvalidArguments(_))),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_missing_path_is_an_error_that_names_it() {
    let Err(ToolError::Failed(message)) = grep("text", "no/such/directory").await else {
        panic!("the search did not fail");
    };

    assert!(message.contains("no/such/directory"), "{message}");
}

#[tokio::test]
async fn a_broken_ignore_file_above_the_path_is_skipped_with_a_note() {
    let root = directory(
        "broken_ignore_file",
        &[(".gitignore", "[z-a]\n"), ("sub/a.txt", "match\n")],
    )
    .await;

    let ToolOutput(output) = grep("match", &format!("{root}/sub")).await.unwrap();

    let (found, note) = output.split_once("\n[").unwrap();
    assert_eq!(found, format!("{root}/sub/a.txt:1:match"));
    assert!(note.contains(&format!("{root}/.gitignore")), "{note}");
}

#[tokio::test]
async fn a_broken_ignore_file_in_the_searched_directory_is_noted() {
    let root = directory(
        "broken_ignore_file_inside",
        &[(".gitignore", "[z-a]\n"), ("a.txt", "match\n")],
    )
    .await;

    let ToolOutput(output) = grep("match", &root).await.unwrap();

    let (found, note) = output.split_once("\n[").unwrap();
    assert_eq!(found, format!("{root}/a.txt:1:match"));
    assert!(note.contains(&format!("{root}/.gitignore")), "{note}");
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_skipped_with_a_note() {
    // Reading a process's own memory from its start fails: nothing is mapped at address 0.
    let arguments = json!({ "pattern": "match", "path": "/proc/self", "glob": "mem" });

    let ToolOutput(output) = run(arguments).await.unwrap();

    assert!(output.starts_with('['), "{output}");
    assert!(output.contains("/proc/self/mem"), "{output}");
}

#[tokio::test]
async fn a_binary_file_gives_no_lines() {
    let root = directory("binary", &[("a.bin", "match\0\n"), ("b.txt", "match\n")]).await;

    assert_eq!(
        grep("match", &root).await,
        Ok(ToolOutput(format!("{root}/b.txt:1:match\n")))
    );
}

#[tokio::test]
async fn a_binary_file_gives_no_lines_even_when_it_matches_before_its_first_nul_byte() {
    let text = format!("match\n{}\0\n", "text\n".repeat(50_000));
    let root = directory("late_binary", &[("a.bin", &text), ("b.txt", "match\n")]).await;

    assert_eq!(
        grep("match", &root).await,
        Ok(ToolOutput(format!("{root}/b.txt:1:match\n")))
    );
}

#[tokio::test]
async fn a_search_without_matches_says_so() {
    let root = directory("no_matches", &[("a.txt", "text\n")]).await;

    let ToolOutput(output) = grep("match", &root).await.unwrap();

    assert!(output.starts_with('['), "{output}");
}

#[tokio::test]
async fn many_matches_give_whole_lines_up_to_the_limit_and_say_they_were_cut() {
    let root = directory("limit", &[("a.txt", &"match\n".repeat(10_000))]).await;

    let ToolOutput(output) = grep("match", &root).await.unwrap();

    let (found, note) = output.rsplit_once('\n').unwrap();
    assert!(note.starts_with("[cut"), "{note}");
    assert!(found.len() < 10_000 * format!("{root}/a.txt:1:match").len());
    assert!(
        found.starts_with(&format!("{root}/a.txt:1:match\n")),
        "{found}"
    );
    for (number, line) in (1..).zip(found.lines()) {
        assert_eq!(line, format!("{root}/a.txt:{number}:match"));
    }
}

#[tokio::test]
async fn the_note_that_the_results_were_cut_comes_last() {
    let root = directory(
        "cut_note_last",
        &[
            (".gitignore", "[z-a]\n"),
            ("sub/a.txt", &"match\n".repeat(10_000)),
        ],
    )
    .await;

    let ToolOutput(output) = grep("match", &format!("{root}/sub")).await.unwrap();

    let (_, last) = output.rsplit_once('\n').unwrap();
    assert!(last.starts_with("[cut"), "{last}");
    assert!(output.contains(&format!("{root}/.gitignore")), "{output}");
}

#[tokio::test]
async fn a_very_long_line_is_shortened_and_the_search_goes_on() {
    let text = format!("match {}\nmatch again\n", "a".repeat(100_000));
    let root = directory("long_line", &[("a.txt", &text)]).await;

    let ToolOutput(output) = grep("match", &root).await.unwrap();

    assert!(
        output.starts_with(&format!("{root}/a.txt:1:match aaa")),
        "{output}"
    );
    assert!(
        output.ends_with(&format!("\n{root}/a.txt:2:match again\n")),
        "{output}"
    );
    assert!(output.len() < 2_000, "{} bytes", output.len());
}

#[tokio::test]
async fn without_a_path_the_working_directory_is_searched() {
    let arguments =
        json!({ "pattern": "without_a_path_the_working", "path": null, "glob": "grep.rs" });

    let ToolOutput(output) = run(arguments).await.unwrap();

    assert!(output.contains("tests/grep.rs:"), "{output}");
}

/// Makes the directory a git repository, which `.gitignore` applies only in. Tests can run outside
/// this repository: `cargo mutants` copies the code without `.git`.
const GIT_REPOSITORY: (&str, &str) = (".git/HEAD", "ref: refs/heads/main\n");

/// A fresh directory with `files` in it, named after the test.
async fn directory(test: &str, files: &[(&str, &str)]) -> String {
    let root = format!("{}/grep/{test}", env!("CARGO_TARGET_TMPDIR"));
    if fs::try_exists(&root).await.unwrap() {
        fs::remove_dir_all(&root).await.unwrap();
    }
    for (name, text) in files {
        let path = Path::new(&root).join(name);
        fs::create_dir_all(path.parent().unwrap()).await.unwrap();
        fs::write(path, text).await.unwrap();
    }
    root
}

async fn grep(pattern: &str, path: &str) -> ToolResult {
    run(json!({ "pattern": pattern, "path": path, "glob": null })).await
}

async fn run(arguments: Value) -> ToolResult {
    let mut output = Output::default();
    tools_factory::create("grep", &arguments)?
        .prepare()
        .await?
        .execute(&mut output)
        .await?;
    Ok(output.finish())
}
