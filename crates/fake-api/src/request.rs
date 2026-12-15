//! The requests the server received, for tests to check what the client sent.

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

    /// The request as one line of JSON Lines, without the newline: a JSON body compact, any
    /// other body as a JSON string.
    pub(crate) fn line(&self) -> String {
        match self.json() {
            Ok(json) => json.to_string(),
            Err(_) => Value::String(self.body.clone()).to_string(),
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
