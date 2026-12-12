use std::mem::take;

use futures_util::{StreamExt, TryStreamExt, stream};
use tokio::select;
use tokio::sync::mpsc::{Receiver, UnboundedSender};

use crate::agent::{AgentEvent, Command};
use crate::provider::{Effort, Input, ModelEvent, Provider, ProviderError, Usage};

const MODEL: &str = "gpt-5-mini";
const EFFORT: Effort = Effort::Medium;

/// How a request ended: a fact, not a decision.
enum RequestEnd {
    Completed(Usage),
    Cancelled,
    Failed(ProviderError),
}

/// Lives for the whole program. The caller creates the channels and the task.
pub struct AgentLoop {
    provider: Box<dyn Provider>,
    commands: Receiver<Command>,
    events: UnboundedSender<AgentEvent>,
}

impl AgentLoop {
    pub fn new(
        provider: Box<dyn Provider>,
        commands: Receiver<Command>,
        events: UnboundedSender<AgentEvent>,
    ) -> Self {
        Self {
            provider,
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

    /// A turn: requests while there is a queue.
    async fn run_turn(&mut self, first: String) {
        let Self {
            provider,
            commands,
            events,
        } = self; // separate field borrows
        let mut queue = Vec::new();
        let mut messages = vec![first];
        loop {
            push_messages(&mut **provider, messages);
            // once + try_flatten: Escape also works while connecting
            let mut stream = stream::once(provider.stream(MODEL, EFFORT)).try_flatten();

            // The request runs until something ends it.
            let end = loop {
                select! {
                    event = stream.next() => match event {
                        Some(Ok(ModelEvent::Completed { usage })) => {
                            break RequestEnd::Completed(usage);
                        }
                        Some(Ok(event)) => forward(events, event),
                        Some(Err(error)) => break RequestEnd::Failed(error),
                        None => break RequestEnd::Failed(ProviderError::StreamClosed),
                    },
                    command = commands.recv() => match command {
                        Some(Command::UserMessage(text)) => queue.push(text),
                        Some(Command::Cancel) | None => break RequestEnd::Cancelled,
                    },
                }
            };
            drop(stream); // ends the borrow of the provider

            // The only decision of the turn: end, or the next request with the queue.
            let last = match end {
                RequestEnd::Completed(usage) => {
                    send(events, AgentEvent::Usage(usage));
                    AgentEvent::TurnDone
                }
                RequestEnd::Cancelled => AgentEvent::TurnCancelled,
                RequestEnd::Failed(error) => AgentEvent::TurnFailed(error),
            };
            if queue.is_empty() {
                return send(events, last);
            }
            if matches!(last, AgentEvent::TurnFailed(_)) {
                send(events, last); // the error shows even when the turn goes on
            }
            messages = take(&mut queue);
            send(events, AgentEvent::QueuedMessagesSent(messages.clone()));
        }
    }
}

fn push_messages(provider: &mut dyn Provider, messages: Vec<String>) {
    for text in messages {
        provider.push(Input::UserMessage(text));
    }
}

/// `ItemCompleted` stays inside the agent loop: the provider already keeps the item.
fn forward(events: &UnboundedSender<AgentEvent>, event: ModelEvent) {
    match event {
        ModelEvent::TextChunk(text) => send(events, AgentEvent::TextChunk(text)),
        ModelEvent::ReasoningSummaryChunk(text) => {
            send(events, AgentEvent::ReasoningSummaryChunk(text));
        }
        ModelEvent::ItemCompleted(_) | ModelEvent::Completed { .. } => {}
    }
}

fn send(events: &UnboundedSender<AgentEvent>, event: AgentEvent) {
    // The front end may have gone away; the loop then ends on its next command.
    drop(events.send(event));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tokio::sync::Notify;
    use tokio::sync::mpsc::{self, Sender, UnboundedReceiver};
    use tokio::task::JoinHandle;
    use tokio::time::{Duration, timeout};

    use super::*;
    use crate::agent::mock_provider::{MockProvider, Request, Requests, Response, Step};
    use crate::provider::{ConversationItem, Effort, ModelEvent, ProviderError, Usage};

    #[tokio::test]
    async fn a_user_message_gets_the_answer_as_events() {
        let mut agent = start(vec![Response::Streams(vec![
            event(ModelEvent::ReasoningSummaryChunk("Thinking".to_owned())),
            event(ModelEvent::TextChunk("Hel".to_owned())),
            event(ModelEvent::TextChunk("lo".to_owned())),
            event(ModelEvent::ItemCompleted(ConversationItem::Assistant {
                text: "Hello".to_owned(),
            })),
            event(ModelEvent::Completed { usage: usage(7) }),
        ])]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        let events = agent.events_until_turn_ends().await;

        assert_eq!(
            events,
            [
                "reasoning Thinking",
                "text Hel",
                "text lo",
                "usage 7",
                "turn done"
            ]
        );
        let conversations: Vec<_> = agent
            .requests()
            .into_iter()
            .map(|request| request.conversation)
            .collect();
        assert_eq!(
            conversations,
            [[ConversationItem::User {
                text: "Hi".to_owned()
            }]]
        );
    }

    #[tokio::test]
    async fn a_provider_failing_before_the_stream_fails_the_turn() {
        let mut agent = start(vec![Response::Fails(ProviderError::Auth {
            message: "bad key".to_owned(),
        })]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;

        assert_eq!(
            agent.events_until_turn_ends().await,
            ["turn failed: authentication failed: bad key"]
        );
    }

    #[tokio::test]
    async fn a_provider_failing_mid_stream_fails_the_turn_after_the_chunks() {
        let mut agent = start(vec![Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Event(Err(ProviderError::Timeout)),
        ])]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;

        assert_eq!(
            agent.events_until_turn_ends().await,
            [
                "text Hel",
                "turn failed: no data from the model within the idle timeout"
            ]
        );
    }

    #[tokio::test]
    async fn a_stream_ending_without_completed_fails_the_turn() {
        let mut agent = start(vec![Response::Streams(vec![event(ModelEvent::TextChunk(
            "Hel".to_owned(),
        ))])]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;

        assert_eq!(
            agent.events_until_turn_ends().await,
            [
                "text Hel",
                "turn failed: stream ended before the response was complete"
            ]
        );
    }

    #[tokio::test]
    async fn escape_between_turns_sends_no_event() {
        let agent = start(vec![]);

        agent.send(Command::Cancel).await;
        let mut events = agent.stop().await;

        assert!(events.recv().await.is_none());
    }

    #[tokio::test]
    async fn dropping_the_command_sender_ends_run() {
        let agent = start(vec![]);

        agent.stop().await;
    }

    #[tokio::test]
    async fn every_request_uses_the_model_and_effort_of_the_agent_loop() {
        let mut agent = start(vec![Response::Streams(vec![event(
            ModelEvent::Completed {
                usage: Usage::default(),
            },
        )])]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        agent.events_until_turn_ends().await;

        let models_and_efforts: Vec<_> = agent
            .requests()
            .into_iter()
            .map(|request| (request.model, request.effort))
            .collect();
        assert_eq!(
            models_and_efforts,
            [("gpt-5-mini".to_owned(), Effort::Medium)]
        );
    }

    #[tokio::test]
    async fn escape_during_a_response_with_an_empty_queue_cancels_the_turn() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(Arc::clone(&release)),
            event(ModelEvent::TextChunk("lo".to_owned())),
            event(ModelEvent::Completed { usage: usage(7) }),
        ])]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        agent.send(Command::Cancel).await;
        assert_eq!(agent.events_until_turn_ends().await, ["turn cancelled"]);
        // A dropped stream cannot be released: the rest of the response never arrives.
        release.notify_one();
        let mut events = agent.stop().await;

        assert!(events.recv().await.is_none());
    }

    #[tokio::test]
    async fn escape_before_the_first_event_cancels_the_turn() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![Response::Streams(vec![
            Step::Hold(Arc::clone(&release)),
            event(ModelEvent::TextChunk("Hel".to_owned())),
            event(ModelEvent::Completed { usage: usage(7) }),
        ])]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        agent.send(Command::Cancel).await;

        assert_eq!(agent.events_until_turn_ends().await, ["turn cancelled"]);
    }

