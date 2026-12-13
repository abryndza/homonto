## Project goals

homonto is a graded Rust course project: it has to show a solid grasp of
Rust. That puts idiomatic, high-quality code and performance on par with
working features (see Performance in `CODING_STANDARDS.md`). The
architecture follows other coding agents.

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

### Seeing the terminal UI

Check a UI change in the running app, not only in unit tests. The [`tui-test`](https://github.com/microsoft/tui-test) CLI runs the app in a real PTY and keeps the session between commands:

```sh
cargo build
tui-test --session <name> run --cols 80 --rows 24 ./target/debug/homonto
tui-test --session <name> expect text "Type a message"   # wait for the first draw
tui-test --session <name> type "Hello"
tui-test --session <name> key press Shift+Enter          # named keys: Enter, Ctrl+C, Shift+Left…
tui-test --session <name> text                           # the screen as text
tui-test --session <name> cells 0 0 10 1                 # colors and styles of cells
tui-test --session <name> screenshot -o shot.png         # read the PNG to see it
tui-test --session <name> close
```

- Give every session its own name.
- Wait with `expect text` or `wait idle`, never with `sleep`: the screen changes a moment after the input.
- If `tui-test` is missing, ask the user to install it; don't write a replacement.

homonto needs a provider config to start. To run it against fake-azure, so no tokens are spent, start `cargo run -p fake-azure -- --scenario crates/fake-azure/scenarios/<file> --loop` and point homonto at the URL it prints, with the key `fake-key`:

```sh
AZURE_OPENAI_ENDPOINT=http://127.0.0.1:<port> AZURE_OPENAI_KEY=fake-key \
  tui-test --session <name> run --cols 80 --rows 24 ./target/debug/homonto
```

The integration tests in `tests/tui/` drive the binary the same way through the `tui-test-rs` library, with fake-azure started in the test process.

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
