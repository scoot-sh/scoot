---
title: "Re-shoot the site look screenshots after the per-look wallpaper composition"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Re-shoot the site look screenshots after the per-look wallpaper composition

Filed 2026-11-30. Serves **daily-drive**: the Theming page and the site's
home are where someone picks a look, and they should show what the look ships.

## The gap

PR #1015 gave each wallpaper scene a `composition` and moved three shipped
looks' subjects: frostline and sumi to the left third, nocturne to the
middle. Their WebPs (`looks/<name>/wallpaper.webp`) were re-baked, but the
site's screenshots of those looks are native scoot captures and still show
the old right-third composition:

- `site/src/assets/frostline-preview.webp`, `sumi-preview.webp`,
  `nocturne-preview.webp` (the Theming page's table)
- `site/public/looks/frostline-480.webp`, `sumi-480.webp`,
  `nocturne-480.webp` (the home page's look strip)

afterglow, linen, hearth, graphite and matte-ink render the same pixels as
before, so their captures are still current.

## What to do

Re-shoot the six files the same way the originals were made (headless scoot,
the look's example desktop, `scoot msg screenshot`, then WebP at the
committed sizes: 1280x720 previews, 480x270 thumbs). Check the alt text still
describes the image (the subject is now covered by the two terminal columns
on frostline and sumi, and the moon on nocturne). Update NOTICE only if the
file list changes.

## Not in this ticket

Changing any look's composition; the lab previews (already posted on #1015).
