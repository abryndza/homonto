//! What the server answers: one reply per request, in order.
//!
//! Tests build a scenario in Rust; the binary reads the same types from a JSON file.

use std::{
    collections::{BTreeMap, VecDeque},
    num::NonZeroUsize,
    time::Duration,
};

use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use serde::{Deserialize, Deserializer, de::Error as _};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    replies: VecDeque<Reply>,
    #[serde(skip)]
    served: usize,
    #[serde(skip)]
    repeating: bool,
}

impl Scenario {
    pub fn new(replies: impl IntoIterator<Item = Reply>) -> Self {
        Self {
            replies: replies.into_iter().collect(),
            served: 0,
            repeating: false,
        }
    }

    /// After the last reply, starts again from the first one, so a manual run can go on
    /// for as many requests as it needs.
    #[must_use]
    pub fn repeating(self) -> Self {
        Self {
            repeating: true,
            ..self
        }
    }

    /// The reply to the next request, or `None` once every reply has been served and the
    /// scenario doesn't repeat.
    pub(crate) fn next_reply(&mut self) -> Option<Reply> {
        let reply = self.replies.pop_front()?;
        if self.repeating {
            self.replies.push_back(reply.clone());
        }
        self.served += 1;
        Some(reply)
    }

    /// How many replies have been served so far.
    pub(crate) fn served(&self) -> usize {
        self.served
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// A `text/event-stream` body built from the steps.
    Stream {
        #[serde(default = "ok", deserialize_with = "status_code")]
        status: StatusCode,
        steps: Vec<Step>,
        /// `None` sends each step as one chunk.
        #[serde(default)]
        chunking: Option<Chunking>,
    },
    /// An `application/json` body, e.g. an Azure error with status 429.
    Json {
        #[serde(deserialize_with = "status_code")]
        status: StatusCode,
        /// Sent besides `Content-Type`, e.g. `retry-after` with a 429. A file gives them as
        /// an object of strings.
        #[serde(default, deserialize_with = "header_map")]
        headers: HeaderMap,
        /// Sent as is, so a test can send JSON that doesn't parse.
        body: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// One SSE event: an `event:` line, a `data:` line, then the blank line that ends the
    /// event. A missing field leaves its line out. `data` goes on one line as given: a
    /// multi-line `data` is a `Raw` step.
    Event {
        event: Option<String>,
        /// A string, not parsed JSON, so a test can send JSON that doesn't parse.
        data: Option<String>,
    },
    /// Bytes sent exactly as given, e.g. an event without its blank line.
    Raw(String),
    /// A pause in the stream.
    #[serde(rename = "wait_ms", deserialize_with = "millis")]
    Wait(Duration),
    /// Breaks the connection without ending the body. Steps after it are not sent.
    Disconnect,
}

impl Reply {
    /// A `200 OK` stream that sends each step as one chunk.
    #[must_use]
    pub fn stream(steps: Vec<Step>) -> Self {
        Self::Stream {
            status: StatusCode::OK,
            steps,
            chunking: None,
        }
    }
}

/// Cuts the body into chunks of `size` bytes with a pause between them. Chunks cross step
/// boundaries, as network reads do; a `Wait` or `Disconnect` step still comes after every
/// byte of the steps before it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chunking {
    pub size: NonZeroUsize,
    #[serde(rename = "delay_ms", deserialize_with = "millis")]
    pub delay: Duration,
}

fn ok() -> StatusCode {
    StatusCode::OK
}

fn status_code<'de, D: Deserializer<'de>>(deserializer: D) -> Result<StatusCode, D::Error> {
    let code = u16::deserialize(deserializer)?;
    StatusCode::from_u16(code).map_err(D::Error::custom)
}

fn header_map<'de, D: Deserializer<'de>>(deserializer: D) -> Result<HeaderMap, D::Error> {
    BTreeMap::<String, String>::deserialize(deserializer)?
        .into_iter()
        .map(|(name, value)| {
            let name = HeaderName::try_from(name).map_err(D::Error::custom)?;
            let value = HeaderValue::try_from(value).map_err(D::Error::custom)?;
            Ok((name, value))
        })
        .collect()
}

fn millis<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
    u64::deserialize(deserializer).map(Duration::from_millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_come_in_order_until_none_is_left() {
        let mut scenario = Scenario::new([json_reply("first"), json_reply("second")]);

        assert_eq!(scenario.next_reply(), Some(json_reply("first")));
        assert_eq!(scenario.next_reply(), Some(json_reply("second")));
        assert_eq!(scenario.next_reply(), None);
        assert_eq!(scenario.served(), 2);
    }

    #[test]
    fn repeating_scenario_starts_again_after_the_last_reply() {
        let mut scenario = Scenario::new([json_reply("first"), json_reply("second")]).repeating();

        assert_eq!(scenario.next_reply(), Some(json_reply("first")));
        assert_eq!(scenario.next_reply(), Some(json_reply("second")));
        assert_eq!(scenario.next_reply(), Some(json_reply("first")));
    }

    #[test]
    fn repeating_scenario_without_replies_has_none() {
        let mut scenario = Scenario::new([]).repeating();

        assert_eq!(scenario.next_reply(), None);
    }

    #[test]
    fn json_file_reads_into_the_same_scenario_as_rust_code() {
        let json = r#"{ "replies": [
            { "stream": {
                "chunking": { "size": 7, "delay_ms": 5 },
                "steps": [
                    { "event": { "event": "response.created", "data": "{}" } },
                    { "event": { "event": "ping" } },
                    { "raw": "data: {\"broken\n\n" },
                    { "wait_ms": 100 },
                    "disconnect"
                ]
            } },
            { "json": { "status": 429, "headers": { "retry-after": "7" }, "body": "{}" } }
        ] }"#;

        let scenario: Scenario = serde_json::from_str(json).unwrap();

        assert_eq!(
            scenario,
            Scenario::new([
                Reply::Stream {
                    status: StatusCode::OK,
                    steps: vec![
                        Step::Event {
                            event: Some("response.created".to_owned()),
                            data: Some("{}".to_owned()),
                        },
                        Step::Event {
                            event: Some("ping".to_owned()),
                            data: None,
                        },
                        Step::Raw("data: {\"broken\n\n".to_owned()),
                        Step::Wait(Duration::from_millis(100)),
                        Step::Disconnect,
                    ],
                    chunking: Some(Chunking {
                        size: NonZeroUsize::new(7).unwrap(),
                        delay: Duration::from_millis(5),
                    }),
                },
                Reply::Json {
                    status: StatusCode::TOO_MANY_REQUESTS,
                    headers: HeaderMap::from_iter([(
                        axum::http::header::RETRY_AFTER,
                        HeaderValue::from_static("7"),
                    )]),
                    body: "{}".to_owned(),
                },
            ])
        );
    }

    #[test]
    fn status_that_is_not_http_is_rejected() {
        let json = r#"{ "replies": [{ "json": { "status": 1000, "body": "" } }] }"#;

        assert!(serde_json::from_str::<Scenario>(json).is_err());
    }

    #[test]
    fn chunk_size_zero_is_rejected() {
        let json = r#"{ "replies": [{ "stream": {
            "steps": [], "chunking": { "size": 0, "delay_ms": 0 }
        } }] }"#;

        assert!(serde_json::from_str::<Scenario>(json).is_err());
    }

    fn json_reply(body: &str) -> Reply {
        Reply::Json {
            status: StatusCode::OK,
            headers: HeaderMap::new(),
            body: body.to_owned(),
        }
    }
}
