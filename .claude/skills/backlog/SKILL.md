---
name: backlog
description: List, read, file, edit, claim and close scoot backlog issues in Linear (team YAC, App label `scoot`) with the Linear MCP server. Use when asked what is left, what to pick next, what is blocked, to file or triage a ticket, or to record that something landed.
---

# Working the backlog

The backlog lives in Linear, team **YAC**. Every scoot issue has the App label
`scoot` and one **Component** label: `compositor`, `scootbar` or `scootbg`.
Work that is moving sits in a project named `scoot: …`; everything else waits
in the **Backlog** status with no project. Plans, specs, the roadmap,
milestone write-ups, research and spike records are Linear docs under the
[scoot](https://linear.app/yackey-labs/document/scoot-c973b50a80c4) doc.

Use the Linear MCP server's tools (`list_issues`, `get_issue`, `save_issue`,
`list_comments`, `save_comment`, `list_projects`, `get_document`). Don't keep
backlog state in the repo.

## Look

- Everything open: `list_issues` with team `YAC`, label `scoot`, and the open
  statuses (Backlog, Todo, In Progress, In Review).
- One component: add the label `scootbar`, `scootbg` or `compositor`.
- What to pick up: status Todo in a `scoot:` project, unassigned, and not
  blocked (no open "blocked by" relation).
- What is blocked: issues with an open "blocked by" relation. Real-world
  blockers (hardware, a maintainer decision) are stated at the top of the
  description as *Blocked on: …*.
- Read one: `get_issue`, then `list_comments` for its discussion.

Pick by `CLAUDE.md`'s framing: computer use and daily-driving both count, and
the case for an item should say which it serves.

## Claim before you work (agent swarms)

Assign the issue to yourself and move it to **In Progress** before starting;
that is the claim, and everyone sees it at once. Check first that nobody else
holds it (an assignee, or In Progress with recent activity). Add a comment
naming your agent and branch. If you stop without finishing, unassign it,
move it back to Todo and comment on where you left it.

A claim is advisory, not a lock on files. Follow `CLAUDE.md`: each concurrent
agent works in its **own git worktree** with its **own `CARGO_TARGET_DIR`**,
and does not run branch-mutating git commands in a shared checkout.

A swarm loop, per agent: pick an issue → claim it → read it and its linked
docs → worktree and branch → implement through the full cycle → review → PR
(link the issue in the PR body) → after it merges, close the issue.

## File

`save_issue` with team `YAC`, labels `scoot` and the right Component, a
priority, and the project if the work belongs to one (otherwise status
Backlog). The description says what is wrong with evidence, what to do and
what is out of scope. Check the claims against the code before writing them;
entries here have been wrong before. Search with `list_issues` first so you
don't file a duplicate. Record "blocked by" as an issue relation, not prose,
when the blocker is another issue.

## Close

When the PR merges, move the issue to **Done**; Linear stamps the date it
landed. Add a comment with what landed, the evidence and the PR link. Don't
rewrite the diagnosis history in the description.

## Cite

Code comments, commits and docs cite an issue or doc by its Linear URL
(`https://linear.app/yackey-labs/issue/YAC-123`), never by a repo path.
