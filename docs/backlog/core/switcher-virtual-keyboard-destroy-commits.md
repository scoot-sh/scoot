---
title: "Window switcher: destroying a virtual keyboard commits an open cycle instead of cancelling it"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Window switcher: destroying a virtual keyboard commits an open cycle instead of cancelling it

Filed 2026-12-01 from the review of PR #1078 (switcher review follow-ups; the
bug is older than that PR). Serves **computer use** and **daily-drive**: a VNC
server, `wtype` or an agent's virtual keyboard that disconnects mid-Alt+Tab
should not switch windows the user never confirmed.

## The gap

`crates/scoot/src/compositor/virtual_input.rs`, `destroyed()` for
`zwp_virtual_keyboard_v1` (lines 521-553 on main at `6424fa43`): when the
device goes away (explicit destroy or client disconnect) its held keys are
released, and then, if a switcher cycle is open, it calls
`switcher_check_release` (line 550). If the released keys included the
cycle's hold modifier, `switcher_check_release` calls `switcher_commit`
(`switcher.rs:433-442`), which focuses the selected card's window.

That is the same unconfirmed switch #1078 fixes for a `--nested` keyboard
`leave`: there, `State::keyboard_focus_lost` calls `switcher_cancel()` before
releasing the held keys. A VT switch and a session lock also cancel first. A
vanished device is a loss of input, not a modifier release, so it should
cancel too.

## What to do

1. In `destroyed()`, when the departing device held keys and a
   `Origin::Keyboard` cycle is open, call `switcher_cancel()` before the
   releases instead of `switcher_check_release` after them. Decide whether a
   cycle the departing device did not open (the physical keyboard still holds
   Alt) should survive; the simplest correct rule is to cancel only when the
   device's releases would lift the hold modifier.
2. Test it in `virtual_input/tests/switcher.rs` (#1078 adds that file):
   open a cycle with a virtual Alt+Tab, destroy the keyboard, assert focus did
   not move and the cycle is closed. Also check the physical-Alt case from
   step 1.
3. Update `site/src/content/docs/scoot/windows.md`'s list of what closes the
   switcher without switching.

## Not in this ticket

Which cycles a nested leave cancels (`switcher-review-nits`).
