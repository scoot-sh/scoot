---
title: "Notification cards enter from and collapse into the bar's bell"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Notification cards enter from and collapse into the bar's bell

Filed 2026-11-29 from the notification thesis
(`dev/design/notification-thesis.md`). Serves **daily-drive** (polish).

## The gap

Cards slide in from the stack's side and expire in place. The center opens
from the bell, but a card's exit does not show that it went to the center,
so "nothing is lost on timeout" is true but not visible.

## What to do

On expiry, a card shrinks toward the bar's bell (its rectangle is in the bar
feed) and the bell's count ticks up as it lands. Entry from the bell is the
mirror. Driven by the existing motion layers (`view/motion.rs`), frame
callbacks only while moving, none at rest; `motion = "none"` and reduced
motion skip it.

## Progress

The exit landed on 2026-11-30 (item 2u): an expired card shrinks and
fades toward the bell, under its position at the stack surface's edge
(the surface clips anything past it), when the bar reports the bell on the
stack's output and edge (`scootnotify/src/view/stow.rs`, `Exit::Stow` in
`view/motion.rs`); and the bell's badge takes the arriving app's color
for 2 s. What is left: the entry from the bell, the count ticking up as the card
lands rather than when it expires, and reaching the bell itself (a
surface that spans the bar, or a compositor-side animation).

## Not in this ticket

Motion across outputs (a bell on another output than the stack).
