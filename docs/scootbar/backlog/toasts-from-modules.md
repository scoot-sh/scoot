---
title: "Toasts emerge from the bar module they belong to"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Toasts emerge from the bar module they belong to

Filed 2026-11-29 with the shared surface tokens (design-push item 2u,
item 6). Serves **daily-drive**: a volume or battery change reads as the
module answering, not as a new window appearing.

## The gap

A volume or brightness change shows an on-screen display
(`docs/backlog/resolved/desktop-audio-osd-done.md`) that appears on its
own, away from the bar module that shows the same value. The compositor
toasts entry (`docs/backlog/core/compositor-toasts.md`) has no origin
either. Nothing ties the toast to the module it is about.

## What to do

A toast that belongs to a bar module grows out of that module: volume from
`volume`, battery from `battery`, brightness from `brightness`. It enters
from the module's rect on the bar edge, uses the shared surface tokens
(`scootui::surface`: radius, pad, the state ladder, the frosted backdrop
token once the blur path exists) and collapses back into the module.

- Needs each module's rect per output: the same module-geometry IPC the
  bell glide uses (design-push item 2u, PR B), so one geometry reply
  serves both.
- Without a bar (or with the module not placed), the toast enters from its
  usual corner.
- Pins: the module moving or vanishing mid-toast (a hotplug, a reload),
  reduced motion (`docs/backlog/core/reduced-motion.md`), several toasts in
  a row (one surface, retargeted, not a stack).

## Not in this ticket

Toasts for apps without a bar module.

## Status (2026-12-01)

Not started; follows [compositor-toasts](../../backlog/core/compositor-toasts.md),
which provides the toast surface this entry gives an origin to. The frosted
backdrop token it names is real since PR #1063 (`scootui::frost`).
