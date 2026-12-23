# Issue tracker: GitHub

Issues and specs for this repo live as GitHub issues. Use the GitHub MCP tools (`mcp__github__*`) for all operations. Always pass `owner: abryndza` and `repo: homonto`.

## Conventions

- **Create an issue**: `issue_write` with `method: create`, `title`, `body`, `labels`.
- **Read an issue**: `issue_read` with `method: get`. Other methods: `get_comments`, `get_labels`, `get_sub_issues`, `get_parent`.
- **List issues**: `list_issues` with `state` and `labels` filters. Pass `fields` (for example `number`, `title`, `labels`) to drop the large `body`.
- **Make an issue a sub-issue of a parent**: `issue_write` with `method: create` and `parent_issue_number`. For an existing issue use `sub_issue_write` with `method: add`, `issue_number` = parent and `sub_issue_id` = the child's database id (not its number; `issue_read` `get` returns it).
- **Blocking**: the GitHub MCP has no tool for native issue dependencies, so a ticket lists its blockers in a `## Blocked by` section of its body, one `#<n>` per line, or "None (can start immediately)". A ticket is unblocked when every listed issue is closed (check with `issue_read` `get`). The user may add native edges later in the GitHub UI.
- **Comment on an issue**: `add_issue_comment`.
- **Apply / remove labels**: `issue_write` with `method: update` and `labels`. It replaces the whole label set, so read the current labels first and send them all.
- **Close**: post the explanation with `add_issue_comment`, then `issue_write` with `method: update`, `state: closed` and `state_reason`. Close sub-issues one by one first and the parent last, only after every sub-issue closed.

## Pull requests as a triage surface

**PRs as a request surface: no.** _(Set to `yes` if this repo treats external PRs as feature requests; `/triage` reads this flag.)_

When set to `yes`, PRs run through the same labels and states as issues. Read a PR with `pull_request_read`; comment with `add_issue_comment` (pass the PR number).

GitHub shares one number space across issues and PRs, so a bare `#42` may be either: try `issue_read` first, then `pull_request_read`.

## When a skill says "publish to the issue tracker"

Create a GitHub issue.

## When a skill says "fetch the relevant ticket"

Read it as in **Read an issue** above, with `get` and `get_comments`.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a single issue with **child** issues as tickets.

- **Map**: a single issue labelled `wayfinder:map`, holding the Notes / Decisions-so-far / Fog body.
- **Child ticket**: a sub-issue of the map (see **Make an issue a sub-issue of a parent**). Labels: `wayfinder:<type>` (`research`/`prototype`/`grilling`/`task`). Once claimed, the ticket is assigned to the driving dev.
- **Blocking**: see **Blocking** under Conventions.
- **Frontier query**: list the map's open children (`issue_read` `get_sub_issues`), drop any with an open blocker (an open issue in its `Blocked by` section) or an assignee; first in map order wins.
- **Claim**: `issue_write` with `method: update` and `assignees` set to the driving dev, as the session's first write.
- **Resolve**: `add_issue_comment` with the answer, then close the ticket, then append a context pointer (gist + link) to the map's Decisions-so-far.

## GitHub Projects (kanban)

The user runs the kanban by hand in GitHub Projects. The agent does not touch it.

- **Statuses**: `Idea`, `Todo`, `In progress`, `In review`, `Done`.
- Cards are plain issues from the repo. New issues land on the board through the Auto-add workflow.
- Label (`needs-grilling`, `ready-for-agent`) describes task readiness. Status is a separate thing.
