---
title: scootnotify overview
description: "The notification daemon — the D-Bus server and its on-demand popup stack."
---

A notification daemon for scoot and any desktop with a session bus.
It owns `org.freedesktop.Notifications` and shows the cards on one
on-demand overlay surface: newest on top, at most three, and under two or
more a "Clear all" pill that also counts the rest ("3 more · Clear all").
`stack = "deck"` collapses them behind the newest instead. The surface exists only while a card shows; an idle
daemon holds no surface and no pixels.

```sh
scootnotify daemon                        # own the name and serve until killed
scootnotify daemon --check                # validate the config file and exit
```

One binary, linking nothing beyond glibc, libm and libgcc_s. Without a
compositor it stays headless: the bus still serves, and cards wait with
their clocks stopped. It answers every call, including oversized
ones: a call past the 4 MiB cap gets `LimitsExceeded`, never silence.

## What it does today

- Owns `org.freedesktop.Notifications` with `DO_NOT_QUEUE`, never
  replacing and never replaceable. A taken name refuses with the
  owner named, and exits 3.
- Answers `GetCapabilities` (`body`, `body-markup`, `actions`,
  `icon-static`), `Notify` (all eight arguments, bounded),
  `CloseNotification` (an unknown id gets the spec's empty error) and
  `GetServerInformation` (`scootnotify`, `scoot`, the version, `1.3`).
- Emits `NotificationClosed` with reasons 1 (expired), 2 (dismissed),
  3 (closed) and 4 (evicted). A pointer click emits `ActivationToken`
  first, then `ActionInvoked`.
- Shows one card per notification: the app's tile at the left (its icon,
  or its initial on the app's own color, in a soft halo of that color), the
  summary at a medium weight, the body wrapped to five lines, the image
  (`image-data`/`image-path`) as a 44 px rounded square at the right, the
  progress bar from `value`, up to four action buttons with the first
  tinted, and a quiet meta line, "foot · now", said once for a burst. The
  app's color is washed faintly across the card. Under the pointer the
  card lifts, the meta line reads "Go to foot →" and a close button appears.
  A click on the body goes to the app: under scoot the window it came from
  is focused (matched by the sender's process ancestry, else its app name),
  then `default` runs, or the card closes; a button click invokes it; the
  close button and a right click dismiss; "Clear all" and a middle click
  dismiss all. Every pointer target has a `msg` equivalent: `msg go [ID]`,
  `msg invoke ID [ACTION]`, `msg dismiss ID` and `msg dismiss --all`.
- Starts each card's expiry clock on the frame callback that first
  presents it. A card arriving while locked or output-less waits with
  its clock stopped; a card already on screen keeps expiring through a
  manual lock. The pointer anywhere on the stack pauses every card on
  screen; sixty input-idle seconds pause them all.
- Hands out u32 ids (0 skipped, live ids skipped), reserved in blocks
  of 1024 in `$XDG_RUNTIME_DIR`, so a restart never reissues an id a
  client may still hold.
- Honors `replaces_id` for the same sender or the same app, in place
  with the expiry restarted (a card the pointer rests on, or one paused
  by input idle, stays paused until the pause ends, then runs the fresh
  timeout). A stranger's id is a fresh card.
- Treats urgency in tiers: low goes straight to the center without
  showing (`low_urgency`), normal shows and expires after 10 s into the
  center, critical shows through do-not-disturb with an `urgent` ring and never
  expires. A positive timeout is honored up to one hour.
- Caps every field (`app_name` 128 B, summary 1 KiB, body 8 KiB, 16
  action pairs, 64 hints), parses the five markup tags into styled
  spans, validates `image-data` and downscales it to the icon size,
  and reads the documented hints (`urgency`, `category`,
  `desktop-entry`, `image-data`, `image-path`, `transient`,
  `resident`, `value`). Unknown hints are ignored, confused ones keep
  their defaults.
- Rate-limits each sender (20 per second, burst 40): past it a
  `Notify` still gets its id, but the card is counted unshown. At
  most 128 cards are live; past that the oldest non-critical one
  closes with reason 4 (the oldest card if all are critical).
- Holds do-not-disturb: while on, new cards skip the screen for
  history, except criticals (while `dnd_allows_critical` holds, the
  default) and cards a rule lets through.
  `msg dnd on|off|toggle|status` steers it; turning it off shows
  nothing retroactively.
- Keeps a bounded history ring (64 entries by default): every shown
  card lands there, and so does every card that skipped the screen.
  `msg history` lists it, `msg restore [ENTRY]` re-shows an entry,
  even under DND, and `msg clear` empties it by entry, app or all.
  A card DND held keeps its id and actions there until it closes.
- Shows the history in a [notification center](./center.md): a panel
  under the bar's bell, one block per app in the app's color, with
  collapse, clear per group and Clear all, a do-not-disturb switch, the
  held notifications' actions, a click that goes to the source window, a
  dismiss button per entry, keyboard navigation, and every row's
  rectangle over `msg center`. Closed, it holds nothing.
- Turns do-not-disturb on and off by the clock with quiet hours
  (`dnd_from`, `dnd_to`).
- Matches `[[rule]]` tables against cards, in file order: hide a card
  straight to history, keep one out of history, let one through DND,
  or run an `exec` (argv, own process group, at most 4 running).
- Reads `$XDG_CONFIG_HOME/scoot/notify.toml` (every key optional; the
  [configure page](./configure.md) lists them) and the look layer
  under it. A bad file at start runs on built-in defaults and reports
  the error; `--check` refuses loudly instead.
- Pushes DND and the unread count to the bar's `notifications` module
  (the `bell`, or a `push` module) on change only (`DND n` muted, `n` urgent or normal, empty
  when idle). A bar started later catches up on its socket appearing;
  a missing module is logged once. The per-update icons are
  `bar_icon_unread` and `bar_icon_dnd` (empty by default).

Every flag is in the [CLI reference](./cli.md).

## Install

The daemon rides the [install script](../start/install/#use-it-every-day)
with `--notify`. Unified `vX.Y.Z`
releases carry a `scootnotify-<version>-<arch>` binary beside the rest.

```sh
curl -fsSL https://www.scoot.sh/install.sh | sh -s -- --notify
```

The cards need a font to draw; the bus service and `--check` need none:

| Distro | A font |
|---|---|
| Debian 12 / Ubuntu 24.04 and newer | `sudo apt install fonts-dejavu-core` |
| Fedora 43 and newer | `sudo dnf install dejavu-sans-fonts` |
| openSUSE Tumbleweed | `sudo zypper install dejavu-fonts` |
| Arch | `sudo pacman -S ttf-dejavu` |

Any font file works with `--font PATH` instead of the packaged one.
The install script's missing-library report names it for your
distro. Distro packages (deb, rpm, Arch) are recipes in `packaging/`
so far, not published repositories. Only one daemon can own
`org.freedesktop.Notifications`: the installer refuses while another
one (mako, dunst, swaync) holds the name, and names it. Stop or
disable that daemon first, and keep only one daemon's unit enabled
(the packages install the user unit and the D-Bus activation file).

## Spec conformance

Against version 1.3 of the Desktop Notifications Specification:

| Item | Status |
|---|---|
| Bus name, object, interface (§2) | Yes, with `DO_NOT_QUEUE` ownership |
| D-Bus activation | A service file ships in the tree; the unit and its install arrive with the Nix module and the distro packages |
| `GetCapabilities` (§9.1.1) | `body`, `body-markup`, `actions`, `icon-static` (not `persistence`) |
| `Notify` (§9.1.2) | All eight arguments, bounded |
| `CloseNotification` (§9.1.3) | Closes with reason 3; unknown ids get the empty error |
| `GetServerInformation` (§9.1.4) | `("scootnotify", "scoot", version, "1.3")` |
| `NotificationClosed` (§9.2.1) | Reasons 1, 2, 3, 4 |
| `ActionInvoked` (§9.2.2) | Clicks on buttons and on the body for `default`; `msg invoke` follows |
| `ActivationToken` (§9.2.3) | Pointer invocations, emitted before `ActionInvoked` |
| `replaces_id` (§9.1.2) | Same sender or same app, swapped in place |
| Ids (§9.1.2) | u32, 0 skipped, live skipped, reserved across restarts |
| `expire_timeout` (§9.1.2) | -1 the urgency default, 0 never, positive clamped to 1 h, counted from first presentation (a scoot-specific guarantee: elsewhere the clock may start while hidden) |
| Urgency (§7) | Low 5 s, normal 10 s, critical never (an explicit timeout is honored) |
| Actions (§2) | 16 pairs read, 4 shown as buttons; `default` never a button but the body invokes it; `resident` keeps the card after an invoke |
| Body markup (§4) | `b` in the bold face, `i` in the italic face (slanted when the family has none), `u` underlined, `a` underlined accent text (never clickable in v1), `img` dropped with `alt` kept; the rest stripped with text kept; entities decoded |
| Icons and images (§5.1) | `image-data` over `image-path` over `app_icon`, plus the 1.1 spellings; theme names draw a letter tile in v1 |
| `image-data` (§5.2) | Validated, downscaled to 128 px at arrival |
| Hints (§8) | Urgency, category, `desktop-entry`, `image-data`/`image_data`, `image-path`/`image_path`, `transient`, `resident` and `value` read, `suppress-sound` accepted and ignored; sound, position and `action-icons` ignored; `x-` skipped unread |
| `transient` (§8) | Kept for history (never enters it) |
| Categories (§6) | Stored; `[[rule]]` tables match on them ([configure](./configure.md)), JSON carries them |
| `desktop-entry` (§8) | Stored; rules match on it, JSON carries it |

Cards draw at the output's real device pixels, fractional scales
included (`wp_fractional_scale_v1` with `wp_viewporter`): on a 2x output
the buffer is twice the stack's size, so text and borders are sharp
instead of a 1x image the compositor scales up. A compositor with only
an integer scale gets the cards drawn at that scale. If the scale
changes while cards are open (the output's scale set, or a monitor
swapped), they redraw at the new one. Sizes, margins and click areas
are logical pixels at every scale. Arabic, Hebrew and
Devanagari draw wrong until shaping lands; Latin, Cyrillic, CJK and
monochrome-fallback emoji are acceptable. There is no sound: the
`sound` capability is not advertised.

`msg dnd`, `msg history`, `msg restore` and the `[[rule]]` tables are in
the [CLI reference](./cli.md) and [Configure](./configure.md). The bar
feed pushes DND and the unread count to the bar; see
[the bar feed](./configure.md#the-bar-feed).

## Nix

Two modules, one switch. `programs.scootnotify` manages the
daemon's own file; `programs.scoot.desktop.notifications.daemon`
picks the daemon behind the keymap's binds and the bar module. The
look reaches the cards as a runtime layer; the Nix profile's
`theme.targets.notifications.enable = false` turns it off (it writes
`look = false` into `settings`; an explicit `settings.look` wins).
Stylix reaches it only as the `stylix` look; there is
no Stylix switch.

| Option | Type / default | Example | Reload |
|---|---|---|---|
| `programs.scootnotify.enable` | bool, `false` (`true` with the profile) | `true` | rebuild or switch |
| `programs.scootnotify.package` | package or null, the flake's build | `inputs.scoot.packages.${pkgs.stdenv.hostPlatform.system}.scootnotify` | rebuild or switch |
| `programs.scootnotify.features` | list of strings or null, `null` (the daemon is one build today) | `[ ]` | rebuild or switch |
| `programs.scootnotify.settings` | TOML table, `{ }` | `{ max_visible = 5; dnd_allows_critical = false; }` | in place (`msg reload`; never a restart) |
| `programs.scootnotify.systemd.enable` | bool, `true` | `false` to start `scootnotify daemon` some other way | rebuild or switch |

The file lands at `scoot/notify.toml` under `$XDG_CONFIG_HOME`
(home-manager) or `/etc/scoot/notify.toml` (NixOS) and holds
only these settings, verbatim. The keys are the daemon's own
(`max_visible`, `dnd_allows_critical`, timeouts, rules; see
[Configure](./configure.md)). Anything else is refused by name, and
`daemon --check` says which. An empty file is the built-in defaults.

The profile runs scootnotify behind `Super+n` (dismiss),
`Super+Shift+n` (do-not-disturb toggle) and `Super+Ctrl+n` (restore),
and the bar's click behind `scootnotify msg dnd toggle`:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.notifications.daemon = "scootnotify";  # the default; drop the line
```

With it, `scootnotify.service` owns the bus name as a `Type=dbus`
user unit, a new config reloads it in place (cards, history and DND
survive; a restart would drop them), and a taken name stops the unit
instead of restart-looping (exit 3). The three binds and the bar's
on-click sit on `scootnotify msg`; there is no mako package, no mako
config and no feed script. The profile already imports the module, so
`programs.scootnotify.settings` is managed with no extra import (an
explicit `scoot.homeModules.scootnotify` /
`scoot.nixosModules.scootnotify` beside it merges harmlessly). A look
swap re-renders `notify.toml`, and `scoot look apply` reloads the
running daemon live (cards, history and DND survive). `scootnotify msg
reload --look` does the same by hand. To go back to mako, set
`daemon = "mako"` and switch again; see [Migrating from
mako](../desktop/notifications/#migrating-from-mako).

`desktop.notifications.settings` does not carry over: it is mako's
flat dialect, and a non-empty one beside the new daemon warns at
eval, naming `programs.scootnotify.settings` instead.

> **Symptom:** the unit starts and stops at once, exit 3.
>
> The bus name is taken: mako (or dunst, or swaync) still runs.
> Stop it (`systemctl --user stop mako`) and remove its D-Bus
> activation file, or the bus activates it again on the next
> notification.

> **Symptom:** switching back leaves no daemon at all.
>
> The daemon switch alone does not re-enable mako's file: with
> `daemon = "mako"` the profile's mako half runs again on the next
> switch. Dropped notifications between the two switches are gone —
> history is in memory, never on disk.
