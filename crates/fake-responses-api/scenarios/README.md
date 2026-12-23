# Scenario files

Converted once by hand (with a throwaway script) from `docs/api-transcripts.md`. Each SSE event is one `event` step, `data` copied byte for byte. No chunking, no waits.

- `text-with-reasoning.json`: Transcript 1, all 121 events, unchanged.
- `tool-call-read.json`: Transcript 4, all 15 events, unchanged.
- `dropped-mid-answer.json`: Transcript 1, cut after the 13th of 24 `response.output_text.delta` events, then a `disconnect`.
- `incomplete-before-text.json`: Transcript 5, 5 events. Output limit hit before any text; ends with `response.incomplete`.
- `incomplete-mid-text.json`: Transcript 6, 30 events. Output limit hit in the middle of the text.
- `two-tool-calls.json`: Transcript 7, 13 events. Two function calls in one response.
- `text-then-tool-call.json`: Transcript 8, 34 events. Text first, then a function call.
- `tool-loop.json`: Transcript 9, two replies (15 and 28 events). A whole tool loop: the function call, then the final answer.
- `unknown-model-404.json`: Transcript 10, JSON reply, status 404 (`DeploymentNotFound`). Real Azure sends this 404 with no `Content-Type` header; the fake server's `json` reply always sends `application/json`.
- `invalid-parameter-400.json`: Transcript 11, JSON reply, status 400 (`invalid_value`).
- `long-markdown.json`: Transcript 12, 106 events. Long markdown answer.
- `long-markdown-with-summary.json`: Transcript 13, 560 events. Long markdown answer with a reasoning summary.
- `demo.json`: made for `./demo.sh`, not from a transcript. 5 replies, events shaped like transcripts 7 and 13, with `wait_ms` pauses so the streaming can be followed: (1) reasoning summary, a long markdown text, then `read`, `glob` and `grep` together; (2) `edit`; (3) a read-only `bash`, which runs without a question; (4) a `bash` that writes, which asks; (5) a short closing text. The tools run for real in the working folder, so the paths are relative and every command stays inside it. A refusal ends the turn, and the server ignores what is sent, so the next message gets the next reply, not the first.

Run one:

```
cargo run -p fake-responses-api -- --scenario crates/fake-responses-api/scenarios/<file> --port 8080
```

With `--loop`, the server starts again from the first reply after the last one, so a manual run of the TUI can send as many messages as it needs. Without it, every request after the last reply gets a 500.

With `--print-requests`, the server prints the body of each request it accepts on stdout, one JSON Lines line per request, so a manual run can check what homonto sent: `… --print-requests > requests.jsonl`, then e.g. `jq -s '.[1].input' requests.jsonl`. The address and the key go to stderr.

A `json` reply can send headers besides `Content-Type`, as an object of strings, e.g. `"headers": { "retry-after": "7" }` with a 429.
