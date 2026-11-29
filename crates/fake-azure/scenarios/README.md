# Scenario files

Converted once by hand (with a throwaway script) from `docs/api-transcripts.md`. Each SSE event is one `event` step, `data` copied byte for byte. No chunking, no waits.

- `text-with-reasoning.json`: Transcript 1, all 121 events, unchanged.
- `tool-call-read.json`: Transcript 4, all 15 events, unchanged.
- `dropped-mid-answer.json`: Transcript 1, cut after the 13th of 24 `response.output_text.delta` events (the notes in the transcript say 27, the recorded stream has 24), then a `disconnect`.

Run one:

```
cargo run -p fake-azure -- --scenario crates/fake-azure/scenarios/<file> --port 8080
```
