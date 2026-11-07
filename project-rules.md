# Project Rules

Rust rules for this project, on top of the coding standards.

## Rust

- When clippy denies `unwrap()` or `expect()`, remove the case that would
  panic instead of moving the panic: restructure so it can't happen (a type,
  `let [a, b] = … else`, `if let`) or return an error. `panic!`,
  `unreachable!`, indexing or `unwrap_or_default()` on a value that must exist
  only hide the same bug.
- Handle every `Result` with `?` or a `match`. `let _ =` drops the error
  without a trace; keep it for best-effort cleanup.
- In a `match` on our own enums, list every variant, so adding a variant
  breaks the build at each place that must handle it. A `_` arm is fine for
  other crates' enums and for strings.
- Once a file is past ~800 lines, put new functionality in a new module next
  to it: long files are hard to review.
- Give new items the narrowest visibility that works: private, `pub(crate)`
  across modules, `pub` only for what other crates, `tests/` or `examples/` use.
  Every `pub` item is more to read and keep stable.
- Put `#[allow]` on the smallest item that needs it. Delete code that clippy
  reports as dead or unused.
- Change `Cargo.lock` only for the crate you add or update (`cargo add`,
  `cargo update -p <crate>`), so the reviewer sees just that crate and what it
  pulls in. A bare `cargo update` bumps every dependency.
