---
title: "Alt/Super+Tab window switcher"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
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

## Resolution

Landed 2026-12-01 (PR: feat/window-switcher).

- **Compositor** (`crates/scoot/src/compositor/switcher.rs` and
  `switcher/`): a 256-entry focus history touched in `set_focus` (every focus
  path), a cycle over the history in `[switcher] scope` (`all` default,
  `output`, `workspace`) bounded to 64 windows, opened and stepped by the
  `switcher next|prev` binds (Alt+Tab, Super+Tab, +Shift), committed when
  the bind's modifiers (less Shift) are released, cancelled by Escape, any
  other key, a lock, a VT switch or session pause, and the removal of its
  output. Tab, arrows, Return and Escape are the cycle's while it is open; a
  held Tab steps at the keyboard repeat rate and never outlives its cycle.
  The UI shows after 130 ms (one calloop timer per open cycle, none at idle).
- **IPC** (protocol 15 → 16): `focus-recent N`, `switcher
  next|prev|commit [ID]|cancel` (an IPC cycle idles out after 10 s), the
  `switcher` request and event kind, `recent` on `windows`.
- **UI**: `scootlaunch --switcher`, started by scoot on the first switch and
  resident after (idle in `poll`, no surface between cycles); lab mock in
  `lab/src/scene/Switcher.vue`, twin tokens in `lab/src/tokens/switcher.ts`.
- Follow-ups: `core/switcher-thumbnails.md`, `core/switcher-same-app.md`,
  `testing/lab-twin-ci-filters.md`.
