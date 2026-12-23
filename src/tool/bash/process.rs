use std::io;
use std::process::{ExitStatus, Stdio};

use rustix::process::{Pid, Signal, kill_process_group};
use tokio::join;
use tokio::net::unix::pipe::Receiver;
use tokio::process::{Child, Command};

use crate::tool::Output;
use crate::tool::bash::capture::capture;

pub(super) async fn run(command: &str, output: &mut Output) -> io::Result<ExitStatus> {
    let (mut child, pipe) = spawn(command)?;
    let group = ProcessGroup::of(&child);

    let finished = async move {
        let status = child.wait().await;
        // What the command left in the background would keep the pipe open.
        drop(group);
        status
    };
    let (status, captured) = join!(finished, capture(pipe, output));
    captured?;
    status
}

/// Stdout and stderr share one pipe. That keeps their lines in the order they were written, which
/// two pipes would lose. The price: nothing says which line came from stderr, and long lines that
/// two processes write at the same time can mix.
fn spawn(command: &str) -> io::Result<(Child, Receiver)> {
    let (reader, writer) = io::pipe()?;
    let pipe = Receiver::from_owned_fd(reader.into())?;
    let child = Command::new("bash")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer)
        .process_group(0)
        .spawn()?;
    Ok((child, pipe))
}

/// Killed on drop: when the shell ends, and when the call runs out of time or is cancelled.
struct ProcessGroup(Option<Pid>);

impl ProcessGroup {
    /// The shell leads the group, so its id is the id of the group.
    fn of(shell: &Child) -> Self {
        let id = shell.id().and_then(|id| i32::try_from(id).ok());
        Self(id.and_then(Pid::from_raw))
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            // An error means that no process is left.
            kill_process_group(id, Signal::KILL).ok();
        }
    }
}
