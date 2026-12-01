---
title: "Themed login and lock screens on scootui"
status: "open"
area: "scootbar"
priority: "low"
blocked: "scootui input components (text field, password field, focus and IME handling)"
---

# Themed login and lock screens on scootui

Filed 2026-11-29 (user request). Scheduled after the unify, windows and
photograph-wallpaper work in `dev/handoff/2026-11-29-design-push.md`. Do not
start before then.

## Goal

scoot's own login (greeter) and lock screens, drawn by scootui from the
active look and matching the notification card and frosted-surface language
of the rest of the desktop, replacing the current ones (the greeter today is
ReGreet on cage; the lock is swaylock-effects showing scootbg's per-output
blurred picture of what each output shows, see
[lock-screen-per-output-blur](../../backlog/resolved/lock-screen-per-output-blur-done.md)).

## Builds on (do not duplicate)

- The greeter epic, [scootgreet](scootgreet.md), and its children,
  especially [greet-ui](greet-ui.md) (the screen) and
  [greet-greetd-client](greet-greetd-client.md). This entry adds the visual
  direction and the lock screen; their scope and acceptance still apply.
- [lock-screen-per-output-blur](../../backlog/resolved/lock-screen-per-output-blur-done.md):
  scootbg already produces a blurred picture per output
  (`lockblur::blurred_png`); reuse it as the backdrop source.
- [lock-blur](../../../dev/design/lock-blur.md): why the backdrop is
  preblurred, not a live screenshot.
- [frosted-backdrops](../../backlog/core/frosted-backdrops.md): the shared
  blur path the backdrop should use.

## Prerequisite

scootui input components: a text field and a password field, with focus
and IME handling. Nothing here starts until those exist.

## Requirements

- Driven by the active look; built-in defaults on any look error, never a
  failure to show the screen.
- CPU/pixman path first, 0 idle wakeups, preblurred backdrop, no per-frame
  allocation.
- Lock: `ext-session-lock-v1`, one surface per output.
- Login: authentication through greetd/PAM.
- Security review before it becomes a default: no secrets in logs, input
  never reaches another client, and every failure fails closed (a crash
  leaves the session locked).
- Both apps set `PR_SET_DUMPABLE` to 0 at start (rustix's safe
  `set_dumpable_behavior`), as scootlaunch's `--password` does: release
  builds abort on a panic without wiping the entry, so this is what keeps a
  crash from leaving the password in a core dump or readable by the same uid.

## Progress (2026-12-01, scootlock session)

The lock half: the lab design merged in #1041 (`dev/design/scootlock.md`,
editorial with hero fallback); the `scootlock` client (#1049) and the Nix
daemon choice (#1065) were reviewed clean but are held: #1040 changed
the scootui password API under them (see scootlock-follow-ups). Remaining lock work is in
[scootlock-follow-ups](scootlock-follow-ups.md) and
[scootlock-default-locker](scootlock-default-locker.md); the compositor side
in [lock-action-and-idle-lock](../../backlog/core/lock-action-and-idle-lock.md).
The greeter half stays with [scootgreet](scootgreet.md).
