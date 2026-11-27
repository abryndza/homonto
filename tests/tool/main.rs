#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers fail the test by panicking"
)]

use std::{fs, path::PathBuf};

use serde_json::{Value, json};

use harness::tool::{self, ToolError, ToolOutput};

/// The documented limit of one read: about 256 KB.
const BYTE_LIMIT: usize = 256 * 1024;

#[tokio::test]
async fn read_returns_the_lines_numbered_from_1_as_number_tab_text() {
    let path = file_with("numbered.txt", "first\nsecond\n\nfourth\n");

    let output = read(&path).await;

    assert_eq!(
        output,
        Ok(ToolOutput::new("1\tfirst\n2\tsecond\n3\t\n4\tfourth"))
    );
}

#[tokio::test]
async fn read_of_an_empty_file_returns_an_empty_output() {
    let path = file_with("empty.txt", "");

    assert_eq!(read(&path).await, Ok(ToolOutput::new("")));
}

#[tokio::test]
async fn read_of_a_missing_file_fails_with_the_path_as_given() {
    let path = scratch_dir().join("missing.txt");

    assert_eq!(
        read(&path).await,
        Err(ToolError::Failed(format!(
            "file not found: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_of_a_directory_fails_because_it_is_not_a_regular_file() {
    let path = scratch_dir();

    assert_eq!(
        read(&path).await,
        Err(ToolError::Failed(format!(
            "not a regular file: {}",
            path.display()
        )))
    );
}

#[cfg(unix)]
#[tokio::test]
async fn read_of_an_unreadable_file_fails_with_permission_denied() {
    use std::os::unix::fs::PermissionsExt;
    let path = file_with("unreadable.txt", "secret");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).expect("chmod");

    let result = read(&path).await;
    // Restore the mode so the next run can overwrite the fixture.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod back");

    // Root ignores file modes, so the read succeeds there.
    if result.is_ok() {
        return;
    }
    assert_eq!(
        result,
        Err(ToolError::Failed(format!(
            "permission denied: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_of_a_file_that_is_not_utf8_fails() {
    let path = scratch_dir().join("binary.bin");
    fs::write(&path, [0xff, 0xfe, 0x00]).expect("writable scratch dir");

    assert_eq!(
        read(&path).await,
        Err(ToolError::Failed(format!(
            "not valid UTF-8: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_skips_offset_lines_and_keeps_the_numbers_of_the_file() {
    let path = file_with("offset.txt", "a\nb\nc\nd\n");

    let output = read_part(&path, json!(2), json!(null)).await;

    assert_eq!(output, Ok(ToolOutput::new("3\tc\n4\td")));
}

#[tokio::test]
async fn read_treats_zero_offset_and_zero_limit_as_unset() {
    let path = file_with("zeros.txt", "a\nb\n");

    let output = read_part(&path, json!(0), json!(0)).await;

    assert_eq!(output, Ok(ToolOutput::new("1\ta\n2\tb")));
}

#[tokio::test]
async fn read_of_a_file_over_the_default_limit_continues_with_the_offset_from_the_notice() {
    let text: String = (1..=2001).map(|n| format!("line {n}\n")).collect();
    let path = file_with("long.txt", &text);

    let first = read_part(&path, json!(null), json!(null)).await;
    let second = read_part(&path, json!(2000), json!(null)).await;

    let Ok(first) = first else {
        panic!("first read failed");
    };
    assert!(first.text().starts_with("1\tline 1\n"));
    assert!(first.text().ends_with(
        "2000\tline 2000\n[Cut at the limit of 2000 lines. Continue with offset 2000.]"
    ));
    assert_eq!(second, Ok(ToolOutput::new("2001\tline 2001")));
}

#[tokio::test]
async fn read_of_a_big_file_returns_the_start_with_a_notice() {
    let text = "0123456789\n".repeat(100_000);
    let path = file_with("big.txt", &text);

    let Ok(output) = read_part(&path, json!(null), json!(100_000)).await else {
        panic!("read failed");
    };

    assert!(output.text().len() < 500_000);
    assert!(output.text().contains("bytes. Continue with offset "));
}

#[tokio::test]
async fn read_with_an_offset_deep_in_a_big_file_reaches_the_end_of_it() {
    let text: String = (1..=100_000).map(|n| format!("line {n}\n")).collect();
    let path = file_with("deep.txt", &text);

    let output = read_part(&path, json!(99_999), json!(null)).await;

    assert_eq!(output, Ok(ToolOutput::new("100000\tline 100000")));
}

#[tokio::test]
async fn read_with_an_offset_at_the_end_of_the_file_fails_with_the_number_of_lines() {
    let path = file_with("end.txt", "a\nb\n");

    let output = read_part(&path, json!(2), json!(null)).await;

    assert_eq!(
        output,
        Err(ToolError::Failed(format!(
            "offset 2 is at or after the end of the file, which has 2 lines: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_with_an_offset_after_the_end_reports_the_real_number_of_lines() {
    let path = file_with("after.txt", "a\nb\nc");

    let output = read_part(&path, json!(10), json!(null)).await;

    assert_eq!(
        output,
        Err(ToolError::Failed(format!(
            "offset 10 is at or after the end of the file, which has 3 lines: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_of_an_empty_file_with_a_positive_offset_fails() {
    let path = file_with("empty_offset.txt", "");

    let output = read_part(&path, json!(1), json!(null)).await;

    assert_eq!(
        output,
        Err(ToolError::Failed(format!(
            "offset 1 is at or after the end of the file, which has 0 lines: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_cuts_at_the_given_limit_with_the_offset_to_continue() {
    let path = file_with("limit.txt", "a\nb\nc\n");

    let output = read_part(&path, json!(null), json!(2)).await;

    assert_eq!(
        output,
        Ok(ToolOutput::new(
            "1\ta\n2\tb\n[Cut at the limit of 2 lines. Continue with offset 2.]"
        ))
    );
}

#[tokio::test]
async fn read_of_exactly_the_limit_of_lines_is_not_cut() {
    let path = file_with("exact.txt", "a\nb\n");

    let output = read_part(&path, json!(null), json!(2)).await;

    assert_eq!(output, Ok(ToolOutput::new("1\ta\n2\tb")));
}

#[tokio::test]
async fn read_of_a_file_over_the_byte_limit_ends_at_the_last_whole_line() {
    let text = format!("{}\n", "x".repeat(99)).repeat(BYTE_LIMIT / 100 + 2);
    let path = file_with("bytes.txt", &text);

    let Ok(output) = read_part(&path, json!(null), json!(usize::MAX)).await else {
        panic!("read failed");
    };

    let shown = BYTE_LIMIT / 100;
    assert!(output.text().ends_with(&format!(
        "\n[Cut at the limit of {BYTE_LIMIT} bytes. Continue with offset {shown}.]"
    )));
    assert_eq!(output.text().lines().count(), shown + 1);
}

#[tokio::test]
async fn read_of_a_character_split_by_the_byte_limit_is_not_an_error() {
    let text = format!("a\nx{}", "ł".repeat(BYTE_LIMIT));
    let path = file_with("split.txt", &text);

    let Ok(output) = read_part(&path, json!(null), json!(usize::MAX)).await else {
        panic!("read failed");
    };

    assert!(output.text().starts_with("1\ta\n[Cut at the limit"));
}

#[tokio::test]
async fn read_of_a_single_line_over_the_byte_limit_shows_it_cut() {
    let path = file_with("single.txt", &"x".repeat(BYTE_LIMIT + 1));

    let Ok(output) = read_part(&path, json!(null), json!(usize::MAX)).await else {
        panic!("read failed");
    };

    assert!(
        output
            .text()
            .starts_with(&format!("1\t{}\n[Cut", "x".repeat(BYTE_LIMIT)))
    );
    assert!(output.text().ends_with("Continue with offset 1.]"));
}

#[test]
fn unknown_tool_is_rejected_with_its_name() {
    assert_eq!(
        build_error("grep", "{}"),
        ToolError::UnknownTool("grep".to_owned())
    );
}

#[test]
fn arguments_without_the_path_are_invalid() {
    let error = build_error("read", r#"{"offset":null,"limit":null}"#);

    assert!(matches!(&error, ToolError::InvalidArguments(message) if message.contains("path")));
}

#[test]
fn arguments_with_an_unknown_field_are_invalid() {
    let error = build_error(
        "read",
        r#"{"path":"a","offset":null,"limit":null,"mode":"x"}"#,
    );

    assert!(
        matches!(&error, ToolError::InvalidArguments(message) if message.contains("unknown field"))
    );
}

#[test]
fn arguments_that_are_not_json_are_invalid() {
    let error = build_error("read", "{\"path\":");

    assert!(matches!(error, ToolError::InvalidArguments(_)));
}

#[test]
fn read_describes_itself_with_its_path_and_is_concurrency_safe() {
    let Ok(call) = tool::build(
        "read",
        r#"{"path":"src/main.rs","offset":null,"limit":null}"#,
    ) else {
        panic!("valid arguments");
    };

    assert_eq!(call.describe(), "read src/main.rs");
    assert!(call.is_concurrency_safe());
}

#[test]
fn every_specification_can_be_built_by_the_factory() {
    for spec in tool::specs() {
        let arguments = arguments_for(&spec.parameters);

        let built = tool::build(spec.name, &arguments.to_string());

        assert!(
            built.is_ok(),
            "{} was not built from {arguments}",
            spec.name
        );
    }
}

#[test]
fn every_specification_lists_all_its_properties_as_required_for_strict_mode() {
    for spec in tool::specs() {
        let mut properties: Vec<&String> = spec.parameters["properties"]
            .as_object()
            .expect("properties object")
            .keys()
            .collect();
        let mut required: Vec<&str> = spec.parameters["required"]
            .as_array()
            .expect("required array")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        properties.sort();
        required.sort();

        assert_eq!(properties, required, "{}", spec.name);
        assert_eq!(spec.parameters["additionalProperties"], json!(false));
    }
}

/// Arguments that follow the schema: a short string for each string, `null` for the rest.
fn arguments_for(parameters: &Value) -> Value {
    let properties = parameters["properties"].as_object().expect("properties");
    properties
        .iter()
        .map(|(name, schema)| {
            let value = if schema["type"] == json!("string") {
                json!("a")
            } else {
                Value::Null
            };
            (name.clone(), value)
        })
        .collect()
}

async fn read(path: &std::path::Path) -> Result<ToolOutput, ToolError> {
    read_part(path, json!(null), json!(null)).await
}

async fn read_part(
    path: &std::path::Path,
    offset: Value,
    limit: Value,
) -> Result<ToolOutput, ToolError> {
    let arguments = json!({ "path": path, "offset": offset, "limit": limit });
    match tool::build("read", &arguments.to_string()) {
        Ok(call) => call.run().await,
        Err(error) => Err(error),
    }
}

fn build_error(name: &str, arguments: &str) -> ToolError {
    match tool::build(name, arguments) {
        Ok(call) => panic!("expected an error, built {}", call.describe()),
        Err(error) => error,
    }
}

fn scratch_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
}

/// Writes a file with a name only this test uses, so tests can run in parallel.
fn file_with(name: &str, content: &str) -> PathBuf {
    let path = scratch_dir().join(name);
    fs::write(&path, content).expect("writable scratch dir");
    path
}

// glob

#[tokio::test]
async fn glob_star_stays_inside_one_directory() {
    let tree = Tree::new("glob_star");
    tree.file("a.rs");
    tree.file("src/b.rs");

    assert_eq!(tree.glob("*.rs").await, tree.lines(&["a.rs"]));
}

#[tokio::test]
async fn glob_double_star_matches_at_any_depth() {
    let tree = Tree::new("glob_double_star");
    tree.file("a.rs");
    tree.file("src/deep/b.rs");
    tree.file("src/c.txt");
    tree.mtime("a.rs", 1);
    tree.mtime("src/deep/b.rs", 2);

    assert_eq!(
        tree.glob("**/*.rs").await,
        tree.lines(&["src/deep/b.rs", "a.rs"])
    );
}

#[tokio::test]
async fn glob_matches_the_path_relative_to_the_searched_directory() {
    let tree = Tree::new("glob_relative");
    tree.file("src/x/mod.rs");
    tree.file("other/mod.rs");

    assert_eq!(
        tree.glob("src/**/mod.rs").await,
        tree.lines(&["src/x/mod.rs"])
    );
}

#[tokio::test]
async fn glob_is_case_sensitive() {
    let tree = Tree::new("glob_case");
    tree.file("README.md");

    assert_eq!(
        tree.glob("readme.md").await,
        Ok(ToolOutput::new("No files found"))
    );
}

#[tokio::test]
async fn glob_lists_directories_with_a_trailing_slash_and_never_the_root() {
    let tree = Tree::new("glob_dirs");
    tree.file("tests/a.rs");
    tree.mtime("tests", 2);
    tree.mtime("tests/a.rs", 1);

    assert_eq!(tree.glob("**/tests").await, tree.lines(&["tests/"]));
    assert_eq!(tree.glob("**").await, tree.lines(&["tests/", "tests/a.rs"]));
}

#[tokio::test]
async fn glob_lists_newest_first_and_equal_times_by_path() {
    let tree = Tree::new("glob_order");
    tree.file("old.txt");
    tree.file("b.txt");
    tree.file("a.txt");
    tree.file("new.txt");
    tree.mtime("old.txt", 10);
    tree.mtime("b.txt", 20);
    tree.mtime("a.txt", 20);
    tree.mtime("new.txt", 30);

    assert_eq!(
        tree.glob("*.txt").await,
        tree.lines(&["new.txt", "a.txt", "b.txt", "old.txt"])
    );
}

#[tokio::test]
async fn glob_sorts_files_and_directories_together() {
    let tree = Tree::new("glob_mixed");
    tree.file("dir/x");
    tree.file("file");
    tree.mtime("file", 5);
    tree.mtime("dir", 9);

    assert_eq!(tree.glob("*").await, tree.lines(&["dir/", "file"]));
}

#[tokio::test]
async fn glob_with_a_null_path_searches_the_working_directory() {
    let output = glob_call("Cargo.toml", json!(null))
        .await
        .expect("glob works");

    // The walk may stop early in a big working directory, so only the first line is checked.
    assert_eq!(output.text().lines().next(), Some("Cargo.toml"));
}

#[tokio::test]
async fn glob_shows_paths_outside_the_working_directory_as_absolute() {
    let tree = Tree::outside("glob_absolute");
    tree.file("a.txt");

    assert_eq!(tree.glob("*.txt").await, tree.lines(&["a.txt"]));
}

#[tokio::test]
async fn glob_normalizes_dot_dot_in_a_relative_path() {
    let tree = Tree::new("glob_dot_dot");
    tree.file("one/a.txt");
    tree.file("two/b.txt");

    let output = glob_call("*.txt", json!(tree.shown("one/../two"))).await;

    assert_eq!(output, tree.lines(&["two/b.txt"]));
}

#[tokio::test]
async fn glob_includes_hidden_entries() {
    let tree = Tree::new("glob_hidden");
    tree.file(".env.example");

    assert_eq!(tree.glob(".*").await, tree.lines(&[".env.example"]));
}

#[cfg(unix)]
#[tokio::test]
async fn glob_does_not_follow_symlinks() {
    let tree = Tree::new("glob_symlink");
    tree.file("real/inner.txt");
    std::os::unix::fs::symlink(tree.root.join("real"), tree.root.join("link")).expect("symlink");

    let output = tree.glob("link/**").await;

    assert_eq!(output, Ok(ToolOutput::new("No files found")));
}

#[tokio::test]
async fn glob_respects_gitignore_inside_a_git_repository() {
    let tree = Tree::new("glob_gitignore");
    tree.write(".gitignore", "target/\n*.log\n");
    tree.file("target/out.o");
    tree.file("debug.log");
    tree.file("src/main.rs");

    tree.mtime(".gitignore", 1);
    tree.mtime("src/main.rs", 2);

    assert_eq!(
        tree.glob("**/*.*").await,
        tree.lines(&["src/main.rs", ".gitignore"])
    );
}

#[tokio::test]
async fn glob_respects_git_info_exclude() {
    let tree = Tree::new("glob_exclude");
    tree.write(".git/info/exclude", "secret.txt\n");
    tree.file("secret.txt");
    tree.file("open.txt");

    assert_eq!(tree.glob("*.txt").await, tree.lines(&["open.txt"]));
}

#[tokio::test]
async fn glob_does_not_apply_gitignore_outside_a_git_repository() {
    // The scratch dir is inside this repository, so use a directory outside any.
    let root = std::env::temp_dir().join("harness_glob_no_repo");
    #[expect(
        clippy::let_underscore_must_use,
        reason = "best-effort cleanup: the directory may not exist yet"
    )]
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("dir");
    fs::write(root.join(".gitignore"), "*.log\n").expect("gitignore");
    fs::write(root.join("debug.log"), "").expect("file");

    let output = glob_call("*.log", json!(root)).await;

    assert_eq!(
        output,
        Ok(ToolOutput::new(
            root.join("debug.log").display().to_string()
        ))
    );
}

#[tokio::test]
async fn glob_respects_ignore_files() {
    let tree = Tree::new("glob_ignore_file");
    tree.write(".ignore", "*.tmp\n");
    tree.file("a.tmp");
    tree.file("a.txt");

    assert_eq!(tree.glob("a.*").await, tree.lines(&["a.txt"]));
}

#[tokio::test]
async fn glob_never_lists_the_git_directory() {
    let tree = Tree::new("glob_git_dir");
    tree.file(".git/HEAD");
    tree.file(".github/ci.yml");

    assert_eq!(tree.glob(".git*/**").await, tree.lines(&[".github/ci.yml"]));
    assert_eq!(tree.glob(".git*").await, tree.lines(&[".github/"]));
}

#[tokio::test]
async fn glob_without_matches_is_a_normal_output() {
    let tree = Tree::new("glob_none");

    assert_eq!(
        tree.glob("*.rs").await,
        Ok(ToolOutput::new("No files found"))
    );
}

#[tokio::test]
async fn glob_with_an_invalid_pattern_fails() {
    let tree = Tree::new("glob_invalid");

    let output = tree.glob("[").await;

    assert!(matches!(output, Err(ToolError::Failed(m)) if m.starts_with("invalid pattern: ")));
}

#[tokio::test]
async fn glob_in_a_missing_directory_fails_with_the_path_as_given() {
    let tree = Tree::new("glob_missing");
    let path = tree.root.join("nope");

    assert_eq!(
        glob_call("*", json!(path)).await,
        Err(ToolError::Failed(format!(
            "directory not found: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn glob_in_a_file_fails_because_it_is_not_a_directory() {
    let tree = Tree::new("glob_file");
    tree.file("a.txt");
    let path = tree.root.join("a.txt");

    assert_eq!(
        glob_call("*", json!(path)).await,
        Err(ToolError::Failed(format!(
            "not a directory: {}",
            path.display()
        )))
    );
}

#[test]
fn glob_arguments_without_the_pattern_or_with_unknown_fields_are_invalid() {
    assert!(matches!(
        build_error("glob", r#"{"path":null}"#),
        ToolError::InvalidArguments(m) if m.contains("pattern")
    ));
    assert!(matches!(
        build_error("glob", r#"{"pattern":"a","path":null,"x":1}"#),
        ToolError::InvalidArguments(m) if m.contains("unknown field")
    ));
    assert!(matches!(
        build_error("glob", r#"{"pattern":"a"}"#),
        ToolError::InvalidArguments(m) if m.contains("path")
    ));
}

#[test]
fn glob_describes_itself_with_and_without_a_path_and_is_concurrency_safe() {
    let Ok(plain) = tool::build("glob", r#"{"pattern":"**/*.rs","path":null}"#) else {
        panic!("valid arguments");
    };
    let Ok(narrowed) = tool::build("glob", r#"{"pattern":"**/*.rs","path":"src"}"#) else {
        panic!("valid arguments");
    };

    assert_eq!(plain.describe(), "glob **/*.rs");
    assert_eq!(narrowed.describe(), "glob **/*.rs in src");
    assert!(plain.is_concurrency_safe());
}

/// A directory of one test, its own git repository, so the harness's `.gitignore` is out of
/// the results.
struct Tree {
    root: PathBuf,
}

impl Tree {
    fn new(test: &str) -> Self {
        let root = scratch_dir().join(test);
        #[expect(
            clippy::let_underscore_must_use,
            reason = "best-effort cleanup: the directory may not exist yet"
        )]
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".git")).expect("writable scratch dir");
        Self { root }
    }

    /// A directory outside the working directory (and outside any git repository), so its
    /// paths are shown as absolute.
    fn outside(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("harness_{test}"));
        #[expect(
            clippy::let_underscore_must_use,
            reason = "best-effort cleanup: the directory may not exist yet"
        )]
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("writable temp dir");
        Self { root }
    }

    /// Creates an empty file and the directories above it.
    fn file(&self, relative: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, "").expect("file");
    }

    /// Creates a file with the given content and the directories above it.
    fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, content).expect("file");
    }

    fn mtime(&self, relative: &str, seconds: u64) {
        let file = fs::File::open(self.root.join(relative)).expect("open");
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            .expect("set mtime");
    }

    /// How a path inside the tree is shown: relative to the working directory.
    /// A tree outside the working directory shows absolute paths.
    fn shown(&self, relative: &str) -> String {
        let base = self
            .root
            .strip_prefix(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or(&self.root);
        base.join(relative).display().to_string()
    }

    fn lines(&self, relative: &[&str]) -> Result<ToolOutput, ToolError> {
        let lines: Vec<String> = relative.iter().map(|path| self.shown(path)).collect();
        Ok(ToolOutput::new(lines.join("\n")))
    }

    async fn glob(&self, pattern: &str) -> Result<ToolOutput, ToolError> {
        glob_call(pattern, json!(self.root)).await
    }
}

async fn glob_call(pattern: &str, path: Value) -> Result<ToolOutput, ToolError> {
    let arguments = json!({ "pattern": pattern, "path": path });
    match tool::build("glob", &arguments.to_string()) {
        Ok(call) => call.run().await,
        Err(error) => Err(error),
    }
}

const CUT_NOTICE: &str = "[Cut at the limit of 100 files. Use a narrower pattern or path.]";
const STOPPED_NOTICE: &str =
    "[Stopped after 1000 entries; the result is incomplete. Use a narrower path.]";

/// `count` files named `f0000.txt`, `f0001.txt`, ..., the higher the number the newer.
fn numbered_files(tree: &Tree, count: u64) -> Vec<String> {
    (0..count)
        .map(|number| {
            let name = format!("f{number:04}.txt");
            tree.file(&name);
            tree.mtime(&name, number + 1);
            name
        })
        .collect()
}

#[tokio::test]
async fn glob_cuts_at_100_results_after_sorting_all_matches_and_says_so() {
    let tree = Tree::new("glob_cut");
    let names = numbered_files(&tree, 150);

    let newest: Vec<&str> = names.iter().rev().take(100).map(String::as_str).collect();
    let expected = format!("{}\n{CUT_NOTICE}", tree.lines(&newest).unwrap().text());
    assert_eq!(tree.glob("*.txt").await, Ok(ToolOutput::new(expected)));
}

#[tokio::test]
async fn glob_with_exactly_100_matches_has_no_notice() {
    let tree = Tree::new("glob_exact_limit");
    let names = numbered_files(&tree, 100);

    let newest: Vec<&str> = names.iter().rev().map(String::as_str).collect();
    assert_eq!(tree.glob("*.txt").await, tree.lines(&newest));
}

#[tokio::test]
async fn glob_stops_the_walk_after_1000_entries_and_says_so() {
    let tree = Tree::new("glob_walk_limit");
    tree.file("a.md");
    for number in 0..1005 {
        tree.file(&format!("big/{number:04}.txt"));
    }

    let expected = format!("{}\n{STOPPED_NOTICE}", tree.shown("a.md"));
    assert_eq!(tree.glob("*.md").await, Ok(ToolOutput::new(expected)));
}

#[tokio::test]
async fn glob_visiting_exactly_1000_entries_has_no_notice() {
    let tree = Tree::new("glob_walk_exact_limit");
    numbered_files(&tree, 1000);

    assert_eq!(
        tree.glob("*.md").await,
        Ok(ToolOutput::new("No files found"))
    );
}

#[tokio::test]
async fn glob_shows_both_notices_when_both_limits_apply() {
    let tree = Tree::new("glob_both_limits");
    let names = numbered_files(&tree, 1100);

    // The walk is in name order, so it collects the 1000 oldest files.
    let newest: Vec<&str> = names[..1000]
        .iter()
        .rev()
        .take(100)
        .map(String::as_str)
        .collect();
    let expected = format!(
        "{}\n{CUT_NOTICE}\n{STOPPED_NOTICE}",
        tree.lines(&newest).unwrap().text()
    );
    assert_eq!(tree.glob("*.txt").await, Ok(ToolOutput::new(expected)));
}

#[tokio::test]
async fn glob_does_not_visit_or_count_ignored_entries() {
    let tree = Tree::new("glob_ignored_not_counted");
    tree.write(".gitignore", "*.log\n");
    tree.file("a.md");
    for number in 0..1100 {
        tree.file(&format!("{number:04}.log"));
    }

    assert_eq!(tree.glob("*.md").await, tree.lines(&["a.md"]));
}
