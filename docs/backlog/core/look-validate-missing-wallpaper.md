---
title: "scoot-look validate passes a look whose wallpaper image is missing"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# scoot-look validate passes a look whose wallpaper image is missing

Filed 2026-11-28. Serves **daily-drive**: a look someone writes or exports
(from the design lab, say) and checks with `scoot-look validate` should not
pass and then show no wallpaper once installed.

## The gap

`scoot-look validate DIR` checks the manifest's grammar, the apps allowlist,
contrast and the static leaves, but never that a relative
`[wallpaper] image` names a file that exists in `DIR`
(`crates/scoot-look/src/main.rs`, `validate_dir`). Measured again with a
binary built from main on 2026-12-01: a copy of `looks/afterglow/look.toml`
(which names `image = "wallpaper.webp"`) alone in a directory named
`afterglow` prints `valid:` and exits 0, with `--origin shipped` and with
the default `user` origin alike.

`build` does not catch it either: it takes the image's absolute path from
the caller (`--wallpaper-abs`, `render.rs` writes it into the rendered
`[wallpaper]` table) and never stats it. The design lab's Nix export check
(`lab/scripts/check-nix-export.nix`) asserts the file sits beside
`look.toml`, but only for lab bundles.

## What to do

In `validate_dir`, when the look sets `wallpaper.image` to a relative path,
refuse it (an `error:` line, exit 1) unless it resolves to a regular file
inside `DIR`. Pin with tests: missing file, a directory of that name, a
symlink (the tool refuses symlinked leaves elsewhere; match that), and an
`https://` image with a sha256 (not a local file, so not checked here). Note
that an `extends` child without its own `[wallpaper]` inherits the base's
image, which lives in the base's directory: only check the look's own table.

## Not in this ticket

Fetching or hashing `https://` wallpapers; checking per-output and
per-workspace `[apps.scoot]` wallpaper overrides, which also take relative
image paths (the same check fits there; file it separately if wanted).
