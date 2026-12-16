//! What a tool writes into an `Output`, with the file for a text that is cut.

use std::path::Path;

use futures_util::FutureExt;
use tokio::fs;

use homonto::tool::{Output, ToolOutput};

const LINE_LIMIT: usize = 2000;
const BYTE_LIMIT: usize = 50 * 1024;

#[tokio::test]
async fn a_short_text_comes_back_as_it_is() {
    let mut output = Output::default();

    output.push(b"hello\n").await;
    output.push(b"world").await;

    assert_eq!(output.finish().await, ToolOutput("hello\nworld".to_owned()));
}

#[tokio::test]
async fn a_text_at_the_limits_is_not_cut() {
    for text in ["line\n".repeat(LINE_LIMIT), "a".repeat(BYTE_LIMIT)] {
        let mut output = Output::default();

        output.push(text.as_bytes()).await;

        assert_eq!(output.finish().await, ToolOutput(text));
    }
}

#[tokio::test]
async fn notes_come_after_the_text_each_on_a_line_of_its_own() {
    let mut output = Output::default();
    output.push(b"text").await;

    output.note("first".to_owned());
    output.note("second".to_owned());

    assert_eq!(
        output.finish().await,
        ToolOutput("text\n[first]\n[second]".to_owned())
    );
}

#[tokio::test]
async fn a_text_over_the_line_limit_gives_its_first_lines() {
    let text = "line\n".repeat(LINE_LIMIT + 1);
    let mut output = Output::default();

    output.push(text.as_bytes()).await;

    let ToolOutput(shown) = output.finish().await;
    assert!(shown.starts_with(&"line\n".repeat(LINE_LIMIT)), "{shown}");
    assert_eq!(shown.matches("line").count(), LINE_LIMIT);
    discard(&shown).await;
}

#[tokio::test]
async fn a_text_over_the_byte_limit_gives_its_beginning() {
    let text = "a".repeat(BYTE_LIMIT + 1);
    let mut output = Output::default();

    output.push(text.as_bytes()).await;

    let ToolOutput(shown) = output.finish().await;
    assert!(shown.starts_with(&"a".repeat(BYTE_LIMIT)), "{shown}");
    assert!(!shown.starts_with(&"a".repeat(BYTE_LIMIT + 1)), "{shown}");
    discard(&shown).await;
}

#[tokio::test]
async fn the_file_holds_the_whole_text_pushed_in_pieces() {
    let pieces: Vec<String> = (0..3000).map(|number| format!("line {number}\n")).collect();
    let mut output = Output::default();

    for piece in &pieces {
        output.push(piece.as_bytes()).await;
    }

    let ToolOutput(shown) = output.finish().await;
    assert_eq!(read(&saved_file(&shown)).await, pieces.concat().as_bytes());
}

#[tokio::test]
async fn the_note_about_the_cut_comes_before_the_notes_of_the_tool() {
    let mut output = Output::default();
    output.note("exit code: 1".to_owned());

    output
        .push("line\n".repeat(LINE_LIMIT + 1).as_bytes())
        .await;

    let ToolOutput(shown) = output.finish().await;
    let cut = shown.find("[cut: the full output is in ").unwrap();
    let note = shown.find("[exit code: 1]").unwrap();
    assert!(cut < note, "{shown}");
    discard(&shown).await;
}

#[tokio::test]
async fn a_character_split_by_the_cut_is_left_out_of_the_text_but_not_of_the_file() {
    // `ą` takes two bytes: the limit falls between them.
    let text = format!("{}ą", "a".repeat(BYTE_LIMIT - 1));
    let mut output = Output::default();

    output.push(text.as_bytes()).await;

    let ToolOutput(shown) = output.finish().await;
    assert!(shown.starts_with(&"a".repeat(BYTE_LIMIT - 1)), "{shown}");
    assert!(
        !shown.contains('ą') && !shown.contains('\u{fffd}'),
        "{shown}"
    );
    assert_eq!(read(&saved_file(&shown)).await, text.as_bytes());
}

#[tokio::test]
async fn a_chunk_that_ends_inside_a_character_is_whole_in_the_file() {
    let text = "ą".repeat(BYTE_LIMIT);
    let mut output = Output::default();

    for chunk in text.as_bytes().chunks(3) {
        output.push(chunk).await;
    }

    let ToolOutput(shown) = output.finish().await;
    assert!(
        shown.starts_with(&"ą".repeat(BYTE_LIMIT / 2 - 1)),
        "{shown}"
    );
    assert_eq!(read(&saved_file(&shown)).await, text.as_bytes());
}

