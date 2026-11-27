#[derive(Debug, PartialEq, Eq)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

/// Pulled like the provider's stream: `push` bytes in, then take complete events with
/// `next_event` until it returns `None`. Pure and sync, it knows nothing of the runtime.
#[derive(Default)]
pub struct SseParser {
    /// Pushed bytes not yet read; `input_pos` is the first unread one.
    input: Vec<u8>,
    input_pos: usize,
    /// The bytes of the line being read, reused for every line.
    line: Vec<u8>,
    skip_lf: bool,
    event: Option<String>,
    data: String,
}

impl SseParser {
    /// Buffers `bytes`. A chunk may end in the middle of a line or of a UTF-8 character.
    pub fn push(&mut self, bytes: &[u8]) {
        if self.input_pos == self.input.len() {
            self.input.clear();
            self.input_pos = 0;
        }
        self.input.extend_from_slice(bytes);
    }

    /// Returns the next event with nonempty data that a blank line has ended, or `None` when
    /// the buffered bytes hold no more. Unfinished input stays buffered until more is pushed;
    /// dropping the parser discards it.
    pub fn next_event(&mut self) -> Option<SseEvent> {
        while let Some(&byte) = self.input.get(self.input_pos) {
            self.input_pos += 1;
            if self.skip_lf {
                self.skip_lf = false;
                if byte == b'\n' {
                    continue;
                }
            }

            if byte == b'\n' || byte == b'\r' {
                self.skip_lf = byte == b'\r';
                if let Some(event) = self.process_line() {
                    return Some(event);
                }
            } else {
                self.line.push(byte);
            }
        }
        None
    }

    fn process_line(&mut self) -> Option<SseEvent> {
        // The SSE spec decodes the stream as UTF-8 and replaces invalid bytes with U+FFFD,
        // so a bad byte costs one character instead of the whole stream.
        let line = String::from_utf8_lossy(&self.line);
        let event = if line.is_empty() {
            let event = self.event.take();
            self.data.pop();
            (!self.data.is_empty()).then(|| SseEvent {
                event,
                data: std::mem::take(&mut self.data),
            })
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
            None
        };
        self.line.clear();
        event
    }
}
