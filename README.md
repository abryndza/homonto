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
Details in [docs/plan.md](docs/plan.md).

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
```

## 🦀 Tech stack

`tokio`, `ratatui`, `crossterm`, `reqwest`, `serde`, `tree-sitter-bash`.
