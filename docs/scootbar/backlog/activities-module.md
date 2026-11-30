---
title: "Activities: in-progress work as an app-colored ring in the bar's center slot"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Activities: in-progress work as an app-colored ring in the bar's center slot

Filed 2026-11-29 with the shared app color (design-push item 2u, item 5).
Serves **daily-drive**: running work takes a few pixels of the bar, not a
card, and **computer use**: an agent's build shows where the user already
looks.

## The gap

A notification with a `value` hint (a build, a test run, a download) is a
full card while it runs (`crates/scootnotify/src/view/layout.rs`, the
progress bar). Most of that time nothing needs reading: the user wants to
know that it is running and when it is done. The bar has no module for it,
and the default bar layout reserves a centered "what is happening now" slot
that is empty today.

## What to do

An `activities` module for the bar's center slot. Each in-progress
notification (latest update carries `value`) draws as a small ring in its
app's color (`scootui::app_color`), filled to the value, with the app's
letter or icon inside. When the update without `value` arrives (the
result), the ring goes and a normal card appears. Recording and timers can
join later as other activity kinds.

- The data arrives over scootnotify's existing bar feed
  (`crates/scootnotify/src/feed.rs`): add the in-progress set (id, app,
  value) to what the feed pushes, so the bar does no D-Bus work.
- scootnotify keeps the card hidden while its ring shows, and shows it if
  the bar is not running (no feed client), so nothing is ever lost.
- Empty when idle: the module draws nothing and costs nothing.
- Hover shows the summary as a tooltip; a click opens the card.
- Pins: at most N rings (overflow as "+k"), a `value` outside 0 to 100
  clamped, an update storm (one repaint per frame at most), the feed going
  away mid-activity.

Relates to `notify-capsules` (the same idea drawn on the stack instead of
the bar); pick one presentation before building both.

## Not in this ticket

Activities that are not notifications (a timer the bar runs itself), and
per-activity actions in the ring.
