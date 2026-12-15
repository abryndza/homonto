# The provider keeps the conversation

> Since the provider was split from the API, "provider" in `GLOSSARY.md` means the company that runs a model service (Azure, OpenAI). The part this record calls the provider is now the **API**; the decision itself is unchanged.

Only the provider reads the conversation: the front end builds its own view from events,
and the agent loop reacts to events without reading the history back. So the provider
keeps the conversation in the form its model service needs, and nothing else holds that
form. The caller adds only what it owns, user messages and tool answers, through `push`;
the provider records the model's items itself while it streams the response. Each request
sends the whole conversation (`store: false`) with the model and effort chosen for that
request. Data only one model service can read, like encrypted reasoning, never leaves the
provider.

## Considered options

- **A stateless provider that reads the agent's state on every request** (the first sketch
  of this design): the provider would rebuild the whole request each time, and data that
  only one API understands, such as encrypted reasoning or a stored response id, would
  have to live in shared state that every provider sees.
- **Stored responses** (`store: true` with `previous_response_id`): smaller requests, but
  the model service holds state that expires, is tied to the model, and must be thrown
  away whenever the history changes. The model still reads the whole conversation, so it
  saves bytes sent over the network, not tokens. The legacy version did this with a provider cursor.
- **The provider hands the conversation back in neutral form** (`fn conversation()`):
  no separate log, but every provider has to translate its own form back.

## Consequences

- The stream borrows the provider (`&'a mut self`), so a `push` while a response streams
  does not compile. A message the user sends during a turn waits in the agent loop's queue
  until the stream ends or is cancelled.
- Dropping the stream cancels the response; the items completed so far stay in the
  conversation.
- The agent loop keeps a conversation log of conversation items. Changing the provider,
  resuming a session or compacting the conversation builds a new provider from that log.
  Encrypted reasoning is lost then, since the log holds only what any provider understands.
- Changing the model or effort does not rebuild the provider: both are passed to each
  request, so the provider keeps what it has already prepared.
- A mock provider for tests has to keep the conversation too.
