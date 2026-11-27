# The provider is a library: a pull-based stream and an opaque cursor

The provider and the SSE parser don't depend on the agent loop.
`Provider::stream` takes a neutral request (the system prompt, the items,
the tool specs and a provider cursor) and returns a pull-based stream that
is `Send` and `'static`, with no task or channel inside. The caller decides
where and when to poll it: in place, in the agent's task, or behind a
channel that reads ahead. State that only one model API needs between
requests (for the Responses API, the stored response it continues from)
travels as a provider cursor: an opaque value the agent keeps next to the
conversation and passes back, and only the provider can read. So the
provider stays stateless and one instance can serve several conversations.
The code doesn't do this yet: see #73.

## Considered options

- **A reader task with a bounded channel** (what the provider did before):
  reads ahead, but hides a second lifecycle behind the interface, puts a
  Tokio type in it, and picks the policy for the caller.
- **The stored response tracked in the conversation**: the agent and the
  conversation learn an optimisation of one API, and every new field of
  that kind leaks into the agent loop.
- **The cursor as state inside the provider**: one shared instance would mix
  the histories of several conversations, and the `'static` stream would
  need shared mutable state to write the cursor back.
- **One provider instance per conversation, its stream borrowing it
  mutably**: no field in the agent, but the stream is no longer `'static`
  and the provider can't be shared.
