---
title: "A global reduced-motion setting the shell apps and the compositor follow"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# A global reduced-motion setting the shell apps and the compositor follow

Filed 2026-11-28 from the review of the PR that made afterglow (a look
with spring motion) the default. Serves **daily-drive**: motion should
never be the price of the default look.

## The gap

The default look now animates notification cards, the launcher panel
and bar popups (`[effects] motion = "spring"`, 240 ms, bounce 0.15).
There is no single switch to turn motion off: the user sets
`motion = "none"` per app (`[apps.scootnotify]`, `[apps.scootlaunch]`,
`bar.motion` in `bar.toml`) and `[animation] enabled = false` for window
slides. The scootnotify and scootlaunch docs say as much ("There is no
reduced-motion setting to follow: scoot has none yet").

## What to do

One setting (a compositor config key, or a look-independent user file
the apps read, or the desktop's `org.gnome.desktop.interface
enable-animations` through the portal) that every animated surface
honors: the compositor's window slides, scootbar popups, scootlaunch,
scootnotify. Off means the end state at once, no frames spent. A look's
motion tokens stay what they are; the setting wins over them. Document
it on each app's page and the Nix option.

## Not in this ticket

Changing any look's motion tokens.
