# 🐴 homonto

An agent harness for LLMs in Rust: a terminal chat where the model uses
tools on its own (files, search, bash) under a permission system.

## 📛 Name

*Homonto* comes from the Polish word **chomąto**: the part of a horse's
harness that lets the horse pull a cart. In the same way, this harness lets
a model do real work, but under control. The spelling is simplified (no "ch"
and no "ą") to make it easier to type in a terminal.

## ✨ What it does

- 💬 Chat in a TUI with live response streaming.
- 🛠️ The model calls tools on its own: `read`, `write`, `edit`, `glob`, `grep`, `bash`.
- 🔐 Reading is allowed right away. Writing and running commands need
  your approval.
- 🧠 Safe bash commands (e.g. `ls`, `git status`) are recognized
  automatically and do not ask for approval.

## 🚧 Status

A course project, work in progress. Works: <fill in, e.g. chat,
streaming, scrolling>. Planned: <fill in, e.g. tools, permissions>.
Scope in [docs/plan.md](docs/plan.md).

## 🚀 Running

Requirements: Rust (stable), access to a model deployment in Azure OpenAI.

```sh
export AZURE_OPENAI_ENDPOINT=...
export AZURE_OPENAI_KEY=...
export AZURE_OPENAI_DEPLOYMENT=...

cargo run
```

## 🧪 Tests

```sh
cargo test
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

`tokio`, `ratatui`, `crossterm`, `reqwest`, `serde`, `tree-sitter-bash`.
