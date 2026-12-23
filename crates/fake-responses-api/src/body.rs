//! Turns the steps of a stream reply into what the server does with the body: send bytes,
//! wait, or break the connection.

use std::{mem, time::Duration};

use axum::body::Bytes;

use crate::scenario::{Chunking, Step};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Send(Bytes),
    Wait(Duration),
    Disconnect,
}

pub(crate) fn actions(steps: Vec<Step>, chunking: Option<&Chunking>) -> Vec<Action> {
    let mut builder = Builder {
        actions: Vec::new(),
        pending: Vec::new(),
        chunking,
    };

    for step in steps {
        match step {
            Step::Event { event, data } => {
                builder.send(event_text(event.as_deref(), data.as_deref()).into_bytes());
            }
            Step::Raw(text) => builder.send(text.into_bytes()),
            Step::Wait(delay) => builder.pause(delay),
            Step::Disconnect => {
                builder.disconnect();
                break;
            }
        }
    }

    builder.finish()
}

fn event_text(event: Option<&str>, data: Option<&str>) -> String {
    let mut text = String::new();
    if let Some(event) = event {
        text.push_str("event: ");
        text.push_str(event);
        text.push('\n');
    }
    if let Some(data) = data {
        text.push_str("data: ");
        text.push_str(data);
        text.push('\n');
    }
    text.push('\n');
    text
}

struct Builder<'a> {
    actions: Vec<Action>,
    /// Bytes not cut into chunks yet; used only with chunking.
    pending: Vec<u8>,
    chunking: Option<&'a Chunking>,
}

impl Builder<'_> {
    fn send(&mut self, bytes: Vec<u8>) {
        if self.chunking.is_some() {
            self.pending.extend_from_slice(&bytes);
        } else {
            self.actions.push(Action::Send(bytes.into()));
        }
    }

    fn pause(&mut self, delay: Duration) {
        self.flush();
        self.actions.push(Action::Wait(delay));
    }

    fn disconnect(&mut self) {
        self.flush();
        self.actions.push(Action::Disconnect);
    }

    fn finish(mut self) -> Vec<Action> {
        self.flush();
        self.actions
    }

    /// Cuts the pending bytes into chunks, with the chunking delay between them.
    fn flush(&mut self) {
        let Some(chunking) = self.chunking else {
            return;
        };
        let pending = Bytes::from(mem::take(&mut self.pending));
        let size = chunking.size.get();

        for start in (0..pending.len()).step_by(size) {
            if start > 0 {
                self.actions.push(Action::Wait(chunking.delay));
            }
            let end = pending.len().min(start + size);
            self.actions.push(Action::Send(pending.slice(start..end)));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::*;

    #[test]
    fn event_with_name_and_data_ends_with_a_blank_line() {
        let actions = actions(vec![event(Some("delta"), Some("{}"))], None);

        assert_eq!(actions, [send("event: delta\ndata: {}\n\n")]);
    }

    #[test]
    fn event_without_data_has_no_data_line() {
        let actions = actions(vec![event(Some("ping"), None)], None);

        assert_eq!(actions, [send("event: ping\n\n")]);
    }

    #[test]
    fn data_without_event_has_no_event_line() {
        let actions = actions(vec![event(None, Some("{}"))], None);

        assert_eq!(actions, [send("data: {}\n\n")]);
    }

    #[test]
    fn raw_text_is_sent_as_given() {
        let actions = actions(vec![Step::Raw("data: {\"cut".to_owned())], None);

        assert_eq!(actions, [send("data: {\"cut")]);
    }

    #[test]
    fn without_chunking_each_step_is_one_chunk() {
        let steps = vec![Step::Raw("ab".to_owned()), Step::Raw("cd".to_owned())];

        let actions = actions(steps, None);

        assert_eq!(actions, [send("ab"), send("cd")]);
    }

    #[test]
    fn chunking_cuts_across_steps_with_a_delay_between_chunks() {
        let steps = vec![Step::Raw("ab".to_owned()), Step::Raw("cde".to_owned())];

        let actions = actions(steps, Some(&chunking(2, 5)));

        assert_eq!(
            actions,
            [send("ab"), wait(5), send("cd"), wait(5), send("e")]
        );
    }

    #[test]
    fn wait_comes_after_every_chunk_of_the_steps_before_it() {
        let steps = vec![
            Step::Raw("abc".to_owned()),
            Step::Wait(Duration::from_millis(100)),
            Step::Raw("d".to_owned()),
        ];

        let actions = actions(steps, Some(&chunking(2, 5)));

        assert_eq!(
            actions,
            [send("ab"), wait(5), send("c"), wait(100), send("d")]
        );
    }

    #[test]
    fn steps_after_disconnect_are_not_sent() {
        let steps = vec![
            Step::Raw("ab".to_owned()),
            Step::Disconnect,
            Step::Raw("cd".to_owned()),
        ];

        let actions = actions(steps, None);

        assert_eq!(actions, [send("ab"), Action::Disconnect]);
    }

    fn event(event: Option<&str>, data: Option<&str>) -> Step {
        Step::Event {
            event: event.map(str::to_owned),
            data: data.map(str::to_owned),
        }
    }

    fn chunking(size: usize, delay_ms: u64) -> Chunking {
        Chunking {
            size: NonZeroUsize::new(size).unwrap(),
            delay: Duration::from_millis(delay_ms),
        }
    }

    fn send(text: &'static str) -> Action {
        Action::Send(Bytes::from_static(text.as_bytes()))
    }

    fn wait(ms: u64) -> Action {
        Action::Wait(Duration::from_millis(ms))
    }
}
