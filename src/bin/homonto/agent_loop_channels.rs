use std::{collections::VecDeque, io};

use homonto::agent::{AgentEvent, Command};
use tokio::sync::mpsc::{Sender, UnboundedReceiver};

/// The front end's ends of the channels to the agent loop.
pub(crate) struct AgentLoopChannels {
    commands: Sender<Command>,
    events: UnboundedReceiver<AgentEvent>,
    /// Commands wait here until the command channel has room, so a full channel never holds
    /// up key handling.
    outbox: VecDeque<Command>,
}

impl AgentLoopChannels {
    pub(crate) const fn new(
        commands: Sender<Command>,
        events: UnboundedReceiver<AgentEvent>,
    ) -> Self {
        Self {
            commands,
            events,
            outbox: VecDeque::new(),
        }
    }

    /// Returns at once. The command goes out during `next_event`, after the ones sent before
    /// it.
    pub(crate) fn send(&mut self, command: Command) {
        self.outbox.push_back(command);
    }

    /// Also sends the waiting commands while it waits. Dropping the future loses no event and
    /// no command. Returns `Err` if the agent loop stopped.
    pub(crate) async fn next_event(&mut self) -> io::Result<AgentEvent> {
        loop {
            tokio::select! {
                event = self.events.recv() => return event.ok_or_else(agent_loop_stopped),
                permit = self.commands.reserve(), if !self.outbox.is_empty() => {
                    let permit = permit.map_err(|_closed| agent_loop_stopped())?;
                    if let Some(command) = self.outbox.pop_front() {
                        permit.send(command);
                    }
                }
            }
        }
    }
}

/// The agent loop ends only once the front end drops its ends of the channels, so it must
/// have panicked. Messages typed after that would go nowhere.
fn agent_loop_stopped() -> io::Error {
    io::Error::other("the agent loop stopped")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::timeout;

    use super::*;
    use crate::test_support::agent_loop_with_room_for;

    /// Much longer than the channels need, so only a stuck wait runs into it.
    const TIMEOUT: Duration = Duration::from_secs(5);

    #[tokio::test]
    async fn commands_wait_for_room_and_go_out_in_order() {
        let (mut agent_loop, mut commands, _events) = agent_loop_with_room_for(1);
        for text in ["first", "second", "third"] {
            agent_loop.send(message(text));
        }

        let received = async {
            let mut received = Vec::new();
            while received.len() < 3 {
                received.extend(commands.recv().await);
            }
            received
        };
        let received = tokio::select! {
            event = agent_loop.next_event() => panic!("unexpected event: {event:?}"),
            received = timeout(TIMEOUT, received) => received,
        };

        assert_eq!(
            received.expect("the commands never arrived"),
            [message("first"), message("second"), message("third")]
        );
    }

    #[tokio::test]
    async fn an_event_arrives_while_the_command_channel_is_full() {
        let (mut agent_loop, _unread_commands, events) = agent_loop_with_room_for(1);
        agent_loop.send(Command::Cancel);
        agent_loop.send(Command::Cancel);
        events.send(AgentEvent::TurnDone).unwrap();

        let event = timeout(TIMEOUT, agent_loop.next_event()).await;

        assert!(
            matches!(event, Ok(Ok(AgentEvent::TurnDone))),
            "got {event:?}"
        );
    }

    #[tokio::test]
    async fn next_event_fails_when_the_agent_loop_stops_sending_events() {
        let (mut agent_loop, _unread_commands, events) = agent_loop_with_room_for(1);
        drop(events);

        let event = timeout(TIMEOUT, agent_loop.next_event()).await;

        assert!(matches!(event, Ok(Err(_))), "got {event:?}");
    }

    #[tokio::test]
    async fn next_event_fails_when_the_agent_loop_stops_reading_commands() {
        let (mut agent_loop, commands, _events) = agent_loop_with_room_for(1);
        drop(commands);
        agent_loop.send(Command::Cancel);

        let event = timeout(TIMEOUT, agent_loop.next_event()).await;

        assert!(matches!(event, Ok(Err(_))), "got {event:?}");
    }

    fn message(text: &str) -> Command {
        Command::UserMessage(text.to_owned())
    }
}
