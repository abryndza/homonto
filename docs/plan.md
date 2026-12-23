# Project scope: homonto

An agent harness for LLMs in Rust: a terminal chat in which the model uses tools on its own (files, search, bash) under a permission system. The model runs on Azure OpenAI through the Responses API.

## MVP

- Terminal UI: chat, input, live response streaming, cancel.
- Streaming over SSE, with our own parser.
- Tools: `read`, `write`, `edit`, `glob`, `grep`, `bash`.
- Permissions: reading is always allowed; writing and running commands need the user's accept. A refusal ends the turn like a cancel; the model gets it as a tool error together with the next message. The permission system can be extended with other modes later.
- Static analysis of bash: a command made only of read-only commands from an allowlist runs without asking; any other command asks the user.
- Concurrency-safe tool calls start while the response is still streaming and run in parallel; their answers keep the order of the tool calls.

## Later (if time allows)

- A simple sandbox for bash (writes only in the working directory, no network).
- Skills.
- A config file: provider, permission mode, allow/deny rules.
- In the permission question, "yes for the whole session" for the same command or file.
- A token and cost counter in the status bar.

## How the scope meets the grading criteria

| Criterion | What covers it | What the teacher will see |
|---|---|---|
| **Usability (2)** | One command to start. Azure config through environment variables. Dockerfile. | README with "build → run → test" steps. Demo in class. |
| **Usage of Rust functionalities (3)** | async (`tokio`, `select!`, channels), TUI (`ratatui`, `crossterm`), traits with dynamic dispatch, serde for the tools' JSON schema, `tree-sitter-bash`, unit and integration tests. | Code with trait objects, async streams, state enums and typed errors. Tests in `cargo test`. |
| **Programming challenges (3)** | 1) An SSE parser that handles chunks cut at any point. 2) Assembling tool calls from deltas. 3) Concurrency-safe tool calls started while streaming, in parallel, keeping the order of answers. 4) Bash analysis: splitting pipes, `&&`, subshells and deciding allow or ask. 5) A UI that stays responsive while the agent streams, runs tools or waits for an accept. | Tests of the hard cases. ADRs in `docs/adr/` with the design decisions. |
| **Size of project (1)** | 6 tools, provider, permissions, TUI, agent, a mock provider for tests. Extras from "Later". | List of features in the README. |
| **Quality of code (1)** | Modules by responsibility. Rules from `CODING_STANDARDS.md`. CI: `fmt`, `clippy -D warnings`, `test`. | Clean `clippy`, few `pub`, no `unwrap`. |
