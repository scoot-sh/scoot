---
title: "A lock action, scoot msg lock, and idle-lock in scoot's config"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# A lock action, scoot msg lock, and idle-lock in scoot's config

Filed 2026-12-01 by the scootlock session. Serves **daily-drive** (lock
without the Nix profile) and **computer use** (an agent can lock and wait for
the lock over IPC).

## The gap

scoot has `scoot msg locked` (query) and a `lock` event, but no way to *start*
a lock: outside the Nix profile a user wires swayidle by hand
(`site/src/content/docs/scoot/configure.md`, "Idle: locking and screen power"),
and `crates/scoot/src/compositor/idle.rs` states "There is no built-in
auto-locker ... No config key, no timer of our own" — a decision the user's
2026-12-01 request ("a lock bind and idle-lock integration through scoot
config, `scoot msg lock`") revisits.

## What to do

- `[lock] command = "scootlock"` (default) in scoot's config.
- A `lock` action, bindable (default `Super+Escape` if free), allowed while
  locked as a no-op.
- `scoot msg lock [--wait]`: runs the command, and with `--wait` returns once
  the `lock` event says locked (bounded), so agents can lock deterministically.
- `[lock] idle_timeout` (seconds, 0 = off): an internal idle notification
  that honors idle inhibitors and costs nothing per input event (reuse
  Smithay's `IdleNotifierState` timers rather than a timer reset on every
  key); lock before any output power-off.
- Update idle.rs's module docs, the site (`scoot/configure.md`,
  `msg/`), and the IPC protocol number if a request is added.
- Tests: action refused/no-op while locked, `msg lock --wait` with scootlock
  under headless scoot, idle timeout with and without an inhibitor.

## Not in this ticket

Before-sleep locking (logind `PrepareForSleep` needs D-Bus; stays with
swayidle or a later scoot-dbus piece).
