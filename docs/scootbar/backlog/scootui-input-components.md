---
title: "scootui input components for the lock screen and greeter"
status: "open"
area: "scootbar"
priority: "medium"
blocked: "scootui-auth-kit-land, scootui-auth-native-field, scootui-auth-buttons-focus, scootui-auth-clock-message, scootui-auth-pickers, scootui-auth-power, scootui-auth-backdrop"
---

# scootui input components for the lock screen and greeter

Filed 2026-12-01 (user request). Serves **daily-drive**: it is the
prerequisite [scoot-lock-and-greeter](scoot-lock-and-greeter.md) and
[greet-ui](greet-ui.md) name, and nothing on either screen starts without it.

## The gap

`scootui::entry` has a `PasswordEntry` over a caller slice, a `FocusChain`
and a `Selector`, but no owned secret buffer (locked, zeroized, never
dumped), no paste policy, no Caps Lock or layout indicator, no buttons, no
user/avatar or session picker, no clock, no error/busy state and no power
confirm. The lab's `Lock.vue` still mocks swaylock-effects.

## What to do

One PR per group, foundations first, lab and native together:

1. The secure password field: a locked, zeroized, never-dumped secret
   region (`scootbg-mem`, `locked` feature, per
   [scootgreet's secret path](../../../dev/design/scootgreet.md)), the
   entry over it, paste per caller policy, no undo, no length leak beyond
   the dots; Caps Lock and layout indicators.
2. Buttons and icon buttons; focus chain with keyboard-only navigation and
   a visible focus ring.
3. Large clock and date; error/auth-failure state (gentle shake, message,
   reduced motion) and busy/progress.
4. User and avatar picker; session picker.
5. Power action buttons with confirm.

All in the shared surface language (#1011, #1012, #1016), accessible
(contrast, visible focus, reduced motion), no hot-path allocation, zero idle
cost. Every PR touching secret handling gets a dedicated security review.

## Progress

- Group 1's secure core is in #1040: `scootbg-mem`'s `wipe` and `locked`
  features (`LockedRegion`: `mlock`, `MADV_DONTDUMP`, `MADV_WIPEONFORK`,
  degrading rather than failing), scootui's `SecretBuf` (and
  `locked-secret`) with its protection report, and `PasswordEntry` over it
  (paste by policy keeping the first line, no undo, no word moves, no length
  beyond the dots, Submit/Cancel and a disabled state). The Caps Lock and
  layout indicators come with the visual PR. **Merged** (`abcb562c`).
- Design: UX brief `dev/research/input-components-2026-12/ux-brief.md`
  (direction C, editorial), on main.
- Lab auth kit: #1048, reviewed clean, CI green, not merged because of
  rebase conflicts with #1038 and #1039; see
  [scootui-auth-kit-land](scootui-auth-kit-land.md).
- Native password field with the Caps Lock and layout indicators: #1061,
  reviewed clean, stacked on #1048; see
  [scootui-auth-native-field](scootui-auth-native-field.md).
- The remaining groups are filed:
  [buttons and focus](scootui-auth-buttons-focus.md),
  [clock, message, busy and shake](scootui-auth-clock-message.md),
  [pickers](scootui-auth-pickers.md), [power](scootui-auth-power.md),
  [backdrop and display face](scootui-auth-backdrop.md).

## Not in this ticket

The lock and greeter apps themselves (their own tickets), greetd and PAM,
logind calls (the power buttons emit an action; the app performs it).
