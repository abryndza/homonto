use std::mem;

#[derive(Debug, PartialEq, Eq)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

/// Push bytes in, then take events with `next_event` until it returns `None`.
#[derive(Default)]
pub struct SseParser {
    input: Vec<u8>,
    position: usize,
    /// The start of a line cut off by the end of the pushed bytes.
    line: Vec<u8>,
    after_cr: bool,
    fields: EventFields,
}

#[derive(Default)]
struct EventFields {
    event: Option<String>,
    data: String,
}

impl SseParser {
    /// A chunk may end anywhere, even inside a line or a UTF-8 character.
    pub fn push(&mut self, bytes: &[u8]) {
        if self.position == self.input.len() {
            self.input.clear();
            self.position = 0;
        }
        self.input.extend_from_slice(bytes);
    }

    /// Returns `None` when the pushed bytes hold no more complete events. An unfinished
    /// event waits for more bytes; dropping the parser discards it.
    pub fn next_event(&mut self) -> Option<SseEvent> {
        while let Some(unread) = self.input.get(self.position..) {
            if self.after_cr && !unread.is_empty() {
                self.after_cr = false;
                if unread.first() == Some(&b'\n') {
                    self.position += 1;
                    continue;
                }
            }

            let Some(end) = unread
                .iter()
                .position(|&byte| byte == b'\n' || byte == b'\r')
            else {
                self.line.extend_from_slice(unread);
                self.position = self.input.len();
                return None;
            };
            let (line_end, terminator) = unread.split_at(end);
            self.after_cr = terminator.first() == Some(&b'\r');
            self.position += end + 1;

            let event = if self.line.is_empty() {
                self.fields.process_line(line_end)
            } else {
                self.line.extend_from_slice(line_end);
                let event = self.fields.process_line(&self.line);
                self.line.clear();
                event
            };
            if event.is_some() {
                return event;
            }
        }
        None
    }
}

impl EventFields {
    fn process_line(&mut self, line: &[u8]) -> Option<SseEvent> {
        if line.is_empty() {
            return self.dispatch();
        }

        // The SSE spec decodes the stream as UTF-8 and replaces invalid bytes with U+FFFD.
        let line = String::from_utf8_lossy(line);
        // A line without a colon is a field with an empty value.
        let (field, value) = line.split_once(':').unwrap_or((&line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);

        // The Responses API sends no `id` or `retry`, so they are ignored like any
        // unknown field. A line starting with `:` is a comment: its field is empty.
        match field {
            "event" => self.event = Some(value.to_owned()),
            "data" => {
                self.data.push_str(value);
                self.data.push('\n');
            }
            _ => {}
        }
        None
    }

    fn dispatch(&mut self) -> Option<SseEvent> {
        let event = self.event.take();
        if self.data.is_empty() {
            return None;
        }

        self.data.pop();
        Some(SseEvent {
            event,
            data: mem::take(&mut self.data),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_with_type_and_data_is_parsed() {
        let events = parse(&[b"event: delta\ndata: hello\n\n"]);

        assert_eq!(events, [event(Some("delta"), "hello")]);
    }

    #[test]
    fn data_lines_are_joined_with_newlines() {
        let events = parse(&[b"data: first\ndata: second\n\n"]);

        assert_eq!(events, [event(None, "first\nsecond")]);
    }

    #[test]
    fn event_without_data_is_not_dispatched() {
        let events = parse(&[b"event: ping\n\ndata: hello\n\n"]);

        assert_eq!(events, [event(None, "hello")]);
    }

    #[test]
    fn crlf_ends_a_line() {
        let events = parse(&[b"event: delta\r\ndata: hello\r\n\r\n"]);

        assert_eq!(events, [event(Some("delta"), "hello")]);
    }

    #[test]
    fn cr_alone_ends_a_line() {
        let events = parse(&[b"event: delta\rdata: hello\r\r"]);

        assert_eq!(events, [event(Some("delta"), "hello")]);
    }

    #[test]
    fn crlf_split_between_chunks_ends_one_line() {
        let events = parse(&[b"data: first\r", b"\ndata: second\r", b"\n\r\n"]);

        assert_eq!(events, [event(None, "first\nsecond")]);
    }

    #[test]
    fn line_split_between_chunks_is_joined() {
        let events = parse(&[b"ev", b"ent: del", b"ta\ndata: hel", b"lo\n", b"\n"]);

        assert_eq!(events, [event(Some("delta"), "hello")]);
    }

    #[test]
    fn utf8_character_split_between_chunks_is_kept() {
        let (first, second) = "data: żółw\n\n".as_bytes().split_at(7);

        let events = parse(&[first, second]);

        assert_eq!(events, [event(None, "żółw")]);
    }

    #[test]
    fn invalid_utf8_becomes_a_replacement_character() {
        let events = parse(&[b"data: a\xffb\n\n"]);

        assert_eq!(events, [event(None, "a\u{fffd}b")]);
    }

    #[test]
    fn comments_and_unknown_fields_are_ignored() {
        let events = parse(&[b": keep-alive\nid: 7\nretry: 100\ndata: hello\n\n"]);

        assert_eq!(events, [event(None, "hello")]);
    }

    #[test]
    fn unfinished_event_waits_for_the_blank_line() {
        let mut parser = SseParser::default();

        parser.push(b"data: hello\n");
        assert_eq!(parser.next_event(), None);

        parser.push(b"\n");
        assert_eq!(parser.next_event(), Some(event(None, "hello")));
    }

    fn parse(chunks: &[&[u8]]) -> Vec<SseEvent> {
        let mut parser = SseParser::default();
        let mut events = Vec::new();
        for chunk in chunks {
            parser.push(chunk);
            events.extend(std::iter::from_fn(|| parser.next_event()));
        }
        events
    }

    fn event(event: Option<&str>, data: &str) -> SseEvent {
        SseEvent {
            event: event.map(str::to_owned),
            data: data.to_owned(),
        }
    }
}
