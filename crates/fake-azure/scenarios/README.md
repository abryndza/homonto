# Scenario files

Converted once by hand (with a throwaway script) from `docs/api-transcripts.md`. Each SSE event is one `event` step, `data` copied byte for byte. No chunking, no waits.

- `text-with-reasoning.json`: Transcript 1, all 121 events, unchanged.
- `tool-call-read.json`: Transcript 4, all 15 events, unchanged.
- `dropped-mid-answer.json`: Transcript 1, cut after the 13th of 24 `response.output_text.delta` events, then a `disconnect`.

Run one:

```
cargo run -p fake-azure -- --scenario crates/fake-azure/scenarios/<file> --port 8080
```

With `--loop`, the server starts again from the first reply after the last one, so a manual run of the TUI can send as many messages as it needs. Without it, every request after the last reply gets a 500.
