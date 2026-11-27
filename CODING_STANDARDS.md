# Coding Standards

These are guidelines, not laws. They describe code that a human can review
quickly. If a guideline makes a specific piece of code worse, don't follow it.
Formatting and anything a tool can check belong to the formatter, linter and
tests, not to this file.

## Priorities

When guidelines conflict, the earlier one wins:

1. Easy to read and review.
2. Simple.
3. Consistent with the surrounding code and the language's conventions.

Correct behaviour comes before all three. On the hot path (see
Performance), fast comes right after correct. If your code departs from the
pattern the surrounding code uses, say why in the commit message.

## Simplicity

- Solve the current problem. Don't add abstractions, options or extension
  points "for later": each one is code the reviewer must understand and
  nobody uses yet.
- Reuse what the codebase and the standard library already have before
  writing something new or adding a dependency.
- Change only what the task needs. Tidying the code you wrote for the task
  is part of the task. Refactoring other code goes in a separate commit,
  because a mixed diff is hard to review.
- If you notice a change worth making outside the task, mention it instead
  of making it.

## Modules

- Dependencies point one way. From the bottom up:
  1. `conversation`, `sse`: use no other module of ours. `tool`: uses only `conversation`
     (for `ToolSpec`).
  2. `provider`: talks to model APIs, using the modules above.
  3. `config`: loads settings and wires providers and tools together.
  4. `agent`: runs turns using everything below it.
  5. `tui` and `main.rs`: the user-facing shell.

  A module never imports from a module above it. If it seems to need to,
  pass the value in or move the shared item down.
- Keep modules deep: a small interface in front of a lot of behaviour. Prefer
  adding behaviour behind an existing interface to widening it. A new `pub`
  item is a design decision; a new module or trait is one the spec should
  name.
- A module doesn't depend on what uses it. `sse` and `provider` work like
  libraries: data in, data out, and no knowledge of the agent loop or the
  front end. A module gives a mechanism and the caller picks the policy: the
  provider returns a stream, and the caller decides where and when to poll
  it (see `docs/adr/0002-*`).
- Logic doesn't know about the runtime. Parsing, mapping and state changes are
  plain synchronous functions. Tokio is used only at the edges (I/O, timers,
  tasks, channels), directly, without our own wrapper around it.
- A module with submodules keeps its root file (`foo.rs`, never
  `foo/mod.rs`) to the interface: submodule declarations, re-exports, and
  the public types and traits callers use, with constructors and methods
  that only delegate. Behaviour goes into submodules named after what it
  does (`stream.rs`, `app.rs`), never `utils.rs` or `helpers.rs`.
- Extend through the existing seams: a new model API is a `Provider`, a new
  tool is a `ToolCall`. Don't build a parallel path next to them.
