---
title: "Notification capsules: in-progress work as a pill with a ring"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Notification capsules: in-progress work as a pill with a ring

Filed 2026-11-29 from the notification thesis
(`dev/design/notification-thesis.md`, Decision: Wash). Serves
**daily-drive**: running work takes one line, finished news a card.

## The gap

A card with a `value` hint (a build, a download) takes a full card while it
runs. The capsules sketch draws it as a small pill with a progress ring and
grows it into the full card when the update without `value` arrives (the
result). Liked, not chosen for this round.

## What to do

A capsule layout for cards whose latest update carries `value`; the
morph to a card on the update that drops it, on the existing motion layers.
Without progress hints a card stays a card.

## Not in this ticket

Grouping several capsules into one row.
