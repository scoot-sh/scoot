---
title: "Run the design lab locally against your own looks (scootctl lab)"
status: "open"
area: "packaging"
priority: "low"
blocked: null
---

# Run the design lab locally against your own looks (scootctl lab)

Filed 2026-12-01. Serves **daily-drive**: designing a look against your own
config, not only the shipped presets. Route (b) of
[design-lab-packaging](../resolved/design-lab-packaging-done.md), which
shipped route (a): the lab at www.scoot.sh/lab/.

## The gap

The published lab (`/lab/`) shows the shipped looks and the example
desktops it was built with. It cannot see your own looks
(`~/.local/share/scoot/user-looks/`), your `config.toml`, `bar.toml` or
wallpaper, so a look designed there is tried against someone else's
desktop and has to be exported and copied by hand.

## What to do

Reuse the static bundle `nix/design-lab.nix` already builds (the output
the site copies to `/lab/`; its URLs are relative, so it serves from any
path):

- `scootctl lab` (or a Nix package plus a small server) serves that bundle
  on localhost and exposes the user's look directories and desktop files
  to the page.
- **Open design question: read-only or write-back.** Read-only (the page
  loads the user's looks and config; export stays a download) cannot
  damage a config. Write-back (save straight into `user-looks/`, then
  `scoot look apply`) closes the loop but needs a localhost-only server
  with a per-run token so another page cannot write, writes confined to
  `user-looks/` (never `config.toml`), `scoot look validate` before any
  write, and an atomic replace. Decide this before building.
- Offline use after first load (a service worker) only if this needs it.

## Not in this ticket

The hosted `/lab/` (done); a lab redesign; editing `config.toml` from the
page.
