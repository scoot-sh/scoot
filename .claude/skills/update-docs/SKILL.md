---
name: update-docs
description: Rewrite or review user-facing documentation (README, guides, runbooks) so it serves readers rather than reviewers. Use when a doc has grown long, mixes audiences, reads defensively, or when asked to make docs concise, helpful, or user-aimed. Also use before writing a new user-facing doc, to avoid the same drift.
---

# Writing docs for readers, not reviewers

Docs written alongside the code drift into a conformance record: every
feature arrives with evidence it was done, every limit with a defense.
Readers don't arrive suspicious; they arrive with a question.

## 1. One audience per file

Name the audiences before editing. Here they are usually end users (can I
run and configure this?), integrators (will my client or toolkit work?) and
automation authors (what exactly will the API refuse?). Give the file to
one of them and link the rest out. A README belongs to users, and changes
only when what scoot is or does changes. Write plainly; history and
internals go in `dev/` or the PR.

## 2. Cut defensive constructions

"Deliberate, not an oversight", "a refusal, not a stub", "this is
intentional", "not a limitation, a design choice". Stating the behavior
plainly is the confidence. If a limit needs a reason, one clause next to
it.

## 3. Evidence goes in the PR, not the doc

Measurements, settle times and sampled counters are evidence for a
reviewer. Resource bounds (fd ceilings, buffer caps) belong with
integrators and automation authors: move them, don't delete them. Links to
resolved tickets and PR archaeology tell the reader they are assumed to be
working *on* the project, not *with* it; a user doc has almost none.

## 4. Enumerating prose becomes a table

More than about four items of the same kind in a sentence (protocols,
flags, keybindings, formats, feature states) wants a table with columns
that earn their place.

## 5. Relocate, never drop

Every config option, keybinding, CLI flag and IPC request stays documented
on the site (`CLAUDE.md`). Before finishing, diff the set of documented
options, flags, keys and commands between the old file and the new file
plus its references, and report that check.

## 6. Add what is missing

- A real screenshot from the running software when the claim is visual.
- The credibility line ("daily-driven on real hardware") near the top.
- Why someone already using the obvious alternative would switch.
- A short "not yet" list near the top.

## 7. Check claims against HEAD

Verify limitations, versions, flag names and defaults against the current
code, not memory or the task brief. A rewrite that keeps a stale claim
makes it look freshly checked; "not yet" lists go stale first.

## Checklist

- [ ] One audience owns the file
- [ ] Defensive constructions gone
- [ ] Measurements, bounds and ticket links relocated
- [ ] Enumerating prose turned into tables
- [ ] Documented options, flags and commands diffed old vs new
- [ ] A screenshot or diagram if the claim is visual
- [ ] Every internal link resolves
