---
title: "Frosted notification backdrops: card, center and toasts over a preblurred wallpaper"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Frosted notification backdrops: card, center and toasts over a preblurred wallpaper

Filed 2026-11-29 at the user's request. Serves **daily-drive**: the glass
looks (Frostline and anything translucent) want their notifications to read as
part of the same material as the bar and the picker.

## The gap

scootnotify's cards and center draw an opaque (or flat-translucent) fill
over whatever is behind them. With `opacity < 1` the wallpaper and windows
show through sharp, which hurts legibility; with `opacity = 1` the glass looks
lose their material. scootbg already blurs each output's wallpaper once for
the lock screen (`crates/scootbg/src/lockblur.rs`), and
`dev/design/scootui-polish-gaps.md` §3.1 (`wallpaper-preblur`) plans the
same baked backdrop for the bar.

## What to do

One shared blur path that serves the notification card, the notification
center, toasts, the wallpaper/look picker's backdrop (design-push item 6) and
window glass (item 7). Build it with whichever of those lands first.

- **CPU/pixman tier: preblur, never per-frame blur of live content.** Blur the
  wallpaper once per output and per look change (like `lockblur`), hand the
  baked image to the shell apps, and paint the card's region of it under a
  translucent fill. Per frame this costs one blit per card, less than a
  translucent fill over live content.
- **GPU tier** may blur live content only if benchmarked cheap (raw numbers
  before/after, CPU and frame time).
- **Per look, user-overridable, off-able**: on/off, fill opacity and blur
  strength as look tokens with a notify.toml override; `off` is the opaque
  card of today.
- **Legibility by measured contrast**: the text inks are checked against the
  worst-case backdrop pixel under the card (or the fill raised until they
  pass), not assumed.
- **Reduced transparency** (a desktop-wide setting) falls back to opaque.

Edge cases: an output with no wallpaper (solid color: skip the blur), a
wallpaper change mid-display (re-blit on the next layout, not per frame), a
card spanning two outputs (never: one surface per output), scale changes.

## Not in this ticket

Live blur of windows under the card on the CPU tier. The bar's own preblur
(`wallpaper-preblur`) is tracked in the polish gaps doc; this ticket shares
its baked image rather than duplicating it.
