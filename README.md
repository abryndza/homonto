# 🐴 homonto

An agent harness for LLMs in Rust: a terminal chat where the model will use
tools on its own (files, search, bash) under a permission system.

A course project, work in progress: the model can read files on its own, and
edit them and run commands with your approval. The other tools are still to come.

![homonto in action: the model searches and reads files, then asks before editing a file and running a command](docs/media/demo.gif)

## 📛 Name

*Homonto* comes from the Polish word **chomąto**: the part of a horse's
harness that lets the horse pull a cart. In the same way, this harness lets
a model do real work, but under control. The spelling is simplified (no "ch"
and no "ą") to make it easier to type in a terminal.

## ✨ What works

- 💬 Chat in a TUI with live response streaming.
- 💭 While the model thinks, the title of its current thought shows below the chat.
- 📖 The model reads files on its own with the `read` tool.
- 🔎 It finds files by a pattern such as `**/*.rs` with the `glob` tool, without a question. Hidden
  files and what `.gitignore` ignores are skipped.
- ✏️ It changes existing files with the `edit` tool, but only after your approval: a
  question shows the change, `Enter` or a click on "Yes" allows it, `Esc` or "No" refuses.
- 🐚 It runs commands with the `bash` tool after your approval. One that only reads (e.g. `ls` or
  `git status`) is recognized and runs without a question. A command that runs too long is
  stopped (after 2 minutes, unless the model asks for more, up to 10).
- ⏳ A message sent while the model answers waits in a queue.
- ✋ `Esc` stops the answer. If messages are queued, they are sent right away.
- 📜 The timeline scrolls with the mouse wheel, `PageUp` and `PageDown`.

## 🚧 Planned

- 🛠️ More tools: `write`, `grep`.
- 🔐 Creating files will need your approval too. Reading does not.

The whole scope is in [docs/plan.md](docs/plan.md).

## 🚀 Running

Requirements: Rust (stable) and an Azure OpenAI resource with a deployment
named `gpt-5-mini`. The name can't be changed yet.

```sh
export AZURE_OPENAI_ENDPOINT=https://<resource>.openai.azure.com
export AZURE_OPENAI_KEY=<key>

cargo run
```

`Enter` sends the message, `Shift+Enter` or `Ctrl+J` starts a new line and
`Ctrl+C` quits.

### Demo without Azure

```sh
./demo.sh
```

One command: it builds both programs, starts `fake-responses-api` on a free port with the
`demo.json` scenario, and runs homonto against it in a fresh temporary folder with a small sample
project. Type any message and the model streams a long answer, runs `read`, `glob` and `grep` side
by side, asks before an `edit` and before a `bash` command that writes, and runs a read-only
`bash` without asking. `Enter` allows, `Esc` refuses. When you quit, the server stops and the
folder is removed. The tools do run, but only inside that folder.

A refusal ends the answer, and the server doesn't look at what you type, so your next message gets
the next step of the script, not the first one. After the last step the tour starts again.

### Without Azure

`fake-responses-api` is a local server that replays a recorded answer, whatever you
ask:

```sh
cargo run -p fake-responses-api -- --scenario crates/fake-responses-api/scenarios/text-with-reasoning.json --loop --port 8080
```

Then, in a second terminal:

```sh
AZURE_OPENAI_ENDPOINT=http://127.0.0.1:8080 AZURE_OPENAI_KEY=fake-key cargo run
```

### ⚠️ What the build does to your clone

`build.rs` is a tool from the course that records the history of the work.
In a git clone, every build that runs it:

- commits a snapshot of `src/` and a few other files to a local `data-*` branch,
- sets `core.hooksPath`, so your own git hooks in this clone stop running,
- installs a `pre-push` hook that pushes the `data-*` branch along with yours.

To build without it, delete `build.rs` first.

## 🧪 Tests

```sh
cargo test --workspace
cargo mutants --in-diff <(git diff origin/main)
```

[`cargo-mutants`](https://mutants.rs/) (`cargo install --locked cargo-mutants`)
changes the code in small ways, such as returning `0` from a function or
turning `+` into `-`, and runs the tests on each change. A change no test
notices is reported as `MISSED`: a missing test or dead code. CI runs it on
the lines a pull request changes; the whole crate runs only by hand
(`workflow_dispatch`). Run without `--in-diff`, it checks the whole crate.

A `TIMEOUT` is a mutant that made the tests hang, so they noticed it; CI
lets it pass.

## 🦀 Tech stack

`tokio`, `ratatui`, `crossterm`, `reqwest`, `serde`.
