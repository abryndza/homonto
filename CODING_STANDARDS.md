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

- Solve the current problem. Don't add abstractions, options or hooks
  "for later": each one is code the reviewer must understand and
  nobody uses yet.
- Reuse what the codebase and the standard library already have before
  writing something new or adding a dependency.
- Change only what the task needs. Tidying the code you wrote for the task
  is part of the task. Refactoring other code goes in a separate commit,
  because a mixed diff is hard to review.
- If you notice a change worth making outside the task, mention it instead
  of making it.

## Modules

- Dependencies point one way: a module doesn't depend on what uses it. If it
  seems to need to, pass the value in or move the shared item down.
  Low-level modules work like libraries: data in, data out, and no knowledge
  of the agent loop or the front end. A module gives a mechanism and the
  caller picks the policy: for example, the provider returns a stream, and
  the caller decides where and when to poll it.
- Keep modules deep: a small interface in front of a lot of behaviour. Add
  behaviour behind an existing interface, for example as another
  implementation of a mock point's trait, instead of widening it or
  building a parallel path next to it. A new `pub`
  item is a design decision; a new module or trait is one the spec should
  name.
- Logic doesn't know about the runtime. Parsing, mapping and state changes are
  plain synchronous functions. Tokio is used only at the edges (I/O, timers,
  tasks, channels), directly, without our own wrapper around it.
- A module with submodules is a folder whose `mod.rs` holds only
  submodule declarations and re-exports. The public types and traits
  callers use go into a submodule next to it (`interface.rs`).
  Behaviour goes into submodules named after what it does
  (`stream.rs`, `app.rs`), never `utils.rs` or `helpers.rs`.
- Types that mirror an external format (a provider's API types, SSE frames)
  stay inside the module that speaks that format. The rest of the code sees
  our domain types (`ConversationItem`, `ModelEvent`), so a change in the
  external API touches one module. State that only one external API needs
  stays in its module too.
- Put code next to the data it works on and with the code that changes for
  the same reason. If a change forces edits across many modules, the boundary
  is in the wrong place: say so instead of spreading the edit.

## Types

- Let the compiler catch as many mistakes as it can. Design types and
  interfaces so that wrong use doesn't compile, instead of relying on a
  runtime check, a test or a comment. The rules below are ways to do that.
- Give domain concepts their own types instead of bare `String`s and
  numbers. Two `String` parameters invite swapped arguments; a newtype
  doesn't.
- Make invalid states unrepresentable: an enum with data per variant beats a
  struct of `Option`s that are only valid in some combinations.
- Parse at the edge: turn input into a typed value where it enters the
  program (user input, files, network, other processes) and pass the typed
  value inward.
- A field with no invariant is `pub`. A field with an invariant is private,
  set by the constructor and read through a getter named after the field
  (`items()`, not `get_items()`) that returns borrowed data. No setters: a
  change that must keep the invariant is a method named after what it does.

## Performance

Rust is chosen for speed, and using it well is part of what this project
shows. The bar: no wasted work anywhere (no needless clones or
allocations, no worse complexity than the task needs), and the strictest
bar on the hot path.

- The hot path is what each piece of a streamed response goes through, from
  the bytes read from the network to drawing. Work there is
  proportional to the new piece, never to the length of the conversation:
  update what changed, keep what didn't.
- Async code waits without blocking. Blocking I/O and CPU-heavy work go to
  `spawn_blocking` or a thread of their own, like a terminal reader: a
  blocked task stalls every other task on its thread,
  drawing included.
- A function borrows what it only reads and takes ownership of what it
  keeps, so the caller moves the value instead of cloning it. A `clone()`
  means two owners really need the value; share read-only data between
  tasks with an `Arc`.
- Pick the data structure and algorithm for the operations the code does:
  a map or a set for lookups by key, binary search on sorted data, one
  pass instead of nested loops over the same data.
- Allocate once: build into one buffer, reserve capacity when the size is
  known, reuse a buffer across loop iterations, and iterate instead of
  collecting into a temporary `Vec`.
- Off the hot path, readability wins over a micro-optimisation that reads
  worse. A change that trades readability for speed comes with a measurement (a
  benchmark or a timing), not a guess.

## Levels of abstraction

- Code reads top-down like prose, with one level of abstraction per
  function. A high-level function says what happens by calling well-named
  steps; details live one level below. The reader goes deeper only where
  they need to.
- Prefer small functions. A named step used only once is fine when it lets
  the caller read as a list of steps. Extract only when the name says more
  than the code: a wrapper that just renames one line adds a layer for
  nothing.
- Push `if` up and `for` down. The caller decides whether to call a
  function, so a function doesn't open with a check that makes it do
  nothing. A loop over many items goes into the function that handles the
  batch, not around a call per item.

```rust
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

```rust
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
- Write full words, not abbreviations: `tool_call`, not `tc`.
- Conversion methods follow the standard library: `as_` borrows cheaply,
  `to_` copies or allocates, `into_` consumes `self`. The name tells the
  reviewer the cost.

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
- Don't write comments about the change or to the reviewer ("now uses X",
  "fixed", "added for issue 12"): that belongs in the commit message.

