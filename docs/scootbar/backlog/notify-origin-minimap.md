---
title: "Bar minimap marks the column a notification came from"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Bar minimap marks the column a notification came from

Filed 2026-11-29 from the notification thesis
(`dev/design/notification-thesis.md`). Serves **daily-drive** and
**computer use**: it shows where a card's source lives before the click.

## The gap

scootnotify now maps a card to its source window (sender pid ancestry or
app id, over scoot's `windows` reply) and focuses it on a body click. The
bar's minimap (`crates/scootbar/src/modules/minimap`) does not know about
it, so nothing on screen says which column a card points at until it is
clicked.

## What to do

While a card is hovered, the bar's minimap draws a marker (the card's app
accent) on the source column. The source window id travels over the
existing bar feed (a hovered-card event carrying the window id); the
minimap already has the column list.

## Not in this ticket

A marker without hover (every card's column at once) and cross-workspace
markers.
