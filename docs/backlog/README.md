# Backlog

Everything not yet scheduled or done, split by area. Each entry is one file
with YAML frontmatter (`title`, `status`, `area`, `priority`, `blocked`, plus `resolved`, the date it landed, once it is), so
the set is filterable without parsing prose:

```sh
rg -l 'status: "open"' docs/backlog                  # everything live
rg -l 'priority: "high"' docs/backlog                # what to pick next
rg 'blocked: ' docs/backlog/**/*.md | rg -v ': null' # what is waiting on something
```

`ROADMAP.md` is the index and carries the ordered work; this directory is
the detail. scootbg, the wallpaper daemon, keeps its own backlog in
[`docs/scootbg/backlog/`](../scootbg/backlog/README.md), and scootbar, the
status bar, in [`docs/scootbar/backlog/`](../scootbar/backlog/README.md). Prose is the original backlog entry, moved verbatim.

**Resolved entries** (struck through in the old monolith, kept for the
diagnosis history) live in [`resolved/`](./resolved/). They are archived, not
actionable — and they still say `flexwm`, the name this project carried until
2026-09-18. That is deliberate: they record evidence (nix store paths, typed
input strings, screenshot paths, exact commands run) that renaming would
falsify. Read `flexwm` there as `scoot`.

## High priority

- [**The dmabuf advertisement killed every GL client**](./resolved/dmabuf-advertised-but-never-imported-done.md)
  — RESOLVED 2026-09-18, regression from `599be4e` found live: scoot
  advertised `zwp_linux_dmabuf_v1` but answered every import `failed`, which
  for `create_immed` is a fatal `InvalidWlBuffer`. Mesa took the advertised
  dmabuf path over `wl_shm` and died, so noctalia v5 could not start a
  session at all — a black screen with a cursor. Fixed by importing for
  real: Smithay's `PixmanRenderer` `mmap`s linear dmabufs on the CPU, so this
  needed no GPU and did not wait on roadmap item 6.
- [**`ext-idle-notify-v1` + `idle-inhibit-unstable-v1`**](./resolved/ext-idle-notify-resolved.md)
  — RESOLVED 2026-09-15: swayidle-style auto-lock trigger, field-proven live.
- [**Custom/client cursor support**](./resolved/cursor-theme-name-done.md)
  — RESOLVED 2026-09-15: real xcursor theme loading, which this entry had
  long (and wrongly) recorded as blocked on a license-clean asset. Shipping
  one is blocked; reading the user's own never was.
- [**The four protocols `foot` warned about**](./resolved/foot-protocol-warnings-done.md)
  — RESOLVED 2026-09-15 (issue #40, PR #41): `wp-cursor-shape-v1` (with ten
  procedurally-drawn shapes, so naming one gets you that shape),
  `xdg-activation-v1`, `xdg-toplevel-icon-v1` (name exposed as
  `WindowSnapshot::icon`), `text-input-v3` + `input-method-v2`. Verified by
  before/after on `foot`'s own warnings.