#[tokio::test]
async fn bytes_that_are_not_utf8_are_shown_as_the_replacement_character_and_saved_as_they_are() {
    let mut bytes = b"a\xffb\n".to_vec();
    bytes.extend("line\n".repeat(LINE_LIMIT).as_bytes());
    let mut output = Output::default();

    output.push(&bytes).await;

    let ToolOutput(shown) = output.finish().await;
    assert!(shown.starts_with("a\u{fffd}b\n"), "{shown}");
    assert_eq!(read(&saved_file(&shown)).await, bytes);
}

#[tokio::test]
async fn every_cut_output_gets_a_file_of_its_own() {
    let mut paths = Vec::new();
    for _ in 0..2 {
        let mut output = Output::default();
        output
            .push("line\n".repeat(LINE_LIMIT + 1).as_bytes())
            .await;
        paths.push(saved_file(&output.finish().await.0));
    }

    let [first, second] = paths.as_slice() else {
        panic!("two outputs, two paths");
    };
    assert_ne!(first, second);
    for path in &paths {
        fs::remove_file(path).await.unwrap();
    }
}

#[cfg(unix)]
#[tokio::test]
async fn only_the_user_can_read_the_file_and_its_folder() {
    use std::os::unix::fs::PermissionsExt;

    let mut output = Output::default();
    output
        .push("line\n".repeat(LINE_LIMIT + 1).as_bytes())
        .await;

    let path = saved_file(&output.finish().await.0);

    let mode = async |path: &Path| fs::metadata(path).await.unwrap().permissions().mode() & 0o777;
    let folder = Path::new(&path).parent().unwrap();
    assert_eq!(mode(Path::new(&path)).await, 0o600);
    assert_eq!(mode(folder).await, 0o700);
    fs::remove_file(path).await.unwrap();
}

#[tokio::test]
async fn the_file_holds_at_most_50_megabytes_and_the_note_says_it_is_not_complete() {
    const MEGABYTE: usize = 1024 * 1024;
    let chunk = vec![b'a'; MEGABYTE];
    let mut output = Output::default();

    for _ in 0..51 {
        output.push(&chunk).await;
    }

    let ToolOutput(shown) = output.finish().await;
    let path = saved_file(&shown);
    assert_eq!(
        fs::metadata(&path).await.unwrap().len(),
        50 * MEGABYTE as u64
    );
    assert!(shown.contains("[the file is not complete"), "{shown}");
    fs::remove_file(path).await.unwrap();
}

#[tokio::test]
async fn a_file_of_exactly_50_megabytes_is_complete() {
    const MEGABYTE: usize = 1024 * 1024;
    let chunk = vec![b'a'; MEGABYTE];
    let mut output = Output::default();

    for _ in 0..50 {
        output.push(&chunk).await;
    }

    let ToolOutput(shown) = output.finish().await;
    let path = saved_file(&shown);
    assert!(!shown.contains("not complete"), "{shown}");
    fs::remove_file(path).await.unwrap();
}

#[tokio::test]
async fn a_call_that_ends_while_the_file_is_created_still_says_the_text_was_cut() {
    let text = "line\n".repeat(LINE_LIMIT + 1);
    let mut output = Output::default();

    // One poll starts creating the file, then the future is dropped, as a time limit does.
    let pushed = output.push(text.as_bytes()).now_or_never();

    assert!(pushed.is_none(), "the push was not interrupted");
    let ToolOutput(shown) = output.finish().await;
    assert!(
        shown.ends_with("[cut: the full output was not saved, the call ended first]"),
        "{shown}"
    );
}

#[tokio::test]
async fn a_call_that_ends_during_a_write_says_the_file_is_not_complete() {
    let mut output = Output::default();
    output
        .push("line\n".repeat(LINE_LIMIT + 1).as_bytes())
        .await;

    // More than the file takes in one write, so one poll can't end it.
    let pushed = output.push(&vec![b'a'; 10 * 1024 * 1024]).now_or_never();

    assert!(pushed.is_none(), "the push was not interrupted");
    let ToolOutput(shown) = output.finish().await;
    assert!(shown.contains("[the file is not complete"), "{shown}");
    discard(&shown).await;
}

/// The path from the note about the cut. The file is removed when the test ends well, so the
/// temporary folder doesn't fill up.
fn saved_file(shown: &str) -> String {
    let (_, after) = shown.split_once("[cut: the full output is in ").unwrap();
    after.split_once(']').unwrap().0.to_owned()
}

async fn discard(shown: &str) {
    fs::remove_file(saved_file(shown)).await.unwrap();
}

async fn read(path: &str) -> Vec<u8> {
    let bytes = fs::read(path).await.unwrap();
    fs::remove_file(path).await.unwrap();
    bytes
}
