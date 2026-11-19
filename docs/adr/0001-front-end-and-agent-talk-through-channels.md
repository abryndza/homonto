# The front end and the agent talk only through channels

The front end has to stay responsive while a turn streams, runs tools or
waits for the user to approve a tool call. So the agent runs in its own
task and shares no state with the front end: the front end sends it
commands (a user message, a cancel, the user's answer to an approval
request) over one channel, and the agent reports what happens as `Event`s
over another. Every wait stays inside the agent, and the front end draws at
its own pace. This follows how other coding agents (e.g. Codex) split the
two.

## Considered options

- **Poll the running turn inside the front end's event loop** (what
  `tui/run.rs` does today): no extra task, but the agent's work between two
  awaits runs on the front end's task, and an approval request would need
  the turn to hand control back to the front end mid-turn. Moving the agent
  into its own task is still to be done.
