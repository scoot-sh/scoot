---
title: "Make scootlock the desktop profile's default locker"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Make scootlock the desktop profile's default locker

Filed 2026-12-01 by the scootlock session. Serves **daily-drive** and "the
default is the product": the user does not like the swaylock look, and
scootlock is the themed lock drawn from the look.

## The gap

`programs.scoot.desktop.idle.lock.daemon` defaults to `"swaylock-effects"`.
#1065 (branch `claude/scoot-lock-screen-client-onx93v-nix`) added
`"scootlock"` as a choice with both PAM services declared; it was deliberately
not made the default the night it landed.

## What to do

After `scootlock-follow-ups` item 2 (a real ready signal, so before-sleep
waits on a shown frame rather than polling IPC) and a live-session test
(swayidle lock, before-sleep with a real suspend, lid close, VT switch, on the
dev VM and real hardware): flip the default, update
`site/src/content/docs/desktop/idle-lock.md` (the table, the "Use scootlock"
section becomes "Use swaylock"), the lab's native mode (`lab/src/scene/lock/`
draws swaylock in native mode), scoot-iso and try-scoot. Breaking? Only the
look of the lock; the option name is unchanged.

## Not in this ticket

The follow-ups themselves (`scootlock-follow-ups`).
