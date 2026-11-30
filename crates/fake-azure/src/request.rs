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

    /// The request as one line of JSON Lines, without the newline: a JSON body compact and
    /// in the order it came, any other body as a JSON string.
    #[expect(clippy::expect_used, reason = "a `String` always serializes to JSON")]
    pub(crate) fn line(&self) -> String {
        if serde_json::from_str::<IgnoredAny>(&self.body).is_ok() {
            compact(&self.body)
        } else {
            serde_json::to_string(&self.body).expect("a string always serializes to JSON")
        }
    }
}

/// Drops the whitespace outside strings of valid JSON. Reparsing would lose the key order.
fn compact(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in json.chars() {
        if in_string {
            out.push(c);
            in_string = escaped || c != '"';
            escaped = !escaped && c == '\\';
        } else if !c.is_ascii_whitespace() {
            out.push(c);
            in_string = c == '"';
        }
    }
    out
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

        assert_eq!(line, r#"{"model":"gpt","store":false}"#);
    }

    #[test]
    fn whitespace_inside_strings_is_kept() {
        let line = request(r#"{ "a b" : "x \" y\\" , "c": 1 }"#).line();

        assert_eq!(line, r#"{"a b":"x \" y\\","c":1}"#);
    }

    #[test]
    fn body_that_is_not_json_becomes_a_json_string() {
        let line = request("not json\n{").line();

        assert_eq!(line, r#""not json\n{""#);
    }
}
