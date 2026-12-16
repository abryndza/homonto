//! The `glob` tool on real folders.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use homonto::tool::{Output, ToolError, ToolOutput, ToolResult, tools_factory};
use serde_json::{Value, json};

#[tokio::test]
async fn a_pattern_gives_the_files_that_match_it() {
    let root = folder_with("matching", &["main.rs", "src/lib.rs", "README.md"]).await;

    assert_eq!(
        glob("**/*.rs", &root).await,
        Ok(ToolOutput(lines(&root, &["main.rs", "src/lib.rs"])))
    );
}

#[tokio::test]
async fn files_come_folder_by_folder_in_the_order_of_their_names() {
    let root = folder_with("order", &["b.rs", "a/z.rs", "a.rs", "a/y.rs"]).await;

    assert_eq!(
        glob("**/*.rs", &root).await,
        Ok(ToolOutput(lines(
            &root,
            &["a/y.rs", "a/z.rs", "a.rs", "b.rs"]
        )))
    );
}

#[tokio::test]
async fn a_star_stays_within_one_folder() {
    let root = folder_with("star", &["main.rs", "src/lib.rs"]).await;

    assert_eq!(
        glob("*.rs", &root).await,
        Ok(ToolOutput(lines(&root, &["main.rs"])))
    );
}

#[tokio::test]
async fn files_that_gitignore_ignores_are_skipped() {
    let root = folder_with(
        "ignored",
        &[".git/HEAD", ".gitignore", "kept.rs", "out/built.rs"],
    )
    .await;
    tokio::fs::write(root.join(".gitignore"), "out/\n")
        .await
        .unwrap();

    assert_eq!(
        glob("**/*.rs", &root).await,
        Ok(ToolOutput(lines(&root, &["kept.rs"])))
    );
}

#[tokio::test]
async fn files_that_gitignore_ignores_are_skipped_outside_a_git_repository() {
    // The target folder lies inside this repository, so the folder must be somewhere else. The
    // name is random: the temp folder is shared with every user and every run.
    let parent = std::env::temp_dir().join(format!("homonto_glob_{:016x}", fastrand::u64(..)));
    let root = folder_in(&parent, "ignored_without_git", &["kept.rs", "out/built.rs"]).await;
    tokio::fs::write(root.join(".gitignore"), "out/\n")
        .await
        .unwrap();

    let result = glob("**/*.rs", &root).await;
    tokio::fs::remove_dir_all(&parent).await.unwrap();

    assert_eq!(result, Ok(ToolOutput(lines(&root, &["kept.rs"]))));
}

#[tokio::test]
async fn hidden_files_are_skipped() {
    let root = folder_with("hidden", &[".env", "visible"]).await;

    assert_eq!(
        glob("*", &root).await,
        Ok(ToolOutput(lines(&root, &["visible"])))
    );
}

#[tokio::test]
async fn more_than_100_matching_files_give_the_first_100_and_a_note() {
    let names: Vec<String> = (100..201).map(|number| format!("{number}.rs")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let root = folder_with("many", &names).await;

    let ToolOutput(output) = glob("*.rs", &root).await.unwrap();

    let (_, first_100) = names.split_last().unwrap();
    let (paths, note) = output.rsplit_once('\n').unwrap();
    assert_eq!(format!("{paths}\n"), lines(&root, first_100));
    assert_is_note(note);
}

#[tokio::test]
async fn no_matching_file_gives_a_note() {
    let root = folder_with("none", &["main.rs"]).await;

    let ToolOutput(output) = glob("*.md", &root).await.unwrap();

    assert_is_note(&output);
}

#[tokio::test]
async fn without_a_path_the_working_directory_is_searched() {
    assert_eq!(
        run(json!({ "pattern": "Cargo.toml", "path": null })).await,
        Ok(ToolOutput("Cargo.toml\n".to_owned()))
    );
}

#[tokio::test]
async fn a_bad_pattern_is_invalid_arguments() {
    let root = folder_with("bad_pattern", &[]).await;

    let error = glob("src/[", &root).await.err();

    assert!(
        matches!(error, Some(ToolError::InvalidArguments(_))),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_path_that_is_not_a_folder_is_an_error_that_names_it() {
    let root = folder_with("not_a_folder", &["file.rs"]).await;

    assert_fails_naming(&root.join("file.rs")).await;
}

#[tokio::test]
async fn a_path_that_does_not_exist_is_an_error_that_names_it() {
    let root = folder_with("missing_path", &[]).await;

    assert_fails_naming(&root.join("missing")).await;
}

#[tokio::test]
async fn a_folder_that_cannot_be_read_gives_a_note() {
    let root = folder_with("unreadable", &["kept.rs", "locked/hidden.rs"]).await;
    let locked = root.join("locked");
    tokio::fs::set_permissions(&locked, Permissions::from_mode(0o000))
        .await
        .unwrap();

    let result = glob("**/*.rs", &root).await;
    tokio::fs::set_permissions(&locked, Permissions::from_mode(0o755))
        .await
        .unwrap();

    let ToolOutput(output) = result.unwrap();
    let (paths, note) = output.rsplit_once('\n').unwrap();
    assert_eq!(format!("{paths}\n"), lines(&root, &["kept.rs"]));
    assert_is_note(note);
}

#[tokio::test]
async fn a_prepared_glob_changes_nothing_and_has_the_name_the_model_uses() {
    let root = folder_with("prepared", &[]).await;
    let arguments = json!({ "pattern": "*", "path": root });

    let prepared = tools_factory::create("glob", &arguments)
        .unwrap()
        .prepare()
        .await
        .unwrap();

    assert!(prepared.is_read_only());
    assert_eq!(prepared.name(), "glob");
}

/// A fresh folder in the test target folder, with empty files at the given paths.
async fn folder_with(name: &str, files: &[&str]) -> PathBuf {
    let parent = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("glob");
    folder_in(&parent, name, files).await
}

/// Like `folder_with`, but inside the given folder.
async fn folder_in(parent: &Path, name: &str, files: &[&str]) -> PathBuf {
    let root = parent.join(name);
    // Left by an earlier run, or missing.
    tokio::fs::remove_dir_all(&root).await.ok();
    tokio::fs::create_dir_all(&root).await.unwrap();
    for file in files {
        let path = root.join(file);
        tokio::fs::create_dir_all(path.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(path, "").await.unwrap();
    }
    root
}

/// The paths as the tool gives them: each under the searched folder, on a line of its own.
fn lines(root: &Path, files: &[&str]) -> String {
    files
        .iter()
        .map(|file| root.join(file).display().to_string() + "\n")
        .collect()
}

/// A note is the text in square brackets on a line of its own, which `Output` adds. The words in
/// it are not the test's business.
fn assert_is_note(line: &str) {
    assert!(
        line.starts_with('[') && line.ends_with(']'),
        "not a note: {line}"
    );
}

async fn assert_fails_naming(path: &Path) {
    let Err(ToolError::Failed(message)) = glob("*", path).await else {
        panic!("the glob did not fail");
    };
    assert!(message.contains(&path.display().to_string()), "{message}");
}

async fn glob(pattern: &str, root: &Path) -> ToolResult {
    run(json!({ "pattern": pattern, "path": root })).await
}

async fn run(arguments: Value) -> ToolResult {
    let prepared = tools_factory::create("glob", &arguments)?.prepare().await?;
    let mut output = Output::default();
    prepared.execute(&mut output).await?;
    Ok(output.finish())
}
