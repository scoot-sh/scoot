---
title: "Nix desktop profile: place the bell instead of the push notifications module"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Nix desktop profile: place the bell instead of the push notifications module

Filed 2026-11-29. Serves **daily-drive**: the desktop profile is how most
users get the bar, and with it they get the old text indicator, not the
bell that opens the notification center.

## The gap

PR #1007 added scootbar's `[bell.NAME]` module (an unread badge, a moon
under do-not-disturb, a click that opens scootnotify's center). The
home-manager profile still defines `programs.scootbar.settings.push.notifications`
(`nix/modules/scootbar.nix`, the `notifPushNeeded` block), whose click
toggles do-not-disturb. The feed writes to the module id `notifications`
whichever kind defines it, so a `[bell.notifications]` table would receive
it unchanged.

The switch is not a one-line change:

- About fifteen assertions in `nix/tests.nix` (`hmDeskBarNotif*`,
  `osDeskBar`, the icon tests around line 11054 to 11200) read
  `settings.push.notifications`.
- `bar.icons.idle` and the per-state icons are push-module concepts; the
  bell draws its own bell and moon, so those options need a decision
  (keep them for mako, deprecate them, or drop them).
- With `notifications.daemon = "mako"` the bell's default click
  (`scootnotify msg center toggle`) has no daemon behind it: the mako path
  must keep the push module, or set the bell's `on-click` to the mako
  toggle.
- The profile runs `scootnotify` by absolute path; the bell's defaults
  run it from `PATH`. Setting `on-click`/`on-right-click` to absolute paths
  works, but it also drops the click hints from the bell's tooltip (which
  names a click only while it is the default), so the bell may want a
  configurable command path instead.

## What to do

With `daemon = "scootnotify"`, define `bell.notifications` in place of
`push.notifications`; keep the push module for mako. Update the nix tests
and `site/src/content/docs/reference/nix.md`, and run the nix module
checks (`nix flake check` on the module tests).

## Not in this ticket

Placing the module in a bar list: placement stays the user's, as today.
