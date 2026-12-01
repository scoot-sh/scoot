---
title: "Window switcher: round-2 review nits from #1033"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Window switcher: round-2 review nits from #1033

Filed 2026-12-01. The round-2 review of #1033 judged these non-blocking and cosmetic.

## What to do

- `crates/scoot/src/compositor/ipc/outbound.rs`: `flush`'s old first doc line ("Pushes out as much of the queue as the socket will take.") now heads `send_slice`'s doc comment, and `flush` has none. Move it back.
- `send_slice_writes_through_and_queues_only_a_tail` checks the queue sizes after a partial write, but not the byte order the peer receives. Add a read-back assertion.
- While a switcher cycle is open, Shift plus a rebound switcher key (e.g. `alt+shift+grave`) steps back, even when that Shift chord is bound to another action. That matches Shift+Tab. Decide whether an explicit bind should win, and document the result in `site/src/content/docs/scoot/windows.md`.
- From the integration review after rebasing onto #1021: `switcher/wire.rs`'s `ring_hex` still reports the active ring's RGB when the focused window paints no ring (a fully transparent active color, or `focus_ring_width = 0`). The UI then rings the selected card in a ring that is never drawn. Fix: send `ring` empty when `painted_ring_width(true) == 0`; scootlaunch already falls back to the look's `focus` (`switcher/paint.rs`). No shipped look is affected.
- Not yet verified: whether the 2 px card ring's corners follow #1021's `corner_profile = continuous` curve the way window rings do. Compare in a screenshot.

## From the review of #1078 (switcher review follow-ups)

#1078 was queued, not yet merged, when these were filed (reviewed head
`6dd0a085`). The older virtual-keyboard commit found in the same review is
its own entry, `switcher-virtual-keyboard-destroy-commits` (medium).

- A `--nested` keyboard `leave` (`State::keyboard_focus_lost`, added in
  `crates/scoot/src/compositor/input.rs`) cancels any open cycle, including
  one an agent opened over IPC (`Origin::Ipc`), which no modifier release
  would ever commit. `site/src/content/docs/scoot/windows.md` documents this.
  Serves **computer use**: an agent driving the switcher in a nested scoot
  loses its cycle when the host moves keyboard focus. Refinement: cancel only
  `Origin::Keyboard` cycles there, and test that an IPC cycle survives a
  leave.
- Nit: `crates/scootlaunch/src/switcher/feed.rs` line 9 (the module doc's
  "...keep half a character. A clean end of stream is scoot going away,")
  runs past the wrap width the rest of the comment uses. Rewrap.
