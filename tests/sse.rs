mod common;

use harness::sse::{SseEvent, SseParser};

fn ev(event: Option<&str>, data: &str) -> SseEvent {
    SseEvent {
        event: event.map(str::to_string),
        data: data.to_string(),
    }
}

fn feed_all(chunks: &[&[u8]]) -> Vec<SseEvent> {
    let mut p = SseParser::new();
    chunks.iter().flat_map(|c| p.feed(c)).collect()
}

#[test]
fn event_with_type_and_data() {
    assert_eq!(
        feed_all(&[b"event: a\ndata: x\n\n"]),
        vec![ev(Some("a"), "x")]
    );
}

#[test]
fn line_cut_midway() {
    assert_eq!(
        feed_all(&[b"event: a\nda", b"ta: hel", b"lo\n", b"\n"]),
        vec![ev(Some("a"), "hello")]
    );
}

#[test]
fn several_events_in_one_chunk() {
    assert_eq!(
        feed_all(&[b"data: 1\n\ndata: 2\n\nevent: b\ndata: 3\n\n"]),
        vec![ev(None, "1"), ev(None, "2"), ev(Some("b"), "3")]
    );
}

#[test]
fn multibyte_character_split_across_chunks() {
    let bytes = "data: zażółć 🦀\n\n".as_bytes();
    for cut in 1..bytes.len() {
        let (a, b) = bytes.split_at(cut);
        assert_eq!(feed_all(&[a, b]), vec![ev(None, "zażółć 🦀")], "cut {cut}");
    }
}

#[test]
fn comments_are_ignored() {
    assert_eq!(
        feed_all(&[b": ping\ndata: x\n:another\n\n"]),
        vec![ev(None, "x")]
    );
}

#[test]
fn multi_line_data_is_joined_with_newline() {
    assert_eq!(
        feed_all(&[b"data: a\ndata: b\ndata:\ndata: c\n\n"]),
        vec![ev(None, "a\nb\n\nc")]
    );
}

#[test]
fn only_one_leading_space_is_stripped() {
    assert_eq!(
        feed_all(&[b"data:  two\n\ndata:none\n\n"]),
        vec![ev(None, " two"), ev(None, "none")]
    );
}

#[test]
fn event_field_is_optional_and_does_not_leak_to_next_event() {
    assert_eq!(
        feed_all(&[b"event: a\ndata: 1\n\ndata: 2\n\n"]),
        vec![ev(Some("a"), "1"), ev(None, "2")]
    );
}

#[test]
fn id_retry_and_unknown_fields_are_ignored() {
    assert_eq!(
        feed_all(&[b"id: 7\nretry: 100\nfoo: bar\nbare\ndata: x\n\n"]),
        vec![ev(None, "x")]
    );
}

#[test]
fn unfinished_event_at_end_is_dropped() {
    assert_eq!(
        feed_all(&[b"data: 1\n\nevent: b\ndata: 2\n"]),
        vec![ev(None, "1")]
    );
}

#[test]
fn empty_data_is_not_emitted() {
    assert_eq!(
        feed_all(&[b"event: a\n\ndata:\n\ndata: x\n\n"]),
        vec![ev(None, "x")]
    );
}

#[test]
fn fixture_split_at_every_byte_position_gives_same_121_events() {
    let bytes = common::stream_answer_sse();
    let whole = SseParser::new().feed(&bytes);
    assert_eq!(whole.len(), 121);

    for cut in 0..=bytes.len() {
        let mut p = SseParser::new();
        let mut got = p.feed(&bytes[..cut]);
        got.extend(p.feed(&bytes[cut..]));
        assert_eq!(got, whole, "cut at {cut}");
    }

    // Also byte-by-byte and a few fixed chunk sizes.
    for size in [1, 2, 3, 7, 64, 1000] {
        let mut p = SseParser::new();
        let got: Vec<_> = bytes.chunks(size).flat_map(|c| p.feed(c)).collect();
        assert_eq!(got, whole, "chunk size {size}");
    }
}

#[test]
fn crlf_version_of_fixture_gives_same_events() {
    let bytes = common::stream_answer_sse();
    let whole = SseParser::new().feed(&bytes);
    let crlf: Vec<u8> = bytes
        .iter()
        .flat_map(|&b| {
            if b == b'\n' {
                vec![b'\r', b'\n']
            } else {
                vec![b]
            }
        })
        .collect();
    for size in [1, 5, 100] {
        let mut p = SseParser::new();
        let got: Vec<_> = crlf.chunks(size).flat_map(|c| p.feed(c)).collect();
        assert_eq!(got, whole, "chunk size {size}");
    }
}

#[test]
fn crlf_line_endings() {
    assert_eq!(
        feed_all(&[b"event: a\r\ndata: x\r\n\r\n"]),
        vec![ev(Some("a"), "x")]
    );
}

#[test]
fn bare_cr_line_endings() {
    assert_eq!(
        feed_all(&[b"event: a\rdata: x\r\r"]),
        vec![ev(Some("a"), "x")]
    );
}

#[test]
fn cr_and_lf_in_different_chunks_are_one_line_ending() {
    // If CR+LF were counted as two endings, the blank line would emit early
    // and the second data line would be lost from the event.
    assert_eq!(
        feed_all(&[b"data: x\r", b"\ndata: y\r", b"\n\r", b"\n"]),
        vec![ev(None, "x\ny")]
    );
}
