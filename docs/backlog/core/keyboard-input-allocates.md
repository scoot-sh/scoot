---
title: "Smithay's KeyboardHandle::input allocates on every key press"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Smithay's KeyboardHandle::input allocates on every key press

Filed 2026-12-01 from the #1033 (window switcher) review round. Serves **daily-drive**: CLAUDE.md asks for no heap allocation on the input path, and every key press goes through this one.

## The gap

When profiling `subscribed_steps_and_opens_allocate_nothing` for #1033, the implementer found 1–2 heap allocations per key press inside Smithay's `KeyboardHandle::input` (fork rev `b65cbc5f`). They happen before scoot's filter closure runs, so no change on scoot's side can remove them. The switcher's tests pin that a subscribed Tab step allocates exactly what an unbound key press does, so this is the floor they measure against.

## What to do

- Find the allocation in the pinned fork's `input/keyboard/mod.rs`. A `Vec` of pressed keys or the xkb state update are the likely sources.
- Measure the cost per key with the headless key-dispatch bench (`compositor/headless/bench`).
- If it is worth removing, follow CLAUDE.md's fork policy: first say why a scoot-side alternative cannot work, then carry the fewest commits.

## Not in this ticket

Allocations inside scoot's own key path. Those are already pinned to zero.
