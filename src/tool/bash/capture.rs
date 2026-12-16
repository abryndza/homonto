use std::path::{Path, PathBuf};
use std::{env, io};

use tokio::fs::{DirBuilder, File, OpenOptions};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt, copy, sink};

use crate::tool::Output;

const MAX_LINES: usize = 2000;
/// A command can print one huge line, which the line limit would let through.
const MAX_BYTES: usize = 50 * 1024;
const MAX_FILE_MEGABYTES: u64 = 50;

/// Gives the beginning of the pipe to `output`. A longer text goes whole to a file. Reads to the
/// end in any case, because a command stops when nobody empties its pipe.
pub(super) async fn capture(
    mut pipe: impl AsyncRead + Unpin,
    output: &mut Output,
) -> io::Result<()> {
    let Some(start) = read_start(&mut pipe, output).await? else {
        return Ok(());
    };

    let path = new_path();
    // Noted before the writing, so that it is there when the call runs out of time.
    output.note(format!("cut: the full output is in {}", path.display()));
    match save(&path, start.as_slice().chain(&mut pipe)).await {
        Ok(true) => {}
        Ok(false) => output.note(format!(
            "the file has only the first {MAX_FILE_MEGABYTES} MB"
        )),
        Err(error) => output.note(format!("the file is not complete: {error}")),
    }
    copy(&mut pipe, &mut sink()).await?;
    Ok(())
}

/// Returns all it has read if that is over the limit, and `None` at the end of the pipe.
async fn read_start(
    pipe: &mut (impl AsyncRead + Unpin),
    output: &mut Output,
) -> io::Result<Option<Vec<u8>>> {
    let mut start = Vec::with_capacity(2 * MAX_BYTES);
    let mut lines = 0;
    loop {
        let old = start.len();
        if pipe.read_buf(&mut start).await? == 0 {
            return Ok(None);
        }
        let (_, new) = start.split_at(old);
        let fits = beginning(new, MAX_LINES - lines, MAX_BYTES - old);

        output.push(fits);
        if fits.len() < new.len() {
            return Ok(Some(start));
        }
        lines += fits.split(|byte| *byte == b'\n').count() - 1;
    }
}

fn beginning(text: &[u8], max_lines: usize, max_bytes: usize) -> &[u8] {
    let lines_end: usize = text
        .split_inclusive(|byte| *byte == b'\n')
        .take(max_lines)
        .map(<[u8]>::len)
        .sum();
    text.split_at(lines_end.min(max_bytes)).0
}

/// Returns whether everything fit in the file.
async fn save(path: &Path, text: impl AsyncRead + Unpin) -> io::Result<bool> {
    let mut file = create(path).await?;
    let mut text = text.take(MAX_FILE_MEGABYTES * 1024 * 1024);
    copy(&mut text, &mut file).await?;
    file.flush().await?;
    Ok(text.limit() > 0)
}

fn new_path() -> PathBuf {
    let name = format!("bash-{:016x}.txt", fastrand::u64(..));
    env::temp_dir().join("homonto").join(name)
}

/// The output may hold secrets, so only the user can read the file and its folder.
async fn create(path: &Path) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)
            .await?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beginning_ends_at_the_limit_that_comes_first() {
        for (max_lines, max_bytes, expected) in [
            (2, 99, "a\nb\n"),
            (3, 99, "a\nb\nc"),
            (9, 3, "a\nb"),
            (9, 5, "a\nb\nc"),
            (0, 99, ""),
        ] {
            let text = beginning(b"a\nb\nc", max_lines, max_bytes);

            assert_eq!(text, expected.as_bytes());
        }
    }

    #[tokio::test]
    async fn a_text_at_the_line_limit_is_whole_and_has_no_file() {
        let text = "line\n".repeat(MAX_LINES);

        assert_eq!(captured(&text).await, text);
    }

    #[tokio::test]
    async fn a_text_at_the_byte_limit_is_whole_and_has_no_file() {
        let text = "a".repeat(MAX_BYTES);

        assert_eq!(captured(&text).await, text);
    }

    #[tokio::test]
    async fn the_limits_count_all_the_pieces_that_arrive() {
        for (piece, expected) in [
            ("line\n".repeat(1500), "line\n".repeat(MAX_LINES)),
            ("a".repeat(30_000), "a".repeat(MAX_BYTES)),
        ] {
            let mut pipe = piece.as_bytes().chain(piece.as_bytes());
            let mut output = Output::default();

            read_start(&mut pipe, &mut output).await.unwrap();

            assert_eq!(output.finish().0, expected);
        }
    }

    async fn captured(text: &str) -> String {
        let mut output = Output::default();
        capture(text.as_bytes(), &mut output).await.unwrap();
        output.finish().0
    }
}
