use harness::sse::{SseEvent, SseParser};

const STREAMED_ANSWER: &[u8] = include_bytes!("fixtures/streamed_answer.sse");

/// Pushes `bytes` and takes every event that is complete.
fn feed(parser: &mut SseParser, bytes: &[u8]) -> Vec<SseEvent> {
    parser.push(bytes);
    std::iter::from_fn(|| parser.next_event()).collect()
}

#[test]
fn fixture_yields_121_identical_events_for_every_byte_split() {
    let expected = feed(&mut SseParser::default(), STREAMED_ANSWER);
    assert_eq!(expected.len(), 121);

    for split in 0..=STREAMED_ANSWER.len() {
        let mut parser = SseParser::default();
        let (first, second) = STREAMED_ANSWER.split_at(split);

        let mut events = feed(&mut parser, first);
        events.extend(feed(&mut parser, second));

        assert_eq!(events, expected, "split at byte {split}");
    }
}

#[test]
fn fixture_fed_in_single_bytes_yields_the_same_events_as_fed_whole() {
    let expected = feed(&mut SseParser::default(), STREAMED_ANSWER);
    let mut parser = SseParser::default();
    let mut events = Vec::new();

    for chunk in STREAMED_ANSWER.chunks(1) {
        events.extend(feed(&mut parser, chunk));
    }

    assert_eq!(events, expected);
}

#[test]
fn fields_without_a_colon_have_an_empty_value() {
    let mut parser = SseParser::default();

    let events = feed(
        &mut parser,
        b"event: previous\nevent\ndata: first\ndata\ndata: third\n\n",
    );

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

        assert_eq!(feed(&mut parser, stream.as_bytes()), vec![]);
        assert_eq!(feed(&mut parser, b""), vec![]);
    }
}

#[test]
fn empty_data_is_not_emitted_and_its_event_type_is_discarded() {
    let mut parser = SseParser::default();

    let events = feed(
        &mut parser,
        b"\n\nevent: ignored\n\nevent: also ignored\ndata:\n\ndata: \n\ndata: kept\n\n",
    );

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

    let events = feed(&mut parser, b": data: ignored\nid: 7\nretry: 1000\nunknown: ignored\nDATA: ignored\ndata: first\n: keepalive\ndata: second\n\n:\n\n");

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
        events.extend(feed(&mut parser, chunk));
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

    assert_eq!(feed(&mut parser, b"event: message\r"), vec![]);
    assert_eq!(feed(&mut parser, b""), vec![]);
    assert_eq!(feed(&mut parser, b"\ndata: first\r"), vec![]);
    assert_eq!(feed(&mut parser, b"\ndata: second\r"), vec![]);
    assert_eq!(
        feed(&mut parser, b"\n\r"),
        vec![SseEvent {
            event: Some("message".into()),
            data: "first\nsecond".into()
        }]
    );
    assert_eq!(feed(&mut parser, b"\n"), vec![]);
}

#[test]
fn bare_cr_terminates_lines_and_dispatches_without_waiting_for_more_bytes() {
    let mut parser = SseParser::default();

    let events = feed(&mut parser, b"event: message\rdata: hello\r\r");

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

    let events = feed(&mut parser, b"event: message\r\ndata: hello\r\n\r\n");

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

    let events = feed(&mut parser, b"data: first\ndata:\ndata: third\ndata:\n\n");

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

    let events = feed(
        &mut parser,
        b"event: old\nevent: message\ndata: first\n\ndata: second\n\n",
    );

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

    let events = feed(&mut parser, b"data:  hello:world\n\n");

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

    assert_eq!(feed(&mut parser, b"data:hel"), vec![]);
    assert_eq!(feed(&mut parser, b"lo\n"), vec![]);
    assert_eq!(
        feed(&mut parser, b"\n"),
        vec![SseEvent {
            event: None,
            data: "hello".into(),
        }]
    );
}

#[test]
fn complete_events_in_one_chunk_come_out_one_at_a_time_and_then_nothing() {
    let mut parser = SseParser::default();

    parser.push(b"data: first\n\ndata: second\n\n");

    assert_eq!(
        parser.next_event(),
        Some(SseEvent {
            event: None,
            data: "first".into()
        })
    );
    assert_eq!(
        parser.next_event(),
        Some(SseEvent {
            event: None,
            data: "second".into()
        })
    );
    assert_eq!(parser.next_event(), None);
    assert_eq!(parser.next_event(), None);
}

#[test]
fn chunk_ending_inside_an_event_gives_nothing_until_the_rest_is_pushed() {
    let mut parser = SseParser::default();

    parser.push(b"data: first\n\ndata: sec");
    assert!(parser.next_event().is_some());
    assert_eq!(parser.next_event(), None);

    parser.push(b"ond\n");
    assert_eq!(parser.next_event(), None);

    parser.push(b"\n");
    assert_eq!(
        parser.next_event(),
        Some(SseEvent {
            event: None,
            data: "second".into()
        })
    );
    assert_eq!(parser.next_event(), None);
}
