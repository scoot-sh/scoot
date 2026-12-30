---
name: backlog
description: List, read, file, edit, claim and close scoot backlog issues in Linear (team YAC, App label `scoot`) with the Linear MCP server. Use when asked what is left, what to pick next, what is blocked, to file or triage a ticket, or to record that something landed.
---

# Working the backlog

The backlog lives in Linear, team **YAC**. Every scoot issue has the App label
`scoot`. The **Component** group has three labels, `compositor`, `scootbar` and
`scootbg`; use one when it fits. The other programs (`scootgreet`, `scootlock`,
`scootnotify`, `scootctl` and so on) have none: start the title with the
program's name, such as `scootgreet: …`.
Active work sits in a project named `scoot: …`; everything else waits in the
**Backlog** status with no project. Plans, specs, the roadmap,
milestone write-ups, research and spike records are Linear docs under the
[scoot](https://linear.app/yackey-labs/document/scoot-c973b50a80c4) doc.

Use the Linear MCP server's tools: `ListIssues`, `ListProjects`,
`SearchEntities`, `RetrieveEntities` (issues, projects and docs, by id or URL),
`CreateIssue`, `UpdateIssue` and `PostComment`. Their names start with
`mcp__Linear__` or `mcp__claude_ai_Linear__`, and they may have to be loaded
with `ToolSearch` first. If a field or a filter is refused,
`DescribeEntityTypes` lists the right ones. Don't keep backlog state in the repo.

## Look

- Everything open: `ListIssues` with the view `{"type": "All"}` and the filter
  `{"labels": {"$any": ["scoot"]}, "status": {"$is": ["Backlog", "Todo", "In Progress", "In Review"]}}`.
  A team in a filter has to be an id, not `YAC`; the label is enough. It
  returns 25 issues, 50 at most: page with `skip` while `hasMore` is true.
- One program: for `compositor`, `scootbar` and `scootbg`, use the label and
  search the titles too, because many issues have no Component. For any other
  program, search the titles.
- What to pick up: status Todo in a `scoot:` project, unassigned, and not
  blocked (no open "blocked by" relation).
- What is blocked: issues with an open "blocked by" relation. No filter finds
  these: add `relations` to `select` and look through the results. Real-world
  blockers (hardware, a maintainer decision) are stated at the top of the
  description as *Blocked on: …*.
- Read one: `RetrieveEntities` with `selectByType` for the Issue fields
  `description`, `comments`, `relations` and `project`. Without it you get only
  a summary.

Pick by `CLAUDE.md`'s framing: computer use and daily-driving both count, and
the case for an item should say which it serves.

## Claim before you work (agent swarms)

Assign the issue to yourself and move it to **In Progress** before starting;
that is the claim, and everyone sees it at once. Check first that nobody else
holds it (an assignee, or In Progress with recent activity). Add a comment
naming your agent and branch. If you stop without finishing, unassign it,
move it back to Todo and comment on where you left it.

A claim is advisory, not a lock on files: each agent still works in its own
worktree (`CLAUDE.md`). Link the issue in
the PR body.

## File

`CreateIssue` with team `YAC`, label `scoot`, a Component label if
one fits, a priority, and the project if the work belongs to one (otherwise status
Backlog). The description says what is wrong with evidence, what to do and
what is out of scope. Check the claims against the code before writing them;
entries here have been wrong before. Search with `SearchEntities` first so you
don't file a duplicate. Record "blocked by" as an issue relation, not prose,
when the blocker is another issue. A team goes in by key, labels and statuses
by name; an assignee, a project, a related issue, and the issue that
`UpdateIssue` changes go in by id.

## Close

When the PR merges, move the issue to **Done**; Linear stamps the date it
landed. Add a comment with what landed, the evidence and the PR link. Don't
rewrite the diagnosis history in the description.

## Cite

Code comments, commits and docs cite an issue or doc by its Linear URL
(`https://linear.app/yackey-labs/issue/YAC-123`), never by a repo path.
