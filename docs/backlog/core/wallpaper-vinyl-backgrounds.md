---
title: "Vinyl backgrounds: a close-up record and a groove-texture wallpaper"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Vinyl backgrounds: a close-up record and a groove-texture wallpaper

Filed 2026-12-01. Serves **daily-drive**. From the user, 2026-12-01: "Or a vinyl looking background etc".

## The gap

The `grooves` shader program (#1035) draws a record as a sun. The user also wants wallpapers that are themselves vinyl.

## What to do

- A close-up record: a huge disc off one edge, its grooves and sheen filling most of the frame, the label in the focus third.
- A calmer groove-texture fill with no label or edge.
- Extend `grooves` if the scissor, cost and alias checks hold with off-canvas centres and large `r`; add a new program only if they don't.
- Judge each against a look's current wallpaper and ship it as the default if it wins.
