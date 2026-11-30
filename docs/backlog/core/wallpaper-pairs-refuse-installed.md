---
title: "Promote the over-any-wallpaper warnings to refusals for installed looks at a breaking release"
status: "open"
area: "core"
priority: "low"
blocked: "the next release that may break a config schema"
---

# Promote the over-any-wallpaper warnings to refusals for installed looks at a breaking release

Filed 2026-11-30. Serves **daily-drive**: a look someone else made should not
wash out the bar over a bright photo.

## The gap

`crates/scoot-look/src/contrast/wallpaper.rs` measures a translucent bar,
terminal or popup's `foreground` over any wallpaper at 4.5:1. It refuses only
shipped looks. Installed, declared and user looks get a warning that names the
fix (for example `raise [opacity] bar to at least 0.68`), because refusing them
would newly reject looks that `scoot look apply`, `install` and `sync`
(home-manager activation included) accepted before (PR #1014's decision: keep
that PR non-breaking). Every other refusing pair refuses installed looks too
(`Origin::contrast_refuses`).

## What to do

At a release that is allowed to break, make the wallpaper `foreground` pairs
follow `Origin::contrast_refuses` (shipped and installed), mark the commit
breaking, and say in the release notes how to fix a refused look (the message
already names the opacity). Update `site/.../reference/look-format.md`
("Translucent surfaces over any wallpaper") and the lab
(`lab/src/tokens/wallpaper-contrast.ts`, its `origin` default).

## Not in this ticket

Declared and user looks: those stay warnings, as every pair does for them.
