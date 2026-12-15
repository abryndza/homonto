# Harness

A terminal chat in which a language model works on the user's files by calling tools, under the user's control.

## Language

### Conversation

**Conversation**:
The whole history of one run of the program: the system prompt and every conversation item exchanged so far.
_Avoid_: Chat, thread, session

**Conversation item**:
One piece of the conversation in a form no API owns: a user message, an assistant message, a tool call, or the answer to a tool call. Encrypted reasoning is not one.
_Avoid_: Item, message (tool calls are not messages)

**Conversation log**:
A copy of the conversation as conversation items, kept apart from the API. The API is built anew from it when the provider changes, a session resumes or the conversation is compacted.
_Avoid_: History, transcript

**Turn**:
Everything that happens between one user message and the final assistant answer. It is made of one or more responses, with tool calls between them.
_Avoid_: Round, exchange, iteration

**Request**:
One call to the model service with the whole conversation. A turn makes one or more requests.
_Avoid_: Call, query

**Response**:
One reply of the model to one request: text, reasoning and tool calls. A turn ends with a response that has no tool calls.
_Avoid_: Completion, answer

**Stored response**:
A response the model service keeps on its side together with the conversation that led to it. The next request refers to it by id and sends only the items added since.
_Avoid_: Cached response, saved response

**Cancel**:
The user stops the current response before it ends. Items the model completed stay in the conversation, the unfinished text is dropped, and every tool call without an answer gets an aborted answer.
_Avoid_: Interrupt, abort

**Queued message**:
A user message sent while a turn runs. It joins the conversation at the next request of that turn, after the answers to the tool calls.
_Avoid_: Pending message, buffered input

**Steer**:
A cancel while a queued message waits. The turn goes on with a new request that includes the queued message.
_Avoid_: Interrupt, redirect

**Reasoning summary**:
A short readable text from the model that sums up its encrypted reasoning. It comes in parts. Today it is shown only as titles in the chat.
_Avoid_: Thoughts, thinking text

**Encrypted reasoning**:
The model's reasoning in a form only the model service that produced it can read. The API sends it back with later requests, so the model keeps its line of thought; it never leaves the API.
_Avoid_: Reasoning item, thinking

**Effort**:
How much the model reasons before it answers: low, medium or high. It is chosen for each request.
_Avoid_: Reasoning level, thinking budget

### Tools

**Tool**:
A capability the model can use, for example `read`. A tool has a name, a description and a schema of its arguments.
_Avoid_: Function, action, command

**Tool spec**:
What the model is told about a tool: its name, its description and the schema of its arguments.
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

**Agent loop**:
The part of the program that runs turns: it talks to the API, runs tools, keeps the queued messages and the conversation log, and reports to the front end.
_Avoid_: Agent, controller, orchestrator

**Provider**:
The company that runs a model service, such as Azure or OpenAI. It sets where requests go and how the key is sent; what the requests say is set by the API.
_Avoid_: Host, vendor, backend

**API**:
The format in which a model service takes a request and streams back the answer, such as the Responses API, together with the part of the program that speaks it. That part keeps the conversation in the form the API needs; the caller adds only user messages and tool answers. Several providers can serve one API.
_Avoid_: Client, protocol, dialect

**API types**:
The types that mirror the JSON format of one model service's API, field for field. They stay inside the part that speaks that API; the rest of the program sees conversation items and model events.
_Avoid_: Wire types, DTO, payload

**Config key**:
The snake case name of one configuration value, such as `azure_openai_endpoint`. The same name is used whatever the value is read from.
_Avoid_: Setting name, variable name

**Mock point**:
A place where the code takes its collaborator through a trait, so a test can put a mock there and new behaviour can be added as another implementation. In Polish: punkt mockowania.
_Avoid_: Seam, extension point

**Front end**:
The part that shows the conversation and sends the user's messages and cancels to the agent loop. Today it is the terminal UI.
_Avoid_: UI layer, view
