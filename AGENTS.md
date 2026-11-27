## Project goals

homonto is a graded Rust course project: it has to show a solid grasp of
Rust. That puts idiomatic, high-quality code and performance on par with
working features (see Performance in `CODING_STANDARDS.md`). The
architecture follows other coding agents, and the front end stays
responsive whatever the agent is doing (see `docs/adr/0001-*`).

## Agent skills

### Issue tracker

Issues live in GitHub Issues of the repo `abryndza/homonto` (GitHub MCP tools). Work state is in the Status field in GitHub Projects. See `docs/agents/issue-tracker.md`.

### Triage labels

Two labels: `needs-grilling`, `ready-for-agent`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` + `docs/adr/` in the root. See `docs/agents/domain.md`.

### Reference code: Codex

Codex source in `.reference/codex` (shallow clone of `openai/codex`, gitignored; the Rust code is in `codex-rs/`). Reading it needs the user's explicit consent: ask first, read after a clear yes. Then use `grep` and partial reads when a design question asks how Codex does something. It is a reference for understanding how such an agent should work, not a source for development: write the harness's own code from its spec and design, never copy or adapt code from the clone. Not part of this project: never edit it or build it.

### Commit messages

Commit messages are written in English.
