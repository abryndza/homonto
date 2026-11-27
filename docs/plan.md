# Project plan: harness

An agent harness for LLMs in Rust: a TUI chat in which the model uses tools on its own (files, search, bash) under a permission system.

## MVP

- TUI: chat, input, live response streaming.
- Streaming over SSE (our own parser).
- Tools: `read`, `write`, `edit`, `glob`, `grep`, `bash`.
- Static analysis of bash: parse (`tree-sitter-bash`) + an allowlist of read-only commands. If every part of the command is read-only, auto-allow; otherwise ask the user.
- A permission system that can be extended (trait `PermissionPolicy`). In the MVP only manual mode: reading is always allowed, writing and exec need an accept.
- Tools run while the response is still streaming (the ones that can: read-only).

## Later (if time allows)

- A simple sandbox for bash (bubblewrap: writes only in cwd, no network).
- Skills.
- A more advanced config (TOML: provider, permissions mode, allow/deny rules).

## How the MVP meets the grading criteria

| Criterion | What in the MVP covers it | What the teacher will see |
|---|---|---|
| **Usability (2)** | One command to start. Azure config through env (`AZURE_OPENAI_ENDPOINT`, `…_KEY`, `…_DEPLOYMENT`). Dockerfile. | README with "build → run → test" steps. Demo in class. |
| **Usage of Rust functionalities (3)** | async (`tokio`, `select!`, channels, `JoinSet`). TUI (`ratatui`, `crossterm`). Traits with dynamic dispatch (`Provider`, `Tool`, `PermissionPolicy`). Serde for the tools' JSON schema. `tree-sitter-bash`. Unit + integration tests. | Code with trait objects, async streams, state enums and error handling (`thiserror`/`anyhow`). Tests in `cargo test`. |
| **Programming challenges (3)** | 1) An SSE parser that handles chunks cut at any point. 2) Assembling tool calls from deltas (the JSON arguments arrive in pieces). 3) Read-only tools started while streaming, in parallel, keeping the order of results. 4) Bash analysis: splitting pipes/`&&`/subshells and deciding allow/ask. 5) A TUI event loop that doesn't block on the stream or on the permissions dialog. | Tests of the hard cases. ADRs in `docs/adr/` with the design decisions. |
| **Size of project (1)** | 6 tools, provider, permissions, TUI, agent loop, mock. Extras at the end. | List of features in the README. |
| **Quality of code (1)** | Modules by responsibility (`provider/`, `agent/`, `tools/`, `permissions/`, `tui/`). Rules from `CODING_STANDARDS.md`. CI: `fmt`, `clippy -D warnings`, `test`. | Clean `clippy`, few `pub`, no `unwrap`. |

## Schedule

### Week 0: 2–5.11 (deadline: Thu 5.11, ideas)

- Description of the idea for the teacher (1 page): goal, MVP, extras, how it meets the criteria.
- Check the Azure deployment: Chat Completions or Responses API, whether streaming + tool calls work.
- Skeleton: dependencies (`tokio`, `ratatui`, `crossterm`, `reqwest`, `serde`, `thiserror`, `anyhow`, `tracing`), modules `provider/`, `agent/`, `tools/`, `permissions/`, `tui/`.
- CI: `fmt`, `clippy -D warnings`, `test`.
- **Done when:** `cargo run` opens an empty TUI, `q` closes it, CI is green.

### Week 1: 6–12.11 (topic accepted by 13.11)

- Domain types: `Message`, `ContentBlock` (text / tool_call / tool_result), `ToolSpec`.
- SSE parser (bytes → events). Tests: a chunk cut in the middle of a line, several events in one chunk, CRLF, comments, `[DONE]`.
- Trait `Provider`: `stream(request) -> Stream<StreamEvent>`. `StreamEvent`: `TextDelta`, `ToolCallStart`, `ToolCallArgsDelta`, `ToolCallEnd`, `Done { usage }`.
- Azure client: URL with deployment + api-version, header `api-key`, mapping to `StreamEvent`.
- Assembling tool calls from deltas.
- Mock provider: replays events from a JSON file.
- Debug CLI: `--print "prompt"` writes the stream to stdout.
- Send the final description for acceptance.
- **Done when:** a response from Azure streams in the terminal and the parser tests pass.

### Week 2: 13–19.11

- Event loop: `AppEvent` (key, tick, agent event) and `tokio::select!`. The agent runs in its own task, communication through `mpsc`.
- TUI: message list (wrapping, scroll), input field, status bar (model, state: idle / streaming / waiting for accept), `Ctrl+C` stops the stream.
- Agent loop: request → stream → tool calls → results → next request. Iteration limit.
- Trait `Tool`: name, description, JSON schema, `kind()` (`ReadOnly` / `Write` / `Exec`), `async run`.
- Tools: `read` (offset/limit, line numbers), `glob` and `grep` (crate `ignore` / `grep-*`, respect `.gitignore`).
- Tool call view in the TUI: name, shortened arguments, collapsed result.
- **Done when:** you ask about the repo, and the agent reads and searches the files on its own, then answers.

### Week 3: 20–26.11

- `write` and `edit` (`old_string` must occur exactly once, then we show a diff).
- `bash`: `tokio::process`, timeout, output limit, kill on timeout or `Ctrl+C`.
- Trait `PermissionPolicy` → `Allow` / `Ask` / `Deny`. `ManualPolicy`: `ReadOnly` → `Allow`, the rest → `Ask`.
- Dialog in the TUI: diff for `edit`/`write`, the command for `bash`, a yes/no answer. The agent waits for it through a `oneshot`.
- A refusal goes back to the model as a tool_result with an error.
- **Done when:** the agent edits a file after an accept, and a refusal doesn't break the conversation.

### Week 4: 27.11–3.12 → MVP ready

- Bash analysis: `tree-sitter-bash` splits the command into simple commands (pipes, `&&`, `||`, `;`, subshell, `$(…)`). A `>` redirect counts as a write, so → `Ask`.
- Read-only allowlist: `ls`, `cat`, `head`, `tail`, `wc`, `grep`, `rg`, `find` (without `-exec`/`-delete`), `git status/log/diff/show`. Every unknown command → `Ask`.
- Table tests: command → expected decision.
- Tools while streaming: after `ToolCallEnd` a read-only tool starts right away (`JoinSet`). Write/exec wait for the end of the stream and an accept. Results come back in the order of the tool calls. Stopping the stream cancels the tasks.
- Test with the mock provider: a tool starts before `Done`.
- **Done when:** the whole MVP scope works.

### Week 5: 4–10.12

- End-to-end tests: mock provider + `tempdir`.
- README: installation, Azure config, TUI controls, architecture overview. Plus a Dockerfile.
- ADRs: SSE parser, tools while streaming, permissions, bash analysis.
- Extra 1: bash sandbox through bubblewrap.
- Spare time for bugs.

### Week 6: 11–17.12 (hand-in: Thu 17.12)

- Extra 2: TOML config or skills.
- `AI_USAGE.md`: declaration of AI use.
- Demo script for the class and one rehearsal.
- Feature freeze 15.12. Until 17.12 only fixes.

### Optional: until 14.01.2027

- An improved version, only after agreeing with the teacher, if the first one had serious gaps.

## Open

- Which Azure API: Chat Completions or Responses. The client from week 1 depends on it.
- How the points count (10 in the table vs 24 for the project).

## Proposals

- In the permissions dialog, a "yes for the whole session" option for the same command or file.
- A token and cost counter in the status bar (data from `Done { usage }`).
