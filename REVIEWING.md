# Reviewing

How to review a change in this repo and what to do with the findings.
`CODING_STANDARDS.md` says what the code should be like; this file says
how to judge a diff against it. Cite its rules instead of restating them.

## What counts as a finding

Report a finding only when you can name its cost: a bug, a reader who
would misread the code or have to stop and work it out, a broken rule
from `CODING_STANDARDS.md`, or code that repeats something that already
exists. No cost, no finding. Matters of taste (a name you like better,
ordering, one equivalent form over another) are not findings: a reviewer
always finds something, and acting on every nit adds layers.

Each finding has one level:

- **Must fix**: a bug, a worse complexity than the task needs, work on
  the hot path that grows with the conversation, blocking in async code,
  or a broken rule from `CODING_STANDARDS.md` that you judge serious
  enough to block the merge.
- **Should fix**: any other broken rule (a needless clone or allocation
  included), or a smell with a concrete cost.
- **Escalate**: the fix needs a design change (moving a module boundary,
  changing an interface used outside its module, adding a module or a
  trait), or the diff adds behaviour the spec didn't ask for. Don't
  propose a fix. Describe the problem and the trade-off in one or two
  sentences for the human.

A bug is never a matter of taste; the limits above don't apply to bugs.

## Order

Review top-down and spend the most attention at the top: a finding there
often makes the ones below moot.

1. Architecture: dependency direction, which module the code lives in,
   new `pub` items, wire types leaking out, seams (`Provider`, `ToolCall`)
   used rather than bypassed, module root files.
2. Efficient Rust: the cost fits the job. Clones and allocations the code
   doesn't need, work repeated that could be kept, a worse complexity than
   the task needs (a linear scan where a map or a binary search fits, a
   quadratic loop), anything on the hot path that grows with the
   conversation (see Performance).
3. Spec: what's missing, what wasn't asked for.
4. New abstractions: every new type, trait, module or parameter is used
   now.
5. Duplication: search the whole repo, not only the diff, for a helper or
   type that already does this. The diff alone can't show it.
6. Tests: through the public interface, not weakened, the inputs and the
   outcome visible in the body.
7. Types, errors, names, comments, blocks.

## Code smells

The Fowler smell baseline applies, with these overrides:

- Repeated Switches: an exhaustive `match` on our own enum in several
  places is intended (see Rust), not a smell.
- Middle Man: a named step used once, so the caller reads as a list of
  steps, is fine (see Levels of abstraction).

## Writing a finding

`path:line` · level · the rule (section of `CODING_STANDARDS.md`) or the
smell · the cost in one sentence · the fix in one sentence.

Group findings by level, Must fix first. A finding that repeats lists all
its places once instead of being reported per place.

## Proposing a fix

- Propose the smallest fix that removes the cost. Don't propose a new
  abstraction; extending a helper that already exists, including a test
  helper, is fine. If only a new abstraction would fix it, the finding
  is Escalate.
- Don't report old code that doesn't follow the standards unless the
  diff already changes those lines.

## When the human review finds more

A finding from the human review that this process missed is a gap here
or in `CODING_STANDARDS.md`. Add a rule when the same kind of finding
comes up twice.
