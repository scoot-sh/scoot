---
title: "Notification center: a keyboard open's layout ask can delay the bar's count after a bar restart"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Notification center: a keyboard open's layout ask can delay the bar's count after a bar restart

Filed 2026-12-01 (PR #1024 second review). Serves **daily-drive**: the bar's bell count must not go stale.

## The gap

In `crates/scootnotify/src/feed.rs`, `ask_layout` and `retry` interact badly:

1. The bar is killed, so a count push is owed and the inotify watch is armed.
2. The bar restarts and binds its socket.
3. In the same turn, or the one before the watch event is handled, the user opens the center from the keyboard.
4. `ask_layout` reaches the new socket and leaves a layout-only request in flight.
5. `service(watch_fired = true)` then calls `retry`, which clears the watch event and returns early because a request is in flight.
6. A layout-only request carries no count, so the bar shows a stale count or its placeholder until the next notification change.

The window is milliseconds wide.

## What to do

When a push is owed, `ask_layout` should start the full push instead, since a placed push already asks for the layout. Alternatively, a layout-only request should not block `retry`. Pin it with a feed unit test: owed push, watch fired, `ask_layout` called first.

## Not in this ticket

Polling the bar's layout while the panel is open (no polling, by design).
