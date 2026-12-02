---
title: "Frosted backdrops for cards, center, toasts and pickers"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Frosted backdrops for cards, center, toasts and pickers

Filed 2026-11-29 (user-approved). Serves **daily-drive** polish.

## What to do

- The notification card, notification center, toasts and pickers get a
  translucent fill over a blurred backdrop.
- Per-look on/off, opacity and blur strength, user-overridable, and off-able
  entirely.
- One shared blur path serves all of them, together with the wallpaper/look
  picker's backdrop and the preblurred bar backdrop and window glass (gap
  `wallpaper-preblur` and its neighbors in
  `dev/design/scootui-polish-gaps.md`). Build it with the picker backdrop if
  that lands first.
- CPU/pixman: preblur. Blur the wallpaper once per output or look change, as
  scootbg's lock blur does, never per-frame blur of live content. The GPU
  tier may blur live content only if a benchmark shows it is cheap.
- Legibility is checked by measured contrast, not by eye, over the lab's
  photograph test set (busy, bright, dark, saturated, foggy, portrait crop),
  not only generated wallpapers.
- A reduced-transparency setting falls back to opaque. No such setting
  exists yet; add it with this work, alongside
  [reduced-motion](./reduced-motion.md).

## Status (2026-12-01)

**PR A, #1063** (branch `feat/frosted-backdrops`): the shared path and
scootnotify. scootbg publishes a small copy of each output's wallpaper
(`$XDG_RUNTIME_DIR/scootbg-NAME.backdrop/`), `scootui::backdrop` +
`scootui::frost` read, watch (inotify) and blur it once per change,
`[effects] backdrop / backdrop-tint / backdrop-blur` per look,
`[accessibility] reduce-transparency` (IPC `accessibility` event,
protocol 17); cards, deck, pill and center frosted; lab and docs.

**PR A state at handoff (05:35 UTC):** independent review clean at
`56a7903` (verdict comment on #1063); head `0494f8a` adds only a CI
path-filter fix (`check-ci-filters.py` ok locally). Not merged: CI at
`0494f8a` had not started before the deadline. Next owner: merge #1063
once CI at its head is green (rebase on main first if it has moved).

**Next (PR B):**

- Frost scootlaunch's panel and scootbar's popups with `Frost::fill`, and
  extend reduce-transparency to them (docs currently scope it to
  scootnotify).
- Review leftovers from #1063:
  - the center's group-count `header_ink` (`center/layout.rs`) still judges
    dim on the unfrosted surface; make it frost-aware like `Inks::of`
    (analytic 3.9–4.4:1 on linen with a dark app color);
  - `lab/scripts/photo-contrast.mjs` applies the settled dim to the
    unfrosted launcher; scope it to cards and center;
  - the lab picks the card body ink once (foot's wash), native per card:
    decide per card in `NotifyStack.vue` or list it in
    `LAB_APPROXIMATIONS`;
  - the inotify watch on `$XDG_RUNTIME_DIR` wakes on unrelated entries;
    watch the parent only while the backdrop dir is absent;
  - the compositor `translucent_strip_blend_cost` before/after was never
    measured;
  - add a frosted row to `bench_center`;
  - cache the opaque `wl_region` by rectangle in `center/surface.rs` and
    `popup.rs` instead of rebuilding it every frame.
- Move the look picker (scootlaunch `--looks`, #1050) onto
  `scootui::frost`, and make reduce-transparency cover it. It frosts from
  scootbg's blurred lock picture today and ignores the setting.
- Hold `daemon::backdrop::sync` for an output until its wallpaper
  transition ends, so the frost does not switch to the new picture at the
  start of a transition.
- Fade scootnotify during the #1053 look-apply cross-fade.
