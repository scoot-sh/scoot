# scootbar backlog

scootbar's own backlog, kept apart from the compositor's
([`docs/backlog/`](../../backlog/README.md)) and scootbg's
([`docs/scootbg/backlog/`](../../scootbg/backlog/README.md)). Same format:
one file per item, YAML frontmatter (`title`, `status`, `area: "scootbar"`,
`priority`, `blocked`, and a `milestone`). Use `scripts/backlog` (or the
`backlog` skill):

```sh
scripts/backlog list --area scootbar --milestone M1   # what is in a milestone
scripts/backlog list --area scootbar --unblocked      # what can start now
scripts/backlog show workspaces-module
```

Items move to `resolved/` here when done, with a `-done` suffix.

## What scootbar is

A status bar for scoot, and for any compositor with `wlr-layer-shell-v1`:
the lightest bar that is still beautiful and configurable. It starts as a
clock, gains workspaces, and grows by modules. It is the first piece of a
composable shell; a launcher (`scootlaunch`) and a notification daemon
(`scootnotify`) follow, each its own small binary.

## How it ships: small steps, each one usable

**There is no big-bang release.** Work is cut into milestones, and each one is a
state of `main` that is useful on its own: any milestone can be the last one
shipped. The first is a clock you can `nix run` on day one; the second is a bar
you can live with; everything after adds a capability, one at a time.

A milestone (and each entry in it) is **done** when:

1. it went through the full per-feature cycle and its review (`CLAUDE.md`);
2. it is installable: `nix build .#scootbar` works and `nix flake check` is green
   ([nix-package](resolved/nix-package-done.md)), and CI covers it;
3. its docs are updated in the same PR (`docs/scootbar/`);
4. its numbers are published and pass the
   [resource ratchet](lightest.md): no row worse than the last milestone, and no
   competitor ahead at this scope;
5. the bounds for every new surface exist with a test that fails without them
   ([robustness-and-limits](robustness-and-limits.md)).

## Decisions the entries assume

Settled in planning (2026-09-29); an entry may reopen one with evidence.

- **One small daemon per component**, not one shell process. Each is optional
  and isolated.
- **Event-driven, no polling.** One single-threaded `poll(2)` loop; no async
  runtime. A module owns an fd the loop waits on, or costs nothing. Idle wakeups
  are a measured row, not a hope.
- **Modules are built in and chosen at compile time** (Cargo features), behind
  one small trait: a module reports what it shows, wakes on its own sources and
  handles clicks and scrolls. The bar owns layout, theme, drawing and damage. No
  dylib plugins, no embedded scripting, no CSS engine.
- **Extension is `exec` and `push`** (streamed lines, and a socket call), with the
  same interaction keys as a built-in; scootbar's own JSON, not Waybar's.
- **Standard protocols first**, so it runs on other compositors like scootbg;
  scoot IPC is an optional extra. The bar's own control socket is separate from
  scoot's IPC.
- **Its own config file, colors as semantic tokens**, so Stylix and any theme
  source map onto it. Until that file exists, options are command-line flags.
- **`wl_shm` only, real device pixels, damage-limited redraws**, GPU-free.
- **Decisions are made by the entry that needs them**, with a measurement, not
  months ahead. The shared ui crate is extracted when a second consumer appears.