    #[tokio::test]
    async fn items_completed_before_escape_stay_in_the_conversation() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![
            Response::Streams(vec![
                event(ModelEvent::ItemCompleted(ConversationItem::Assistant {
                    text: "Hel".to_owned(),
                })),
                event(ModelEvent::TextChunk("Hel".to_owned())),
                Step::Hold(release),
            ]),
            Response::Streams(vec![event(ModelEvent::Completed {
                usage: Usage::default(),
            })]),
        ]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        agent.send(Command::Cancel).await;
        agent.events_until_turn_ends().await;
        agent.send(Command::UserMessage("Next".to_owned())).await;
        agent.events_until_turn_ends().await;

        let second_request = agent.requests().remove(1);
        assert_eq!(
            second_request.conversation,
            [
                ConversationItem::User {
                    text: "Hi".to_owned()
                },
                ConversationItem::Assistant {
                    text: "Hel".to_owned()
                },
                ConversationItem::User {
                    text: "Next".to_owned()
                },
            ]
        );
    }

    #[tokio::test]
    async fn dropping_the_command_sender_during_a_turn_cancels_it_and_ends_run() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(release),
        ])]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        let mut events = agent.stop().await;

        assert_eq!(
            events.recv().await.map(|event| describe(&event)),
            Some("turn cancelled".to_owned())
        );
        assert!(events.recv().await.is_none());
    }

    #[tokio::test]
    async fn a_message_sent_during_a_response_sends_no_event_and_the_response_goes_on() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Hel".to_owned())),
                Step::Hold(Arc::clone(&release)),
                event(ModelEvent::TextChunk("lo".to_owned())),
                event(ModelEvent::Completed { usage: usage(7) }),
            ]),
            Response::Streams(vec![event(ModelEvent::Completed {
                usage: Usage::default(),
            })]),
        ]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        agent.send(Command::UserMessage("Also".to_owned())).await;
        agent.assert_no_event().await;
        release.notify_one();

        assert_eq!(agent.next_line().await, "text lo");
    }

    #[tokio::test]
    async fn a_completed_response_with_a_queue_goes_on_with_the_queue_in_one_turn() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Hel".to_owned())),
                Step::Hold(Arc::clone(&release)),
                event(ModelEvent::Completed { usage: usage(7) }),
            ]),
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Sure".to_owned())),
                event(ModelEvent::Completed { usage: usage(3) }),
            ]),
        ]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        agent.send(Command::UserMessage("Also".to_owned())).await;
        agent.assert_no_event().await;
        release.notify_one();

        assert_eq!(
            agent.next_lines(4).await,
            ["usage 7", r#"queued sent ["Also"]"#, "text Sure", "usage 3"]
        );
        assert_eq!(agent.next_line().await, "turn done");
        let mut events = agent.stop().await;
        assert!(events.recv().await.is_none());
    }

    #[tokio::test]
    async fn two_queued_messages_reach_the_provider_as_separate_messages_in_one_request() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Hel".to_owned())),
                Step::Hold(Arc::clone(&release)),
                event(ModelEvent::Completed {
                    usage: Usage::default(),
                }),
            ]),
            Response::Streams(vec![event(ModelEvent::Completed {
                usage: Usage::default(),
            })]),
        ]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        agent.send(Command::UserMessage("First".to_owned())).await;
        agent.send(Command::UserMessage("Second".to_owned())).await;
        agent.assert_no_event().await;
        release.notify_one();
        agent.events_until_turn_ends().await;

        let requests = agent.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[1].conversation,
            [
                ConversationItem::User {
                    text: "Hi".to_owned()
                },
                ConversationItem::User {
                    text: "First".to_owned()
                },
                ConversationItem::User {
                    text: "Second".to_owned()
                },
            ]
        );
    }

    #[tokio::test]
    async fn escape_with_a_queue_steers_without_cancelling_the_turn() {
        let mut agent = start(vec![
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Hel".to_owned())),
                Step::Hold(Arc::new(Notify::new())),
            ]),
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Sure".to_owned())),
                event(ModelEvent::Completed { usage: usage(3) }),
            ]),
        ]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        agent.send(Command::UserMessage("Instead".to_owned())).await;
        agent.assert_no_event().await;
        agent.send(Command::Cancel).await;

        assert_eq!(
            agent.next_lines(4).await,
            [
                r#"queued sent ["Instead"]"#,
                "text Sure",
                "usage 3",
                "turn done"
            ]
        );
        let mut events = agent.stop().await;
        assert!(events.recv().await.is_none());
    }

    #[tokio::test]
    async fn a_provider_error_with_a_queue_reports_it_and_starts_a_new_turn_at_once() {
        let release = Arc::new(Notify::new());
        let mut agent = start(vec![
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Hel".to_owned())),
                Step::Hold(Arc::clone(&release)),
                Step::Event(Err(ProviderError::Timeout)),
            ]),
            Response::Streams(vec![
                event(ModelEvent::TextChunk("Sure".to_owned())),
                event(ModelEvent::Completed { usage: usage(3) }),
            ]),
        ]);

        agent.send(Command::UserMessage("Hi".to_owned())).await;
        assert_eq!(agent.next_line().await, "text Hel");
        agent.send(Command::UserMessage("Also".to_owned())).await;
        agent.assert_no_event().await;
        release.notify_one();

        let lines = agent.next_lines(5).await;
        assert!(lines[0].starts_with("turn failed"), "{lines:?}");
        assert_eq!(
            lines[1..],
            [
                r#"queued sent ["Also"]"#,
                "text Sure",
                "usage 3",
                "turn done"
            ]
        );
    }

    struct Agent {
        commands: Sender<Command>,
        events: UnboundedReceiver<AgentEvent>,
        requests: Requests,
        task: JoinHandle<()>,
    }

    fn start(responses: Vec<Response>) -> Agent {
        let (provider, requests) = MockProvider::new(responses);
        let (commands, command_rx) = mpsc::channel(32);
        #[expect(
            clippy::disallowed_methods,
            reason = "the events channel is unbounded so the network never waits for the front end"
        )]
        let (event_tx, events) = mpsc::unbounded_channel();
        let task = tokio::spawn(AgentLoop::new(Box::new(provider), command_rx, event_tx).run());
        Agent {
            commands,
            events,
            requests,
            task,
        }
    }

    impl Agent {
        async fn send(&self, command: Command) {
            self.commands.send(command).await.expect("run has ended");
        }

        /// Drops the command sender, waits for `run` to end and returns what is left of the events.
        async fn stop(self) -> UnboundedReceiver<AgentEvent> {
            drop(self.commands);
            timeout(Duration::from_secs(5), self.task)
                .await
                .expect("run did not end")
                .expect("run panicked");
            self.events
        }

        /// The next event as a short line.
        async fn next_line(&mut self) -> String {
            let event = timeout(Duration::from_secs(5), self.events.recv())
                .await
                .expect("no event arrived")
                .expect("run has ended");
            describe(&event)
        }

        /// The next `count` events as short lines.
        async fn next_lines(&mut self, count: usize) -> Vec<String> {
            let mut lines = Vec::new();
            for _ in 0..count {
                lines.push(self.next_line().await);
            }
            lines
        }

        /// Gives the agent loop time to handle what was sent: it runs until it waits again.
        async fn assert_no_event(&mut self) {
            let event = timeout(Duration::from_millis(50), self.events.recv()).await;
            assert!(event.is_err(), "an event arrived: {event:?}");
        }

        /// The events as short lines, up to the one that ends the turn.
        async fn events_until_turn_ends(&mut self) -> Vec<String> {
            let mut lines = Vec::new();
            while let Some(event) = self.events.recv().await {
                let ends_turn = matches!(
                    event,
                    AgentEvent::TurnDone | AgentEvent::TurnCancelled | AgentEvent::TurnFailed(_)
                );
                lines.push(describe(&event));
                if ends_turn {
                    break;
                }
            }
            lines
        }

        fn requests(&self) -> Vec<Request> {
            self.requests
                .lock()
                .expect("a test thread panicked")
                .clone()
        }
    }

    fn describe(event: &AgentEvent) -> String {
        match event {
            AgentEvent::TextChunk(text) => format!("text {text}"),
            AgentEvent::ReasoningSummaryChunk(text) => format!("reasoning {text}"),
            AgentEvent::QueuedMessagesSent(messages) => format!("queued sent {messages:?}"),
            AgentEvent::Usage(usage) => format!("usage {}", usage.output_tokens),
            AgentEvent::TurnDone => "turn done".to_owned(),
            AgentEvent::TurnCancelled => "turn cancelled".to_owned(),
            AgentEvent::TurnFailed(error) => format!("turn failed: {error}"),
        }
    }

    fn event(event: ModelEvent) -> Step {
        Step::Event(Ok(event))
    }

    fn usage(output_tokens: u64) -> Usage {
        Usage {
            output_tokens,
            ..Usage::default()
        }
    }
}
