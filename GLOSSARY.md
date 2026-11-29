# Harness

A terminal chat in which a language model works on the user's files by calling tools, under the user's control.

## Language

### Conversation

**Conversation**:
The whole history of one run of the program: the system prompt and every conversation item exchanged so far.
_Avoid_: Chat, thread, session

**Conversation item**:
One piece of the conversation: a user message, an assistant message, the model's reasoning, a tool call, or the answer to a tool call.
_Avoid_: Item, message (reasoning and tool calls are not messages)

**Turn**:
Everything that happens between one user message and the final assistant answer. It is made of one or more responses, with tool calls between them.
_Avoid_: Round, exchange, iteration

**Response**:
One reply of the model to one request: text, reasoning and tool calls. A turn ends with a response that has no tool calls.
_Avoid_: Completion, answer

**Stored response**:
A response the model service keeps on its side together with the conversation that led to it. The next request refers to it by id and sends only the items added since.
_Avoid_: Cached response, saved response

**Cancel**:
The user stops the current turn before it ends. Work in progress is dropped and every tool call without an answer gets an aborted answer.
_Avoid_: Interrupt, abort

**Reasoning summary**:
A short readable text from the model that sums up its reasoning, which is itself encrypted. It comes in parts. Today it is shown only as titles in the chat.
_Avoid_: Thoughts, thinking text

### Tools

**Tool**:
A capability the model can use, for example `read`. A tool has a name, a description and a schema of its arguments.
_Avoid_: Function, action, command

**Tool spec**:
What the model is told about a tool: its name, its description and the schema of its arguments. The caller gives the tool specs to the provider with every request.
_Avoid_: Tool definition, tool schema

**Tool call**:
The model's request to run a tool with given arguments. Each tool call has a call id, and its answer carries the same id.
_Avoid_: Tool use, function call, invocation

**Tool output**:
The text a tool returns when the call succeeds. It goes back to the model and is shown to the user.
_Avoid_: Tool result

**Tool error**:
A failure that is the answer to a tool call and goes back to the model: either a bad call (unknown tool, invalid arguments) or a failed execution (for example a missing file). The model can react to it, so it does not end the turn.
_Avoid_: Exception, tool failure

**Aborted answer**:
The placeholder answer to a tool call that did not finish because of a cancel or a failed response. Every tool call in the conversation has an answer.
_Avoid_: Cancelled result

**Concurrency-safe**:
Said of a tool call that can run at the same time as other concurrency-safe calls without them affecting each other. Reading is concurrency-safe; writing and running commands are not.
_Avoid_: Parallel-safe, read-only (read-only is one reason a call is concurrency-safe, not the definition)

**Batch**:
A group of consecutive tool calls from one response that run together. Concurrency-safe calls share a batch; any other call is a batch of its own. Batches run one after another in the order of the calls.
_Avoid_: Block, group, wave

### Program parts

**Agent**:
The part of the program that runs turns: it talks to the model, runs tools and reports to the front end.
_Avoid_: Controller, orchestrator

**Provider**:
The adapter that sends a conversation to a language model service and streams back what the model produces.
_Avoid_: Backend, client

**Provider cursor**:
An opaque value the provider gives back at the end of a response and gets again with the next request, so that it sends only what the model service doesn't hold yet. For the Responses API it points to the stored response. Only the provider can read it; if it can't use it, it sends the whole conversation.
_Avoid_: Previous response id, session, token

**Mock point**:
A place where the code takes its collaborator through a trait, so a test can put a mock there and new behaviour can be added as another implementation. In Polish: punkt mockowania.
_Avoid_: Seam, extension point

**Front end**:
The part that shows the conversation and sends the user's messages and cancels to the agent. Today it is the terminal UI.
_Avoid_: UI layer, view
