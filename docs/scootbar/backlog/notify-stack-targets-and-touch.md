---
title: "Notification stack: hit rectangles over IPC, touch input, slide-to-dismiss"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Notification stack: hit rectangles over IPC, touch input, slide-to-dismiss

Filed 2026-11-29 from the Wash card (`dev/design/notification-thesis.md`).
Serves **computer use** (an agent aiming at a card's close button) and
**daily-drive** (touch screens).

## The gap

- The cards' rectangles (the card, its close button, its buttons) are not
  over IPC: an agent can `msg go`, `msg dismiss` and `msg invoke` by id,
  but cannot aim the pointer at a target the way `msg center` lets it aim at
  the center's rows.
- The stack reads pointer input only (`wl_pointer`); it binds no
  `wl_touch`, so a tap does nothing, and the close button, shown on hover,
  has no always-visible state for touch.
- Slide-to-dismiss (drag a card toward the edge, release past about 35% or
  with a flick) was asked for and then dropped from the Wash PR: the
  dismiss slide is an animation there, not a gesture.

## What to do

- `msg stack`: each card's rectangles, surface-local and output-global, as
  `msg center` reports its rows (`control/global.rs`).
- Bind `wl_touch` on the seat: a tap is a left click; with a touch-capable
  seat, draw the close button always.
- The drag gesture, if wanted: an implicit grab keeps motion flowing while
  the button is held; touchpad two-finger swipes arrive as `wl_pointer` axis
  events with `axis_source = finger` and `axis_stop`.

## Not in this ticket

The notification center's rows (design-push item 2c).
