---
title: "Bar minimap marks the column a notification came from"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Bar minimap marks the column a notification came from

Filed 2026-11-29 from the notification thesis
(`dev/design/notification-thesis.md`); widened the same day by design-push
item 2u (item 4) to keyboard focus and a named message. Serves
**daily-drive** and **computer use**: it shows where a card's source lives
before the click.

## The gap

scootnotify maps a card to its source window (sender pid ancestry or app
id, over scoot's `windows` reply) and focuses it on a body click. The
bar's minimap (`crates/scootbar/src/modules/minimap`) does not know about
it, so nothing on screen says which column a card points at until it is
clicked.

## What to do

While a card is hovered, or focused from the keyboard (a card through
`msg` binds, a row in the notification center), the bar's minimap
highlights the source column in the card's app color
(`scootui::app_color`, the same color the card's tile and wash carry).

- A small scootnotify-to-scootbar message, `highlight-window` with the
  source window id (or none to clear), over the existing bar feed
  (`crates/scootnotify/src/feed.rs`). The minimap already has the column
  list and each column's focused window id from scoot's `columns` event.
- Cleared when the pointer leaves the card, the card closes, the center
  closes, or the feed reconnects.
- A window on another workspace or output: no highlight (see below).

## Not in this ticket

A marker without hover or focus (every card's column at once) and
cross-workspace markers.