- Types that mirror an external format (a provider's wire JSON, SSE frames)
  stay inside the module that speaks that format. The rest of the code sees
  our domain types (`ResponseItem`, `ModelEvent`), so a change in the
  external API touches one module. State that only one external API needs
  stays in its module too. If the caller must carry it between calls, it
  gets an opaque value it can't read, like the provider cursor.
- Put code next to the data it works on and with the code that changes for
  the same reason. If a change forces edits across many modules, the boundary
  is in the wrong place: say so instead of spreading the edit.

## Types

- Let the compiler catch as many mistakes as it can. Design types and
  interfaces so that wrong use doesn't compile, instead of relying on a
  runtime check, a test or a comment. The rules below are ways to do that.
- Give domain concepts their own types instead of bare `String`s, numbers and
  `bool`s. Two `bool` or two `String` parameters invite swapped arguments; an
  enum or a newtype doesn't.
- Make invalid states unrepresentable: an enum with data per variant beats a
  struct of `Option`s that are only valid in some combinations.
- Parse at the edge: turn input into a typed value where it enters the
  program and pass the typed value inward.

## Performance

Rust is chosen for speed, and using it well is part of what this project
shows. The bar: no wasted work anywhere (no needless clones or
allocations, no worse complexity than the task needs), and the strictest
bar on the hot path.

- The hot path is what each piece of a streamed response goes through: SSE
  bytes → `ModelEvent` → `Event` → front end state → drawing. Work there is
  proportional to the new piece, never to the length of the conversation:
  update what changed, keep what didn't.
- Async code waits without blocking. Blocking I/O and CPU-heavy work go to
  `spawn_blocking` or a thread of their own, like the terminal reader in
  `tui/run.rs`: a blocked task stalls every other task on its thread,
  drawing included.
- A function borrows what it only reads and takes ownership of what it
  keeps, so the caller moves the value instead of cloning it. A `clone()`
  means two owners really need the value; share read-only data between
  tasks with an `Arc`.
- Pick the data structure and algorithm for the operations the code does:
  a map or a set for lookups by key, binary search on sorted data, one
  pass instead of nested loops over the same data. A worse complexity
  class is a defect, on or off the hot path.
- Allocate once: build into one buffer, reserve capacity when the size is
  known, reuse a buffer across loop iterations, and iterate instead of
  collecting into a temporary `Vec`.
- Give a channel a bound when its sender can outrun its receiver. An
  unbounded channel needs a comment saying why the sender can't.
- Off the hot path, readability wins over a micro-optimisation that reads
  worse. A needless clone or a worse complexity class is waste, not a
  readability trade-off.
  A change that trades readability for speed comes with a measurement (a
  benchmark or a timing), not a guess.

## Levels of abstraction

- Code reads top-down like prose. A high-level function says what happens by
  calling well-named steps; details live one level below. The reader goes
  deeper only where they need to.
- Keep one level of abstraction per function.
- Prefer small functions. A named step used only once is fine when it lets
  the caller read as a list of steps. Extract only when the name says more
  than the code: a wrapper that just renames one line adds a layer for
  nothing.

```
// Good
handle_click(position):
    card = card_at(position)
    open_details(card)

// Bad: high-level intent mixed with low-level details
handle_click(position):
    for column in columns:
        if position.x >= column.x and position.x < column.x + column.width:
            ...
```

## Blocks

- Split a function body into logical blocks with a blank line between them,
  like paragraphs in text: e.g. gathering the input, the work, the result.
  A wall of code hides where one step ends and the next begins, so the
  reviewer has to work it out line by line.
- One block is one step. If a block needs a comment to say what it does,
  consider extracting it into a named function instead.

```
// Good
start_run(epic):
    issues = ready_issues(epic)
    branch = epic_branch(epic)

    for issue in issues:
        run_issue(issue, branch)

    report = summary(issues)
    save(report)
```

## Names

- Use the project's domain words from `GLOSSARY.md`, one word per concept,
  no synonyms. A synonym makes the reader wonder whether two things differ.

## Comments

- A comment says what the code can't: why it is this way (an API quirk, a
  workaround, a constraint from outside the code, where a magic value comes
  from). Test: delete it. If a reader who knows Rust and `GLOSSARY.md` would
  still read the code right and wouldn't undo it, leave it deleted.
- The test covers doc comments (`///`) too. A doc comment that puts the name
  and the signature into words is noise.
- On an item used outside its module, a doc comment may also state the
  contract the signature doesn't show: when it returns `Err` or `None`, what
  dropping or cancelling does, ordering, blocking. Only what a caller could
  get wrong.
- If a comment would explain what the code does, rename or extract instead.
- Don't write comments about the change or to the reviewer ("now uses X",
  "fixed", "added for issue 12"): that belongs in the commit message.
- Don't add or rewrite comments in code the task doesn't otherwise change.

```
// Good: a fact about the outside world the code depends on
/// The API rejects a reasoning item without `summary`, even an empty one.
summary: Vec<SummaryPart<'a>>,

// Good: a contract the caller can't see in the signature
/// Returns `Err` if the response fails before streaming starts.
/// Later errors arrive in the stream. Dropping the stream cancels the response.
async fn stream(&self, conversation: &Conversation) -> Result<ModelEventStream, ProviderError>;

// Bad: the name and the types already say this
/// Joins the `output_text` parts, or returns `None` if there are none.
fn assistant_text(content: Vec<wire::OutputContent>) -> Option<String>
```

## Errors

- Don't swallow errors. Handle them where you can do something useful;
  otherwise pass them up with context. Silent failures are hard to find.
