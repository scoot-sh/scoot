---
title: "Notification card: image at the right, and a look's [state] ladder in the notify fragment"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Notification card: image at the right, and a look's [state] ladder in the notify fragment

Two follow-ups from the card redesign (header row, hairline, quiet buttons,
"N more · Clear all", per-app OKLCH accent).

## Image at the right (done 2026-11-29, the thesis card)

Shipped: the store keeps `icon` (app_icon) and `image` (image-data, else
image-path) apart, and the card draws the image as a 44 px rounded square
at the right (`Canvas::blit_rounded`). What follows is the original note.

A notification's `image-data` or `image-path` (an avatar, album art) drew
on the 20 px header tile, the same slot as `app_icon`. Chat and media
cards read better with the image as a 44 px rounded square at the right of
the text and the app's own icon in the header. The lab draws it under
`lab.notify-card = "header"` (`gap:notify-header-card`).

- The store keeps one icon slot (`Icon`, image-data > image-path >
  app_icon). Keeping the image and the app icon apart means two slots and
  two decodes per notification (about 31 KB for 88 px at 2x).
- The blit needs rounded corners: `Corners::coverage_at` plus
  `blend_premultiplied`, about 2k pixels a paint.
- Layout: the text column narrows by 44 + 10 when an image is present.

## The look's [state] ladder in `notify.toml`

The card draws its hairline, hover and first-button fills from the state
ladder: `Look::ladder()` is the look theme's `state` when set, else the
default ladder of the foreground. The notify fragment never carries
`[state]` (scoot-look renders the ladder for the bar only,
`BAR_STATE_KEYS`), so a look that tunes its ladder changes the bar's popups
and not the cards. No shipped look sets `[state]` today.

- Render `colors.hairline`, `colors.state-hover` and
  `colors.state-selected` into `notify.toml` when the look has `[state]`,
  as `render_bar` does, with the same refusal of an `[apps.scootnotify]`
  override.
- Read them in `look.rs` into `theme.state`.
