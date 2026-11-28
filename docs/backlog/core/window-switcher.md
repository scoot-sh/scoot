---
title: "Alt/Super+Tab window switcher"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Alt/Super+Tab window switcher

Filed 2026-11-28 (user request). Serves **daily-drive**: holding a modifier
and tapping Tab to flip between recent windows is muscle memory for Mac,
Windows, GNOME and KDE users. Its absence is one of the first things a
switcher notices, which works against the "feel at home, but better" goal in
the design-lab work (`lab/LOOKS.md`).

## The gap

scoot has no recency-ordered (MRU) window switcher. Focus moves only
spatially along the column strip. `site/src/content/docs/scoot/protocols.md`
states scoot draws no "titlebars, taskbar or window switcher". External
tools can enumerate windows through `ext-foreign-toplevel-list-v1` and the
wlr toplevel protocol, but nothing in the desktop profile provides the
switcher itself.

## What to do

Decide the shape first, then build:
- **Where it lives.** Either a compositor action that keeps an MRU focus
  history and cycles on Mod+Tab / Mod+Shift+Tab, committing on modifier
  release, or a small layer-shell app (scootui, launcher-like) driven by
  that history over IPC. The MRU history belongs in the compositor either
  way, because only it sees every focus change. Keep it out of `scoot-core`
  unless a measured reason says otherwise.
- **The UI.** A horizontal strip of window cards (app icon, title, maybe a
  cached thumbnail), shaped by the active look and designed in the lab
  first. Scoot-specific: show where each window sits in the column strip,
  in the same spirit as the minimap.
- **Edge cases.** Zero or one window; windows on other workspaces and
  outputs (both included, or current workspace only, as config); a window
  closing mid-cycle; fullscreen; a lock screen arriving mid-cycle; holding
  the modifier with no Tab tap; key repeat on Tab at the real maximum rate.
- **Agents.** Expose the MRU list and a "focus Nth recent" action over
  `scoot msg`, so an agent can use the same history.
- **Perf.** No per-frame allocation. Thumbnails only if cheap: no thumbnail
  is a valid first version.

## Not in this ticket

Application-level (same-app) switching, Mod+` style, and a full overview /
exposé mode.
