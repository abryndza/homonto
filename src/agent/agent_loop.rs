use futures_util::{StreamExt, TryStreamExt, stream};
use tokio::select;
use tokio::sync::mpsc::{Receiver, UnboundedSender};

use crate::agent::tools_orchestrator::{CreateTool, Finished, ToolsOrchestrator};
use crate::agent::{AgentEvent, Command, Permissions};
use crate::provider::{ConversationItem, Effort, Input, ModelEvent, Provider, ProviderError};

pub(super) const MODEL: &str = "gpt-5-mini";
pub(super) const EFFORT: Effort = Effort::Medium;

/// How a request ended: a fact, not a decision.
enum RequestEnd {
    /// The response is complete and every tool it called has finished.
    Completed,
    /// By the user: with a cancel, or by refusing a tool call.
    Cancelled,
    Failed(ProviderError),
    FrontEndGone,
}

/// Lives for the whole program. The caller creates the channels and the task.
pub struct AgentLoop {
    provider: Box<dyn Provider>,
    tools: ToolsOrchestrator,
    commands: Receiver<Command>,
    events: UnboundedSender<AgentEvent>,
}

impl AgentLoop {
    pub fn new(
        provider: Box<dyn Provider>,
        create_tool: CreateTool,
        permissions: Permissions,
        commands: Receiver<Command>,
        events: UnboundedSender<AgentEvent>,
    ) -> Self {
        Self {
            provider,
            tools: ToolsOrchestrator::new(create_tool, permissions, events.clone()),
            commands,
            events,
        }
    }

    /// Between turns: waits for a message and runs a turn.
    /// Ends when the front end drops its sender.
    pub async fn run(mut self) {
        while let Some(command) = self.commands.recv().await {
            match command {
                Command::UserMessage(text) => self.run_turn(text).await,
                Command::Cancel => {} // nothing to cancel
            }
        }
    }

    /// A turn: requests while there are tool answers or queued messages to send.
    async fn run_turn(&mut self, first: String) {
        send(&self.events, AgentEvent::UserMessageSent(first.clone()));
        self.provider.push(Input::UserMessage(first));
        let mut queue = Vec::new();

        loop {
            let end = self.run_request(&mut queue).await;
            let has_tool_answers = self.push_tool_answers();

            // The only decision of the turn: end, or the next request.
            match end {
                RequestEnd::Completed if has_tool_answers => {}
                RequestEnd::Completed if queue.is_empty() => {
                    return send(&self.events, AgentEvent::TurnDone);
                }
                RequestEnd::Cancelled if queue.is_empty() => {
                    return send(&self.events, AgentEvent::TurnCancelled);
                }
                RequestEnd::Completed | RequestEnd::Cancelled => {}
                RequestEnd::Failed(error) => {
                    // the error shows even when the turn goes on
                    send(&self.events, AgentEvent::TurnFailed(error));
                    if queue.is_empty() {
                        return;
                    }
                }
                // The queue has nobody to go to.
                RequestEnd::FrontEndGone => {
                    return send(&self.events, AgentEvent::TurnCancelled);
                }
            }

            self.push_queue(&mut queue);
        }
    }

    /// Streams one response and runs the tools it calls, until both are done or something ends them
    /// early. Messages the user sends meanwhile go to `queue`.
    async fn run_request(&mut self, queue: &mut Vec<String>) -> RequestEnd {
        let Self {
            provider,
            tools,
            commands,
            events,
        } = self; // separate field borrows
        // once + try_flatten: Escape also works while connecting
        let mut stream = stream::once(provider.stream(MODEL, EFFORT)).try_flatten();
        let mut is_streaming = true;

        while is_streaming || tools.is_running() {
            select! {
                event = stream.next(), if is_streaming => match event {
                    Some(Ok(ModelEvent::Completed { usage })) => {
                        send(events, AgentEvent::Usage(usage));
                        is_streaming = false;
                    }
                    Some(Ok(event)) => handle_model_event(tools, events, event),
                    Some(Err(error)) => return RequestEnd::Failed(error),
                    None => return RequestEnd::Failed(ProviderError::StreamClosed),
                },
                Some(finished) = tools.next_finished() => match finished {
                    Finished::Answered => {} // the orchestrator has reported it
                    Finished::Refused => return RequestEnd::Cancelled,
                },
                command = commands.recv() => match command {
                    Some(Command::UserMessage(text)) => enqueue(queue, events, text),
                    Some(Command::Cancel) => return RequestEnd::Cancelled,
                    None => return RequestEnd::FrontEndGone,
                },
            }
        }
        RequestEnd::Completed
    }

    /// Returns whether there were any. Tools that still run are aborted.
    fn push_tool_answers(&mut self) -> bool {
        let answers = self.tools.take_answers();
        let has_answers = !answers.is_empty();
        for answer in answers {
            self.provider.push(answer);
        }
        has_answers
    }

    fn push_queue(&mut self, queue: &mut Vec<String>) {
        if queue.is_empty() {
            return;
        }
        for text in queue.drain(..) {
            self.provider.push(Input::UserMessage(text));
        }
        send(&self.events, AgentEvent::QueuedMessagesSent);
    }
}

fn enqueue(queue: &mut Vec<String>, events: &UnboundedSender<AgentEvent>, text: String) {
    send(events, AgentEvent::UserMessageQueued(text.clone()));
    queue.push(text);
}

fn handle_model_event(
    tools: &mut ToolsOrchestrator,
    events: &UnboundedSender<AgentEvent>,
    event: ModelEvent,
) {
    match event {
        ModelEvent::TextChunk(text) => send(events, AgentEvent::TextChunk(text)),
        ModelEvent::ReasoningSummaryPartStarted => {
            send(events, AgentEvent::ReasoningSummaryPartStarted);
        }
        ModelEvent::ReasoningSummaryChunk(text) => {
            send(events, AgentEvent::ReasoningSummaryChunk(text));
        }
        ModelEvent::ItemCompleted(ConversationItem::ToolCall {
            call_id,
            name,
            arguments,
        }) => tools.enqueue(call_id, &name, &arguments),
        ModelEvent::ItemCompleted(ConversationItem::Assistant { text }) => {
            send(events, AgentEvent::TextCompleted(text));
        }
        // Other items stay inside the agent loop: the provider already keeps them.
        ModelEvent::ItemCompleted(_) | ModelEvent::Completed { .. } => {}
    }
}

fn send(events: &UnboundedSender<AgentEvent>, event: AgentEvent) {
    // The front end may have gone away; the loop then ends on its next command.
    drop(events.send(event));
}