- [**`xdg-activation-v1` had no input-serial gate**](./resolved/activation-serial-validation-done.md)
  — RESOLVED 2026-09-16 (PR #42), found by independent review of the
  four-protocols PR: an unfocused client with no user interaction at all
  could self-activate its own surface. A token now has to name a real,
  recent key/button event actually delivered to the requesting client.
- [**Popup input: grabs, keyboard focus, layer-parented popups**](./resolved/xdg-popup-input-resolved.md)
  — RESOLVED 2026-09-16 (PR #44): `xdg_popup.grab` is honoured, with a
  stated focus precedence (lock > exclusive layer surface > popup grab >
  window). Locking dismisses any open popup grab and refuses new ones, so a
  menu left open at lock time cannot receive the password.

## Open

### Protocols
- [Research: HDR and color management](./resolved/hdr-color-management-done.md) — RESOLVED 2026-10-11 (research only, no code): findings + 4-stage GPU-tier plan with per-stage fork separation; stages filed as `hdr-probe`, `hdr-10bit-scanout`, `hdr-color-protocol`, `hdr-output-signaling`
- [Server-side `wp-color-management-v1`](./protocols/hdr-color-protocol.md) — low (HDR plan stage 3): hand-written scoot-side dispatch on the vendored staging types, GPU tier only; re-check Smithay #1143 first
- [Foreign-toplevel management](./resolved/foreign-toplevel-list-done.md)
  — RESOLVED 2026-09-16 (PR #47): `ext-foreign-toplevel-list-v1`, the `ext-`
  successor the entry told its reader to check for, so a taskbar or switcher
  can list windows. Enumeration only (the protocol has no control requests);
  the identifier carries the `scoot msg windows` id, which is the bridge to
  acting on a window over IPC. Quickshell binds the wlr protocol and ignores
  this one (measured), which is the entry below.
- [Quickshell's window list needs `wlr-foreign-toplevel-management-v1`](./resolved/wlr-foreign-toplevel-management-done.md)
  — RESOLVED 2026-09-16 (PR #50): the older protocol implemented alongside
  the `ext-` one, from the same window-lifecycle events. Enumeration
  (title/app id/output), `activate`, `close`, and `activated` as the one
  state bit scoot can honestly answer; minimize/maximize/fullscreen are
  accepted and ignored, since the core has no concept of any of them.
  Verified live against the real quickshell: window list, click-to-focus and
  close all work.
- [`xdg-activation-v1` / IPC focus leaves the keyboard on a clicked layer surface](./resolved/activation-clicked-layer-keyboard-done.md)
  — RESOLVED 2026-09-16 (PR #53): `request_activation` and every focus-family IPC
  action now spend the click (`clicked_layer = None`), the way PR #50's own
  `activate` and a window click already did. A launcher or panel that stays
  mapped no longer keeps every keystroke after handing focus away.
- [`ext_workspace.rs`'s cross-client check takes two backend locks per manager, per `wl_output` bind](./resolved/ext-workspace-client-lookup-per-bind-done.md)
  — RESOLVED (PR #68): `ObjectId::same_client_as` answers the exact same
  question without locking. Originally filed pre-existing, same review.
- [Flake: activation taskbar-click precondition misses under extreme parallel load](./resolved/activation-taskbar-click-settle-flake-done.md)
  — RESOLVED 2026-09-18 (test-only): verify-first found three distinct
  load-only trip mechanisms at the same test, not one (settle-insufficiency,
  a racing `activate` spending the click before the assert, and
  `focus_before` read after the racing dispatch) — settle-until-hittable on
  the click's own hit test plus synchronous press-asserts, production pin
  untouched
- [`ext-workspace-v1` workspace activation moves window focus but leaves the keyboard on a clicked layer surface](./resolved/ext-workspace-clicked-layer-keyboard-done.md)
  — RESOLVED 2026-09-16 (PR #54): confirmed real, not not-a-bug — two
  fail-first tests proved the switch path consults `clicked_layer`, and the
  fix spends the click before `act` (refusing a locked session first, and
  spending it on the already-active early return too, so the path agrees
  with IPC `FocusWorkspaceIndex` rather than differing by transport)
- [Output management for shell display pages](./resolved/output-management-read-only-done.md)
  — RESOLVED 2026-09-16 (PR #49), read half only:
  `wlr-output-management-unstable-v1` (no `ext-` successor exists at the
  pinned rev, and Smithay has no helper for either, so the handler layer is
  hand-written against the generated wlr bindings the way `gamma_control.rs`
  is). One head for scoot's one output, read from the same `Output` that
  configures `wl_output`.
- [`wlr-output-management` reconfiguration](./resolved/output-management-reconfiguration-done.md)
  — CLOSED 2026-09-18 as a deliberate refusal (accepted tradeoff, kept as a
  landing spot): verify-first found no Smithay helper at the pinned rev, no
  authorization concept in the protocol and no privilege model to attach one
  to, per-backend honesty gaps (nested is host-constrained, custom modes are
  unhonorable, disable has no state to land in), and zero write attempts from
  either probed shell. Revisit conditions are in the record.
- [An already-bound `wl_output` client is never told a `--nested` resize's new mode is preferred](./resolved/wl-output-preferred-flag-on-late-mode-done.md)
  — RESOLVED 2026-09-17: fixed as filed — `set_mode` now marks the new mode
  preferred *before* `change_current_state` sends it (no batching at the
  pinned rev, verified in source), one fix covering `--nested` and `--tty`,
  pinned by a fail-first harness test asserting both protocols agree
- [Screen capture for clients (`wlr-screencopy` / `ext-image-copy-capture`)](./resolved/screencopy-capture-done.md)
  — HALF-RESOLVED 2026-09-16: `ext-image-copy-capture-v1` +
  `ext-image-capture-source-v1` for **output** capture, so `grim` and a
  workspace-overview preview work. `wlr-screencopy` deliberately not
  implemented alongside it — measured, both clients that matter speak the
  `ext-` protocol. scoot's own IPC screenshot is unchanged.
- [Screen capture, toplevel half](./resolved/screencopy-toplevel-capture-done.md)
  — CLOSED UNREACHABLE 2026-09-17 by phase-1 probe (no build): stock
  quickshell 0.3.1 routes a `Toplevel` capture source exclusively to
  `hyprland-toplevel-export-v1`, so the ext toplevel-source manager would
  never be bound. Fallback filed as
  [shell thumbnails without a toplevel protocol](./resolved/screencopy-shell-thumbnails-fallback-done.md).
- [Minimal, honest `zwp_linux_dmabuf_v1`](./resolved/linux-dmabuf-advertisement-done.md)
  — RESOLVED 2026-09-17 (PR #60): the readiness-gate follow-up — default
  feedback with the real scanout `dev_t` plus the two LINEAR formats shm
  serves, imports answered `failed`; quickshell's overview preview displays
  over shm on headless, no-node, `--nested` and `--tty`.
- [Shell window thumbnails without a toplevel protocol](./resolved/screencopy-shell-thumbnails-fallback-done.md)
  — CLOSED NEEDS-UPSTREAM 2026-09-17 (measured, no build): the overview
  preview lights up with real pixels on shipped `main`, and the
  screen-source + clip-crop recipe for per-window thumbnails is proven
  live pixel-for-pixel — but DMS's `TileItem.qml` hard-requires a
  `Toplevel` source and current Noctalia has no per-window
  live-thumbnail view, so the change belongs upstream. No compositor
  work follows; `hyprland-toplevel-export-v1` stays out of scope.
- [Screen capture: the session count is unbounded](./resolved/screencopy-session-cap-done.md)
  — RESOLVED (PR #70): frames capped, sessions decided. Found building the
  output half; the entry records why a cap was not simply added
- [Screen capture forces `Xrgb8888`'s undefined fourth byte opaque](./resolved/screencopy-xrgb-alpha-forcing-done.md)
  — RESOLVED (conditional, PR #71). Found measuring a review finding on the output half: the forcing is ~13%
  of a release capture and ~77% of a debug one, to set a byte the format says
  is undefined and `grim` demonstrably ignores
- [`xdg-toplevel-icon-v1` pixel-buffer icons are not exposed](./resolved/toplevel-icon-buffers-done.md)
  — RESOLVED 2026-09-18: name-only stands as the honest scope (verified, not
  assumed — no leak, nothing to release, both list protocols icon-less, no
  consumer for pixels); four harness tests pin the buffer half against the
  live-buffer budget.
- [An IME popup over a lock screen is tracked but never drawn](./resolved/ime-popup-over-lock-screen-done.md)
  — RESOLVED 2026-09-17: the locked path gathers each current lock surface's
  popup tree and sends it frame callbacks, with the trust decision recorded
  (an IME is trusted with pixels for the focused field's candidate window,
  which shows it nothing composition doesn't already route through it).
  Five harness tests: inclusion + caret placement + frames, background-xdg
  and background-IME exclusion, unlock restore over two cycles, disable
  dismiss.
- [An IME keyboard grab makes the activation gate credit a client that received nothing](./resolved/interaction-serial-ime-grab-done.md)
  — RESOLVED 2026-09-17 (decide + pin, no behavior change): crediting the
  focused window is the intended outcome, so the decision is recorded and
  pinned by two harness tests (real `grab_keyboard`, token creation plus
  redemption) rather than changed. The ticket's three options were each worse
  than the status quo.
- [`spawn` hands its child no `XDG_ACTIVATION_TOKEN`](./resolved/activation-token-for-spawned-children-done.md)
  — RESOLVED 2026-09-17 (PR #65): `State::spawn` mints via
  `create_external_token` and sets it on the child's `Command`, under both
  existing bounds (30s from spawn, one of the same 64 slots, swept the same
  way); a full table means no token, never an eviction. Pinned by seven
  harness tests around a real spawned child.
- [Popup input](./resolved/xdg-popup-input-resolved.md)
  — RESOLVED 2026-09-16: `xdg_popup.grab` is honoured, with a stated focus
  precedence (lock > `exclusive` layer surface > popup grab > window /
  click-focused layer surface). Layer-parented popups turned out already to
  work; implementing the handler this entry asked for would have
  double-tracked them. Follow-up: the grab serial is now validated (next
  entry).
- [`xdg_popup.grab` accepts any serial](./resolved/popup-grab-serial-validation-done.md)
  — RESOLVED 2026-09-16 (PR #56): the grab must name a real, recent
  key/button/`enter` event delivered to the grabbing client (or continue
  its own open menu); background clients can no longer take the keyboard
  unprompted. `start_drag` needs its own analysis and stays open separately.
- [An `exclusive` layer surface's own popup grab dismisses itself](./resolved/popup-grab-exclusive-self-dismiss-done.md)
  — RESOLVED 2026-09-17 (PR #72): grant and pre-emption both check the
  grab's root — an exclusive surface no longer outranks its own menu,
  while a different exclusive surface still does; rule 3 now true as written
- [A window-focus change doesn't dismiss an active popup grab](./resolved/popup-grab-focus-divergence-done.md)
  — RESOLVED 2026-09-16 (PR #55): grab semantics unchanged, but `msg windows`
  now reports `popup_grab` per window so an agent can tell focus from where
  keys actually go; relevant to computer-use targeting fidelity
- [An IME keyboard grab blocks every popup grab](./resolved/popup-grab-blocked-by-ime-grab-done.md)
  — RESOLVED 2026-09-18: verify-first found the reverse order unhandled (an
  IME grabbing while a menu held the keyboard left it mapped with no
  keyboard) — a live grab displaced by a foreign keyboard grab is now
  dismissed with `popup_done` on the next dispatch, so either order ends
  with no menu while the IME holds the seat. Precedence pinned
  (lock > exclusive layer > IME grab > popup grab) and documented in the
  README; lock and serial-gate interplay pinned alongside.
- [Layer surface with no buffer still holds its exclusive zone](./resolved/layer-surface-bufferless-exclusive-zone-done.md)
  — RESOLVED 2026-09-18 (decide + pin, no behavior change): the zone applies
  from the buffer-less initial commit the protocol mandates (so windows never
  jump when the first buffer lands), not the first buffer; re-verified in the
  pinned Smithay `arrange` that filtering would mean forking the geometry.
  Three new harness tests pin the edges (never-draws held until disconnect,
  buffer-less destroy, post-buffer zone drop), each confirmed fail-first by
  neutering; no timeout by design, lifetime bounded by disconnect/destroy.
- [Unbounded `ext_workspace_manager_v1` binds per client](./resolved/ext-workspace-object-binding-cap-done.md)
  — RESOLVED 2026-09-17 (PR #74): one shared `BindBudget` — 8 binds per
  client across all four globals (ext-workspace, ext/wlr toplevel lists,
  output management), refused with each global's own `finished`; includes
  re-homing the ext list off Smithay state and an idle-deferred refusal
  (backend panics on in-bind destructor events)
- [Lock surfaces are per-output; scoot has one output](./resolved/session-lock-per-output-done.md)
  — RESOLVED 2026-09-18 (PR #103, pin + document, no behavior change): the first
  blanked frame on the one output confirms the lock whatever the surface
  count (zero-surface half already pinned), every admitted surface shares
  that output's size (pinned by a new two-surface suite, first-created on
  top, keyboard on the first, resize reaching all), and the single-output
  marker's doc (now `Outputs::primary`) lists the four session-lock sites
  multi-output must revisit. The
  duplicate-bind admission question stays with its own open entry below.
- [Unbounded lock surfaces via duplicate `wl_output` binds](./resolved/session-lock-duplicate-output-done.md)
  — RESOLVED 2026-09-18 (refuse, no Smithay patch): a second live surface
  for an already-covered output is refused with the protocol's own
  `duplicate_output` error (code 3 on the lock), keyed on the physical
  `Output` Smithay's resource-identity guard admits past; destroying the
  surface frees the output for a rebuild. Neither probed shell (DMS,
  Noctalia) ever holds two at once. Supersedes PR #103's two-surface
  composition pins; the single-surface per-output pins stand.
- [Lock blanks immediately instead of waiting for the first surface](./resolved/session-lock-blank-timing-done.md)
  — RESOLVED 2026-09-18 (decide + pin, no behavior change): the accept →
  input-captured → first-frame-blanks → `locked`-after-blank ordering
  verified in-harness and pinned by a new combined test (fail-first
  proven by neutering the accept-time transition); the niri-shape wait
  stays declined, revisitable only if the black flash proves annoying in
  daily use
- [`locked` sent on rendered frame, not confirmed vblank](./resolved/session-lock-vblank-confirm-done.md)
  — RESOLVED 2026-09-17 (PR #84): `locked` waits for the vblank of the flip carrying
  the blanked frame under `--tty` (sequence-tracked; one-second fallback
  confirms anyway rather than hanging the locker); headless/nested confirm
  on render unchanged
- [A lock surface mapped after the confirming frame never appears on live `--tty`](./resolved/session-lock-surface-not-drawn-live-done.md)
  — CLOSED UNREPRODUCED 2026-09-17 by isolate-first probe (no PR): six
  live sessions all green with pixel censuses, and the suspected damage
  hole disconfirmed by mechanism audit (all surface damage flows through
  the generic commit handler + new-element rules). Likely artifact class:
  hundreds of stale probe sockets on the dev VM (since swept); future
  probes must pin `--socket` + `WAYLAND_DISPLAY`. Adjacent code-traced
  present-skip damage finding filed as
  [present-skip eats frame damage](./resolved/present-skip-eats-frame-damage-done.md).
- [A held pointer lock survives a session lock, so a client keeps pointer input while locked](./resolved/pointer-lock-session-lock-done.md)
  — RESOLVED: the lock transition deactivates the held constraint (game sees
  `unlocked`), focus lands on the lock surface, and unlock re-arms through
  the ordinary arrival path. Confinement needed no fix (fail-open +
  leave-deactivation already handled it; pinned).
- [Lock manager global offered to every client](./resolved/session-lock-global-restriction-done.md)
  — CLOSED 2026-09-18 as an accepted tradeoff (no code): the protocol
  defines no privilege, the pinned Smithay filter is hide-from-registry
  only, and no available primitive (peer creds, security-context, bind
  budget) keys a locker allow-list without breaking the ordinary-client
  lock flows both shells use; kept as the landing spot
- [First click on a fresh lock screen reaches nobody](./resolved/session-lock-first-click-done.md)
  — RESOLVED 2026-09-17 (PR #76): pointer focus is re-derived on the commit
  that maps the lock surface, so the first click lands on it without the
  mouse having to move; recognition is one branch plus one typemap probe,
  zero new state
- [`ext-workspace-v1` `urgent` state bit](./protocols/ext-workspace-urgent-state.md) — low, filed 2026-09-29 (scootbar planning); needs a policy decision first, since an xdg-activation request always focuses today
- [`zwp_pointer_gestures_v1`](./resolved/pointer-gestures-v1-done.md) — RESOLVED 2026-11-05: opt-in global (`[gestures] client_gestures`), pinch and hold forwarded under the begin-decides-and-end-matches rule, and a focus change mid-gesture already cancelled by Smithay's `leave` (pinned by tests)
- [Pointer gestures: real-pad check before default-on, and nested host gestures](./protocols/pointer-gestures-followups.md) — low, filed 2026-11-05: check GTK4, Firefox and Chromium on a real touchpad before the global defaults on; bind the host's gestures under `--nested`
- [Portal global-shortcuts backend (stage 2)](./resolved/global-shortcuts-portal-backend-done.md) — RESOLVED 2026-10-22: `scoot-globalshortcuts-portal` serves `impl.portal.GlobalShortcuts` v2 over the stage-1 grab, with `.portal` file, packaging, Nix wiring and live proof (Activated/Deactivated with timestamps, heal across a compositor restart)
- [Deferred: hyprland-global-shortcuts-v1 and xx-hotkey-v1](./protocols/global-shortcuts-deferred-wayland.md) — low, filed 2026-10-22 (W43): the two protocol paths not taken, and what would make either worthwhile; revisit once the portal backend exists
- [Pointer cursor session follow-ups from the #774 review](./protocols/cursor-session-followups.md) — low, filed 2026-10-27: scale-change test, a real-GPU run, hotspot rounding at fractional scale, a session cap
- [Verify the corner_radius reload repaint on a real GPU scanout output](./core/corner-radius-reload-scanout-hardware.md) — low, filed 2026-11-02: #868 arms a full repaint on the scanout tier from the pinned fork source; no GPU run has confirmed it
- [Promote the over-any-wallpaper warnings to refusals for installed looks at a breaking release](./core/wallpaper-pairs-refuse-installed.md) — low, filed 2026-11-30, blocked on a breaking release: installed looks only warn so apply, install and sync keep accepting them
- [Alt/Super+Tab window switcher](./resolved/window-switcher-done.md) — RESOLVED 2026-12-01: scoot keeps the focus history and runs the cycle (commit on release, 130 ms show delay, every cancel path), `focus-recent N`, `switcher` actions, request and event over IPC, `scootlaunch --switcher` draws it
- [Window switcher: live window thumbnails on the cards](./core/switcher-thumbnails.md) — low, filed 2026-12-01: cards show icon, title and position; thumbnails need a cheap per-cycle capture
- [Switch between windows of one app (Mod+grave)](./core/switcher-same-app.md) — low, filed 2026-12-01: the switcher cycles every window in scope; no bind keeps to the focused app
- [Windows cast the shared shadow presets](./core/window-shadows.md) — medium, filed 2026-11-30: cards, the bar and the launcher cast the look's shadow; windows cast none, so the depth family stops at the windows
- [Notification center: bring full repaint and layout back to main's cost](./core/center-full-repaint-cost.md) — low, filed 2026-12-01: open and content changes cost 7–39% more than before the Wash design; scroll and rest repaints are at parity at integer scales; the fractional-scale scroll path is tracked there too
- [Notification center: a keyboard open's layout ask can delay the bar's count after a bar restart](./core/center-layout-ask-blocks-retry.md) — low, filed 2026-12-01: `ask_layout` in flight makes `retry` drop an owed count push
- [Linen's translucent windows look milky over busy or saturated photos](./resolved/linen-translucent-windows-over-photos-done.md) — RESOLVED 2026-11-30 (item 2w): Linen's terminals are opaque paper (`terminal = 1.0`)
- [Hold the workspaces' inactive color to a bar on an opaque bar](./core/inactive-workspace-contrast.md) — low, filed 2026-11-30: nocturne's reads 2.79:1 on its opaque bar and no check measures it there
- [Verify anti-aliased corners, the corner_profile reload and the ring glow on real --tty hardware](./core/aa-corners-tty-hardware.md) — low, filed 2026-11-28: the fringe's focus-move and ring-color damage is pinned at buffer age 1 on pixman only (#1019 added the ring tests); no `--tty` run has confirmed it, nor the ring glow (#1055) or its ~0.2 ms scale-2 redraw cost
- [Lit focus ring (ring glow)](./resolved/ring-glow-done.md) — RESOLVED 2026-12-01: `[appearance] focus_ring_glow` / look `shape.ring-glow`, a nine-tile bloom under the windows, on in every shipped look but Matte Ink; lab gap `ring-glow` closed
- [Agent presence: agent cursor, ring and bar chip](./core/agent-presence.md) — medium, filed 2026-12-01: lab gap `agent-presence`
- [Wallpaper parallax with the column scroll](./core/wallpaper-parallax.md) — medium, filed 2026-12-01: lab gap `wallpaper-parallax`
- [Medium and semibold font weights in scootui](./resolved/font-weights-done.md) — RESOLVED 2026-12-01: weights 100 to 900 in the family's nearest face (variable instance, `.ttc` face, or static sibling), italic, `fonts.ui-weight` (500 in the shipped looks) on the bar and launcher; lab gap closed
- [Harden look-target reloads and paths: bounded pipes, NFC duplicates, write-site path check](./resolved/look-targets-hardening-done.md) — RESOLVED 2026-11-02: one shared bounded runner (process-group kill, 64 KiB cap per stream) serves the target reloads and `run_with_timeout`; non-ASCII outputs refuse at parse; absolute and `..` outputs refuse at the join; the look-targets page names the case-insensitive duplicate refusal (PR #874).
- [Ring annulus test gaps: translucent ring, tiny windows, client rounder than the config](./resolved/ring-annulus-test-gaps-done.md) — RESOLVED 2026-11-03: all three cases pinned on pixman and the GPU tier (PR #885)
- [CSD backdrop is cut off at the ring strip's height](./resolved/csd-backdrop-truncated-by-strip-done.md) — RESOLVED 2026-11-03: a CSD window's strips now hold the whole backdrop square, so a rounder client no longer shows a background sliver (PR #885)

- [Turn screens off when idle (`wlr-output-power-management`)](./resolved/output-power-management-done.md) — RESOLVED 2026-10-04 (daily-drive: idle Asahi laptop keeps both panels lit; agent IPC half included)
- [Smaller/general protocol gaps (bundled)](./resolved/protocol-gaps-general-bundle-done.md) — every item resolved; archived 2026-10-12
- [Niche protocol gaps (bundled)](./resolved/protocol-gaps-niche-bundle-done.md) — every item resolved or a recorded non-entry; archived 2026-10-12
- [Virtual pointer and keyboard protocols, so wayvnc gives full remote control](./resolved/virtual-input-remote-control-done.md) — RESOLVED 2026-10-05 (PR #448): both managers behind `[virtual_input] enabled`, refused under lock, keys translated by keysym; capture already worked
- [Per-client allow-list for the virtual-input globals via `security-context-v1`](./resolved/virtual-input-allow-list-done.md) — CLOSED 2026-10-08 as an accepted tradeoff (no code): `security-context-v1` marks sandboxed clients only, so it cannot tell wayvnc from any other same-uid client; the on/off switch stays the whole gate
- [Opt-in keybindings for virtual keyboards](./resolved/virtual-input-binds-done.md) — RESOLVED 2026-10-07 (PR #494): `[virtual_input] binds` (default off, restart-only) lets virtual keys run binds by seat keysym for webtop/try-scoot sessions
- [Research: native remote desktop that streams the scene, not pixels](./protocols/native-remote-scene-streaming.md) (research, filed 2026-10-04): per-surface content plus arrangement deltas, so a scroll costs bytes not frames; frame mode for video and thin viewers; network code in a separate helper

### IPC / computer use
- [A side-effect-free way to ask whether the session is locked](./resolved/ipc-locked-query-done.md) — RESOLVED 2026-10-05 (PR #463): `locked` query and `lock_changed` event (protocol 7 → 8), `focus-window-id` miss keeps the click, clipboard probe moved to the query
- [Make every --help agent-friendly](./resolved/agent-friendly-help-done.md) — RESOLVED in #436: one help contract (docs/cli-help.md) with topics, examples, `--help --json` from the same source, errors that teach (exit 2)
- [Nested scoot in the Selkies webtop image stops accepting IPC connections after the first query](./resolved/nested-ipc-socket-refuses-done.md) — RESOLVED 2026-10-06: the nested process had exited on host-connection loss, leaving a stale `scoot.sock`; the host source now stops the session cleanly with a named error (exit 1)
- [Help follow-ups: one suggest(), build-gated push wording, live llms.txt URL](./resolved/help-followups-done.md) — RESOLVED 2026-10-06 in #478: one `suggest()` in `scoot-ipc`, no-push builds name no push module, every SEE ALSO ends on the live llms.txt
- [Live keymap query (`scoot msg binds`), default Super+? bind, and explicit unbind](./resolved/ipc-binds-query-done.md) — RESOLVED 2026-10-06 (PR #479)
- [Targeted input injection without moving seat focus](./ipc/targeted-input-injection.md) — the computer-use gap (research)
- [A coalesced `workspace` event on `subscribe`](./resolved/workspace-snapshot-event-done.md)
  — RESOLVED 2026-10-03 in #406: per-output `{active, counts[]}` snapshot (protocol 7)
- [Keyboard layout in IPC](./resolved/keyboard-layout-event-done.md)
  — RESOLVED 2026-10-03 in #404: `keyboard` query + `keyboard` subscribe event (protocol 6), read-only
- [Switch a specific output's workspace](./resolved/workspace-switch-targeted-output-done.md)
  — RESOLVED 2026-10-04 in #409: `FocusOutputWorkspaceIndex` (sibling tag, focus-follows), `focus-workspace-index N [--output ID]`
- [IPC bundle: usable rect, focus-workspace-index, ambient locked](./resolved/protocol-bundle-resolved.md) — RESOLVED 2026-09-15, no bump needed
- [No cap on concurrent IPC connections, and a half-closed client leaks one](./resolved/ipc-connection-cap-resolved.md) — RESOLVED 2026-09-16: 64 connections, refused with a reason past that, and a write-stall deadline that drops a peer which has stopped reading
- [Screenshot capture and encode run on the event-loop thread](./resolved/screenshot-encode-off-thread-resolved.md) — RESOLVED 2026-09-17 (PR #57): PNG encode moved to a single FIFO worker; per-connection ordering via refused-with-retry, 4 captures max globally, `wait-idle` unchanged
- [The accept loop swallows `EMFILE` and can spin the event loop](./resolved/accept-loop-emfile-resolved.md) — RESOLVED 2026-09-17 (PR #66): pending connections shed on `EMFILE` instead of spinning the accept loop; originally pre-existing, found reviewing the cap
- [The connection cap turns one client's leak into everyone's refusal](./resolved/connection-cap-denies-the-same-user-done.md) — CLOSED 2026-09-17 as an accepted tradeoff (no workload has hit it; per-pid sub-cap stays unbuilt as speculative); kept as the landing spot for a future "the bar cannot connect"
- [A large `msg type` blocks the event loop](./resolved/msg-type-blocks-event-loop-resolved.md) — RESOLVED 2026-09-17: `type` text capped at 16,384 characters per request (sized by measurement; worst case ~75ms), refused naming the limit and the split-workaround, counted in characters not bytes
- [`scoot msg` panics when its stdout reader goes away](./resolved/msg-client-broken-pipe-done.md) — RESOLVED 2026-09-17 (PR #62): per-write EPIPE handling at every client-binary stdio site, quiet exit 0; compositor unaffected
- [IPC focus actions run a full `apply` even when nothing moves](./resolved/focus-action-no-op-fast-path-done.md) — RESOLVED 2026-09-17 (PR #67): already-there focus actions skip `act` and run only the keyboard half, mirroring PR #54; relative steps deliberately left on the full path
- [XWayland stalled-paste test failed once under cargo test](./resolved/xwayland-stalled-pastes-flake-done.md) — RESOLVED 2026-10-28: a test race (a sibling test's fork holds the read ends until exec, so the pipe has not hung up); the test now pastes until one is admitted, bounded at 5 s
- [qemu-test phase 3e: `nh os switch` races the greeter's user manager shutdown](./resolved/qemu-test-3e-activation-race-done.md) (low) — RESOLVED 2026-11-07 (scoot-iso#82): phase 3e waits, bounded, for the greeter's user manager to settle; seen once and never reproduced, so no before/after rate
- [Probe Sunshine/Moonlight on the M2](./testing/moonlight-sunshine-on-m2.md) (low, filed 2026-10-04): KMS capture + uinput may already stream a `--tty` session; Asahi's DCP is the open question
- [Pin idle-notify activity on the pinch and hold paths](./resolved/gesture-idle-notify-test-done.md) — RESOLVED 2026-11-06: a real `ext_idle_notifier_v1` client watches the seat; a pinch or hold begin must resume it, and both tests fail with `announce_activity()` removed
- [Pin idle-notify activity on the remaining gesture paths](./testing/gesture-idle-notify-update-end-swipe.md) — pinch update/end, hold end and swipe are unpinned (low, filed 2026-11-07, #967 review)
- [Lab: WebMCP actually on in the published lab, and tested](./resolved/lab-webmcp-enabled-done.md) — RESOLVED 2026-12-03: one registration path with its status in `lab.snapshot().webmcp`, a real-Chromium check in CI (`lab/scripts/webmcp-check.cjs`), the origin-trial mechanism; the token itself is the next entry
- [Lab: the WebMCP origin trial token for www.scoot.sh](./testing/lab-webmcp-origin-trial-token.md) (medium, filed 2026-12-03; blocked: a person registers the origin): the mechanism landed, the token is `null`
- [CI: run the lab job when a Rust file a lab twin test reads changes](./testing/lab-twin-ci-filters.md) (low, filed 2026-12-01): `crates/scootui/src/surface.rs` alone never runs the lab job its twin test lives in
- [Run the photo wallpaper contrast set in CI](./testing/photo-contrast-ci.md) (low, filed 2026-11-30): `lab/scripts/photo-contrast.mjs` runs by hand only; needs cached photos and a headless session per look
- [CI wall-clock: the speed-ups left after #1018](./testing/ci-wall-clock-followups.md) (medium, filed 2026-12-01): 7 GB cache restored by five jobs, serial scootbar module loop, a nightly that reruns a green HEAD
- [CI: the macOS (scoot client) job is cancelled after ~16-21 min without ever getting a runner](./testing/ci-macos-runner-cancelled.md) (medium, filed 2026-12-01): six cancellations in one day failed `ci-ok` and dropped PRs from the merge queue
- [Confirm #1018 and #1066 on main](./testing/ci-post-merge-confirmations.md) (medium, filed 2026-12-01): first nightly `cargo test` run, release-plz's new install (run 46583298758), docs-only pushes starting nothing
- [look_leaves_cli editor_signals_are_really_delivered flakes on macOS under load](./testing/editor-signals-test-flake.md) (low, filed 2026-11-07): fails on about a third of full-suite runs on macOS, also on clean main; passes alone
- [Session launcher harness T23 reads env-at-graphical before it exists](./resolved/session-test-t23-race-done.md) — RESOLVED 2026-11-06 (`wait_graphical` gate plus an atomic publish in the fake systemctl; T1, T3 and T23)
- [Pin the look auto vanished-executable refusal](./resolved/look-auto-deleted-exe-test-done.md) — RESOLVED 2026-11-07: the check is now `unit_exe`; a missing and a `(deleted)` path are refused, and both tests fail with the check removed
- [Pin nested host-pointer re-announce and the floating-drag end on pointer loss](./resolved/nested-pointer-loss-tests-done.md) — RESOLVED 2026-11-07: a host `add_touch` re-announces the seat with the pointer still set and the pointer, its gesture objects and an open swipe must survive; a removed host pointer must end a floating drag; each test fails with its branch mutated
- [Run the scoot-session launcher harness in CI](./resolved/scoot-session-harness-in-ci-done.md) — RESOLVED 2026-10-05 (PR #453): `session-harness` CI job (sh + python3, ~20 s) with true activation semantics and the carried stale-graphical-target limitation pinned; the heal deliberately does not restart graphical-bound units

### Input
- [Second read()-based keyboard client gets an empty keymap](./resolved/keymap-fd-shared-offset-done.md) — RESOLVED 2026-10-27: each keymap send goes out on its own file description (fork `b65cbc5f` repin), so a second `read()`-based client reads the full keymap instead of zero bytes
- [`msg key` hard-codes `_L` modifier keysyms](./resolved/msg-key-modifier-resolution-done.md) — RESOLVED 2026-09-17 (PR #83): modifiers resolve through the keymap probe like `type_text` (either hand's key; toggle-option layouts work); `msg key A` still refuses
- [`msg type`: dead keys, compose, inactive layouts](./resolved/msg-type-dead-keys-compose-done.md) — RESOLVED 2026-09-18 (PR #121): two-key dead-led sequences from the session-locale compose table (é on `de`, dead-ASCII gaps closed — all 95 ASCII on all fourteen swept Latin layouts); inactive groups, lock/latch levels and `Multi_key` 3-key sequences stay refused
- [`zwp_tablet_manager_v2` (drawing-tablet input)](./resolved/tablet-v2-done.md)
- [[nested] pointer clicks never reach layer-shell surfaces](./resolved/layer-shell-pointer-clicks-done.md) — CLOSED 2026-09-21 as could-not-reproduce (gh #182): the issue's exact `--nested` probes deliver every click shape on current `main` and on the reported rev alike; kept as a wire-level pinning test, no compositor change. Shared root with #183 refuted for the input path.
- [Touchpad scrolling does not reach Chrome (axis source/v120/stop dropped)](./resolved/touchpad-scroll-chrome-done.md) — RESOLVED 2026-10-04: scrolls forward their real source, wheel `v120`, finger `stop` and relative direction (tty, nested, injected)
- [The session launcher's 1 s poll is the desktop's biggest idle wakeup source](./resolved/session-launcher-idle-poll-done.md) — RESOLVED 2026-10-05 (PR #453): the session wait blocks in `busctl wait` (Asahi: 4+32 ticks and 221+470 wakes per 60 s went to zero); loud poll fallback with per-round re-resolve
- [scoot's `[stack]` mapping reports 17 MB PSS at idle](./resolved/compositor-stack-pss-done.md) — CLOSED 2026-10-05 as a classifier artifact: the benchmark's `smaps.sh` credits each block's PSS to the next block's class, so a client shm buffer read as `[stack]` (live `[stack]` is 128 kB); no compositor change

### --tty / backend
- [Seat reconnect for the GPU scanout tier](./resolved/scanout-seat-reconnect-done.md) — high, filed 2026-10-10 (runtime-renderer plan): `tty/reconnect.rs` refuses scanout sessions, so a GPU `--tty` session that loses the VT-switch-back master race sits at `live: false` while pixman rebuilds and recovers. Extend the teardown-first rebuild (drop `ScanoutPresenter`s + `ScanoutBackend`s, new `GbmDevice` on the fresh fd, `try_scanout` per head, `Backend::replace_scanout` handoff, synchronous master proof) with its own Asahi live matrix. Gates the default flip to `auto`.
- [Config-file key for the DRM device](./resolved/tty-gpu-config-key-done.md)
- [Unprivileged `--tty` display stays dead after the seat daemon loses the VT-switch-back master race](./resolved/seatd-reacquire-after-vt-switch-done.md) — RESOLVED 2026-10-09 (live-spiked reopen disproves the same-client re-open, no behavior change): same-client re-open hands back the same master-less file (seatd reuses the entry, single `SET_MASTER`, close-to-zero frees); seat reconnect and close-to-zero remain -- see the follow-up below; kept `probe_held` pin for the `EBUSY`-vs-`EACCES` split
- [Recover the display scoot-side after the seat daemon loses the VT-switch-back master race: seat reconnect or close-to-zero](./resolved/seatd-reconnect-or-close-to-zero-done.md) — RESOLVED 2026-10-10 (route (a) seat reconnect ships: one fresh seat client per vacant switch back, teardown-first rebuild, synchronous master proof; 5/5 lost races recovered live on the M2): same-client re-open was already disproven; close-to-zero unneeded and untried
- [Switching back to a scoot `--tty` session fails to reactivate DRM while the greeter holds master](./resolved/vt-switch-back-greeter-master-done.md) — found live during #492's review (daily-drive: a VT switch is the recovery path back to a running session; not the 05b defect)
  — RESOLVED 2026-09-18: `[tty] gpu` names the device `--gpu` would
  (exactly that device, no fallback, fail-closed startup error; `--gpu`
  wins when both name one), verified live on the dev VM single-GPU
  (byte-identical default path, fail-closed refusal, flag precedence).
  The residual it carried -- confirming the Apple Silicon case on the
  reporter's own hardware -- is CLOSED 2026-09-18: the automatic search
  works there unattended, so `--gpu` is a convenience on that machine and
  not a requirement.
- [Background color not painted where no window covers](./resolved/tty-background-not-painted-done.md)
  — RESOLVED 2026-09-16: it always was painted. The smoke test's background
  sample pixel sat on the cursor, which only `--tty` draws. Closes the
  duplicate `testing/` entry that had the right diagnosis all along.
- [Same-VT no-op VT-switch warning](./resolved/vt-switch-same-vt-warning-done.md)
  — RESOLVED 2026-09-18: `change_vt` compares the request against the
  kernel's live displayed VT (`/sys/class/tty/tty0/active`, no new `Tty`
  field) before calling libseat, answering a new quiet `IgnoredSameVt`
  (plain IPC `Ok`) instead of the hedged `Requested` warning; unknown
  display falls back to asking. Real switch-away/back (pause/reactivate +
  modeset + byte-identical repaint) verified live, 5b unregressed.
- [`O_CLOEXEC` request is a no-op at the libseat layer](./resolved/tty-o-cloexec-noop-done.md)
  — RESOLVED 2026-09-18: the flag was dead (`LibSeatSession::open` takes
  `_flags` at the pinned rev, re-verified in source) and is removed; the
  guarantee it appeared to give still holds via libseat's
  `MSG_CMSG_CLOEXEC` receive, now pinned by a real-spawn test that also
  proves the bit load-bearing (a marker without it IS inherited — kept as
  the test's permanent positive control). Per-source audit filed under
  Security.
- [`--tty` quit sometimes logs a DRM "restore previous state" EPERM](./resolved/drm-teardown-restore-eperm-done.md)
  — RESOLVED 2026-09-18: strace-proven our own teardown racing itself (the
  restore-on-drop lives behind an `Arc` cloned into the event loop's DRM
  notifier, so it runs after the seat socket closes); `Tty` now pauses the
  device in its own `Drop`. Fail-first live 6/6 → 0/6.
- [`--tty` hotplug can only switch to a connector its current CRTC can drive](./resolved/tty-connector-switch-crtc-done.md)
  — RESOLVED 2026-09-18: `retarget` falls through to a CRTC switch
  (build-first-swap-on-success, no `Option<DrmSurface>` refactor — the
  ticket's anticipated refactor proved unnecessary once the per-CRTC plane
  claims were re-verified in source); total failure stays put and retries.
  Gamma LUT length re-read per CRTC, live control failed only on change.
  Four fail-first harness tests; the switch itself unverified live
  (single-CRTC dev VM), legacy blind-probe limit stated in the record.
- [`--tty` hotplug follow-up: both unreproduced paths confirmed live](./resolved/tty-hotplug-confirmation-done.md)
  — RESOLVED 2026-09-28: `NewMode` driven live both directions by QEMU Cocoa
  resize/fullscreen with Zoom To Fit on (session follows the new preferred,
  `wl_output.mode`/`done` reach clients); `MoveTo` driven live via
  Virtual-1 force-off / Virtual-2 force-on (`retarget` refused in place,
  `switch_crtc` moved to CRTC 44, modeset committed — session never black,
  windows followed). Rig notes: virtio-gpu `force` latch leaves sysfs stale
  for minutes (scoot's re-probe is authoritative), `unspecified` refused, a
  natural force event needs the synthetic-trigger pairing.

### Live looks (filed 2026-10-12)

Swap a whole-desktop look at runtime, with a tool, an IPC request and a
Stylix source. Epic and design first; the children are in order of the
first slice (non-Nix, compositor + bar + wallpaper) and then the rest.
Design and evidence: [`dev/research/live-looks-design.md`](../../dev/research/live-looks-design.md).
The bar's three children are in [scootbar's backlog](../scootbar/backlog/README.md#live-looks-filed-2026-10-12).

- [**Live-swappable looks across the scoot desktop (epic)**](./core/live-looks.md) (high)
- [The look format: the scoot-look crate, schema, value grammar, pure validation](./core/look-format.md) (high)
- [The five shipped looks as look.toml under looks/, validated in CI](./core/look-shipped.md) (high, blocked on `look-format`)
- [The compositor reads a look layer under the user's config](./core/look-layer-scoot.md) (high, blocked on `look-format`)
- [A look-scoped reload in scoot](./resolved/look-scoped-reload-done.md) (high) — RESOLVED 2026-10-15
- [Reload wallpaper wait as a deferred reply](./core/reload-wallpaper-deferred-reply.md) (medium)
- [Per-session look state for headless and `--private-look` sessions](./resolved/look-session-state-done.md) (medium, computer use)
- [`scoot look apply`: the atomic swap, scoped reloads, rollback](./resolved/look-apply-cli-done.md) (high) — RESOLVED 2026-10-15
- [`scoot look next`/`prev`/`random` and timed previews](./resolved/look-cycle-preview-done.md) (medium) — RESOLVED 2026-10-16
- [IPC: look-apply and looks requests, a look event](./resolved/look-ipc-done.md) (medium, computer use) — RESOLVED 2026-10-15
- [Golden screenshots per shipped look](./resolved/look-golden-screenshots-done.md) (medium, computer use) — RESOLVED 2026-10-16
- [Nix: the `programs.scoot.looks` catalog and the switch rule](./packaging/look-nix-catalog.md) (high, breaking)
- [`scoot look import-base16`: the one base16-to-token mapping](./core/look-import-base16.md) (medium)
- [Stylix becomes a synthesized `stylix` look instead of a layer above the look](./resolved/look-stylix-source-done.md) (high, breaking) — RESOLVED 2026-10-16
- [GTK, libadwaita, Qt, cursor and fonts follow a swap through dconf and the portal](./resolved/look-toolkit-live-done.md) (medium) — RESOLVED 2026-10-15
- [Qt palette under the Adwaita style ignores the look (measured)](./packaging/qt-adwaita-palette.md) (low)
- [ReGreet on GPU-less systems: set `GDK_DISABLE=gl,vulkan`](./resolved/regreet-gdk-disable-done.md) (medium, filed 2026-12-01; resolved 2026-12-01 in #1060): about 0.5 GiB to 170 MiB RSS at the login screen
- [Skip every udiskie keyring test, not two](./resolved/udiskie-skip-all-keyring-tests-done.md) — RESOLVED 2026-10-24: the shared udiskie default skips the whole of `test_keyutils.py` and `test_cache.py` (`TestPasswordCache` included), so Docker's default seccomp EPERM no longer fails the check
- [bump-downstream resolves tags via prefix glob; query the exact ref and peel](./resolved/bump-downstream-exact-ref-done.md) — RESOLVED 2026-10-24: the resolve queries the exact ref plus its peel, with an offline test that fails on the old glob
- [Bump the nixpkgs pin past the eMudhra/Comodo CA mitigation](./resolved/nixpkgs-pin-ca-mitigation-done.md) (low) — RESOLVED 2026-10-21
- [`apply` follows an in-dir symlink for a leaf while `build` refuses all symlinks](./resolved/look-apply-symlink-leaf-done.md) (low) — RESOLVED 2026-10-29: both tools locate a static leaf through one symlink-free walk, so a symlinked leaf or `apps/` directory refuses in `apply` and `build` alike
- [Look leaves for mako, wob, fcitx5 and the night light](./resolved/look-leaves-daemons-done.md) (medium) — RESOLVED 2026-10-15
- [Look leaves for swaylock, fuzzel and the pickers](./resolved/look-leaves-launchers-done.md) (medium) — RESOLVED 2026-10-15
- [Look leaves for foot, Helix, btop and starship](./resolved/look-leaves-terminal-done.md) (medium) — RESOLVED 2026-10-16
- [The greeter's look](./resolved/look-greeter-done.md) (low) — RESOLVED 2026-10-16
- [Retire the Nix look registry](./resolved/look-nix-retire-registry-done.md) (medium, last) — RESOLVED 2026-10-16
- [Authoring: look new, watch and preview capture](./resolved/look-authoring-done.md) (medium) — RESOLVED 2026-10-16
- [`scoot look install` from a path, export and save](./resolved/look-install-done.md) (low) — RESOLVED 2026-10-17
- [Bundle the maintainer's vinyl-sunset image and retheme the look](./resolved/vinyl-sunset-image-done.md) (medium) — RESOLVED 2026-10-17
- [install.sh `--look` installs the catalog and applies a look](./resolved/look-install-sh-done.md) (medium) — RESOLVED 2026-10-15
- [install.sh: say clearly that `--system` adds the login-screen entry, and warn about a per-user copy](./resolved/install-sh-system-clarity-done.md) (medium) — RESOLVED 2026-10-17
- [Later: flake `lookPacks` output for `programs.scoot.looks`](./resolved/look-packs-flake-done.md) (low, later)
- [User and community look targets: render any app from a template](./core/look-user-targets.md) (medium)
- [Later: opt-in automatic look switching](./resolved/look-auto-switch-done.md) (low, later) — RESOLVED 2026-11-07: `--schedule`, `--follow-portal` and `--sun`
- [`look auto --sun`: switch looks at sunrise and sunset](./resolved/look-auto-sun-done.md) (low) — RESOLVED 2026-11-07: the Sun's altitude from `--latitude`/`--longitude`, a daily timer arming a one-shot UTC timer for each boundary
- [Nix: pass the night-light latitude and longitude to `look auto --sun`](./resolved/look-auto-sun-nix-done.md) (low) — RESOLVED 2026-11-07: a note in the night-light page; no module declares the units
- [`look auto --follow-portal`: follow the desktop light/dark setting](./resolved/look-auto-follow-portal-done.md) (low) — RESOLVED 2026-11-07: a path unit on the dconf database, polarity-compared so one external flip is one swap
- [Later: accept context-bearing path strings in `programs.scoot.looks`](./resolved/look-packs-context-strings-done.md) (low) — RESOLVED 2026-11-07
- [`scoot-look validate` passes a look whose wallpaper image is missing](./core/look-validate-missing-wallpaper.md) (low, filed 2026-11-28)
- [Re-shoot the site look screenshots after the per-look wallpaper composition](./resolved/site-look-screenshots-recompose-done.md) — RESOLVED 2026-12-01 (PR #1026): all eight looks re-shot with `scripts/look-preview-shot.sh` on current chrome; three alts rewritten

### Found reviewing the shell-app extractions (2026-10-18)

- [Keyboard `leave` when a client destroys its only surface](./resolved/keyboard-leave-on-last-surface-destroy-probe-done.md) — RESOLVED 2026-11-05 (test-only: `leave` arrives in every case probed; the six-case test is kept).
- [scootctl look wiring tests race on `STARSHIP_CONFIG`](./resolved/scootctl-starship-env-race-done.md) — RESOLVED 2026-10-27 (test-only, no new code: the injection fix landed in #711; this PR verifies 50/50 under load and audits the remaining env users as safe).
- [look_ipc second-swap test flakes when the lock holder exits early](./resolved/look-second-swap-timing-flake-done.md) — RESOLVED 2026-10-27 (test-only: in-process exclusive lock held until the second request is answered, 300 ms grace removed; 50/50 green).

### Core / config / rendering
- [A lock action, scoot msg lock, and idle-lock in scoot's config](./core/lock-action-and-idle-lock.md) — medium, filed 2026-12-01: scoot can query a lock but not start one; no bind, no IPC request, no idle timeout
- [A core action that scrolls the view to a column](./core/scroll-view-to-column.md) — medium, filed 2026-10-31 (touchpad swipes, #820): a swipe follows the fingers then eases back when the target column is already fully visible; only the focus ring moves
- [Slide animation follow-up: open/close fade](./resolved/animation-open-close-fade-done.md) — RESOLVED 2026-10-26: tiled windows fade in on open and out on close behind the same gate (fade-only, no scale; closes retain last buffers bounded at 8 × one duration)
- [Slide animation follow-up: workspace-switch slide](./resolved/animation-workspace-switch-slide-done.md) — RESOLVED 2026-10-26: workspace switches slide the incoming strip as one viewport offset (no new option; per-output, lock/reload snap, empty snaps)
- [Slide animation follow-up: vertical slide](./resolved/animation-vertical-slide-done.md) — RESOLVED 2026-10-26: the slide interpolates y with the same curve, retarget-from-visual and damage discipline (PR #749); stacked-column y moves glide instead of jumping
- [Merge the window switcher (PR #1033)](./resolved/window-switcher-merge-done.md) — RESOLVED 2026-12-01: rebased onto main `fb86f0db` (after #1025, #1028, #1032, #1071), re-verified, and resolved inside the PR so it lands with the merge
- [Smithay's KeyboardHandle::input allocates on every key press](./core/keyboard-input-allocates.md) — low, filed 2026-12-01 (#1033): 1–2 allocations per key before scoot's filter
- [Window switcher: round-2 review nits from #1033](./core/switcher-review-nits.md) — low, filed 2026-12-01: a misplaced doc line, a byte-order test, Shift-fallback precedence; from #1078, a nested leave cancels IPC cycles too
- [Window switcher: destroying a virtual keyboard commits an open cycle instead of cancelling it](./core/switcher-virtual-keyboard-destroy-commits.md) — medium, filed 2026-12-01: an unconfirmed switch when a VNC server or agent keyboard disconnects mid-Alt+Tab (found in #1078's review)
- [Slide animation follow-up: spring easing](./resolved/animation-spring-easing-done.md) — RESOLVED 2026-10-26: an optional `"spring"` easing (baked 65-entry table, ~9% overshoot, same retarget-from-visual and damage discipline); still lands exactly and idles (PR #751)
- [Lock blur follows the live per-output wallpaper](./resolved/lock-screen-per-output-blur-done.md) — RESOLVED 2026-11-06: scootbg keeps a small blurred PNG per output (made on the decode thread with the pixels, rewritten only when an output's wallpaper choice changes) in `$XDG_RUNTIME_DIR/scootbg-NAME.lockscreen/` with a `name<TAB>file` index; `scoot-locker` passes one `-i OUTPUT:FILE` per line over the built blur and the color
- [Idle lock shows a blank white screen with no prompt](./resolved/lock-screen-blank-no-prompt-done.md) — RESOLVED 2026-10-24: the white frame was the locker's own default (swaylock paints white with no background configured); every emitted config now carries a background, and the default lock shows the look's wallpaper blurred with an always-visible indicator and an unlock message
- [`scoot look list` prints every look twice (shadowed duplicates)](./resolved/look-list-shadowed-duplicates-done.md) — RESOLVED 2026-10-29: home-manager copied the source again as `hm_<name>`, so the two halves linked different store paths; both now link one, and a later entry with the winner's manifest directory is not a shadow (PR #799).
- [nested binds the host's own wayland socket, talks to itself, and deletes the host socket on exit](./resolved/nested-steals-host-wayland-socket-done.md) — RESOLVED 2026-10-17: the bind excludes `$WAYLAND_DISPLAY` and skips every other live socket via a pre-bind connect probe, so a lock file alone never takes a name; `run` refuses loudly instead of timing out if the session still bound the host's name
- [look apply reports reloaded compositor but decorations keep the old look until restart](./resolved/look-apply-compositor-appearance-not-live-done.md) — RESOLVED 2026-10-26: verified live on current main (all five shipped looks swap background and focus ring, ~7067 px of the new color per screenshot); added a focus-ring live-reload regression test
- [webtop page names no glibc tag and the install page does not warn off Alpine/musl](./resolved/webtop-docs-glibc-tag-done.md) — RESOLVED 2026-10-27: webtop names the glibc floor and tags, Install warns off Alpine/musl, curl-(23) pipe noise documented as fallout
- [look apply refuses the whole look when the installed foot is older than initial-color-theme](./resolved/look-apply-older-foot-refuses-done.md) — RESOLVED 2026-10-27: `foot --version` is probed at render time and foots before 1.26 (the release that added the themed sections and `dark`/`light` values; Debian 13 ships 1.21.0) render the legacy `[colors]` fragment with a note, or downgrade off the `--check-config` refusal when the version does not parse; genuinely broken fragments still refuse, install.sh flags an older foot, and the install page names the 1.26 floor
- [A global reduced-motion setting](./core/reduced-motion.md) — medium, filed 2026-11-28: one switch every animated surface honors (the default look moves)
- [Compositor toasts for scoot's own actions](./core/compositor-toasts.md) — medium, filed 2026-11-29: brief, history-free feedback (screenshot copied, config reloaded with errors), never in the notification center, fully configurable
- [A disconnected client keeps its socket until another client's request](./core/killed-client-socket-lingers.md) — low, filed 2026-11-29: run the backend's cleanup after a flush that killed a client, so it sees the hang-up
- [Frosted backdrops for cards, center, toasts and pickers](./core/frosted-backdrops.md) — medium, filed 2026-11-29: one shared blur path; preblur on the CPU tier, opaque under reduced transparency
- [**Generative wallpaper styles: flat subject, duotone, line art, pixel art**](./resolved/wallpaper-generative-styles-done.md) — RESOLVED 2026-12-01 (#1020): lab scene layers fill, emblem, linework and the filters duotone, pixelate, outline, with six library scenes baked to WebP
- [Wallpaper render style chain: composable post-process styles over any scene](./core/wallpaper-style-chain.md) — medium, filed 2026-12-01: no scene can take a finish (film, paper-cut, riso, outline, halftone, woodblock, tilt-shift, hatching, watercolor)
- [G-buffer: scene3d layers write no ID, so layer-scoped styles leak over the room](./core/wallpaper-style-chain-scene3d-ids.md) — medium, filed 2026-12-01: blocked on #1056; must land before the first G-buffer stage ships
- [Flat lay: an orthographic music still life on scene3d](./core/scene3d-flat-lay.md) — medium, filed 2026-12-01: music scene 3, mostly content on scene3d
- [Morning keys through blinds](./core/scene3d-morning-keys.md) — medium, filed 2026-12-01: keys, plant and blinds props
- [Practice corner](./core/scene3d-practice-corner.md) — medium, filed 2026-12-01: guitar, speaker and books props
- [Listening room, isometric cutaway](./core/scene3d-listening-room.md) — medium, filed 2026-12-01: last, after scenes 1–5 prove the lighting
- [Vinyl backgrounds](./core/wallpaper-vinyl-backgrounds.md) — medium, filed 2026-12-01: the wallpaper itself as a record (user request)
- [scene3d follow-ups from review](./core/scene3d-followups.md) — medium, filed 2026-12-01: scatter, glass kinds, rain coverage, budget headroom
- [Wallpaper places: skyline, town, bridge, rooftop, street, observatory, diorama](./core/wallpaper-places.md) — medium, filed 2026-12-01: no layer draws a city, town, bridge or street, and only one cabin has lit windows
- [Rooftop and bridge wallpaper layer nits after #1037 and #1064](./core/wallpaper-rooftop-nits.md) — low, filed 2026-12-01: rooftop ignores a stricter keep-clear margin, `towerX` is unused without the tower, the lab chunk is past 900 kB
- [city3d: a 3D city wallpaper on the scene3d layer](./core/wallpaper-city3d.md) — medium, filed 2026-12-01, unblocked now that scene3d has landed (#1047): the SVG skyline cannot draw a city in perspective
- [Scene pipeline capabilities: determinism harness, critique loop, camera solver, bake budgets, variants, aspects, CC0 intake](./core/scene-pipeline-capabilities.md) — medium, filed 2026-12-01: GL determinism is not in CI, agents cannot preview or sweep, one scene is one wallpaper
- [Scene variant sets: light/dark, time of day and season from one scene, with scootbg selection](./core/scene-variants.md) — medium, filed 2026-12-01: design settled (lab spec, look format, scootbg CLOCK_REALTIME timer), no code
- [Per-output aspect matrix: bake 16:9, 16:10, 21:9 and 9:16 per scene, scootbg picks the nearest](./core/scene-aspect-matrix.md) — medium, filed 2026-12-01: non-16:9 outputs show a cover-crop
- [Bake: composite GL layers straight to the canvas, pool render targets, then raise the 2-GL-layer cap](./core/bake-gl-composite.md) — low, filed 2026-12-01: each GL layer round-trips through WebP and base64
- [Asset intake: decimate in a worker thread with a wall-clock kill](./core/asset-intake-worker-timeout.md) — low, filed 2026-12-01: a high-valence vertex still makes decimation slow (100k tris: 18.9 s)
- [Wallpaper nature and atmosphere: sea, clouds, terrain light, fog, aurora, deep sky](./core/wallpaper-nature-atmosphere.md) — medium, filed 2026-12-01: no GL layer draws lit water, clouds, mist or hour light; `caustics` removed for its license
- [Look apply: restyle client apps at the transition's midpoint](./core/look-apply-client-restyle-midpoint.md) — low, filed 2026-12-01: the chrome and bar fade with the wallpaper, but terminals, toolkits, helix and btop flip at the start
- [scootnotify and scootlaunch cross-fade with the wallpaper on a look change](./core/shell-apps-look-crossfade.md) — low, filed 2026-12-01: the fade is shared scootui code, but nothing carries the timing to those apps
- [Look picker follow-ups: 4K repaint cache, backdrop key, stalls, retired lenders](./core/picker-followups.md) — low, filed 2026-12-01: deferred findings from the review of #1050
- [Chrome fade and wallpaper transition start on one clock](./core/chrome-wallpaper-fade-sync.md) — low, filed 2026-12-01: the ring and bar start at the reload, the wallpaper after scootbg decodes
- [App colors: name Flatpak ids in KNOWN_HUES](./core/known-hues-flatpak-ids.md) — low, filed 2026-11-30: com.spotify.Client keys as "Client"; look up the whole id first
- [Site: bump Starlight to 0.43 so .mdx uses astro's markdown pipeline](./core/site-starlight-mdx-bump.md) — low, filed 2026-12-01: after #1017 the lockfile carries two `markdown-satteri` and `internal-helpers` versions; `.mdx` renders through the older one
- [Restyle the docs site in the shared design language](./core/site-redesign.md) — low, filed 2026-11-29: keep Astro/Starlight, theme it from tokens generated from the looks, serve the lab at /lab
- [Lab: export re-raster at 1280x800, wallpaperBytes slot, bundle and asset gate edge cases](./core/lab-export-and-gate-followups.md) — low, filed 2026-12-01: follow-ups from the #1025 and #1046 reviews (the first `.glb` the bundle gate will refuse)
- [Follow-ups from the 2026-12-02 merge train](./core/train-followups-2026-12-02.md) — low, filed 2026-12-02: held password dots for a wipe-at-Enter locker, glow-fade bench at max radius, chip lettering, the scootlock idle-test flake that turned main red once
- [Lab: a first-class wallpaper generator (generate, compare, keep new backgrounds)](./core/lab-wallpaper-generator.md) — medium, filed 2026-12-02 (user request): today only a reseed control in the File tab; the style, sweep, critique and export calls are API-only
- [Native scene renderer (Rust, tiny-skia) so `scoot look new` can generate wallpapers](./core/native-scene-renderer.md) — low, filed 2026-11-30: scene specs (and the lab's shader and terrain3d layers) render only in the lab's Chromium today; scoot loads the baked WebP
- [frostline's committed wallpaper.webp does not match its scene](./core/frostline-webp-stale.md) — low, filed 2026-12-01: a re-bake changes frostline's WebP, identically with main's script; the other seven reproduce byte for byte
- [Refit the scene raster cost model's SVG terms (thin tall blobs, stacked ridges)](./core/raster-cost-svg-refit.md) — low, filed 2026-12-01: two valid SVG-only specs measured 1.37x and 1.9x the bound, on main too
- [Looks: follow-ups to shipping the eight and retiring the five](./core/looks-after-retirement.md) — medium, filed 2026-11-28: nine feature screenshots under the retired looks (seven more predate the new pickers and cards), the lab fidelity gate behind #995/#996/#998, launcher selected-row and inactive-ring contrast, `LOOKS_SINCE`
- [Dark looks' inactive focus ring is below 3:1 on the background](./core/look-dark-inactive-ring-contrast.md) — low, filed 2026-10-30 from the #824/#825 reviews: ginger-night and moonrise 1.5, vinyl-sunset 2.5 (music-desk `urgent` 2.9); retune or accept, plus validator rounding and a pin
- [corner_radius surface clip: runtime toggle, opaque-region coverage, X windows](./resolved/corner-radius-clip-followups-done.md) — RESOLVED 2026-11-02: a runtime toggle is a real stale-pixel bug on damage-tracked backends and now forces a full repaint on reload; the opaque cut is covered at age 1 through a real pixman tracker; XWayland windows are documented as rounded-but-unclipped (PR #868).
- [scoot-look test litter in the system temp dir](./resolved/scoot-look-test-litter-done.md) — low, filed 2026-10-16 from the #634 review: `tmp_case` in `crates/scoot-look/src/main.rs` never removes its per-case dirs
- [A refused managed X window costs the server fds](./resolved/xwayland-refused-cost-fd-leak-done.md) — RESOLVED 2026-10-26: not a leak, the test asserted on the fd ledger's unswept upper bound (17 dead resize-pool records); it now measures a swept delta over its own baseline with the cap kept
- [`scoot --help`/JSON config section list omits `[virtual_input]`](./resolved/help-config-sections-omit-virtual-input-done.md) — RESOLVED 2026-10-28: the help and JSON now render from one `CONFIG_SECTIONS` table that also gained `[animation]` (missing too) and is pinned to the config file's own tables; a note names the restart-only keys
- [CPU-tier output swap with empty bindings can strand a headless output reporting live:true](./resolved/cpu-swap-empty-bindings-strand-done.md) — RESOLVED 2026-10-28: the CPU swap no longer drops unbound fresh heads (they take the hotplug `Added` shape, as on the GPU tier) and a proven swap with nothing presenting reports `live:false`; the decisions are pinned headlessly, the end-to-end strand was not reproduced on hardware
- [`scoot --version`](./resolved/cli-version-flag-done.md) — RESOLVED 2026-09-21: `scoot --version` and `scootctl --version` print `scoot <version> (ipc protocol <N>)` from one shared helper (no drift, no session needed); the bare `version` word stays the remote IPC request by deliberate spelling decision.
- [[nested] top-layer content missing from frames with no toplevels](./resolved/layer-content-without-toplevels-done.md) — CLOSED 2026-09-21 as could-not-reproduce (gh #183): a real Top-layer bar with a committed buffer draws with zero toplevels on current `main` and on the reported rev alike (live `--nested` matrix + harness pixel pins); the field symptom is the designed bufferless-bar shape (zone reserved, nothing painted), so the client had almost certainly committed no buffer — no compositor change.
- [`--width`/`--height` are unbounded `i32`s](./resolved/width-height-bounded-done.md)
  — RESOLVED 2026-09-17: refused past 65535 per axis at parse (the most DRM
  itself can report for a mode axis); `Rect::inset`/`right()`/`bottom()`,
  `scroll_into_view` and the arrange on-screen test saturate.
- [`[binds]` capital letter parses but never fires](./resolved/binds-capital-letter-done.md)
  — RESOLVED 2026-09-17: single ASCII letters fold to lowercase at
  config-parse time with a warning (`"A"` means plain `a`, not `shift+a`);
  `msg key A` still refuses.
- [Per-frame `Vec` alloc in the cursor fallback path](./resolved/cursor-element-per-frame-alloc-done.md)
  — CLOSED DELIBERATE with measured numbers: the fallback `vec![...]` is
  already the minimal allocation (448 bytes, capacity exactly 1, ~107ns net
  per call), firing 0 times/sec at idle and at most ~62.5/sec during dirty
  `--tty` frames; the ticket's push-into-a-local-`Vec` shape allocates 4x
  the bytes (1792, measured), and a persistent buffer's ripple costs more
  than ~7µs/s saves. Pinned by capacity tests.
- [Flake: parked-captures poll sees an extra `frame_serial` advance under full-suite load](./resolved/screencopy-parked-poll-flake-done.md)
  — RESOLVED 2026-09-18 (test-only): the filed mechanism was corrected
  (`delivered`-lag at park time, measured at an unmoving serial — not an
  advance between park and poll); quiescence wait plus synchronize-then-assert
  retry, production pin untouched
- [A `present()` skipped for an in-flight flip consumes that frame's damage](./resolved/present-skip-eats-frame-damage-done.md)
  — RESOLVED 2026-09-18 (PR #107): the filed in-flight shape self-heals
  (Smithay extends empty damage with history); the real loss was the
  refused commit/page-flip arm (freed slot kept a fresh age, retry read
  `None`, no vblank owed) — fixed with `note_write_failed` (free slot +
  clear age, per-slot) and a bounded frame-timer retry (3 consecutive
  refusals, then quiet).
- [A screencopy frame parked for a lock's blank is never re-armed after the vblank confirm](./resolved/screencopy-parked-across-lock-confirm-done.md)
  — RESOLVED 2026-09-17 (PR #93): `confirm_lock` itself owns one
  `ensure_ticking()` (structural — future confirm paths inherit it);
  parked frames deliver post-confirm, pixel-verified blank.
- [Cursor frames while VT-paused](./resolved/cursor-frame-callback-when-paused-done.md)
  — RESOLVED 2026-09-17: `render()` (and the frame-callback dispatch) is
  skipped while the `--tty` session holds no DRM master, so a paused
  session neither renders frames `present()` would drop nor wakes clients
  to paint them; reactivation still mode-sets and repaints fully.
- [`wl_surface.offset` moves the cursor hotspot](./resolved/cursor-surface-offset-hotspot-done.md)
  — RESOLVED 2026-09-18: PR #106's NEEDS-UPSTREAM triage re-derived and
  overturned (Smithay's own anvil does the decrement compositor-side, so
  scoot can too). `Cursor::note_surface_commit` decrements the hotspot by
  this commit's `buffer_delta` (saturating — both operands are
  client-controlled `i32`), gated on the active cursor surface; four
  fail-first harness tests.
- [The pointer starts at the output's origin, not centred](./resolved/pointer-starts-at-origin-done.md)
  — RESOLVED 2026-09-17: centred once at startup through
  `pointer_move_quietly` (no idle-timer reset, no focus, no interaction
  serial); resize and VT-switch reactivation leave it where the user left
  it; the smoke test's park-the-pointer workaround stays as harmless
  protection.
- [`auto` renderer request: gpu on real hardware, cpu in VMs and headless](./resolved/renderer-auto-policy-done.md) — RESOLVED 2026-10-10: `--renderer auto` / `SCOOT_RENDERER` / `[renderer] backend = "auto"` through a pure `render/policy.rs` (flag > env > config precedence, KMS-driver + GBM/EGL + `GL_RENDERER` software checks, one INFO line, reload request-diff fix). Default is `auto`.
- [Swap cpu <-> gpu at runtime over IPC](./core/runtime-renderer-swap.md) — research, filed 2026-10-10 (runtime-renderer plan): `scoot msg renderer` query + `set` without restarting clients, headless/nested first, `--tty` second. Design gate: no client kill (target must import every advertised and live dma-buf, else refuse); teardown-first; refuse while locked.
- [Measure cpu vs gpu scanout on virgl/venus and vmwgfx](./core/renderer-auto-virtual-gpus.md) — research, filed 2026-10-10 (runtime-renderer plan): flip those `auto` rows to the gpu tier only on >10% bench numbers over ≥4 rounds; no such host exists in this project today.
- [Measure nested gpu+dma-buf vs cpu on real hardware](./core/renderer-auto-nested.md) — research, filed 2026-10-10 (runtime-renderer plan): `INNER_RENDERER` bench variable on the M2, same >10% rule before nested `auto` picks the gpu.

### Packaging and releases (filed 2026-09-29)

Project-wide, not tied to one binary; the bar's own Nix package is
[scootbar's `nix-package`](../scootbar/backlog/resolved/nix-package-done.md).

- [Independent versions per shipped binary](./resolved/independent-versioning-done.md) — RESOLVED 2026-10-07 in #495: per-crate versions (trio lockstep, bar independent), `scripts/version` plan/check/changelog, per-package flake versions, version CI job, contributor `docs/versioning.md` and user `reference/versions.md`; superseded 2026-10-13 by one repository-wide version (`docs/versioning.md`)
- [Vendored sources, third-party licenses, advisories](./resolved/vendoring-and-licenses-done.md) — medium: what every distro package needs first (two git-fork dependencies vendor and resolve offline) — RESOLVED 2026-10-07 in #491
- [Release artifacts](./resolved/release-artifacts-done.md) — RESOLVED 2026-10-07 in #498: tag-triggered release workflow with dry run, vendored tarball, portable glibc binaries for both architectures, SBOM, checksums, keyless provenance, per-package changelog notes
- [A Nix binary cache for users](./resolved/nix-binary-cache-done.md) — RESOLVED 2026-10-07 in #499: verified serving (all Linux outputs), clean-machine proof, trust/rotation docs on site/start/binary-cache
- [Arch packages](./resolved/arch-package-done.md) — RESOLVED 2026-10-08 in #517: six PKGBUILDs (release and `-git`) in `packaging/arch/`, built and linted in CI. [Debian and Ubuntu packages](./resolved/deb-package-done.md) — RESOLVED 2026-10-08 in #528 (build from the release tarball). [RPM packages](./resolved/rpm-package-done.md) — RESOLVED 2026-10-08 in #526.
- [A Stylix target for the compositor](./resolved/scoot-stylix-target-done.md) — medium (M6): window borders, background, cursor and wallpaper from the scheme, the way `programs.scootbar` already themes the bar — RESOLVED 2026-10-03 (PR #407)
- [Nix: a wallpaper color beside Stylix's image is refused, and only the log says so](./resolved/stylix-wallpaper-color-trap-done.md) (low): from the #407 review — RESOLVED 2026-10-04 in #426
- [Publish: binaries on Cachix, the flake on FlakeHub](resolved/nix-publishing-done.md) (medium) — RESOLVED 2026-10-04 in #410
- [Nix: crane, so compiled dependencies are cached](./resolved/nix-crane-done.md) — medium: was ready once Cachix received pushes — RESOLVED 2026-10-04 in #420
- [A user-facing docs site, with internal notes moved out of docs](./resolved/docs-site-done.md) (medium) — RESOLVED 2026-10-08: verify-first pass, every "What to do" bullet landed (49 pages live at https://www.scoot.sh/ with llms.txt sets, search, gates green); contributor-tree remainder already split to [docs-contributor-tree](./resolved/docs-contributor-tree-done.md)
- [Contributor tree: internal notes out of docs/ into dev/, links updated](./resolved/docs-contributor-tree-done.md) — RESOLVED 2026-10-08 in #545: conservative move (backlogs/roadmap stay per PR #447), benches/spikes/forks.md/guide/research-testing to `dev/`, repo-wide link updates, stubs kept for the maintainer's `.claude/` hand
- [The docs-site build stays green when a referenced asset is missing](./resolved/docs-site-asset-check-done.md) (low) — RESOLVED 2026-10-07 in #504: `check-assets` gate (every asset url/src/srcset in `dist/`, base-aware) plus the missing-font-plus-image fixture
- [Theme follow-ups: upstream gtk/qt win, QT_PLUGIN_PATH composes, bar font from the look](./resolved/theme-precedence-followups-done.md) (high, filed 2026-10-06 from #474's review)
- [Docs site HTML links to raw `.md` twins instead of pages](./resolved/site-md-links-done.md) (high) — RESOLVED 2026-10-06 in #476: post-build rewrite of relative `.md` links in `*.html` only, plus the `check-md-links` gate
- [A systemd session for scoot](resolved/scoot-systemd-session-done.md) (medium) — RESOLVED 2026-10-04 in #416: greeter-started sessions get `graphical-session.target`, the activation environment and a clean shutdown
 - [Paved path to a full lightweight desktop](./resolved/desktop-paved-path-done.md) (epic, high, filed 2026-10-04): inventory (session+greeter/XWayland provided, nine slots missing, eight partial) and the `programs.scoot.desktop.enable` + `look` design — with fifteen children, one implementer each: [profile](./resolved/desktop-profile-done.md) (high, resolved PR #432), [idle policy + lock screen](./resolved/desktop-idle-lock-done.md) (high, resolved PR #435), [notifications](./resolved/desktop-notifications-done.md) (high, resolved PR #441; mako now, scootnotify later), [launcher](./resolved/desktop-launcher-done.md) (resolved PR #451; fuzzel now, scootlaunch later), [capture stack](./resolved/desktop-capture-done.md) (resolved PR #459; portal backends, PipeWire, grim/slurp, chooser, screenshot keys), [polkit + secrets](./resolved/desktop-auth-secrets-done.md), [audio/brightness/media keys + OSD](./resolved/desktop-audio-osd-done.md), [clipboard](./resolved/desktop-clipboard-done.md) (high, resolved PR #443; lean cliphist now), [night light](./resolved/desktop-nightlight-done.md) (low, resolved PR #472; wlsunset now, gammastep for location), [power](./resolved/desktop-power-done.md) (medium, resolved PR #465; PPD plus logind/UPower policy and the desk-aware charge limit), [theme/look](./resolved/desktop-theme-look-done.md) (fonts, cursor, GTK/Qt, dark mode), [apps](./resolved/desktop-apps-done.md) (resolved PR #484; foot, opt-in pcmanfm, keyboard WiFi/Bluetooth pickers, trayless udiskie), [default keymap](./resolved/desktop-keys-done.md) (high: brightness, volume, media, screenshot and desktop-action keys), [display arrangement](./resolved/desktop-displays-done.md) (medium, resolved PR #482; scoot-native profiles, stock kanshi cannot drive the read-only write half), [input method](./resolved/desktop-input-method-done.md) (low, off by default; resolved PR #512) — EPIC RESOLVED 2026-10-07 (14/15 children shipped then; input method has since landed as its own entry)
- [scoot-session ends the login when the user manager re-executes](resolved/session-manager-reexec-done.md) (high) — RESOLVED 2026-10-04 in #425: every NixOS switch re-execs the user manager, and one `is-active` poll inside that window read as "scoot stopped"; the launcher now tells "not active" from "could not ask"
- [`graphical-session.target` is reached before the session has a display](./resolved/graphical-session-after-display-done.md) (high) — RESOLVED 2026-10-05 in #431: the service pulled the target in at fork time, so `ConditionEnvironment=WAYLAND_DISPLAY` units (swayidle) skipped every login; a launcher-started `scoot-session.target` now gates the target on the display import
- [Desktop profile user units start in every graphical session](./resolved/desktop-profile-units-leak-done.md) (high) — RESOLVED 2026-10-05 in #454: idle, mako, clipboard watchers and the profile-managed bar were `WantedBy` `graphical-session.target`, so they started in GNOME/KDE/niri/Hyprland too; bound to `scoot-session.target`, which the home-manager side installs itself
- [Fourth example look: moonrise (chill)](./resolved/look-moonrise-done.md) (medium) — RESOLVED 2026-10-05 in #437: the night-sky Unsplash illustration as a registered `desktop.look` with the full example set
- [The desktop look writes dconf, but the NixOS module never enables programs.dconf](./resolved/nixos-dconf-for-theme-done.md) (high, filed 2026-10-06 from the scoot-iso review) — RESOLVED 2026-10-06 in #483: the profile turns on `programs.dconf.enable` as a default, so home-manager's activation lands the look's `color-scheme`
- [Each greeter session leaves two dbus-daemons and a closing logind session behind](./resolved/greeter-session-leak-done.md) (medium) — RESOLVED 2026-10-06 in #468: logind `KillUserProcesses` scoped to the greeter user through `KillOnlyUsers`, so the greeter's leftover buses die with its session and other users' lingering processes are untouched
- [kunifiedpush-distributor runs in minimal sessions at 15 MB PSS](./resolved/kunifiedpush-sessions-done.md) (low) — RESOLVED 2026-10-08 in #538: no portal backend pulls it in (nothing advertises the Push portal); the benchmark sessions carried it via the harness's system-wide Plasma (`requiredPackages`, every graphical session), which a pure scoot profile never installs — docs-only, mask the user unit on Plasma boxes
- [Remove the standalone scootctl client](./resolved/remove-scootctl-done.md) (medium) — RESOLVED 2026-10-05 in #464: `scoot msg` is the only client; no compatibility link
- [Drop compatibility aliases for scoot's own old names](./resolved/drop-compat-shims-done.md) (medium) — RESOLVED 2026-10-06 in #475: `homeManagerModules` goes away clean, no alias period
- [Always compile in xwayland](./resolved/xwayland-always-done.md) — RESOLVED 2026-10-14 in the docs review: `default = ["gpu-scanout", "xwayland"]`, the `-xwayland` packages collapsed (stream X default-on, stream G collapse in PR #588)

### Security
- [Live `wl_shm` pools per client](./resolved/shm-pool-count-cap-done.md) — RESOLVED 2026-09-17: at most 128 live pools per Wayland client (refused with `InvalidStride`, released on destroy/disconnect); the byte total stays open behind an upstream size accessor (proven unknowable at the pinned rev). **But see the entry below: the fd/mapping bound it documents is not the bound it has.**
- [The live-pool cap does not bound fds or mappings, which is what its docs claim](./resolved/shm-pool-cap-misses-retained-fds-done.md)
  — RESOLVED 2026-09-17: claims corrected everywhere (pool count bounds
  live objects + the address-space envelope, not fds/mappings), and the
  real fix landed as a per-client live-`wl_buffer` cap (512, refused with
  a protocol error per creating interface, released on destroy/disconnect)
  that catches exactly the bypass shape. The open ticket's
  "upstream-gated" expectation proved wrong -- buffers are fully
  observable, unlike pool internals.
- [No cap on Wayland connection count](./resolved/wayland-connection-cap-done.md) — RESOLVED 2026-09-18: the EMFILE-on-accept kill is fixed (Wayland listener sheds like the IPC one; pre-fix binary proven dead live, post-fix alive), and the count itself is closed as an accepted tradeoff (any usable count admits the two greedy connections that fill the table, so a count denies shells while stopping nothing)
- [A global fd/buffer ceiling across Wayland connections](./resolved/wayland-global-fd-ceiling-done.md) — RESOLVED 2026-09-18: a compositor-wide pressure ceiling with a shed strategy — newcomers shed past 128 free fds (Wayland EOF, IPC refused with a reason naming the pressure), past-grace creations (128 buffers / 64 pools) refused with the interfaces' own protocol errors, under-grace clients never refused for another's greed; sized from live measurement (idle 14, +foot 17), proven live with a 374-connection horde plus shed/survive/recover
- [Every compositor fd must carry close-on-exec](./resolved/spawn-fd-cloexec-audit-done.md) — RESOLVED 2026-09-18 (audit + test-only pin, no production change): every fd source verified at creation — event-loop, channel, listener/spare/accepted-socket, seatd, shm/dmabuf receipt, sealed memfds, libinput/udev, transient file reads — measured live on headless and `--tty` (every non-stdio fd carries the bit; an IPC-spawned child inherits none) with pinned sources re-verified where libraries create the fd; the spawn pin now also covers socket, `try_clone` and eventfd markers, each proven sensitive by neutering
- [Pin the fd-pressure grace conjunction's boundaries](./resolved/fd-pressure-grace-boundary-pins-done.md) — RESOLVED 2026-09-18 (pin, no behavior change): `pressure_refusal`'s pure conjunction split out as `pressure_refusal_for` and pinned at both operators and both graces (129 refused, 128 passes; either half alone passes); the ceiling record's 400 stands as "two at grace", the permitted maximum is 404

### Packaging / tooling
- [Run the design lab locally against your own looks (scootctl lab)](./packaging/local-design-lab.md) — low, filed 2026-12-01: route (b) of the lab packaging, reusing the `/lab/` bundle; open question is read-only vs write-back
- [Package the design lab](./resolved/design-lab-packaging-done.md) — RESOLVED 2026-12-01: the lab's static bundle (`nix/design-lab.nix`, its own derivation) is served at www.scoot.sh/lab/, with a build-time allowlist gate (`lab/scripts/check-bundle.mjs`) and the bundled packages' licenses; the local app is [local-design-lab](./packaging/local-design-lab.md)
- [Slim the scoot ISO under GitHub's 2 GB release-asset cap](./resolved/iso-slim-under-2gb-done.md) — RESOLVED 2026-10-28 (scoot-sh/scoot-iso#20): x86_64 1,908,867,072 bytes (CI), aarch64 1,972,770,816; speechd off, live firmware trimmed, xz squashfs; CI failed above 2,000,000,000 bytes. SUPERSEDED 2026-10-28 by scoot-iso#21: the cuts and the gate are reverted; see [online-iso-default](./resolved/online-iso-default-done.md) and [iso-distribution](./core/iso-distribution.md)
- [Online ISO as the default build, offline ISO as a build-it-yourself option](./resolved/online-iso-default-done.md) — RESOLVED 2026-10-29 in scoot-iso#21: two untrimmed flake outputs (`iso`, `iso-offline`), the build script's `--offline`, both boot-tested in CI; publishing an ISO is parked in [iso-distribution](./core/iso-distribution.md)
- [Automate the Nix pnpm-deps hash bump for dependabot site PRs](./resolved/pnpm-deps-hash-automation-done.md) — RESOLVED 2026-11-05: `scripts/update-pnpm-deps-hash` (Linux) rewrites the pin; the docs-site job names it on a hash mismatch
- [Nix package can reach neither GPU tier](./resolved/nix-gpu-tiers-done.md)
  — RESOLVED 2026-09-21 (gh #177): `packages.scoot` force-links libEGL
  (niri's `--no-as-needed` trick, Linux-only) so packaged `--renderer gles`
  reaches the OS's EGL drivers (dev-VM proof: `the GLES renderer is up`
  over llvmpipe); new `packages.scoot-gpu` carries `gpu-scanout` (`ldd`
  shows libgbm); a `dlopen` pre-flight turns a missing libEGL into the
  designed startup error (proven live with the library hidden). Mesa ICDs
  stay the host OS's by decision. Test 4 on Asahi stays open; roadmap row 6
  fixed toward done-on-paper at the same time (also closes #178.6).
- [`packages.scoot` ships `scootctl` too](./resolved/scoot-package-ships-scootctl-done.md)
  — RESOLVED 2026-09-21: `cargoBuildFlags = [ "-p" "scoot" ]` (packaging
  matches the docs; the split is the documented design and the `scootctl`
  derivation already shows the shape). `packages.scoot` bin carries only
  `scoot` on both systems (the 529440-byte redundant `scootctl` is gone,
  byte-count matched to #172's pre-fix `ls`); wrappers, `apps` and module
  checks all still resolve, live IPC proven against the packaged pair.
- [home-manager `sessionScript` vs `configFile` override](./resolved/hm-session-script-path-done.md)
  — RESOLVED 2026-09-21 (gh #174): script path derived from `configFile`'s directory (`scoot/session.sh` by default, byte-identical), `hmRelocated` pins the pairing.
- [CI never exercises the Nix packaging](./resolved/ci-nix-packaging-done.md)
  — RESOLVED 2026-09-21 (gh #173): `nix flake check -L` every PR (Linux + macOS jobs, each its own systems) plus `nix fmt --check` over all tracked `.nix`; `nix build .#scoot .#scootctl` main-only (5m10s cold, zero cache reuse — per-push tax declined).
- [NixOS session entry can't launch a shell](./resolved/nixos-session-command-done.md)
  — RESOLVED 2026-09-21 (gh #171): `session.command` (nullOr str, default null = bare `--tty`, byte-identical) takes the full `Exec=` line — append shape and wrapper-script path both expressible, HM `sessionScript` pairing documented both sides.
- [Flake polish: `homeModules` alias, Darwin default, nixfmt](./resolved/flake-polish-done.md)
  — RESOLVED 2026-09-21 (gh #175): `homeModules` alias over legacy `homeManagerModules` (both evaluate identically), Darwin HM default `null` (files-only; explicit `package` still wins), `compositor-deps.nix` formatted, formatter un-aliased to `pkgs.nixfmt`. Flake-only, zero `.rs`.
- [Nix `src = self` invalidates the build on doc-only edits](./resolved/nix-src-fileset-done.md)
  — RESOLVED 2026-09-18: `src` is a `lib.fileset` union of `Cargo.toml`,
  `Cargo.lock`, `crates/` (every other `./` read in the flake re-verified
  eval-time); the old working-tree copy also dragged `target/` + `.git`
  along, so `src` drops from ~1.1 GB to ~3.3 MB in-store and doc/target
  edits no longer move the drv. Proven by `nix build` (aarch64-darwin).
- [`x86_64-darwin` in `systems` breaks `flake check --all-systems`](./resolved/flake-x86-darwin-system-done.md)
  — RESOLVED 2026-09-18 as deliberate exclusion: the pinned nixpkgs
  (26.11) throws at `legacyPackages.x86_64-darwin` before any per-system
  definition is reached, so the system is dropped (a whole-tree repin to
  26.05 declined on cost); the Darwin client path is arch-independent,
  so `cargo build` from source stays open on Intel Macs.
- [`flake.nix` description drift](./resolved/flake-description-drift-done.md) (nit)
  — RESOLVED 2026-09-18: top-level `description` names both (compositor on
  Linux, `scoot msg` client on macOS); `meta.description` is per system
  (Linux reads `crates/scoot/Cargo.toml`, Darwin names the client). A fully
  single-sourced fix is loader-impossible (top level must be a syntactic
  attrset, `description` a string literal — both proven live), so the top
  level stays one literal by fiat.
- [`smoke-test.sh` hardcodes temp paths](./resolved/smoke-test-temp-prefix-done.md) — RESOLVED 2026-09-17: every temp path derives from `$SMOKE_PREFIX` (unset = byte-identical legacy defaults); two concurrent runs with different prefixes proven green
- [`smoke-test.sh` background check samples the cursor under `--tty`](./resolved/tty-background-not-painted-done.md)
  — RESOLVED 2026-09-16, together with the `--tty` entry above that had
  independently (and wrongly) filed the same failure as a compositor bug.
- [virtual-input protocol-error tests race EPIPE after the server closes](./resolved/virtual-input-protocol-error-epipe-done.md)
  — RESOLVED 2026-10-05 (test-only): poison rides the round trip's own flush and `expect_error` drains read-side-only on I/O errors before deciding
- [Enhanced hardware/DRM testing ideas](./testing/hardware-testing-ideas.md) (research)
- [screencopy/window_commit timer tests flake under parallel load](./resolved/screencopy-window-commit-timer-flakes-done.md) — RESOLVED 2026-10-27 (test-only: quiescence wait before parking in `park_across_deferred_lock` and `outlives_locker`; 50/50 parked green, full `cargo test` 2831/0).
- [scootbg-mem fd-close test races on fd reuse](./resolved/scootbg-mem-fd-close-test-race-done.md)
  — RESOLVED 2026-10-03 (already landed in #331): the dev+ino identity check was in the tree 4 minutes before the ticket was filed; verified with 46 green suite runs plus mutation checks.
- [cursor_hide tests read the host cursor theme](./resolved/cursor-hide-tests-theme-hermetic-done.md)
  — RESOLVED 2026-10-03 in #394 (test-only): fixtures pass a nonexistent theme by value, forcing the built-in arrow.
- [Dispatch flood tests die on fd-pressure kills under a pressured process table](./resolved/dispatch-flood-fd-pressure-flake-done.md)
  — RESOLVED 2026-09-20 (test-only): both dispatch halves run under the icon test's treatment (raised `RLIMIT_NOFILE` ceiling with verified headroom — 896 free for the 512-retaining fill, 384 for the fd-less single-pixel flood — plus budget-cause pinning by message); the single-pixel flood now takes the shared `FD_FLOOD_LOCK`. The `immed`   twin reproduces identically and is left for a follow-up per the ticket's scope.
- [Two more dispatch floods in the same fd-pressure class (`immed`, second-client)](./resolved/dispatch-flood-remainder-flake-done.md)
  — RESOLVED 2026-09-20 (test-only): the `immed` twin takes the same two-line treatment (headroom + budget-cause pin by message), second-client takes headroom only (it asserts the fill succeeds); both locks and checks on the test thread.
- [Pin the budget cause by message in the two bypass-loop cap tests](./resolved/bypass-loop-cap-cause-pin-done.md)
  — RESOLVED 2026-09-20 (test-only): per-call-site message pins (`maximum of 512 live buffers`) with the helper's code-only stance left standing for its other users; proven vacuous-then-biting (`prlimit 650` green-while-guarding-pressure pre-fix, loud red post-fix).
- [`msg_broken_pipe`'s unbounded `accept()` wedges the suite on a transient connect failure](./resolved/msg-broken-pipe-accept-hang-done.md)
  — RESOLVED 2026-09-20 (test-only + one config stanza): 30s accept deadline in the fixture (loud `TimedOut` naming the cause, `resume_unwind` across the join) plus `.config/nextest.toml` backstop (`period = 60s, terminate-after = 2`, ~15x above the 7.72s measured max); `Command` timeout deliberately left to the backstop.
- [Bind-before-spawn in the `msg_broken_pipe` fixture](./resolved/broken-pipe-bind-race-done.md)
  — RESOLVED 2026-09-20 (test-only): `serve_once` takes an already-bound listener, so program-order `bind` → spawn closes the bind-vs-connect race (before-control 21/22 with one 30.01s race-red, after 22/22 green); 30s deadline and 2s regression test unchanged.
- [Test socket paths overflow macOS `SUN_LEN` under a long `$TMPDIR`](./resolved/fixture-socket-sun-len-done.md)
  — RESOLVED 2026-09-20 (test-only): `socket_path` now builds `scoot-ep-{pid}-{nanos-lo32-hex}-{tag}.sock` (32–34-char filenames, 81–83 total against the dev Mac's 49-byte `$TMPDIR`); pre-fix `SUN_LEN` failure reproduced on the Mac, 4/4 green after, full Linux gate green. macOS CI is check-only, so coverage is local-only by construction.
- [No CI: every verification run is manual and self-reported](./resolved/ci-test-run-done.md)
  — LANDED 2026-09-19 (PR #140): `.github/workflows/ci.yml` runs fmt,
  clippy, `cargo nextest run --workspace`, `cargo test --workspace`, the
  `--headless` smoke test, and an `ldd` pair asserting the default build
  links no `libgbm`/`libEGL` while the `--features gpu-scanout` build does
  — all through `nix develop`; plus a macOS `cargo check` of the `scoot
  msg` client. 4m30s warm, 8m05s cold. What CI cannot cover (`--tty`, a
  DRM/VT seat, GPU hardware, `--nested`, performance) is named in the
  workflow's own header.
- [Extract a shared test harness; split the largest test files; adopt `cargo-nextest`](./resolved/large-test-file-organization-done.md)
  — RESOLVED 2026-09-16: `compositor/test_support.rs` now carries the
  real-client harness the five largest suites each reimplemented; the two
  biggest are split by concern; `cargo-nextest` is on the dev VM and in the
  documented verification set. Same tests, same assertions, 707 fewer lines
  of duplication.

### Found reviewing the webtop fixes (2026-09-19)

- [Every host configure is acted on immediately](./resolved/coalesce-host-configures-done.md)
  — RESOLVED 2026-09-20: a later configure only overwrites an
  allocation-free queue slot and the next render drains at most one size per
  frame tick (live flood: 81 modes pre-fix, 25 post-fix release); a failed
  resize's never-rendered size is `delete_mode`d off the failure path. The
  unbounded product and the in-place GLES resize stay open as stated in the
  record.
- [`smoke-test.sh` defaults to a shared target dir](./resolved/smoke-test-binary-default-done.md)
  — RESOLVED 2026-09-20: SCOOT/SCOOTCTL default to the invoking tree
  (`$CARGO_TARGET_DIR`, else the script's own repo) with SCOOTCTL always
  paired next to SCOOT (same build); any unresolvable binary fails loudly
  before launch, and the header prints path + source + mtime. Silent
  wrong-binary runs are now either loud failures or auditable in the log.

### Field reports from the webtop deployment (2026-09-19)

Both filed as GitHub issues from running scoot nested inside webtop — the
deployment target `README.md` names. **Both RESOLVED 2026-09-19**, shipped
together as one PR since they are one field report.

- [`--nested` ignores every configure after the first](./resolved/nested-follow-host-resize-done.md)
  (issue #144) — RESOLVED. A `--nested` session now follows the host
  window's size for its whole life, not just the first configure. The
  design question the issue asked is answered in the code rather than
  inferred: two entry points, `Host::apply_first_configure` (a failure is
  fatal — nothing is on screen yet) and `Host::apply_resize` (a failure
  logs and keeps the session at the size it was), over one private core.
- [A clean disconnect logs at INFO, flooding an idle session](./resolved/clean-disconnect-log-flood-done.md)
  (issue #145) — RESOLVED. Only the `ConnectionClosed` arm moved to
  `debug!`; all the diagnostic value the logging was added for is in the
  `ProtocolError` arm, which stays at `warn!`. Ten connect/bind/disconnect
  cycles now add zero lines to an `info`-level log.

### Requested 2026-09-19

Filed together and **sequenced behind the `scootctl` split and milestone 6**
at the user's direction. The `blocked:` field on each records that ordering;
none of them is technically blocked, so the sequencing is a choice and can
be revisited.

- [Multi-output: more than one monitor at a time](./resolved/multi-output-superseded.md)
  — SUPERSEDED 2026-09-28 (docs-only triage, no live gap): the original spec
  is archived with a section-by-section landing map. The live tracker is
  [Milestone 19](../roadmap/19-multi-output.md) (phases A–F done, E included
  2026-09-25, `--tty` drives every connected monitor), and the
  [remainder](./resolved/multi-output-remainder-done.md) — RESOLVED
  2026-10-14 in the docs review (its scale/mode surface landed 2026-09-29;
  position and a live mode change are the
  [follow-up](./resolved/output-position-and-live-mode-done.md)).
- [Cycle outputs left and right, wrapping](./resolved/output-cycle-binds-done.md)
  — RESOLVED 2026-10-03 in #400: `focus-output-left/right` + `move-window-to-output-left/right` (wrapping ring in scoot-core); defaults retargeted.
- [Nested scoot waits forever at startup against a host that accepts but never answers](./resolved/nested-startup-wedge-done.md)
  — RESOLVED 2026-10-06 in #469: the startup handshake waits at most 10 s, then a loud host-naming error and exit 1 for the supervisor to retry.
- [Night light on outputs with no gamma LUT (Apple DCP): warm the image in scoot's renderer](./resolved/nightlight-without-lut-done.md)
  — RESOLVED 2026-10-06 in #473: no LUT, but the DCP exposes per-CRTC `CTM`, so the ramp's white endpoints go out as a diagonal S31.32 matrix (exact at default gamma, zero per-frame cost).
- [output_power test set_mode_off_reaches_every_holder races under load](./resolved/output-power-test-race-done.md)
  — RESOLVED 2026-10-07: test-quality fix, `wait_for_event` and the second-output registry wait use a 10 s wall-clock deadline instead of a fixed roundtrip budget.
- [Cursor overlay plane follow-ups](./resolved/cursor-overlay-followups-done.md)
  — RESOLVED 2026-10-07 in #492: stale-flip floor on the lit gate, off-output twin skip + cache clear on cursor rebuild, single-overlay yield to a marked window; doc nits and the fork rebase note with it.
- [scoot panics when seatd dies under a running session](./resolved/seatd-loss-panics-done.md)
  — RESOLVED 2026-10-07 in #489: fork commit `fdf424d` (repinned) returns `ConnectionLost` instead of panicking; the session shuts down cleanly with exit 1.
- [Audit the fork decisions](./resolved/fork-decisions-audit-done.md)
  — RESOLVED 2026-10-08 (this PR), docs-only: every carried commit group classified against the fork rule with its constraint re-checked against the pinned fork source (rev `fdf424d`); no decision found wrong, so no code changed. The class 2/3 gaps (XWayland selection + hooks, XDND, pixman edge, buffer scale, XSETTINGS flush) are now recorded with their rejected scoot-side routes in `dev/forks.md`'s "Decision audit" section; all were already priority routes in the entry below.
- [Which fork changes could live in scoot instead](./resolved/fork-changes-in-scoot-done.md)
  — RESOLVED 2026-10-08: per-commit verdicts against the pinned fork rev, all in `dev/forks.md`; nothing moves (one delete at the next rebase), no follow-up tickets.

- [Persistent workspaces: a decision](./core/persistent-workspaces.md) — low, filed 2026-09-29 (scootbar research): the top-requested bar feature vs scoot's deliberately dynamic set
- [Pointer-button presses don't activate browser modal buttons, and virtual button hold doesn't persist across IPC calls](./resolved/pointer-button-popups-done.md)
  — RESOLVED 2026-10-05, not a defect: a held press across IPC calls drags
  and popup buttons activate (headless proof); the filing screenshots showed
  a Share button disabled behind an open chooser and clicks aimed at the page
- [The first pointer move after a client ends a popup grab lands at the old position](./resolved/pointer-motion-after-popup-grab-end-done.md)
  — RESOLVED 2026-10-03 in #396: `settle_popup_grab` unsets the seat pointer grab (serial-guarded), mirroring the dismiss path.
- [A real maximize](./resolved/maximize-done.md)
  — RESOLVED 2026-10-03 (PR #391): per-window maximized state filling the usable area, bar visible; fullscreen wins while both hold
- [Per-output scale/mode configuration surface](./resolved/per-output-scale-mode-done.md)
  — RESOLVED 2026-09-29: `[[outputs]]` entries by output name set each
  output's scale (live on reload) and mode (startup and replug), proven on
  the Asahi M2 Air's eDP-1 + DP-1 (`Asahi.md` Test 16). `apply`/`test` stay
  refused.
- [Per-output position, and a live mode change on reload](./resolved/output-position-and-live-mode-done.md)
  — RESOLVED 2026-10-08 in #525: `position = [x, y]` per `[[outputs]]` entry (placed startup/hotplug/reload, overlaps and gaps allowed) and live mode changes (headless resize, `--tty` hotplug-path `NewMode`, `--nested` still refused).
- [Usable area is one pixel narrower than the output after a scale reload](./resolved/usable-area-shrinks-after-rescale-done.md)
  — RESOLVED 2026-10-03 in #395: reload files the Space (ceil) geometry when no layer reserves space (Smithay ceil vs round).
- [Workspace shortcuts: no numbered bind, and no move-to-index action at all](./resolved/workspace-index-keybindings-done.md)
  — RESOLVED 2026-09-20: `Super+1`..`9` focuses and `Super+Shift+1`..`9`
  carries-and-follows (new `MoveWindowToWorkspaceIndex` core/IPC/config
  action mirroring `FocusWorkspaceIndex`'s ignore-out-of-range rule); agent
  window placement is absolute, not stepped.
- [An action that sets a column's width directly](./resolved/set-column-width-done.md)
  — RESOLVED 2026-09-21 (gh #204, PR #206): `set-column-width N` (0-based
  into `[layout] column_widths`, out-of-range ignored) through core → IPC →
  shared grammar → docs; no default bind, no protocol bump, toggle still out.
- [No config reload](./resolved/config-reload-done.md) — RESOLVED 2026-09-20:
  `scootctl reload` re-applies gap, appearance and keybindings live with an
  applied-vs-refused reply; scale/gpu/renderer/autostart/cursor stay
  startup-only and refuse with a message. Failed reloads keep the running
  config; `--tty` VT recovery binds are un-strippable.
- [SIGHUP trigger for config reload](./resolved/reload-sighup-trigger-done.md)
  — RESOLVED 2026-09-21: `kill -HUP` drives the same shared reload path with
  no reply channel (the applied/refused summary goes to the log); default
  terminate disposition fully replaced, composes with the SIGCHLD reaper,
  children keep default HUP. inotify stays out; `scootctl` gets no handler.
- [Consuming scoot from another flake, and the missing home-manager module](./resolved/flake-consumer-and-home-manager-done.md)
  — RESOLVED 2026-09-20: README Install carries the consumer snippet and
  `docs/nix.md` owns the fuller section; thin `programs.scoot` modules on
  both sides (free-form `settings` via `pkgs.formats.toml`, opt-in
  additive login-screen entry defaulted off, portals.conf installed by
  default). Hermetic eval + content checks under `nix flake check`;
  module-rendered configs proven live through a real `--headless`
  session (empty, binds-with-quoting, wrong-type fail-safe).
- [No way to emit a default config file](./resolved/default-config-command-done.md)
  — RESOLVED 2026-09-20: `scoot --print-default-config` emits a commented
  starting file to stdout, generated from the live defaults, parsing back to
  all of them exactly.
- [`--print-default-config --write`: refuse-to-overwrite convenience](./resolved/default-config-write-done.md)
  — RESOLVED 2026-09-21: the follow-up the entry above left open. `--write`
  places the same emission at the default location (parents created, `0o600`,
  symlinks refused as themselves) and refuses loudly — one winner under
  concurrency — instead of overwriting; no custom path, no `scootctl`
  surface.
- [`scoot --help` hides `--renderer` under `--tty`](./resolved/cli-help-tty-missing-renderer-done.md)
  — RESOLVED 2026-09-20: one-line `--help` fix (`--tty` usage line names
  `[--renderer pixman|gles]`, no behavior change) plus a usage-vs-parser
  pinning test; the stale unconditional `--tty`-warns-and-keeps-pixman
  claim corrected everywhere it appeared.
- [CPU vs GPU rendering, measured on a real GPU](./resolved/gpu-vs-cpu-measured-done.md)
  — RESOLVED 2026-09-21 on the user's Apple M2 under Asahi Linux. The
  extrapolation held and then some: GPU scanout costs **4.2–5.1x less
  compositor CPU** under damage (llvmpipe had it ~1.5x *worse*), draws the
  same pixels bar the cursor's antialiasing, and draws ~0.2 W *less* power —
  for +7–16 MB RSS. Offscreen GLES reached **parity** with pixman where
  llvmpipe measured 18–31x. Both tiers use zero CPU at idle. Two
  methodology lessons: the VM's unpaced-injection benchmark measures nothing
  on hardware 14x faster per IPC round trip (damage gets coalesced away), and
  "confirm which tier is live" nearly failed because the compositor
  colorized redirected logs.
- [Rounded window corners](./resolved/rounded-window-corners-done.md) — the cost
  is not the corners, it is that a rounded window is no longer opaque, so
  what is behind it can no longer be skipped. Measure with *overlapping*
  windows; a single-window benchmark will show nothing. Milestone 6 changes
  the calculus, which is why it is sequenced after it.
- [Fractional-scale ring-hole drift in the painted-ring origin refresh](./resolved/ring-hole-fractional-drift-done.md) — RESOLVED 2026-09-21: the reuse check compares `plan.inner`/`plan.outer` too (one more comparison on the already-computed plan, still allocation-free); pinned by the ticket's x=1→2 instance fail-first plus an in-harness brute-force sweep (1.25/1.5/1.75/1.33) and an integer-scale never-repaints test.
- [Ring and content corners do not line up at fractional scale](./resolved/rounded-ring-content-fractional-mismatch-done.md)
  — RESOLVED 2026-09-21 (gh #205, PR #207): ticket hypothesis falsified
  (2.0 fails like 1.5); real cause was `src: None` defaulting to logical
  size on physical-pixel strip buffers — explicit full-buffer `src` both
  strips, GLES fixed by the same change.
- [dma-buf capture buffers for `ext-image-copy-capture-v1`](./resolved/screencopy-dmabuf-capture-done.md)
  — RESOLVED 2026-09-28 (verdict-only, no code change): documented don't-build.
  Filed out of milestone 6 stage 4, which was expected to cover it and
  should not have: importing a client's dma-buf and *rendering into* one are
  different capabilities. All four blockers re-verified against current `main`
  and the pinned fork rev `e7130254` (no write path in `deliver`, render vs
  texture sets still differ, `DmabufConstraints` still needs a `DrmNode` the
  GPU-less target lacks, the pixman cache-drain landmine still live) — and no
  measured client need: `grim` captures into `wl_shm`, quickshell's
  `ScreencopyView` captures into `wl_shm` off dmabuf-feedback readiness, and
  the tree holds no other capture consumer. Reopen on a measured client need,
  benchmarked against the shm path.
- [README rewrite: helpful, concise, aimed at the user](./resolved/readme-rewrite-done.md)
  — RESOLVED 2026-09-20: the third item of this queue, worked as an audit +
  tightening pass rather than a rewrite (PR #132 had already given
  `README.md` its front-door shape). Every checklist item verified by
  running, not reading: keys table vs defaults, config example vs
  `Config::default()`, both `--help` outputs live, all 31 protocol
  versions against a live `wayland-info` dump, all 15 README anchors
  mechanically. Five doc corrections, one precision restructure (dmabuf's
  own subsection anchor), and one code bug filed-not-fixed (`scoot --help`
  hides `--renderer` under `--tty`).
- [README + docs consistency re-audit](./resolved/readme-rereview-done.md)
  — RESOLVED 2026-09-21 (coordinator-directed, no gh issue): every
  user-facing surface since PR #159 re-verified against `README.md` and
  `docs/` (both `--help` outputs and `--print-default-config` run live,
  defaults vs `Config::default()`, binds vs defaults, IPC actions vs
  `scoot-ipc`, protocol versions unchanged). Twelve of thirteen
  surfaces already consistent; six fixes — README "Not yet" retitled
  past one-output, three stale one-output sentences in `docs/`,
  the `nix.md` live-defaults paste (missing `corner_radius`,
  `cursor_theme`/`gpu` shown as defaults while unset), and one word
  in the CI paragraph.

### Found asking how a session starts its own programs (2026-09-19)

One question — *"how do we handle startup exec of other processes like
Waybar, fuzzel, browsers?"* — turned up one confirmed bug, since fixed
([every spawned child became a zombie](./resolved/spawned-children-never-reaped-done.md),
resolved 2026-09-20: a `SIGCHLD` handler plus a tracked-pid drain reaps
exactly what `State::spawn` started), and two gaps. They share a mechanism
(what a session owes the programs inside it) but are separately actionable.

- [`XDG_CURRENT_DESKTOP` is set nowhere, so a portal has no backend to pick](./resolved/session-environment-and-portals-done.md)
  — RESOLVED 2026-09-20: `XDG_CURRENT_DESKTOP=scoot` exported unconditionally
  plus `XDG_SESSION_TYPE`/`XDG_SESSION_DESKTOP` filled where no logind set
  them (one pure `resolve`, applied in-process and per spawned child, pinned
  by unit + live-child tests and a smoke-test section); activation
  propagation decided as the session script's job (documented with both
  shapes); `resources/scoot-portals.conf` shipped (`default=gtk`,
  capture via `wlr` — xdg-desktop-portal-wlr ≥ 0.8.0 speaks
  `ext-image-copy-capture`, and its Screenshot portal shells out to ext-only
  `grim`, so the ticket's "no backend speaks ext" premise is superseded with
  sources cited). Flake install wiring filed as the packaging remainder;
  live portal proof impossible on the dev VM (no portal stack installed).
- [Nothing documents how to start a bar or a launcher, and `--` takes one command](./resolved/startup-programs-and-autostart-done.md)
  — RESOLVED 2026-09-20: "Starting a session" documented (`session.sh` +
  webtop `/defaults/startwm.sh` variant, in `docs/configuration.md` with a
  README pointer), `[autostart] commands` built as a flat list of action
  strings through the shared `scootctl::action` parser (fail-open per
  entry, entries first in file order then the `--` command, no supervision),
  home-manager left as a pointer for the flake ticket. The entry's design
  argument stands: config is *state*, the session script is *behavior*, and
  the reason that line holds is that one vocabulary parses in three doors.
- [Docs gaps found converting a real NixOS config](./resolved/nixos-conversion-docs-gaps-done.md) — RESOLVED 2026-09-21 (gh #178): CHANGELOG session-identity strings + repo-move notice, a migration section in `docs/nix.md`, a packaged-renderer pointer on the live-defaults reference, an end-to-end session example on the new `session.command` surface, the `scoot msg reload` one-liner. Two premises stale at fix time, corrected not preserved: the roadmap row (fixed by #198 already) and the renderer premise (fixed by #198's GPU tiers).

### GPU tier completion (filed 2026-09-22)

Survey of what the README/`docs/tty.md` still name as missing on the
optional GPU tier. pixman stays the default and GPU-free operation stays a
hard requirement; this is "the GPU tier is complete and safe", not "GPU
becomes the primary path". Work order: exporter → client fullscreen + format gate → candidates →
capture-cursor → resize-in-place → syncobj → nested dmabuf → VRR.
`screencopy-dmabuf-capture` (above) was gated on measured need, and closed
2026-09-28 as a documented don't-build for lack of one.
- [Widen the scanout framebuffer exporter](./resolved/gpu-direct-scanout-exporter-done.md) — RESOLVED 2026-09-22: `NodeFilter::All` (a `Node` filter is inert: client dma-bufs carry no node without v6 `set_sampling_device`); force/refusal halves pinned and watched firing live on the dev VM under an uncommitted `ANY`-bit experiment. Found the next gate instead of direct scanout: the swapchain format match.
- [Primary-direct format gate](./resolved/gpu-primary-direct-format-gate-done.md) — RESOLVED 2026-09-23 (PR #228, with the candidates ticket's primary-plane half): a fullscreen window covering its output goes primary-direct, flags decided per frame (`ALLOW_SCANOUT | ANY` only for an eligible frame -- unlocked, covered, no capture stream, nothing translucent or rounded -- no primary bit on any other frame); a capture-streamed output stays composited (forcing per frame measured a net loss). Live on the dev VM at default config; ~50x less compositor CPU than llvmpipe compositing there.
- [Honour client fullscreen](./resolved/client-fullscreen-done.md) — RESOLVED 2026-09-22: a per-window fullscreen state in `scoot-core` (covers the output while its column is focused, keeps its slot, restores exactly), wired to xdg `set_fullscreen`, the wlr request + state bit, IPC `toggle-fullscreen`/`set-fullscreen` and `Super+f`; the `top` layer is hidden from drawing, pointer and keyboard under it. Also fixed frame learning pairing a commit with the wrong configure.
- [Scanout candidates + scanout-tranche feedback](./resolved/gpu-scanout-candidates-done.md) — RESOLVED 2026-09-23 (PR #230; the primary-plane half with the format gate above, PR #228): the fullscreen window covering an output gets per-surface feedback with a `scanout` tranche (the advertised pairs the primary plane accepts, `target_device` the display device) while the output may go direct, reverted at once when the covering window changes and, for a lock/stream/translucency, on the first frame after a 2 s hold; `wp_presentation` reports `zero_copy` for the surface scanned out directly. Overlay-plane candidates split out below.
- [Captures lose the pointer on the scanout tier](./resolved/capture-cursor-parity-done.md) — RESOLVED 2026-09-23: the pointer in a capture is the request's on every backend and renderer -- `paint_cursors` honoured, IPC `screenshot` `cursor` field (default drawn in, `--no-cursor`) -- by re-rendering the cursor's region from the frame's own elements where the frame does not already match; the scanout tier reads what rode a plane from the `DrmCompositor`. Headless/nested screenshots now show the pointer (they never drew one; the dispatch assumed they did). An overlay-planed cursor's possible underlay hole is filled whatever was asked; a stream's region buffers are pooled; a no-cursor session is not re-served on pointer-only moves. Dev VM: arrow pixels identical across the scanout and dumb tiers, exactly one cursor through primary-direct captures; a 0.4-0.9 ms region per pointer-requesting capture on the llvmpipe scanout tier.
- [Captures allocate a whole frame per capture](./core/capture-whole-frame-allocations.md) — low (computer use): the read-back and the IPC copy allocate multi-MB buffers per capture, and screenshot latency tracks their page faults more than any capture work (found reviewing PR #231).
- [GLES resize in place](./resolved/gles-resize-in-place-done.md) — RESOLVED 2026-09-23 (PR #232): a GLES resize reallocates only the renderbuffer, keeping the EGL context, shaders, client textures and device; a size over the context's limit is refused up front; any other failure falls back to a pinned rebuild, then refuses as before. Dev VM (LTO off): 3.95 ms → 15.7 µs per resize (pixman 11.3 µs); `--nested` drag 17.0 → 14.7 ms CPU per size, the rest being llvmpipe's frame at the new size.
- [Explicit sync, `linux-drm-syncobj-v1`](./resolved/linux-drm-syncobj-done.md) — RESOLVED 2026-09-23 (PR #233): offered on the GPU scanout tier only, where the display device (or failing that `/dev/dri/renderD128`) passes Smithay's syncobj-eventfd probe (every `renderD*` in order); acquire points waited on with eventfd blockers (signalled points: one ioctl, no eventfd; sources removed on surface destroy and disconnect; 64 outstanding waits per client, then `wl_display.no_memory`); release points held for composited frames until their flip (frames never shown release at once, no fence wait on pause/activate), direct buffers already held until off the plane; 128 live timeline objects per client (since 2026-09-24: 128 retained timeline fds, see client-held fd bound below). Dev VM: global on the GPU tier only, held commits and releases seen live across a VT switch, a stalled client isolated, both bounds killing only the offender, fds back to baseline, CPU unchanged. Real GPU and real Vulkan/NVIDIA clients: `Asahi.md` Test 7.
- [Smithay leaks a syncobj handle per timeline import](./resolved/syncobj-handle-leak-done.md) — RESOLVED 2026-09-24 (PR #233) in scoot by repinning Smithay to the scoot-sh fork (`43f50eb2` = upstream `0ff0098` + one `Drop`): the import-and-destroy loop went from +4332 kB to +0 kB, and abandoned waits after client exit from +3668 kB to +84 kB. Upstream is still open; nothing is filed from this project (`dev/forks.md`).
- [Repin Smithay from the fork back to upstream](./core/smithay-fork-repin.md) — low, blocked on an upstream rev carrying the fix.
- [Client-held fds no cap counts](./resolved/client-held-fd-bound-done.md) — RESOLVED 2026-09-24 (PR #236): dma-buf planes added to params objects not yet created are counted per client (32, 8 under fd pressure; `wl_display.no_memory` past it), released on consume, destroy or disconnect; the syncobj timeline cap (128, 32 under pressure) now counts the timeline fds scoot really holds, observed through the fd itself (the ledger then in `drm_syncobj/retained.rs`, since generalised into `client_fds.rs` by PR #239), so points on destroyed timelines count until they go. Dev VM: both 927-fd shapes now refused at the cap (params at the 9th object, timelines at surface 65), newcomers and `scootctl` served throughout, real GL/Vulkan clients and an explicit-sync client unaffected.
- [Buffer fds retained past their object](./resolved/buffer-fds-past-their-object-done.md) — RESOLVED 2026-09-24 (PR #239): every fd a client hands scoot that scoot keeps (shm pools, dma-buf planes, syncobj timelines) is counted per client until it really closes, by number with the file's identity (`client_fds.rs`, generalising PR #236's timeline ledger); 512 per client, one 128-fd pressure grace replacing the per-kind ones; the GLES renderer's own copy of each imported plane (llvmpipe keeps one) is measured once per session and charged too. Dev VM: 900 surfaces keeping destroyed buffers (919 fds, newcomers shed on `main`) refused at 512; 200 three-plane surfaces on the `--tty` GLES tier (table full on `main`) refused at 85 buffers, 557 fds at the bound; real clients unchanged.
- [wayland-backend's unbounded received-fd queue](./resolved/wayland-backend-fd-queue-done.md) — RESOLVED 2026-09-25 (PR #241) with the fd-limit raise below: scoot builds against the scoot-sh wayland-rs fork (`dev/forks.md`: 0.3.17 + `a39311b8` + `70f81e00`, via `[patch.crates-io]`), which disconnects a client leaving more than its cap of received fds unclaimed, one eighth of the soft limit clamped 128..=1024: 1024, libwayland-server's default, at scoot's raised limit. Dev VM: the PR #236 probe disconnected at 1036 (18 fds after, everyone served); a stock libwayland client stalled behind a stopped scoot served at 160/600/1000 (the first round's fixed 128 disconnected it). `fd_pressure/tests/backend_queue*.rs` fail if the patch is dropped.
- [Raise the fd limit at startup; children get the original](./resolved/raise-nofile-limit-done.md) — RESOLVED 2026-09-25 (PR #241): soft `RLIMIT_NOFILE` set to min(hard, 65536) (up or down), logged; the fd-table reading is cached (reused for 20x its cost) so an accept storm against a full table costs one readdir (35.6 s freeze → 101 ms); `State::spawn` children get the original back (`pre_exec`); Xwayland raises its own limit (measured), so it is not restored; a 1024 hard limit stays 1024 with a log line and the 128 cap.
- [`--nested` gles presents by dmabuf](./resolved/nested-dmabuf-present-done.md) — RESOLVED 2026-09-24 (PR #235): in a `gpu-scanout` build, a nested GLES session whose host composites on the renderer's own DRM device blits each frame into a host dma-buf (GBM on that device, render node then primary; `zwp_linux_buffer_params_v1.create`; at most three per size, grown on demand; a frame with no free buffer handed over as drawn) instead of reading it back; read-back otherwise, chosen at startup from the host's v4 feedback and logged; a host refusal falls back for good with one WARN. Dev VM (llvmpipe, outer scoot as host): host screenshot byte-identical, CPU-neutral per frame, ~6-8% dearer per resize (software drawing dominates). Real GPU: `Asahi.md` Test 8.
- [GLES captures keep a whole frame each while nothing redraws](./resolved/gles-capture-leaks-a-frame-per-shot-done.md) — RESOLVED 2026-09-24 (PR #238): Smithay queues a dropped read-back buffer (and the bind's framebuffer object) until the next frame's drain, and a capture of a static screen reached no drain. Both GLES arms of `Backend::capture` and the GLES capture-cursor region render now drain once the capture returns. Dev VM: 120 `scootctl screenshot --no-cursor` or `grim` captures went from +750–763 MB to flat after one frame, on `--nested`, `--headless`, the `--tty` GPU tier and the `--nested` dma-buf tier. p50 8.8 → 7.9 ms.
- [VRR on the scanout tier](./core/gpu-vrr.md) — low, blocked on a VRR-capable display (the Asahi M2 eDP panel is confirmed not to be: no `vrr_capable` property, 2026-09-25).
- [HDR readiness probe](./resolved/hdr-probe-done.md) — RESOLVED 2026-11-07: `--tty` logs once at startup, per driven connector, whether `HDR_OUTPUT_METADATA`, a BT.2020 `Colorspace`, `max bpc` >= 10 and a 10-bit primary-plane format exist, and names each missing piece; read-only, no fork change.
- [install.sh follow-ups from the #565 re-review](./resolved/install-sh-review-nits-done.md) — RESOLVED 2026-10-29: the gate is clean on shellcheck 0.9 and 0.11, the refusal names a concurrent install, and the no-`systemctl` note is tested; the `foot` fallback and `--version` grep were already fixed.
- [Distribute the scoot ISO](./core/iso-distribution.md) — low, parked on the maintainer: the online ISO is 2.73 GB, over GitHub's 2 GiB release-asset cap; options measured in the entry.
- [Headless VNC shows no mouse](./resolved/vnc-cursor-session-done.md) — RESOLVED 2026-10-27: pointer cursor sessions (`create_pointer_cursor_session`) are served on every backend -- the cursor image in its own buffer, rendered only when it changes, with enter/leave, position and hotspot events -- so wayvnc sends the shape and a VNC viewer draws a real pointer; `wayvnc -r` also lands pointer pixels and now doubles the pointer.
- [Opt-in 10-bit scanout](./core/hdr-10bit-scanout.md) — low (HDR plan stage 2), blocked on a 10-bit-capable display for the positive path.
- [HDR connector signaling](./core/hdr-output-signaling.md) — low (HDR plan stage 4), blocked on HDR hardware plus a Smithay fork change (see the research ticket).
- [Productionise runtime-loaded libgbm](./resolved/runtime-gbm-productionise-done.md) — RESOLVED 2026-10-13 (PR #588): one default build for GPU and GPU-free boxes via a static libgbm ABI stub (no DT_NEEDED, dlopen on use, fail-closed without); M2 scanout proven, auto policy live, `scoot`/`scoot-gpu` collapsed with a cargo-only minimal build (no published minimal package; rebase 2026-10-14 also folds `xwayland` in: `default = ["gpu-scanout", "xwayland"]`, single `scoot` package).

### Shell apps, the compositor side (filed 2026-10-12)
The scootnotify, scootlaunch and scootgreet plans ([dev/design/shell-apps.md](../../dev/design/shell-apps.md)) live in [scootbar's backlog](../scootbar/backlog/README.md#m7--the-rest-of-the-shell-separate-products-own-backlogs-when-they-start); these two are scoot changes they want.
- [An output-less layer surface goes to the pointer's output](./resolved/layer-shell-default-output-done.md) — RESOLVED 2026-10-27: a surface that names no output maps on the output under the pointer, falling back to the primary when the pointer is over no output — the same rule new windows use.
- [A locked-down greeter-host mode](./core/scoot-greeter-mode.md) — low, only if cage fails the GPU-free check (blocked on its spike): no IPC socket, no binds but VT switch, exit with the child; opt-in.

### Requested 2026-09-24
- [Floating windows (dialogs auto-float, window rules, toggle, move/resize)](./resolved/floating-windows-done.md) — RESOLVED 2026-09-25 in two PRs. PR 1 (#242): the floating layer, auto-float by `xdg-dialog-v1`/parent/fixed size, `[[window_rule]]`, the toggle and focus switch, IPC. PR 2 (#243): `[floating] modifier` (Super) + left/right drag moves/resizes, the client's own `xdg_toplevel.move`/`resize` honoured on its held press (tiled windows' ignored), IPC `move-floating`/`resize-floating`, cross-output moves, a window's dialogs always drawn above it (the re-review's fullscreen-game case), resize configures paced to client acks; no allocation per pointer motion (a resize allocates only for its configures, ~11 each, about one per client ack).

### Found verifying desktop-keys (2026-10-05)
- [Binds do not repeat while held; no key repeat at all](./resolved/bind-repeat-done.md) — RESOLVED 2026-10-05 (PR #444): per-bind `repeat` on the `[binds]` table form, re-firing at the seat keyboard's own 200 ms / 25 s; `quit`/`close` never repeat. Correction: clients already repeated (repeat_info 200/25) -- only binds fired once.
- [No per-bind allow-when-locked: volume and brightness die at the lock screen](./resolved/bind-allow-when-locked-done.md) — RESOLVED 2026-10-05 (PR #444): per-bind `allow_when_locked` for `spawn` only (volume/brightness/media in the desktop keymap); IPC actions stay refused while locked.

### Found measuring scootbg's dependencies (2026-09-26)
- [Upscaled surfaces get a semi-transparent 1-px edge under pixman](./core/shm-viewport-upscale-edge-fade.md) — medium: Smithay's pixman renderer samples bilinear with `Repeat::None`, so every buffer-scale-1 window on a scaled output gets a faded 1-px edge (at scale 2, alpha ~0.75 along edges, ~0.56 at corners), and a 1×1 shm buffer viewported to the output is a full gradient. Fix: `Repeat::Pad`, as a scoot-sh/smithay fork commit. GLES and single-pixel buffers are unaffected.

### Found building scootbg's images (2026-09-27)
- [A new buffer scale is ignored until a new buffer is attached](./resolved/buffer-scale-without-new-buffer-done.md) — RESOLVED 2026-09-28 (PR #300): the fork applies a commit's cached `buffer_scale`/`buffer_transform` on every commit that has a buffer, not only on a new one (fork `6ab8b4a2`, `e7130254`'s content cherry-picked onto `7e18b661` on its own branch); pinned by `compositor/output_scale/tests.rs`'s scale-only-commit test (fails on the pre-fix fork, passes after).

### Found drawing scootbg at fractional scales (2026-09-27)
- [A scale that is not a multiple of 1/120 cannot be drawn exactly by any client](./resolved/fractional-scale-in-120ths-done.md) — RESOLVED 2026-09-27 (PR #298): `[output] scale` resolves to the nearest 1/120 at the clamp (1.33 → 160/120), so rendering and every advertisement agree and a protocol-exact client buffer lands one to one.

### From the PR #264 review (2026-09-26)
- [Withhold frame callbacks from layer surfaces nobody can see](./core/frame-callbacks-for-hidden-surfaces.md) — low: every mapped layer surface gets `frame` on every render with no occlusion check, so an animated wallpaper under a fullscreen window never learns it is covered. Blocks scootbg's animated wallpapers (its milestone 2), not v1.

### From the PR #243 review (2026-09-25)
- [No per-client toplevel cap: floods or chains of toplevels stall arrange](./core/per-client-toplevel-cap.md) — medium: `arrange` runs per frame per output and is multi-ms at a few thousand windows; floating a transient window runs a full `arrange` (`parent_centre`), so n transients are O(n^2) (4000-chain build 7.3 s debug), and `recentre_floating` does the same per floating window on an output change. Model a cap on the popup/subsurface caps (64).

### From the PR #239 review (2026-09-24)
- [Many light connections can still pressure the table and shed scootctl](./core/pressure-many-light-connections.md) — medium; cheapest fix is a lower pressure line for IPC accepts. Since PR #241's raised table it takes 64 idle connections parking 1024 fds each (no objects) to fill it, measured; still 7 where the hard limit is 1024.

### From the gh #205 re-verification (2026-09-24)
- [Clip and ring the committed size; send tiled states](./resolved/clip-to-committed-size-done.md) — RESOLVED 2026-09-24: layout windows are told they are tiled on all four edges (default foot now fills its slot: 958x1068 → 966x1083 at 1.5), and the rounded clip, both rings and IPC `rect` follow the committed size clamped to the slot (`drawn.rs`), so a client that still draws short (GTK 4 dialogs, mpv) is clipped and ringed where it drew. Default foot at 1.0/1.5, headless and `--tty`: all four corners pass (right and bottom failed on `main`). The review found that a re-map had lost size, tiled states and the decoration mode; they are now rebuilt from the layout. Residual filed below.
- [A client that rounds its own corners leaves a sliver between its corner and the ring](./resolved/client-rounded-corners-vs-ring-done.md) — RESOLVED 2026-09-27: a self-decorated window (no `zxdg_toplevel_decoration_v1` object, the way GTK never binds one) gets a ring-colored backdrop under its drawn rect, so its own corners read as the ring hugging its curve with no radius knowledge anywhere. libadwaita dialog at 1.0/1.5: 58/58 and 36/36 crescent rows blue (0 before); foot byte-identical.
- [Ring outer corners have square shoulders](./resolved/ring-outer-corner-shoulders-done.md) — RESOLVED 2026-09-24: the painted ring's side bars span only the rows between its strips (from the strips' own physical geometry), so the outer edge is a concentric arc in every row. Pixman and GLES, 1.0–2.0.

### GPU tier, after primary-direct (2026-09-23)
- [A/B resource usage vs niri](./resolved/niri-ab-benchmark-done.md) — RESOLVED 2026-09-24 (PR #237, dev VM half), at the user's direct request: both compositors nested in the same cage host on llvmpipe, three rotating rounds, results and caveats in [`dev/benches/benchmarks.md`](../../dev/benches/benchmarks.md). The real-GPU half is the next entry.
- [A/B vs niri on a real GPU, `--tty` included](./testing/niri-ab-real-gpu.md) — low: **run 2026-09-25** on the Apple M2 (`Asahi.md` Test 9, `dev/benches/benchmarks.md`); only input-to-present latency remains, which needs a method first.
- [GLES tier advertises only LINEAR dma-bufs](./resolved/gles-dmabuf-full-formats-done.md) — RESOLVED 2026-09-23 (PR #229): under `gles` the feedback is the driver's own import set (every fourcc at every explicit modifier, external-only YUV included), `Invalid` never offered next to explicit layouts (an implicit YUV buffer draws the wrong color, measured), pixman byte-identical. On llvmpipe: 57 formats at `LINEAR`, `NV12`/`P010`/`YU12`/`YUYV` imported through `create_immed` and drawn correctly from dumb buffers. Real GPU: `Asahi.md` Test 6.
- [Scanout-tranche feedback + `zero_copy` flag](./resolved/gpu-scanout-candidates-done.md) — RESOLVED 2026-09-23: see the GPU tier completion entry above. Dev VM: tranche `XR24`/`AR24` at `LINEAR`, sent/reverted live, `zero_copy` on exactly the frames Smithay scanned out directly. Real GPU (does a GL client reallocate into it and go direct): `Asahi.md` Test 6 Part C.
- [Windows on overlay planes](./core/gpu-overlay-window-candidates.md) — low, **unblocked 2026-09-25**: Asahi's `apple,dcp` has one overlay (zpos 1, `LINEAR` only, alpha RGB + YUV formats, no `XR24`) and no cursor plane.
- [A composited cursor blocks primary-direct](./resolved/gpu-direct-blocked-by-composited-cursor-done.md) — RESOLVED 2026-10-06: option 1 (opt-in `[appearance] cursor_hide_after_ms`, Asahi Tests 14 and 15) and then option 2. On a CRTC with no cursor plane, scoot's drawn cursor now rides an overlay as a `LINEAR` dma-buf (scoot-sh Smithay fork `7ab72d53`, `UnderlyingStorage::Dmabuf`), so fullscreen mpv goes direct with the pointer visible. On the M2 (`Asahi.md` Test 17) that is 13-15 jiffies per 10 s against 22-33, and pointer motion over a desktop costs 11 against 17-19.
- [mpv `--vo=gpu` intermittently black/striped under GLES](./resolved/gles-mpv-shm-black-done.md) — CLOSED WITHOUT CODE 2026-09-26: rate loops (N=20, both renderers) plus a pool-bytes-vs-screenshot proof show the dots and the black are states of mpv/Mesa's own shm present buffers on llvmpipe (pre-present, mid-render tile wavefront), displayed faithfully by both renderers; well-behaved GL shm clients (es2gears) and `mpv --vo=wlshm` are solid. Harness in `scripts/mpv-shm-rate/`.

### Found reviewing client fullscreen (2026-09-23)
- [Flake: xwayland DISPLAY test read "" instead of unset](./resolved/xwayland-display-env-flake-duplicate.md) — CLOSED 2026-09-27 as a duplicate of the `read_marker` race (PR #284).
- [Deep popup chains crash or freeze the compositor](./resolved/popup-depth-bound-done.md) — RESOLVED 2026-09-23 (PR #226): popup chains are capped at 64, and the ways an open chain could be re-parented deeper are refused (`already_constructed`, `not_the_topmost_popup`, a parent with no live role object); a layer surface may adopt only a fresh parentless popup; a surface made a popup again no longer has its same-flush child inserted under its dead tree node. Every chain and tree node is at most 64 deep.
- [Windows bleed onto the neighbouring output](./resolved/windows-bleed-across-outputs-done.md) — RESOLVED 2026-09-23 (PR #224): a window is drawn and hit only on the output it is placed on (render gather, ring and both hit sites); popups go with their parent. Also fixed: the ring and rounded clip never drew right on outputs after the first (global coordinates).
- [Popup constraint adjustment](./resolved/popup-constraint-adjustment-done.md) — RESOLVED 2026-09-23 (PR #225): popups are flipped/slid/resized into their output (a window's: usable area, whole output while it is fullscreen; a layer surface's: whole output), relative to the immediate parent, at the initial configure and on `reposition`. Also fixed: a popup whose parent chain loops back to itself froze the compositor; it is now refused.
- [Reactive popup re-constraining](./resolved/popup-reactive-reconstrain-done.md) — RESOLVED 2026-09-27 (PR #295): `apply()` ends with a reactive-only re-constrain (fresh configure pair when geometry differs); non-reactive never touched.
- [Output membership read from geometry](./resolved/output-membership-by-geometry-done.md) — RESOLVED 2026-09-27: frame callbacks, `wl_surface.enter`/`leave` and foreign-toplevel `output_of_window` read `output_clip::placed_on` (stamp → core placement → pointer → primary); a post-`refresh` reconcile owns the enter/leave membership. Override-redirect frame pacing audited consistent-by-design.
- [Frame learning never flushes its own relayout](./resolved/frame-learning-apply-flush-done.md) — RESOLVED 2026-09-27 (PR #291): `handle_event` reports arrangement-changing frames, one coalesced apply per dispatch.
- [Smoke xwayland step keys on PATH, not the build feature](./resolved/smoke-xwayland-step-feature-gate-done.md) — RESOLVED 2026-09-25 (PR #244, with XWayland Phases 2+3): the step branches on what the binary logs for `--xwayland` (READY / no-feature warning / spawn failure), runs `--headless` under `MODE=--tty`, and maps and closes an `xeyes` when one is on `PATH`.

### Found implementing the popup depth bound (2026-09-23)
- [Deeply nested subsurfaces overflow the stack](./resolved/subsurface-depth-bound-done.md) — RESOLVED 2026-09-23 (PR #227): no surface is ever more than 64 subsurface levels below its tree's root. Checked in a `dispatch.rs` guard before Smithay links the surfaces or runs its recursive `is_ancestor`, against the new parent's depth *plus the height of the subtree being attached* (a per-surface bound, never lowered), since a subsurface can be re-attached after `wl_subsurface.destroy` or its parent's destruction and a role-less surface can be given children first. Refused as `wl_subcompositor.bad_parent`.
- [Smithay accepts a second `wl_subsurface` for an orphaned subsurface](./resolved/subsurface-second-wl-subsurface-done.md) — RESOLVED 2026-09-28 (PR #302): scoot tracks the live `wl_subsurface` per surface and refuses a second `get_subsurface` with `bad_surface`; filed on link, forgotten when the role object or the surface dies. A proper destroy-then-reattach still works, twice over in one flush. No fork change.
- [Many desynchronized subsurfaces stall the compositor](./core/subsurface-count-quadratic.md) — medium, measured: `N` sibling desync subsurfaces in one window cost roughly quadratically to create (release: 10000 took 1.15 s, 30000 over 10 s). Pre-existing; breadth, not depth.
- [Many side-by-side popups stall the compositor](./core/popup-count-quadratic.md) — medium, measured (review of #226): popup creation is roughly quadratic in the number open (1954 popups 0.73 s, 5104 5.4 s). Pre-existing.

### Found reviewing nested dma-buf presentation (2026-09-24)
- [`--nested` confirms a lock before the host shows it](./resolved/nested-lock-confirm-on-present-done.md) — RESOLVED 2026-09-28 (PR #304): the nested tail confirms on the host's commit (`note_nested_frame` over `FrameOutcome::host_committed`), not the draw; dropped read-back and owed dma-buf frames wait for the owed hand-over (`note_nested_handed_over`, gated on a draw recorded for this lock), a re-render, or the shared one-second fallback. Eight unit tests, three behind `gpu-scanout`.

### Found by the niri A/B (2026-09-24)
- [Test the seat/VT-switch recovery path on a logind-backed session](./testing/logind-session-reconnect-test.md) — #546/#551 were proven on seatd only
- [Nested scoot presents fewer frames than niri for a ~60 Hz client](./resolved/nested-frame-rate-vs-client-done.md) — RESOLVED 2026-09-28 (PR #308, verdict-only, no code change): own 16 ms timer rather than host callbacks; the done-gated client draws fewer frames on the longer loop — loop-paced, nothing cheap and safe to fix.

### Meta
- [Docs migration remainder: M7 split, M8 STE pass, M9 coming-flips](./core/docs-migration-m7-m9.md)
- [Site: scootlaunch/scootnotify break the per-app page template](./resolved/site-section-templates-done.md) — RESOLVED 2026-10-27: new troubleshooting pages for both apps, sidebar entries, links both ways; panel+configure stays one page
- [Site: verify search ranking in a browser; descriptive preview alts](./resolved/site-search-alts-pass-done.md) — RESOLVED 2026-12-01 (PR #1026): all ten queries rank the right page first at desktop and phone widths; hero sized
- [Split the CLI out into `scootctl`](./resolved/rename-flex-family-done.md) — CLOSED 2026-09-20: the `flexwm` → `scoot` rename half landed 2026-09-18 (PR #128); the crate split landed 2026-09-20 ([record](./resolved/scootctl-split-done.md)): new `scootctl` lib+bin crate, `scoot msg` kept as a permanent alias, Darwin default is `scootctl`. A status bar stays separate.

### Not-yet removal plan (2026-09-21, macOS excluded)

One entry per README "Not yet" bullet, filed so each has a costed landing
spot. Order across tracks: cursor/`column_widths` + XWayland spike +
TTY-enumeration first (independent); TTY add/remove → placement → default
binds → scale/mode surface; Asahi proof gates scanout planes; autostart
policy → renderer/GPU reword. Batch Asahi trips (multi-CRTC + scanout +
scale/mode) into one hardware session.

- [Restore windows, workspaces and binds when a monitor reconnects](./resolved/output-reconnect-restore-done.md)
  — RESOLVED 2026-09-25 (PR #249): removal files the core's `EvictedOutput`
  keyed by connector identity, a matching add restores workspaces in order,
  binds name the first/second screen. Live on the Asahi M2 Air since:
  virtual pull on the dumb tier (`Asahi.md` Test 11) and a real replug on
  the GPU tier (Test 12). No debounce until flap timing is measured.
- [Lock-confirm bound wording, and aging out stale dumb-tier vblanks](./resolved/lock-vblank-bound-hardening-done.md)
  — RESOLVED 2026-09-28 (PR #303): `await_vblank`'s "late, never early" now
  says the guarantee (no later than one bound after the first blank drew,
  never before one has drawn; the two `headless.rs` comments that still
  described the restarted bound corrected); `stale_vblanks` entries carry
  push timestamps and age out past one second, pinned by six unit tests
  including the ticket's synthetic-clock pin. Filed from PR #247's round-2
  review.
- [An unplugged monitor's windows seem to disappear](./resolved/unplug-adopted-windows-visible-done.md)
  — RESOLVED, medium (daily-drive, filed from `Asahi.md` Test 12): on unplug the
  monitor's workspaces are adopted as background workspaces of the focused
  screen and nothing visible changes, so the person at the machine read it
  as the window vanishing. Shipped: the adopter switches to the adopted
  workspace holding the focused window (focus elsewhere: unchanged), a
  replug restores both the monitor and the adopter's pre-adopt view with
  focus following a carried window home, adopted workspaces are named by
  origin over `ext-workspace-v1` ("2 DP-1"), and IPC `windows` reports the
  0-based workspace, adoption and origin. Follow-up filed:
  [IPC output-removed/restored event](./ipc/output-removed-restored-event.md).
- [Multi-output remainder: --tty multi-CRTC, placement, default binds](./resolved/multi-output-remainder-done.md)
  — RESOLVED 2026-10-14 in the docs review: everything else in milestone
  19's wake is landed and proven. G (pointer-output placement) + H (default `Super+comma/period`
  output binds) LANDED 2026-09-21 (PR #208). E1 (every connector driven at
  startup) + E2 (per-head rendering, per-output lock waits, hotplug
  add/remove) LANDED 2026-09-25, live on the Asahi M2 Air including a
  physical unplug and replug; the GPU-tier runtime add and the multi-head
  mode change proven there (`Asahi.md` Tests 11–12), Hold/Reconnected on
  vkms 2026-09-26, and #48 `MoveTo` proven live on the dev VM 2026-09-28
  ([record](./resolved/tty-hotplug-confirmation-done.md); the "Left: #48
  `MoveTo`" this entry used to carry is closed). [Reconnect
  restore](./resolved/output-reconnect-restore-done.md) resolved (PR #249);
  per-output render scheduling parked as not-planned (~1 pp optimisation).
  The [per-output scale/mode](./resolved/per-output-scale-mode-done.md)
  entry landed 2026-09-29, and [position and a live mode
  change](./resolved/output-position-and-live-mode-done.md) landed 2026-10-08.
- [XWayland: drops onto X windows do not land](./resolved/xwayland-pointer-focus-x11-done.md)
  — RESOLVED (filed by XWayland Phase 4, PR #246). The pointer focus has
  an X arm, and with the fork's proxy-remap flush (`6e6fe896`) drops work
  in every direction, live; review follow-ups fixed in the fork
  (`7388af13`, `9515d7e5`: a dead or hung X target no longer wedges X
  drags, the source hears a drop once; `d3a4cd73`: only a drag scoot lets
  start gives a pending drop up).
- [XWayland support](./resolved/xwayland-support-done.md)
  — RESOLVED 2026-09-27: spike (PR #220), skeleton (PR #221) and mapping + focus gate
  (Phases 2+3, PR #244) landed: X windows tile, dialogs float, rules
  match `WM_CLASS`, fullscreen both ways, override-redirect menus drawn
  unmanaged; an X window takes focus only when nothing is focused, the
  focused window is the same X process, or it redeems its spawn's token
  (`_NET_STARTUP_ID` on the window or its client leader, or X-Resource pid;
  spent whichever rule grants focus), and
  `_NET_ACTIVE_WINDOW` goes through the same gate. Phase 4 (PR #246) landed: the
  clipboard and primary selection cross both ways while an X window is
  focused (never while locked), a paste is refused once the X selection has
  changed hands since it crossed (raises the bar; a forged owner answer is
  still possible), X drags need a press on the dragging client's own
  window (presses on Wayland surfaces protected; on X windows not), and thirteen measured XWM fixes/hooks moved into the Smithay fork;
  drag-and-drop works in every direction
  ([pointer focus X arm](./resolved/xwayland-pointer-focus-x11-done.md)),
  no XIM.
  Phases 5–7 closed it: captures pinned (screenshot and screen capture
  carry X windows per output, nothing under the lock), flake packages
  `scoot-xwayland` / `scoot-gpu-xwayland` with `Xwayland` on `PATH`, the
  missing-binary fallback proven everywhere with a log line that names the
  binary. Split out, open and low:
  [`_NET_WM_MOVERESIZE`](./resolved/xwayland-net-wm-moveresize-done.md)
  (RESOLVED 2026-09-28: an X app's titlebar drag moves a floating X
  window; its cancel is [split out](./protocols/xwayland-net-wm-moveresize-cancel.md)),
  [`_NET_WM_ICON`](./resolved/xwayland-net-wm-icon-done.md)
  (RESOLVED: deliberately not read -- an X icon is raw pixels and IPC
  carries names only, the same parity a pixel-only xdg client gets; bars
  resolve X icons from `WM_CLASS` through `.desktop` files),
  [scale-aware X windows](./resolved/xwayland-scale-aware-done.md)
  (RESOLVED 2026-09-28: X draws at `ceil(scale)`, toolkits told over
  XSETTINGS, live across a reload; follow-up, low:
  [choose sharp or light X apps at a fractional scale](./resolved/xwayland-fractional-scale-choice-done.md)
  — RESOLVED 2026-10-03 in #398: `[xwayland] fractional = "sharp" | "light"`, default sharp), The [WM-failure
  pin](./resolved/xwayland-phase1-wm-failure-pin-done.md) is resolved (its
  rival-claimant recipe cannot work: XWayland admits no X client before the
  WM attaches). [Bind startup-id redemption to the spawned
  process](./resolved/xwayland-startup-id-race-done.md) is RESOLVED
  2026-09-27: while the spawned process runs, its token's startup id
  redeems only for that process or a descendant (bounded `/proc` ppid
  walk); once it has exited (a forwarder, a fork into the background) the
  token keeps the unbound rule, like a Wayland launcher's -- both races
  documented. [An X drag released on its first motion into an X
  window may drop on the proxy](./resolved/xwayland-x-drag-first-motion-race-done.md)
  is RESOLVED 2026-09-27 (reproduced live with GTK by two mechanisms -- a
  drag's first motion onto an X window before the source named its types,
  0/20 drops landed; a proxy flicker between two X windows, 18/20 landed -- both
  20/20 with scoot-sh/smithay `b1ac3ca7`). Its side finding, [a press batched with a move onto another X window
  reached no X window](./resolved/xwayland-press-after-crossing-done.md),
  is RESOLVED 2026-09-27: a product bug, not a harness one, and not about
  batching -- XWayland applied the crossing move's relative delta again
  after the `enter`, so every `scoot msg pointer click` onto the other of
  two X apps was lost (0/40 live with `xev`, 40/40 after); scoot now
  withholds the relative event on a move off an X window. Its review fix is fork
  `7e18b661` (an X window mapped again under an X drag got the proxy over
  it); its known gap, [a quick drag between two windows of the
  same X app instance dropping nothing](./resolved/xwayland-same-client-quick-drag-done.md),
  is RESOLVED too (fork `b16cd6a2`).
  [XWayland dying at ~250 X windows](./resolved/xwayland-server-death-many-unmanaged-done.md)
  is RESOLVED 2026-09-27. It was scoot disconnecting the server: one
  Wayland client for every X window, held to one app's 512 fds and 512
  buffers at 2 of each per window, so it was killed at the 257th window
  whichever X clients owned it. Fixed with the server's own budget, a
  sixteenth of the fd table, 512..=4096 (300 windows over 3 X clients stay
  up live; still refused at the budget). Its acquire-wait bound (GPU
  tier) now scales with that budget too: 512 on the usual table, not one
  app's 64. Follow-up [a refused override-redirect X window still costs
  the server its
  buffers](./resolved/xwayland-refused-windows-still-commit-done.md) is
  RESOLVED 2026-10-08 (PR #511): 64 refused menus past the 128 cap are
  tolerated, past that the runaway client's X connection is killed, so one
  client cannot spend the server's budget on its own.
- [GPU scanout: cursor + overlay planes](./resolved/gpu-scanout-planes-done.md)
  — RESOLVED 2026-09-22 (coordinator-filed, no gh issue): all three phase-2
  steps landed — cursor plane active where exposed (PR #216), overlay planes
  enumerated per CRTC (PR #217), and `ALLOW_SCANOUT` with its capture fix in
  the same change (direct frames mark the recording, captures served off a
  marked recording force one composite frame first, loud refusal where the
  force cannot draw). No window leaves the primary yet (no candidates, and
  the exporter stayed `NodeFilter::None` until the [exporter
  widening](./resolved/gpu-direct-scanout-exporter-done.md), after which the
  format gate still holds), so the flag is assignment-inert
  and the fix is proven by pins + trace + byte-identity live. Numbers:
  [the measurement entry](./resolved/gpu-vs-cpu-measured-done.md).
- [Config reload: from partial to full](./resolved/config-reload-full-done.md)
  — RESOLVED 2026-09-22 (all phases): autostart spawn-delta (only entries
  the session has not seen run, new spawns once each, reloaded non-spawn
  refused by name, locked reloads defer to the first unlocked one) plus
  renderer/GPU refusals reworded to restart semantics. End state: live
  except `renderer.backend` + `tty.gpu`. SIGHUP inherits; no wire bump.
  Review remainder filed as [autostart
  follow-ups](./resolved/reload-autostart-followups-done.md) — RESOLVED
  2026-09-22 (PR #215): failed spawns refuse by name and retry on the next
  reload (per-entry snapshot via a `spawn`→`act` acceptance bool), the
  locked-skip message promises only a decision, and the
  removal-while-locked cancellation is pinned.
