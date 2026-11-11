//! Server-sent event parsing.

#[derive(Debug, PartialEq, Eq)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

#[derive(Default)]
pub struct SseParser {
    line: Vec<u8>,
    skip_lf: bool,
    event: Option<String>,
    data: String,
}

impl SseParser {
    /// Returns events with nonempty data after a blank line and buffers unfinished input.
    /// Dropping the parser discards unfinished input.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<SseEvent> {
        let mut events = Vec::new();
        for &byte in bytes {
            if self.skip_lf {
                self.skip_lf = false;
                if byte == b'\n' {
                    continue;
                }
            }

            if byte == b'\n' || byte == b'\r' {
                self.process_line(&mut events);
                self.skip_lf = byte == b'\r';
            } else {
                self.line.push(byte);
            }
        }
        events
    }

    fn process_line(&mut self, events: &mut Vec<SseEvent>) {
        let bytes = std::mem::take(&mut self.line);
        // The SSE spec decodes the stream as UTF-8 and replaces invalid bytes with U+FFFD,
        // so a bad byte costs one character instead of the whole stream.
        let line = String::from_utf8_lossy(&bytes);
        if line.is_empty() {
            let event = self.event.take();
            self.data.pop();
            if !self.data.is_empty() {
                events.push(SseEvent {
                    event,
                    data: std::mem::take(&mut self.data),
                });
            }
        } else {
            let (field, value) = line.split_once(':').unwrap_or((&line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match field {
                "event" => self.event = Some(value.to_owned()),
                "data" => {
                    self.data.push_str(value);
                    self.data.push('\n');
                }
                _ => {}
            }
        }
    }
}
