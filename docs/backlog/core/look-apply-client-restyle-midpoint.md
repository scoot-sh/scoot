---
title: "Look apply: restyle client apps at the transition's midpoint"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Look apply: restyle client apps at the transition's midpoint

Filed 2026-12-01. Serves **daily-drive**: a look change should read as one change, and client apps restyling at the start while the wallpaper and chrome are still fading reads as two.

## The gap

`scoot look apply` signals client apps as soon as the look is recorded: the toolkit's dconf keys, the terminals' OSC palette, helix (`SIGUSR1`) and btop (`SIGUSR2`) (`crates/scootctl/src/look/apply.rs`, `leaves.rs`, `terminals.rs`). The wallpaper, the window chrome and the bar then fade over the look's transition (500 ms for the shipped looks), so the clients flip before the rest of the desktop has moved. The design lab's transition player restyles clients once at the midpoint (`clients: t >= 0.5` in `lab/src/transition/chrome.ts`).

## What to do

Send the client signals at half the compositor's fade (`Response::Reloaded.fade`), not at once. This was left out of the chrome cross-fade PR because it is not clean inside the current transaction: those steps run under the state-dir lock, are recorded in `look.json` for rollback, and a sleep there holds the lock for the delay. Options to weigh:

- a detached step after the lock is released, keyed by the record's generation so a later apply cancels it (the timed-preview revert already works this way);
- the compositor signals clients at its own midpoint.

Pin: a second apply inside the delay, a rollback after a refused reload, `--no-toolkit`, and the IPC `LookApply` path (its child must not outlive the reply with the lock held).

## Not in this ticket

The chrome and bar cross-fade itself (shipped).