```rust
// Good: a fact about the outside world the code depends on
/// The API rejects a reasoning item without `summary`, even an empty one.
summary: Vec<SummaryPart<'a>>,

// Good: a contract the caller can't see in the signature
/// Returns `Err` if the response fails before streaming starts.
/// Later errors arrive in the stream. Dropping the stream cancels the response.
async fn stream<'a>(&'a mut self, model: &str, effort: Effort) -> Result<ModelEvents<'a>, ProviderError>;

// Bad: the name and the types already say this
/// Joins the `output_text` parts, or returns `None` if there are none.
fn assistant_text(content: Vec<api::OutputContent>) -> Option<String>
```

## Errors

- Don't swallow errors. Handle them where you can do something useful;
  otherwise pass them up with context. Silent failures are hard to find.
- Don't hide an error behind a default value, an empty result or a silent
  retry. If a fallback is the right behaviour, make it visible in the code
  and comment why.
- Don't add handling or validation for cases that can't happen. Check data
  at the edge (see Types) and trust the code inside.
- Each module reports failures through its own error type (`ProviderError`,
  `ToolError`). Convert to the caller's error at the module boundary and keep
  the cause. Don't pass errors around as `String`s.
- Error messages are short and lowercase, with no trailing period, so
  nested messages read as one line: `request failed: connection refused`.

## Tests

There are two kinds of tests. Prefer unit tests: they are cheap, and
integration tests are expensive.

- Unit tests sit at the bottom of the file they test, in a
  `#[cfg(test)] mod tests`. They are fast and depend on nothing outside the
  process: no network, files or environment variables. Most tests are unit
  tests, so most logic must be testable without I/O (see Modules).
- Integration tests live in `tests/`. They may use the network, files,
  environment variables and a fake model server. Add one only for
  behaviour a unit test can't check, such as how the agent, a provider and
  the server work together.

- A test reads like a short scenario in domain words. Setup, building data and
  finding things go into helpers, so the reviewer sees what is tested without
  reading how.
- Hide only what doesn't matter for this test. The body still shows everything
  a reader needs to see why the result follows: the inputs that drive it and
  the expected outcome. A helper that hides those makes the test harder to
  read, not easier.
- Test behaviour, not implementation: call the module's functions and check
  what they return or do, not its internal state. A test fails when behaviour breaks, not when code is
  refactored.
- One behaviour per test; the test name states it.
- Test a behaviour once, at the highest interface a unit test can drive
  (`App`, `Timeline`, the agent loop). When a test there covers it, delete
  the test of the same behaviour one level down. Before you delete it, run
  `cargo mutants -f <its file>`: CI checks only the lines a pull request
  changes, so it won't see what the tests stop catching.
- Assert what the behaviour promises, nothing more. Don't pin details the
  test doesn't care about, such as how many files a folder has, the length
  of a list the test doesn't build, or the full text of an error message.
  Adding a file or rewording a message must not break a test. When a test
  loops over what it found, assert that it found something, so it can't
  pass without checking anything.
- Before writing a test, name the change to the code that would make it
  fail. If only a decision can (a blank row, a column, a word, a new kind
  of event), assert the behaviour that depends on the decision instead.
- Wait for a condition, not for a span of time. Wait a fixed time only
  when the code sets it: first wait for the condition, then for that time,
  and say in a comment where the time comes from.
- Make the code pass the test, not the test pass the code. Don't weaken,
  skip or rewrite an existing test to get it green, and don't special-case
  test inputs in the code. If a test looks wrong, say so instead of working
  around it.
- Check `None` or `Err` with an assertion, not with `#[should_panic]`: it
  passes on any panic, including one from another bug. Don't use
  `#[ignore]`: if a test can't pass yet, assert today's behaviour and say
  in a comment why it is wrong.
- Don't add tests for constants, for cases that can't happen, or for code
  that was removed.
- A mutant that `cargo mutants` reports as `MISSED` is a missing test or
  dead code: add a test for the behaviour the mutant broke, or remove the
  code. Skip a mutant only with an entry in `.cargo/mutants.toml` and a
  comment that says why no test can catch it.

```rust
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
  type, `let [a, b] = … else`, `if let`) or return an error. Indexing or
  `unwrap_or_default()` on a value that must exist only hide the same bug.
- Give each branch of a `select!` and each kind of event its own named
  function. A `match` arm calls that function and does not hold another
  `match`. Clippy's `excessive_nesting` skips code inside `select!`, so the
  reviewer checks this by reading.
- Keep files small: one file, one responsibility. Split a file when it does
  more than one thing, not only when it gets long. Long files are hard to
  review. Test files too: split them by the area of behaviour they cover.
- Give new items the narrowest visibility that works: private, `pub(crate)`
  across modules, `pub` only for what other crates, `tests/` or `examples/` use.
  Every `pub` item is more to read and keep stable.
- Fix what clippy reports instead of silencing it. When a lint is wrong for
  one item, put `#[expect(lint, reason = "...")]` on that item, not on the
  module or crate.
- Put `use` items at the top of the file instead of writing long paths in
  the code. Outside test modules, import with `crate::` paths, not
  `super::`.
- Change `Cargo.lock` only for the crate you add or update (`cargo add`,
  `cargo update -p <crate>`), so the reviewer sees just that crate and what it
  pulls in. A bare `cargo update` bumps every dependency.
- Before adding a crate, check what it pulls into `Cargo.lock` and turn
  off the default features you don't use. Say in the commit message why
  the crate is worth what it adds.

## Changing this file

- Add a guideline when an agent makes the same mistake twice.
- Remove a guideline once a tool checks it.
- Remove a guideline when agents follow it without being told, or when it
  leads to noisy or over-applied changes.