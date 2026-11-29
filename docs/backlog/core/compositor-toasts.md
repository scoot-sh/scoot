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
