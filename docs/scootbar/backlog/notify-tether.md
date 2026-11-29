---
title: "Notification tether: a column map on each card, the source lit"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Notification tether: a column map on each card, the source lit

Filed 2026-11-29 from the notification thesis
(`dev/design/notification-thesis.md`, Decision: Wash). Serves **computer
use** and **daily-drive**: where a card came from, visible before the click.

## The gap

The Wash card goes to its source window on a click, but nothing on the card
shows where that window is. The user liked the tether sketch (a small map of
the workspace's columns under the card, the source column lit in the app's
color, clickable) and did not choose it for this round.

## What to do

Draw the map from the card's `source` (window and column, found at
arrival) and scoot's column count; a click on it is the same "go". Match
the bar minimap's colors (see `notify-origin-minimap`). Show it only on
hover, or only when the source is off screen, so it does not add a row to
every card.

## Not in this ticket

The minimap marker in the bar itself (`notify-origin-minimap`).
