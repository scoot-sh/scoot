---
title: "App colors: name Flatpak ids in KNOWN_HUES"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# App colors: name Flatpak ids in KNOWN_HUES

Filed 2026-11-30 from item 2u. Serves **daily-drive** (polish).

## The gap

`scoot_look::app_color::app_key` keys a reverse-DNS id on its last segment,
so `com.spotify.Client` keys as `Client` and `org.telegram.desktop` as
`desktop`: generic words that hash to arbitrary hues instead of the
brand hue the table gives `spotify` or `telegram`.

## What to do

Look up the whole lowercased id in `KNOWN_HUES` before the key, and add
the common Flatpak ids whose last segment is generic (`com.spotify.Client`,
`org.telegram.desktop`, `com.discordapp.Discord` keys fine already). Keep
the lab twin (`lab/src/tokens/app-color.ts`) and its pins in step.

## Not in this ticket

Reading an app's color from its icon.
