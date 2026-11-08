use harness::sse::{SseEvent, SseParser};

const STREAMED_ANSWER: &[u8] = include_bytes!("fixtures/streamed_answer.sse");

#[test]
fn fixture_yields_121_identical_events_for_every_byte_split() {
    let expected = SseParser::default().feed(STREAMED_ANSWER);
    assert_eq!(expected.len(), 121);

    for split in 0..=STREAMED_ANSWER.len() {
        let mut parser = SseParser::default();
        let (first, second) = STREAMED_ANSWER.split_at(split);

        let mut events = parser.feed(first);
        events.extend(parser.feed(second));

        assert_eq!(events, expected, "split at byte {split}");
    }
}

#[test]
fn fixture_fed_in_single_bytes_yields_the_same_events_as_fed_whole() {
    let expected = SseParser::default().feed(STREAMED_ANSWER);
    let mut parser = SseParser::default();
    let mut events = Vec::new();

    for chunk in STREAMED_ANSWER.chunks(1) {
        events.extend(parser.feed(chunk));
    }

    assert_eq!(events, expected);
}

#[test]
fn fields_without_a_colon_have_an_empty_value() {
    let mut parser = SseParser::default();

    let events = parser.feed(b"event: previous\nevent\ndata: first\ndata\ndata: third\n\n");

    assert_eq!(
        events,
        vec![SseEvent {
            event: Some("".into()),
            data: "first\n\nthird".into()
        }]
    );
}

#[test]
fn unfinished_event_is_dropped_when_input_ends_without_a_blank_line() {
    for stream in [
        "event: message\ndata: unfinished",
        "event: message\ndata: unfinished\n",
    ] {
        let mut parser = SseParser::default();

        assert_eq!(parser.feed(stream.as_bytes()), vec![]);
        assert_eq!(parser.feed(b""), vec![]);
    }
}

#[test]
fn empty_data_is_not_emitted_and_its_event_type_is_discarded() {
    let mut parser = SseParser::default();

    let events = parser
        .feed(b"\n\nevent: ignored\n\nevent: also ignored\ndata:\n\ndata: \n\ndata: kept\n\n");

    assert_eq!(
        events,
        vec![SseEvent {
            event: None,
            data: "kept".into()
        }]
    );
}

#[test]
fn comments_and_unsupported_fields_do_not_change_the_event() {
    let mut parser = SseParser::default();

    let events = parser.feed(b": data: ignored\nid: 7\nretry: 1000\nunknown: ignored\nDATA: ignored\ndata: first\n: keepalive\ndata: second\n\n:\n\n");

    assert_eq!(
        events,
        vec![SseEvent {
            event: None,
            data: "first\nsecond".into()
        }]
    );
}

#[test]
fn multibyte_utf8_in_event_and_data_survives_single_byte_chunks() {
    let mut parser = SseParser::default();
    let stream = "event: żółw🦀\ndata: Zażółć 🦀\n\n";
    let mut events = Vec::new();

    for chunk in stream.as_bytes().chunks(1) {
        events.extend(parser.feed(chunk));
    }

    assert_eq!(
        events,
        vec![SseEvent {
            event: Some("żółw🦀".into()),
            data: "Zażółć 🦀".into()
        }]
    );
}

#[test]
fn crlf_split_between_chunks_is_one_line_ending() {
    let mut parser = SseParser::default();

    assert_eq!(parser.feed(b"event: message\r"), vec![]);
    assert_eq!(parser.feed(b""), vec![]);
    assert_eq!(parser.feed(b"\ndata: first\r"), vec![]);
    assert_eq!(parser.feed(b"\ndata: second\r"), vec![]);
    assert_eq!(
        parser.feed(b"\n\r"),
        vec![SseEvent {
            event: Some("message".into()),
            data: "first\nsecond".into()
        }]
    );
    assert_eq!(parser.feed(b"\n"), vec![]);
}

#[test]
fn bare_cr_terminates_lines_and_dispatches_without_waiting_for_more_bytes() {
    let mut parser = SseParser::default();

    let events = parser.feed(b"event: message\rdata: hello\r\r");

    assert_eq!(
        events,
        vec![SseEvent {
            event: Some("message".into()),
            data: "hello".into()
        }]
    );
}

#[test]
fn crlf_terminates_lines_without_becoming_event_data() {
    let mut parser = SseParser::default();

    let events = parser.feed(b"event: message\r\ndata: hello\r\n\r\n");

    assert_eq!(
        events,
        vec![SseEvent {
            event: Some("message".into()),
            data: "hello".into()
        }]
    );
}

#[test]
fn data_lines_are_joined_with_newlines_including_empty_lines() {
    let mut parser = SseParser::default();

    let events = parser.feed(b"data: first\ndata:\ndata: third\ndata:\n\n");

    assert_eq!(
        events,
        vec![SseEvent {
            event: None,
            data: "first\n\nthird\n".into()
        }]
    );
}

#[test]
fn several_events_in_one_chunk_keep_their_own_type_and_data() {
    let mut parser = SseParser::default();

    let events = parser.feed(b"event: old\nevent: message\ndata: first\n\ndata: second\n\n");

    assert_eq!(
        events,
        vec![
            SseEvent {
                event: Some("message".into()),
                data: "first".into()
            },
            SseEvent {
                event: None,
                data: "second".into()
            },
        ]
    );
}

#[test]
fn data_fields_strip_only_one_space_after_the_colon() {
    let mut parser = SseParser::default();

    let events = parser.feed(b"data:  hello:world\n\n");

    assert_eq!(
        events,
        vec![SseEvent {
            event: None,
            data: " hello:world".into()
        }]
    );
}

#[test]
fn line_split_between_chunks_emits_only_after_the_blank_line() {
    let mut parser = SseParser::default();

    assert_eq!(parser.feed(b"data:hel"), vec![]);
    assert_eq!(parser.feed(b"lo\n"), vec![]);
    assert_eq!(
        parser.feed(b"\n"),
        vec![SseEvent {
            event: None,
            data: "hello".into(),
        }]
    );
}
