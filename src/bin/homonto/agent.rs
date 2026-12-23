//! The agent loop as the rest of the front end sees it: plain methods, no channels or tasks.

use std::{env, io, path::Path};

use homonto::{
    agent::{AgentEvent, AgentLoop, Command, PermissionRequest, Permissions},
    permission::ReadOnlyPolicy,
    provider::{ConfigError, ProviderKind, create_provider},
    tool::tools_factory,
};
use tokio::sync::mpsc::{self, Receiver, Sender, UnboundedReceiver};

/// The agent loop takes commands also while a response streams, so they don't pile up.
const COMMAND_CAPACITY: usize = 32;

/// The user answers one request at a time, so the next ones wait in the tools that ask.
const REQUEST_CAPACITY: usize = 1;

/// A running agent loop. Dropping it ends the loop.
pub(crate) struct Agent {
    commands: Sender<Command>,
    events: UnboundedReceiver<AgentEvent>,
}

impl Agent {
    /// Call it inside the Tokio runtime: the agent loop runs in a task of its own. The permission
    /// requests come on their own, so the caller can wait for one and for an event at once.
    pub(crate) fn start() -> Result<(Self, Receiver<PermissionRequest>), AgentError> {
        let directory = env::current_dir().map_err(AgentError::WorkingDirectory)?;
        let client = reqwest::Client::new();
        let provider = create_provider(
            ProviderKind::Azure,
            &client,
            system_prompt(&directory),
            tools_factory::specs(),
            &[],
        )?;

        let (commands, command_receiver) = mpsc::channel(COMMAND_CAPACITY);
        #[expect(
            clippy::disallowed_methods,
            reason = "the agent loop must not wait for the front end; the model's pace bounds it"
        )]
        let (event_sender, events) = mpsc::unbounded_channel();
        let (request_sender, requests) = mpsc::channel(REQUEST_CAPACITY);
        let permissions = Permissions {
            policy: Box::new(ReadOnlyPolicy),
            requests: request_sender,
        };
        let agent_loop = AgentLoop::new(
            provider,
            tools_factory::create,
            permissions,
            command_receiver,
            event_sender,
        );
        tokio::spawn(agent_loop.run());

        Ok((Self { commands, events }, requests))
    }

    /// Starts a turn, or queues the message if one is running.
    pub(crate) async fn send_message(&self, text: String) -> Result<(), AgentError> {
        self.send(Command::UserMessage(text)).await
    }

    /// Does nothing if no response is streaming.
    pub(crate) async fn cancel(&self) -> Result<(), AgentError> {
        self.send(Command::Cancel).await
    }

    /// Waits for the next event. Dropping the future loses no event.
    pub(crate) async fn next_event(&mut self) -> Result<AgentEvent, AgentError> {
        self.events.recv().await.ok_or(AgentError::Stopped)
    }

    async fn send(&self, command: Command) -> Result<(), AgentError> {
        let sent = self.commands.send(command).await;
        sent.map_err(|_unsent| AgentError::Stopped)
    }
}

fn system_prompt(directory: &Path) -> String {
    format!(
        "You are homonto, a coding agent running in the user's terminal.
Operating system: {}
Working directory: {}

Help the user with software engineering tasks. Keep answers short and clear.
Format answers in markdown: the terminal shows headings, lists, tables, code blocks, bold and \
         italics. Put code, commands and file paths in backticks. Don't use images, math, footnotes \
         or HTML: the terminal shows them as raw text.
Use your tools to look at files yourself instead of asking for their content, to edit them and to \
         run commands.
Don't ask the user for permission to edit a file or run a command: call the tool, and the user \
         approves or rejects it before it runs.
Don't ask the user for a timeout: pick one that fits the command, and if it runs out, run the \
         command again with a longer one.
Make in one turn every tool call you already know you need, edits and commands included: they run \
         in the order you make them, and an edit or a command starts only after the calls before it \
         have finished. Wait for a result only when you need it to write the next call.",
        env::consts::OS,
        directory.display(),
    )
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum AgentError {
    #[error(transparent)]
    Config(#[from] ConfigError),

    #[error("cannot read the working directory: {0}")]
    WorkingDirectory(#[source] io::Error),

    /// The loop runs as long as `Agent` lives, so this means it panicked.
    #[error("the agent loop stopped unexpectedly")]
    Stopped,
}
