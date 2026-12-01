---
title: "Compositor toasts for scoot's own actions"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Compositor toasts for scoot's own actions

Filed 2026-11-29 (user-approved; queued under "Later" in `dev/handoff/2026-11-29-design-push.md`). Serves **daily-drive**.

## The gap

When scoot itself does something the user asked for (screenshot copied,
config or layout saved, a reload that found errors, clipboard copied), there
is no brief, in-place confirmation. Routing these through the notification
server would fill the notification center with noise.

## What to do

- Brief, history-free feedback for scoot's own actions. Toasts never enter
  the notification center and never steal focus.
- Visually kin to scootnotify's notification card (the "Wash" design from
  the notification-thesis PR; same surface tokens, same app/source color
  language) but recognizably distinct, so a toast never
  reads as a notification.
- Fully configurable: global on/off, per-event enable/disable, position and
  duration.
- Workspace switches do **not** toast by default: they are too frequent, and
  the bar already shows the workspace.
- Later idea (unify backlog): toasts emerge from their bar module (volume
  from volume, battery from battery).
- Absorbs the optional "look changed" toast floated in
  [scootnotify](../../scootbar/backlog/scootnotify.md) (scoot's `look`
  event).
- Usual bar: 0 idle wakeups, no per-frame allocation, reduced motion
  respected, lab and native land together.

## Status (2026-12-01)

Not started: the session that claimed it spent its window on
`frosted-backdrops` (PR #1063). Design decided, ready to implement:

- scoot emits a `toast` IPC event kind (additive protocol bump) for its own
  actions: screenshot copied, config or layout saved, reload with errors,
  clipboard copied, look changed. Per-event enable/disable, position and
  duration live in scoot's config; workspace switches are off by default.
- scootnotify subscribes and presents toasts with its card presentation
  only (deck, pause on hover, the frosted fill via `scootui::frost`), never
  its semantics: no history, no center, no DND gate, no focus.
- Styled kin to the card but distinct (no app tile; a source glyph and the
  shorter single-line layout), lab mocks and fidelity in the same PR.
