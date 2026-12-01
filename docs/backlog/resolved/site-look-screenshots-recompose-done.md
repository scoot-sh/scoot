---
title: "Re-shoot the site look screenshots after the per-look wallpaper composition"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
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
committed sizes: 1280x720 previews, 480x270 thumbs). Rewrite the alt text of all three in `site/src/content/docs/scoot/theming.md`
and `site/src/content/docs/index.md` to describe the new images: on the
two-column desktop, frostline's peak and cabin and sumi's sun and pagoda sit
behind the terminal columns (frostline's moon and sumi's pine show in the open
third), and nocturne's moon now sits right of center over a centered peak. Update NOTICE only if the
file list changes.

## Not in this ticket

Changing any look's composition; the lab previews (already posted on #1015).

## Resolution (2026-12-01, PR #1026)

Re-shot all eight looks (sixteen files) with `scripts/look-preview-shot.sh`,
which records the rig the originals came from (it was never committed;
`site/README.md` "Look screenshots" points at it): headless scoot at
1920x1080, `scoot look apply`, `docs/examples/LOOK/` copied where the
Theming page says, two 1/3 foot columns of staged text, the example bar with
its symbols fallback font, one scootnotify card, `scoot msg screenshot`,
then WebP at 1280x720 (q82) and 480x270 (q80). A first afterglow re-shot
matched the committed one in framing, windows and bar (open-third wallpaper
patch: mean difference 2.06/255, WebP noise); what differed was the 12 px
gap from #1016 and the newer card and bar chrome. That chrome drift is why
the other five (afterglow, linen, hearth, graphite, matte-ink) were re-shot
too, beyond the ticket's six: the table and the home strip now all show
current chrome. The alts of frostline, sumi and nocturne in `theming.md` and
`index.md` describe the new pictures; the other five alts still match theirs.
The afterglow desktop shot (`site/src/assets/afterglow-desktop.webp` and
`docs/assets/afterglow-desktop.webp`, 1920x1080, `cwebp -q 90 -m 6 -sns 0 -f 0
-segments 2` so its swatches do not smear) comes from the same
afterglow capture; its alts in `index.md` and `README.md` still match.
NOTICE unchanged (same file list). The rig cleans up on Ctrl-C under dash,
pins the locale and computes the clock offset in seconds; re-running it
from the rebased head gave byte-identical PNGs for all eight looks.
