//! The requests the server received, for tests to check what the client sent.

use serde::de::IgnoredAny;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The body as received; bytes that aren't UTF-8 become U+FFFD.
    pub body: String,
}

impl Request {
    pub fn json(&self) -> serde_json::Result<Value> {
        serde_json::from_str(&self.body)
    }

    /// The request as one line of JSON Lines, without the newline: a JSON body as it came,
    /// any other body as a JSON string.
    pub(crate) fn line(&self) -> String {
        if serde_json::from_str::<IgnoredAny>(&self.body).is_ok() {
            // Valid JSON has line breaks only between tokens, never inside a string, so
            // dropping them keeps it valid and keeps the key order a reparse would lose.
            self.body.replace(['\n', '\r'], "")
        } else {
            Value::String(self.body.clone()).to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(body: &str) -> Request {
        Request {
            body: body.to_owned(),
        }
    }

    #[test]
    fn json_body_spread_over_lines_becomes_one_line() {
        let line = request("{\n  \"model\": \"gpt\",\r\n  \"store\": false\n}").line();

        assert_eq!(line, r#"{  "model": "gpt",  "store": false}"#);
    }

    #[test]
    fn body_that_is_not_json_becomes_a_json_string() {
        let line = request("not json\n{").line();

        assert_eq!(line, r#""not json\n{""#);
    }
}
