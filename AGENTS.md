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

### Reference code

Two references:

- Codex: `.reference/codex` (shallow clone of `openai/codex`, gitignored; the Rust code is in `codex-rs/`). Read it with `grep` and partial reads. Never edit or build it.
- legacy: the previous version of homonto, on the `legacy` branch of this repo. Read it in place with `git show origin/legacy:<path>` and `git grep <pattern> origin/legacy`, without checking the branch out. Never commit to, merge or rebase onto it.

Reading either needs the user's explicit consent: ask first, read after a clear yes. Both show how a problem was solved; they are not a source for development. Write the new code from its spec and design, never copy or adapt code from them.

### Commit messages

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
and are written in English.

- Type: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `ci`, `build`
  or `chore`.
- Scope: optional, the module the change is in, e.g. `feat(provider): …`.
- Body: why the change is made, not what it does; the diff shows what.
  This is where a departure from the surrounding code's pattern is
  explained (see `CODING_STANDARDS.md`).
- Footer: `Closes #<n>` when the commit finishes an issue.