- Don't hide an error behind a default value, an empty result or a silent
  retry. If a fallback is the right behaviour, make it visible in the code
  and comment why.
- Don't add handling or validation for cases that can't happen. Check data
  where it enters the program (user input, files, network, other processes)
  and trust the code inside.
- Each module reports failures through its own error type (`ProviderError`,
  `ToolError`). Convert to the caller's error at the module boundary and keep
  the cause. Don't pass errors around as `String`s.

## Tests

There are two kinds of tests. Prefer unit tests: they are cheap, and
integration tests are expensive.

- Unit tests sit at the bottom of the file they test, in a
  `#[cfg(test)] mod tests`. They are fast and depend on nothing outside the
  process: no network, files or environment variables. Most tests are unit
  tests, so most logic must be testable without I/O (see Modules).
- Integration tests live in `tests/`. They may use the network, files,
  environment variables and the fake model server. Add one only for
  behaviour a unit test can't check, such as how the agent, a provider and
  the server work together.

- A test reads like a short scenario in domain words. Setup, building data and
  finding things go into helpers, so the reviewer sees what is tested without
  reading how.
- Hide only what doesn't matter for this test. The body still shows everything
  a reader needs to see why the result follows: the inputs that drive it and
  the expected outcome. A helper that hides those makes the test harder to
  read, not easier.
- When a test shows details the reader doesn't need, add or extend a helper.
- Test behaviour, not implementation: call the module's functions and check
  what they return or do, not its internal state. A test fails when behaviour breaks, not when code is
  refactored.
- One behaviour per test; the test name states it.
- Make the code pass the test, not the test pass the code. Don't weaken,
  skip or rewrite an existing test to get it green, and don't special-case
  test inputs in the code. If a test looks wrong, say so instead of working
  around it.
- Don't add tests for constants, for cases that can't happen, or for code
  that was removed.

```
// Good: the blocker that causes the tag is visible, the setup is not
test blocked_issue_shows_blocked_tag:
    board = board_with(issue("A").blocked_by("B"))
    assert render(board).shows("BLOCKED")
```

## Reviewing

How to judge a diff against this file and grade the findings: `REVIEWING.md`.

## Rust

- When clippy denies `unwrap()`, `expect()` or `panic!`, remove the case that
  would panic instead of moving the panic: restructure so it can't happen (a
  type, `let [a, b] = … else`, `if let`) or return an error. `unreachable!`,
  indexing or `unwrap_or_default()` on a value that must exist only hide the
  same bug.
- Handle every `Result` with `?` or a `match`. `let _ =` drops the error
  without a trace; keep it for best-effort cleanup.
- In a `match` on our own enums, list every variant, so adding a variant
  breaks the build at each place that must handle it. A `_` arm is fine for
  other crates' enums and for strings.
- Give each branch of a `select!` and each kind of event its own named
  function. A `match` arm calls that function and does not hold another
  `match`. Clippy's `excessive_nesting` skips code inside `select!`, so the
  reviewer checks this by reading.
- Once a file is past ~800 lines, put new functionality in a new module next
  to it: long files are hard to review. This includes test files: split
  them by the area of behaviour they cover.
- Give new items the narrowest visibility that works: private, `pub(crate)`
  across modules, `pub` only for what other crates, `tests/` or `examples/` use.
  Every `pub` item is more to read and keep stable.
- Fix what clippy reports instead of silencing it. When a lint is wrong for
  one item, put `#[expect(lint, reason = "...")]` on that item, not on the
  module or crate. The exception: an integration test crate in `tests/` may
  allow `unwrap_used`, `expect_used` and `panic` at its root, because its
  helpers fail the test by panicking. Delete code that clippy reports as dead or unused.
- Change `Cargo.lock` only for the crate you add or update (`cargo add`,
  `cargo update -p <crate>`), so the reviewer sees just that crate and what it
  pulls in. A bare `cargo update` bumps every dependency.

## Changing this file

- Add a guideline when an agent makes the same mistake twice.
- Remove a guideline once a tool checks it.
- Remove a guideline when agents follow it without being told, or when it
  leads to noisy or over-applied changes.