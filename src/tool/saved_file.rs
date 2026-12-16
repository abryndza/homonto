use std::path::PathBuf;
use std::{env, io};

use tokio::fs::{DirBuilder, File, OpenOptions};
use tokio::io::AsyncWriteExt;

const MAX_MEGABYTES: usize = 50;
const MAX_FILE_BYTES: usize = MAX_MEGABYTES * 1024 * 1024;

/// The full text of an output that was cut. The output may hold secrets, so on Unix only the
/// user can read the file and the folder.
pub(super) struct SavedFile {
    path: PathBuf,
    file: File,
    written: usize,
    /// Once set, nothing more is written.
    incomplete: Option<Incomplete>,
}

enum Incomplete {
    TooBig,
    /// The call ended during a write.
    Interrupted,
    WriteFailed(io::ErrorKind),
}

impl SavedFile {
    /// A file that is new, with a name that no earlier run has: it never overwrites a file and
    /// never follows a link.
    pub(super) async fn create() -> io::Result<Self> {
        let folder = env::temp_dir().join("homonto");
        let mut folders = DirBuilder::new();
        folders.recursive(true);
        #[cfg(unix)]
        folders.mode(0o700);
        folders.create(&folder).await?;

        let path = folder.join(format!("output-{:016x}.txt", fastrand::u64(..)));
        let mut files = OpenOptions::new();
        files.write(true).create_new(true);
        #[cfg(unix)]
        files.mode(0o600);
        let file = files.open(&path).await?;

        Ok(Self {
            path,
            file,
            written: 0,
            incomplete: None,
        })
    }

    /// Never fails: a file that can't take more is reported by `finish`.
    pub(super) async fn append(&mut self, bytes: &[u8]) {
        if self.incomplete.is_some() {
            return;
        }

        let room = MAX_FILE_BYTES - self.written;
        let (fits, over) = bytes.split_at(bytes.len().min(room));
        // Stays when this future is dropped before the write ends.
        self.incomplete = Some(Incomplete::Interrupted);
        self.incomplete = match self.file.write_all(fits).await {
            Ok(()) if over.is_empty() => None,
            Ok(()) => Some(Incomplete::TooBig),
            Err(error) => Some(Incomplete::WriteFailed(error.kind())),
        };
        self.written += fits.len();
    }

    /// Flushes the file. Returns the notes about it for the model.
    pub(super) async fn finish(mut self) -> Vec<String> {
        if let Err(error) = self.file.flush().await {
            self.incomplete
                .get_or_insert_with(|| Incomplete::WriteFailed(error.kind()));
        }

        let mut notes = vec![format!(
            "cut: the full output is in {}",
            self.path.display()
        )];
        notes.extend(self.incomplete.map(|incomplete| match incomplete {
            Incomplete::TooBig => {
                format!("the file is not complete: it holds only the first {MAX_MEGABYTES} MB")
            }
            Incomplete::Interrupted => {
                "the file is not complete: the call ended before all of it was written".to_owned()
            }
            Incomplete::WriteFailed(kind) => format!("the file is not complete: {kind}"),
        }));
        notes
    }
}