- **Distribution is part of the product**: Nix from the first milestone, distro
  packages and a binary cache later
  ([project packaging backlog](../../backlog/README.md#packaging-and-releases-filed-2026-09-29)).

What people actually complain about in bars (workspace fragility, the tray,
memory growth, resume and hotplug crashes, polled scripts) shaped the order and
the bounds: [research notes](../../../dev/research/scootbar-research.md).

## Milestones

`blocked` on each entry names what it waits on. Priorities are inside a milestone.

### M0 — Measure (small, then stop)
- [**Baselines, and the two spikes the first milestone needs**](resolved/baselines-and-spikes-done.md) — RESOLVED 2026-09-29: `ab_glyph` over a mapped font, a timerfd clock with a hand-rolled TZif reader, and the [baselines](../README.md#baselines). The record later entries extend: [dependencies-done](resolved/dependencies-done.md)

### M1 — A clock you can `nix run`
Walking skeleton: every piece exists once, end to end, so later steps only add.
- [**Skeleton: a layer surface per output**](resolved/skeleton-layer-surface-done.md) — RESOLVED 2026-09-29: `scootbar daemon`, a solid bar per output across hotplug, device pixels at fractional scales, zero idle wakeups; flags, no config file ([cli.md](../cli.md))
- [**Module API, layout, theme tokens and the clock**](resolved/module-api-and-clock-done.md) — RESOLVED 2026-09-29: the module contract, three-section layout, color tokens, `ab_glyph` text with a bounded cache, and a timerfd clock (`3:07 pm` by default) redrawing only its own span; `--font` or a well-known file, else a refusal; fonts mapped only when root-owned, unwritable and on a read-only mount, as in the Nix store ([cli.md](../cli.md))
- [**Nix package**](resolved/nix-package-done.md) — RESOLVED 2026-09-29: `packages.scootbar` (no font in its closure; 49 MB, glibc and libgcc_s) and `scootbar-demo` (DejaVu Sans by default), `pkgs.scootbar`, `nix run`, features by `.override`, eval pins and main-only CI builds ([docs/nix.md](../../nix.md#the-status-bar-scootbar))
- [**Testing and CI**](resolved/testing-and-ci-done.md) — RESOLVED 2026-09-29: snapshot tests of the canvas and the bar at 1x and fractional scales, fake events through the module harness and a contract every registered module is held to, the fuzz corpus replayed on stable and both targets run in CI for a fixed budget, a per-module feature matrix, and `scripts/scootbar-bench` on scootbg's runner, with M1's run as the ratchet's baseline ([testing.md](../../../dev/research/scootbar-testing.md))

### M2 — Workspaces: the first bar you can live with
- [Workspaces module](resolved/workspaces-module-done.md) (high): `ext-workspace-v1`, click to switch — RESOLVED 2026-09-29
- [M1 review follow-ups](resolved/m1-review-followups-done.md) (medium): a clock that retries a failed draw, and four hardening gaps (the fuzz crate's CI build done) — RESOLVED 2026-09-29

### M3 — Configurable
- [Config file, control socket and reload](resolved/config-cli-and-reload-done.md) (medium): `scootbar msg`, `query` — RESOLVED 2026-09-29
- [Nix modules and Stylix](resolved/nix-modules-and-stylix-done.md) (medium): `programs.scootbar` for NixOS and home-manager, Stylix defaults with pinned precedence, the restarting user unit, `scootbar daemon --check`; run under a real user manager and a real Stylix — RESOLVED 2026-10-01
- [Appearance](resolved/appearance-done.md) (medium): rounded corners, opacity, spacing, pill and circle workspaces, the corner-shaped input region, measured on hardware — RESOLVED 2026-09-30
- [Icons and fonts](resolved/icons-and-fonts-done.md) (medium): the fallback chain, a glyph, a path or a PNG icon on the clock — RESOLVED 2026-09-30
- [Multi-output policy](resolved/multi-output-done.md) (medium): `outputs`, `[output."NAME"]` overrides — RESOLVED 2026-09-30
- [Visibility and layering](resolved/visibility-and-layering-done.md) (medium): layer, edge, zone or float, `msg hide|show|toggle` — RESOLVED 2026-09-30

### M4 — Interactive, and readable by agents
- [Pointer input and interactions](resolved/pointer-and-interactions-done.md) (medium): click, scroll and hover, `exec` and `scoot = "quit"` actions — RESOLVED 2026-09-30
- [`exec`, `push` and `button` modules](resolved/exec-push-button-modules-done.md) (medium): launcher and power buttons — RESOLVED 2026-09-30
- [Keep an unchanged `exec` command across a reload](resolved/exec-keep-across-reload-done.md) (low): unchanged tables keep their child — RESOLVED 2026-10-01
- [Agent interface](resolved/agent-interface-done.md) (medium): `invoke`, `layout`, `subscribe` — RESOLVED 2026-09-30
- [Appearance follow-ups](resolved/appearance-followups-done.md) (low): hover token, per-module state colors, dot indicators, inactive-workspace colors — RESOLVED 2026-10-01
- [Bring M4's idle memory and CPU back down](resolved/m4-usage-optimization-done.md) — RESOLVED 2026-10-01, not pursued: the maintainer accepted the idle memory as it stands; the measured cause and levers are kept in the entry

### M5 — Daily-driver modules, one release each
The [umbrella](resolved/data-source-modules-done.md) holds the rules they share — RESOLVED 2026-10-07 (all eight children resolved, each with its cost published).
- [Window title](resolved/window-title-module-done.md) (medium): the focused window's title per output, click to focus — RESOLVED 2026-10-01
- [Volume](resolved/volume-module-done.md) (medium): default sink level and mute, scroll to change, click to mute — RESOLVED 2026-10-02
- [Volume scan_names test passes for the wrong reason](resolved/volume-scan-names-test-done.md) (medium): review follow-up from PR #376 — RESOLVED 2026-10-02
- [Volume re-probe a present socket](resolved/volume-reprobe-present-socket-done.md) (medium): review follow-up from PR #376 — RESOLVED 2026-10-02
- [Network](resolved/network-module-done.md) (medium): link state, WiFi name and signal, click to pick — RESOLVED 2026-10-02
- [Battery](resolved/battery-module-done.md) (medium): charge level and state, warn and urgent classes, the low hook — RESOLVED 2026-10-02
- [Brightness](resolved/brightness-module-done.md) (low): backlight level, scroll to adjust — RESOLVED 2026-10-02
- [Battery: unplug and capacity-step uevents](resolved/battery-unplug-uevent-measure-done.md) (medium): plug and unplug emit uevents, capacity steps do not, so the discharge timer stays — RESOLVED 2026-10-02

### M6 — Infrastructure and the tray
- [A shared D-Bus client](resolved/dbus-client-done.md) (low): hand-rolled, built with the tray — RESOLVED 2026-10-02
- [System tray](resolved/tray-done.md) (medium): the watcher is core infrastructure; first version landed 2026-10-02, menus 2026-10-03 in #405 — RESOLVED 2026-10-03
- [Tray D-Bus client: hardening left over from the #388 review](resolved/tray-review-hardening-done.md) (low): a per-pump byte budget while discarding, a stuck flight on an oversize reply with huge header fields, and a few smaller items — RESOLVED 2026-10-03
- [Popups](resolved/popups-done.md) (done), [Tooltips](resolved/tooltips-done.md) (done), [A native WiFi list popup](resolved/popup-network-list-done.md) (low), [Keyboard navigation of popup lists](resolved/popup-list-keyboard-done.md) (low, #508), [Network module icons](resolved/network-module-icons-done.md) (low, gh #379) — RESOLVED 2026-10-03 in #401
- [Media (MPRIS)](resolved/media-module-done.md) (low): now playing and play/pause, next, previous over MPRIS — RESOLVED 2026-10-03
- [Bluetooth](resolved/bluetooth-module-done.md) (low) — RESOLVED 2026-10-03
- [Bluetooth: real adapter and headset validation](bluetooth-real-hardware.md) (medium): what the VM cannot prove — real power toggles, Battery1 pacing, real `GetManagedObjects` scale, Waybar beside it
- [Move the tray onto `dbus::link`](resolved/tray-onto-dbus-link-done.md) (low): one copy of the bus lifecycle, and whether the modules should share one connection — RESOLVED 2026-10-03
 - [Icons on every module that shows a value](resolved/module-icons-done.md) (medium): battery, brightness, bluetooth, media and window-title take icons; workspaces takes none — RESOLVED 2026-10-04 in #411
- [**An icon on exec and push modules**](resolved/payload-icons-done.md) — RESOLVED 2026-10-04: `icon`, `icon-path`, `icon-image` and `show-text` on `exec` and `push`, and a per-update `icon` in the payload (version 1, ignored by older bars) ([cli.md](../cli.md#exec))
- [Separators between groups of modules](resolved/separator-groups-done.md) (low): a line between groups, not every pair — RESOLVED 2026-10-07 in #516
- [Popups that match rounded windows](resolved/popup-corners-done.md) (low): corners for the popups — RESOLVED 2026-10-04 in #429
- [The help's module list doubles with every module](resolved/cli-help-matrix-done.md) (medium): 519 macro arms after the power module; build it at run time — RESOLVED 2026-10-04 in #417
- [Network: a second radio's empty scan replaces the real one](resolved/network-multi-radio-scan-done.md) (medium): the last interface's scan dump wins, so a dongle or hotspot interface can empty the list (#403 review) — RESOLVED 2026-10-04 in #422
 - [Network: WiFi signal as a strength icon, not text bars](resolved/network-signal-icon-done.md) (medium): the icon shows the strength, the text is just the SSID
- [Tray: themed icon names](resolved/tray-icon-themes-done.md) (medium) — RESOLVED 2026-10-07 in #497, [Tray: real Qt, GTK and Electron apps](resolved/tray-real-apps-done.md) (medium) — RESOLVED 2026-10-07 in #496, [Tray: themed-icon hardening follow-ups](resolved/tray-theme-hardening-done.md) (medium) — RESOLVED 2026-10-07 in #502, [Tray: Qt-scale scroll deltas for KDE items](resolved/tray-qt-scroll-scale-done.md) (medium) — RESOLVED 2026-10-08 in #541, [Tray: session buses on abstract sockets](resolved/tray-abstract-socket-done.md) (low) — RESOLVED 2026-10-08 in #523, [Tray: coalesce a runaway item's redraws](resolved/tray-redraw-coalesce-done.md) (low) — RESOLVED 2026-10-08 in #515: split out of the tray when its menus landed
- [Tray themed icons: small leftovers from the #497 and #502 reviews](resolved/tray-theme-leftovers-done.md) (low) — a directory-swap hardening step, an attention-name doc caveat, a dead arm comment, stale ticket text — RESOLVED 2026-10-08 in #524
- [Tray `--help` says menus are not built](resolved/tray-help-menus-shipped-done.md) (low): `tray_help!` claimed no DBusMenu client; menus shipped in #405 — RESOLVED 2026-11-07: the help describes the popup menu
- [A power menu: lock, log out, suspend, reboot, shut down, with a confirm](resolved/power-menu-done.md) (medium) — RESOLVED 2026-10-04 in #414
- [The bar wakes about 40 times a minute at idle](resolved/second-wakeups-done.md) (low) — RESOLVED 2026-10-05 in #458: the clock was already minute-aligned (2 wakes); the network module redrew on raw-dBm jitter and now redraws on level change

### M7 — The rest of the shell (separate products, own backlogs when they start)
Planned 2026-10-12. The designs are [dev/design/](../../../dev/design/shell-apps.md) (shared
foundation, start order, decisions needed), [scootnotify](../../../dev/design/scootnotify.md),
[scootlaunch](../../../dev/design/scootlaunch.md) and [scootgreet](../../../dev/design/scootgreet.md).
The tickets live here until each app gets its own backlog.

What starts when:

- **Now:** the two spikes and `greet-baseline` (with the core
  [`layer-shell-default-output`](../../backlog/resolved/layer-shell-default-output-done.md)).
- **On the maintainer's go-ahead:** the three go/no-go prototypes, which run out of the
  workspace (Decisions needed 1).
- **Only after a gate's GO:** the extraction and the app work, held by prose blockers that
  `resolve` cannot strip ([how](../../../dev/design/shell-apps.md#how-the-gates-stay-closed)).

Shared foundation ([epic](resolved/extract-scootui-done.md)):
- [Spike: the keyboard stack](resolved/scootui-keyboard-spike-done.md) (medium) — RESOLVED 2026-10-17: `xkbcommon`, no wrapper crate; record: [scootui-keyboard](../../../dev/spikes/scootui-keyboard.md) — and [Spike: shaping and bidi](resolved/scootui-text-shaping-spike-done.md) (medium) — RESOLVED 2026-10-18: NO-GO (343.4 KiB `.text` over the ~250 KiB gate): the two choices that are expensive to reverse
- [Extract the drawing half and `scoot-rt`](scootui-extract-draw.md), then the mechanical moves: [`scoot-dbus`](scoot-dbus-extract.md), [the Wayland half](scootui-extract-wayland.md), [the control socket](scootui-extract-control.md)
- New code: [on-demand surfaces](resolved/scootui-surfaces-on-demand-done.md), [keyboard](scootui-keyboard.md), then [entry, list and focus](scootui-entry-and-list.md)

[`scootnotify`: the notification daemon](scootnotify.md) (epic):
- [Prototype: the go/no-go gate against mako](resolved/notify-prototype-done.md) (medium)
- [The D-Bus server and model](resolved/notify-server-done.md), [popups](resolved/notify-popups-done.md), [the control interface](notify-control.md), [DND, history, rules](resolved/notify-dnd-history-rules-done.md), [the bar feed](resolved/notify-bar-feed-done.md)
- [Nix, the look layer and the opt-in switch](resolved/notify-nix-done.md), [packaging and the site](resolved/notify-packaging-done.md), [flip the default](resolved/notify-default-flip-done.md); follow-ups: [scootnotify vs mako A/B](resolved/notify-ab-bench-done.md), [theme the daemon behind a target](resolved/notify-look-target-done.md), [`look apply` sends `msg reload --look`](resolved/notify-look-reload-done.md)
- Experiment: [a fullscreen hold through a `top` surface](resolved/notify-fullscreen-hold-spike-done.md): conditional GO, measured 2026-11-05 (needs [a core fix](../../backlog/resolved/top-layer-withhold-under-any-fullscreen-done.md) first)

[`scootlaunch`: the launcher](launcher.md) (epic):
- [Prototype: the go/no-go gate against fuzzel](resolved/launch-prototype-done.md) (medium): GO, measured 2026-10-18 on the dev VM (no M2 access)
- [The desktop entry index](resolved/launch-desktop-index-done.md), [matching and ranking](launch-match-rank.md)
- [The panel](resolved/launch-ui-done.md), [launching](launch-spawn.md), [icons](resolved/launch-icons-done.md)
- [dmenu and run](launch-dmenu.md), [the agent interface](resolved/launch-agent-json-done.md)
- [The panel](resolved/launch-ui-done.md), [launching](launch-spawn.md), [icons](resolved/launch-icons-done.md)
- [dmenu and run](launch-dmenu.md), [the agent interface](resolved/launch-agent-json-done.md)
- [Nix, the look layer and the opt-in switch](resolved/launch-nix-done.md), [packaging and the site](resolved/launch-packaging-done.md), [flip the default](resolved/launch-default-flip-done.md); follow-ups: [first-open outlier](launch-first-open-outlier.md), [xdpw chooser live proof](launch-xdpw-chooser-live-proof.md); later, [windows mode](resolved/launch-windows-mode-done.md)
- Review follow-ups (#803, #805): [click-outside](resolved/launch-click-outside-followups-done.md), [panel visuals](resolved/launch-panel-visual-followups-done.md)

[`scootgreet`: the login greeter](scootgreet.md) (epic):
- [Baseline: measure ReGreet + cage](resolved/greet-baseline-done.md) (medium), then [the prototype: the go/no-go gate against a real greetd](resolved/greet-prototype-done.md) (medium)
- [A headless greetd login for agents](greet-headless-login.md) (candidate early ticket), [the supervisor and the agreety fallback](greet-greetd-client.md)
- Follow-ups (filed 2026-12-01): [count unsafe with the compiler](greet-unsafe-gate-compiler.md) (low), [greeter lab mock adopts the auth kit](greet-lab-adopt-auth-kit.md) (medium)
- [The screen](greet-ui.md), [users and sessions](greet-users-sessions.md), [power](greet-power.md)
- [NixOS](greet-nixos.md), [packaging, docs and the ISO](greet-packaging-iso.md), [flip the default](greet-default-flip.md)
- [Themed login and lock screens on scootui](scoot-lock-and-greeter.md) (low, filed 2026-11-29): the visual direction and the lock screen, after [scootui input components](scootui-input-components.md)
- [scootlock follow-ups: shared auth kit, ready signal, spec gaps](scootlock-follow-ups.md) (medium, filed 2026-12-01): adopt #1040/#1048, a ready signal for before-sleep, the remaining spec gaps
- [Make scootlock the desktop profile's default locker](scootlock-default-locker.md) (medium, filed 2026-12-01): after the ready signal and a live-session test
- [scootui input components](scootui-input-components.md) (medium, filed 2026-12-01): password field, indicators, buttons, focus, pickers, clock, error/busy and power confirm
  - Follow-ups (filed 2026-12-01): [land the lab auth kit, #1048](scootui-auth-kit-land.md), [land the native field, #1061](scootui-auth-native-field.md), [buttons and focus](scootui-auth-buttons-focus.md), [clock, message, busy and shake](scootui-auth-clock-message.md), [avatar, user and session pickers](scootui-auth-pickers.md), [power confirm](scootui-auth-power.md), [baked backdrop and display face](scootui-auth-backdrop.md)
- Only if cage fails the GPU-free check: [spike: scoot as the host](greet-scoot-kiosk-spike.md), then the [core ticket](../../backlog/core/scoot-greeter-mode.md)

### Live looks (filed 2026-10-12)
The bar's half of the [live-looks epic](../../backlog/core/live-looks.md) ([design](../../../dev/research/live-looks-design.md)):
- [scootbar reads a look layer under bar.toml, with a look-scoped reload](resolved/look-layer-scootbar-done.md) (high) — RESOLVED 2026-10-15
- [A style-only reload keeps every module running and repaints](resolved/scootbar-style-reload-done.md) (medium) — RESOLVED 2026-10-15 in #609: a reload differing only in style keeps every module running, restyles an open popup or tooltip in place (remade or closed where it cannot be), and repaints every output
- [A looks picker: a bar popup module and a launcher list](resolved/look-picker-done.md) (medium) — RESOLVED 2026-10-15 in #637

### Shell UI motion and depth (filed 2026-10-31)
The bar's slice of the [shell motion/depth epic](https://github.com/scoot-sh/scoot/issues/807)
(section 4, "scootbar (optional, later)"; sections 1-3 shipped in #810, #811, #812, #814, #835, #836, #838, #839, #841):
- [Bar opacity pixman benchmark: the gate for translucent bars](resolved/bar-opacity-benchmark-done.md) (medium) — RESOLVED 2026-11-01: every budget passed, the five `[opacity] bar` pins rose to the examples' values
- [Shadow and gradient fill tokens for the bar and its popups](resolved/scootbar-depth-tokens-done.md) (low) — RESOLVED 2026-11-01: shadow and gradient reach the bar and all five popups, room vs clip pinned, goldens for each style
- [Popups open with the notification-card entrance](resolved/scootbar-popup-entrance-done.md) (low) — RESOLVED 2026-11-01: slide entrance via shared Timing, instant exit (dmenu precedent), grab on first frame, input follows every frame, goldens + live 1x/2x mid/rest + 0 wakes idle
- [Translucent bar: measure the compositor-side recomposite cost under animation](resolved/bar-translucent-compositor-cost-done.md) (low) — RESOLVED 2026-11-01: the translucent strip costs ~2.3-4.4x its opaque blit per redraw (micro-bench FAIL vs +10%), documented next to `[opacity]`; looks unchanged

### Notification center follow-ups (filed 2026-11-29)

- [Nix desktop profile: place the bell instead of the push notifications module](nix-profile-bell.md) (medium)

### Design-push follow-ups (filed 2026-12-01)

- [Workspaces: a circle or square pill can reach the next number's ink](workspace-pill-room.md) (low): `pill_geometry`'s room ends at the neighbours' ink; no shipped look hits it after #1021

### Unscheduled (until someone asks)
- [Hung spawned children block every other exec binding until the bar restarts](resolved/hung-spawn-blocks-binds-done.md) (low) — RESOLVED 2026-10-28: a refused spawn names the running commands (program, pid, age, oldest first); queue and `msg` kill declined
- [Gate integration tests on module features, tidy the unit-test script](resolved/scootbar-test-gating-and-script-hygiene-done.md) (low) — RESOLVED 2026-10-08 in #527
- [Documented exec recipes for CPU/memory/pressure readouts](resolved/exec-stats-recipes-done.md) (low) — RESOLVED 2026-10-08 in #519: CPU, memory and PSI-stall exec recipes beside the exec module, each with cost and reload behavior
- [drive_placed pidfile-vs-pipe race flakes the exec keep tests](resolved/exec-keep-pidfile-race-done.md) (low) — RESOLVED 2026-10-03 in #402: waits on shown text, pidfile as identity check only
- [Network: a connect or menu command that never exits blocks the next one](resolved/network-child-stuck-done.md) (low) — RESOLVED 2026-10-04 in #428: a second connect/menu replaces the running child (SIGTERM, then SIGKILL), drop ends both; scan list resets on the re-dump's first page (#403 review)
- [Network: the WiFi picker can list a network twice after a scan handover](resolved/network-scan-refill-duplicates-done.md) (low) — RESOLVED 2026-10-08 in #507: the queued refill owns the handed reset when the in-flight scan consumes or cancels it
- [Network: flaky menu-file tests race the menu child](resolved/network-menu-file-race-done.md) (high) — RESOLVED 2026-10-04: every `read_to_string` after a menu/connect spawn polls for the expected content (`wait_file`); 18/300 flakes before, 0 after
- [Per-output font size](resolved/multi-output-font-size-done.md) (low): deferred 2026-10-01 by the maintainer, left M3; built 2026-10-08

### Ongoing (no milestone, applies to all)
- [The resource ratchet](lightest.md) (high)
- [Robustness and resource limits](robustness-and-limits.md) (medium): a standing checklist, delivered bound by bound with each surface
- [Decision: no built-in CPU/memory/temperature/disk](system-stats-decision.md) (low)
- [Seamless in scoot: a `[bar]` section](resolved/scoot-integration-done.md) (low) — RESOLVED 2026-10-08 as a documented won't-do: the unit-based path already covers start, reload and restart
- [Hermetic integration tests: no real config, no sound server needed](resolved/scootbar-tests-hermetic-done.md) (medium) — RESOLVED 2026-10-06: the harness sandboxes `XDG_CONFIG_HOME`/`XDG_STATE_HOME`/`XDG_CACHE_HOME` per test, `tests/hermetic.rs` pins it with a conflicting `bar.toml`, volume runs against the stub in `tests/pulse/`, and CI runs the visibility and workspaces suites too

## Scoot-side changes the bar wants

Filed in the compositor's backlog, and built only when the module that needs them
hits the wall:
[workspace snapshot event](../../backlog/ipc/workspace-snapshot-event.md),
[output-targeted workspace switch](../../backlog/ipc/workspace-switch-targeted-output.md),
[`urgent` state bit](../../backlog/protocols/ext-workspace-urgent-state.md),
[a real maximize](../../backlog/resolved/maximize-done.md),
[persistent workspaces (a decision)](../../backlog/core/persistent-workspaces.md),
[keyboard layout event](../../backlog/ipc/keyboard-layout-event.md).

- [Audit the popup and icon zero-allocation pins](resolved/scootui-popup-alloc-pins-audit-done.md): all 12 pins mutation-proved real; `count_allocations` now panics when no counting allocator is installed — RESOLVED 2026-10-27
- [launch-panel-shrink-to-content](resolved/launch-panel-shrink-to-content-done.md): the apps and run panel is as tall as its matches (three rows at least), drawn at the top of a full-height surface, so no resize and no allocation on a key — RESOLVED 2026-11-05
- [launch-panel-bare-desktop-click](resolved/launch-panel-bare-desktop-click-done.md): the compositor sends an exclusive `scootlaunch` panel `closed` on a press outside it; the panel exits 1 on any `closed` — RESOLVED 2026-10-29
- [launch-toggle-race-and-socket-mode](resolved/launch-toggle-race-and-socket-mode-done.md): atomic lock claim plus `0600`-before-publish staging rename — RESOLVED 2026-10-27
- [control-socket-mode-window](resolved/control-socket-mode-window-done.md): the control socket is built `0600` in a `0700` staging dir and renamed onto its name; no chmod-after-bind window, in scootui and scootbg — RESOLVED 2026-10-27
- [scootlaunch socket claim follow-ups from the #766 review](resolved/scootlaunch-socket-claim-followups-done.md): lock-holder wedge, blocking fast-path connect, unlink-then-rename gap, unpinned staging, lock without `O_NOFOLLOW`, dead `SUN_PATH_MAX` message, lock file unnamed on the site, untidy archive, stale `_lock` comment — RESOLVED 2026-10-27
- [launch-ci-scootui-manifest-fanout](resolved/launch-ci-scootui-manifest-fanout-done.md) (low): already fanned out since #703 (its own `crates/scootui/Cargo.toml` arm sets `scootlaunch=true`) — RESOLVED 2026-11-04
- [launch-look-selected-row-contrast](resolved/launch-look-selected-row-contrast-done.md) (low): not a defect on main; the 1.57:1 match highlight was fixed by #709, text on fill is 6.2 to 8.6 in every shipped look, now pinned by a test — RESOLVED 2026-11-05
- [launch-match-on-selection-contrast](resolved/launch-match-on-selection-contrast-done.md) (low): selected-row match spans now resolve through `Theme::match_on_selection` (readable `hover` kept, else the inverted chip) — RESOLVED 2026-10-21
- [launch-iconless-tile-cache-share](resolved/launch-iconless-tile-cache-share-done.md) (low): letter tiles never enter the cache, so icon-less rows draw their own letters — RESOLVED 2026-10-21
- [release-plz-changelog-include-shell-apps](resolved/release-plz-changelog-include-shell-apps-done.md)
- [launch-spawn-detach-cwd-and-close](resolved/launch-spawn-detach-cwd-and-close-done.md) (low): both nits were already handled or not worth doing (the helper only ever gets the resolved absolute cwd; a close cannot undo a spawned app); the detached relative-`Path=` leg is now pinned — RESOLVED 2026-11-04
- [launch-dmenu-doc-and-pin-notes](resolved/launch-dmenu-doc-and-pin-notes-done.md) (low): password mode is list-less (no side channel), edge behaviors documented, `apply_colors` pinned — RESOLVED 2026-11-04
- [notify-popups-review-notes](resolved/notify-popups-review-notes-done.md) (low): clicks queue, a replace under hover stays paused, idle arms on a late seat, libm named in the docs — RESOLVED 2026-11-04
- [packaging-workflows-red-on-main](resolved/packaging-workflows-red-on-main-done.md)
- [thp-arena-check](resolved/thp-arena-check-done.md): a many-module bar's main heap was a resident 2 MiB huge page in 4 of 8 runs; the daemon now opts out, and what it launches gets huge pages back — RESOLVED 2026-11-05
- [notify-look-radius-unread](resolved/notify-look-radius-unread-done.md): the look's `radius` now reaches the cards, the config file's `radius` winning when set
- [shell-font-resolution](resolved/shell-font-resolution-done.md): scootnotify and scootlaunch resolve the look's font family to a file, and scootnotify draws a real bold face beside it
- [notify-card-image-and-ladder](notify-card-image-and-ladder.md): after the card redesign, the 44 px image at the right and a look's `[state]` ladder in the notify fragment
- [notify-origin-minimap](notify-origin-minimap.md) (low): the bar's minimap highlights, in the app's color, the column a hovered or focused card came from
- [center-wash-land](center-wash-land.md) (high): land PR #1024, the notification center opened at the bell. It is reviewed clean and needs a lab-prose merge and green CI
- [notify-bell-motion](notify-bell-motion.md) (low): cards enter from and collapse into the bar's bell
- [notify-tether](notify-tether.md) (low): a column map on each card, the source lit
- [notify-capsules](notify-capsules.md) (low): in-progress work as a pill with a progress ring
- [activities-module](activities-module.md) (low): in-progress work as an app-colored ring in the bar's center slot, a card only on completion
- [microphone-in-use](microphone-in-use.md) (medium): a microphone module that shows only while a source records, for the default's status group
- [**bar-sections-islands**](resolved/bar-sections-islands-done.md) — RESOLVED 2026-12-01: `[bar] shape = "islands"` (a capsule per section, transparent and click-through between) and `"island"` (one centered capsule), with `[bar] chrome` (chips, hairline separators) and the workspaces `underline`; lab == native
- [bar-corner-repaint-drops-shadow](bar-corner-repaint-drops-shadow.md) (low): a clock tick at a rounded, shadowed bar's end leaves the corner's edge without its shadow until the next whole paint
- [bar-design-generator](bar-design-generator.md) (medium): generate the bar's layout, shape and module chrome (lab + native, agent tool)
- [lab-bar-badge-and-preview-fidelity](lab-bar-badge-and-preview-fidelity.md) (low): lab bell badge at native's 75 %, preview bar nits
- [nix-profile-default-bar](nix-profile-default-bar.md) (medium): the desktop profile's bar.toml shadows the built-in default layout
- [toasts-from-modules](toasts-from-modules.md) (low): a volume, battery or brightness toast grows out of its bar module
- [notify-stack-targets-and-touch](notify-stack-targets-and-touch.md) (medium): the cards' hit rectangles over IPC, touch input, slide-to-dismiss
- [workspaces-colors-crossfade](workspaces-colors-crossfade.md) (low): a look's `workspaces.*-color` changes at once while the rest of the bar fades
- [**launcher-scaled-composite-cost**](resolved/launcher-scaled-composite-cost-done.md) — RESOLVED 2026-11-01: the scaled path blends rows vertically into a pooled scratch row then horizontally, byte-identical output, 3x entrance 19.8 ms to 13.7 ms median (under 16.6 ms), `bench_effects` now covers 3x
- [**scootlaunch fit remainder, one rounding rule, and the 3x entrance**](resolved/launch-fit-remainder-and-scale-len-done.md) — RESOLVED 2026-11-01: the fit remainder joins the top and bottom padding, `scale_len` rounds the integer way the buffer does, and the 3x entrance frame is measured over budget with the cheapest fix filed
- [**scootlaunch --dmenu takes the look's depth and motion**](resolved/dmenu-ignores-depth-and-motion-done.md) — RESOLVED 2026-10-31: the dmenu panel composes on the stage with the look's shadow, fill gradient and entrance, no exit fade and no sliding highlight; a pick prints and exits at once
- [**look-font-file-at-apply**](resolved/look-font-file-at-apply-done.md) — RESOLVED 2026-10-31: `scoot look apply` resolves the look's font family to a file once and renders `font-file` into `notify.toml`/`launch.toml`, so the apps walk nothing on open
- [**scootlaunch follows the compositor's scale**](resolved/launch-ignores-preferred-scale-done.md) — RESOLVED 2026-10-31: every mode draws a buffer of exactly the surface's size times the preferred scale (fractional, buffer or output), redrawn when it changes, with the device layout held to the scaled height
- [**scootnotify follows the compositor's scale**](resolved/notify-ignores-preferred-scale-done.md) — RESOLVED 2026-10-31: the stack draws a buffer of exactly the surface's logical size times the scale (`wp_fractional_scale_v1` with a viewporter, else `preferred_buffer_scale`, else `wl_output.scale`); the layout, input region and hit test stay in logical pixels and only the paint and the motion layers are in device pixels
