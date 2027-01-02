---
title: scootnotify overview
description: "The notification daemon — the D-Bus server and its on-demand popup stack."
url: /scootnotify/
sidebar_label: "Overview"
order: 1
section_title: "scootnotify"
section_order: 9
section_hint: "Notifications"
---

A notification daemon for scoot and any desktop with a session bus.
It owns `org.freedesktop.Notifications` and shows the cards on one
overlay surface: newest on top, at most three, and under two or more a
"Clear all" pill that also counts the rest ("3 more · Clear all").
`stack = "deck"` collapses them behind the newest instead. The surface
exists only while a card shows.

```sh
scootnotify daemon                        # own the name and serve until killed
scootnotify daemon --check                # validate the config file and exit
```

Without a compositor it stays headless: the bus still serves, and cards
wait with their clocks stopped.

## What it does

- Shows one card per notification: the app's icon or initial on the
  app's own color, the summary, the body, an image, up to four action
  buttons and a "foot · now" meta line. A non-critical card whose latest
  update carries a progress hint (`value`) is a [ring in the
  bar](./configure.md#progress-in-the-bar) until the result arrives, or a
  one-line capsule with a progress ring where no bar shows it. A
  click on the card focuses the window the notification came from, then
  runs its `default` action. See [The card](./configure.md#the-card).
- Takes a touch as a left click: a tap on a card's close box dismisses
  it, on a button invokes it, on the body goes. With a touch-capable
  seat the close button is drawn on every card (a finger cannot hover).
  Drag a card horizontally and release past about 35% of its width, or
  with a flick, to dismiss it; under that it springs back. See [Aim at a
  card](./cli.md#aim-at-a-card).
- Starts each card's expiry clock when the card first appears, pauses it
  while the pointer is on the stack or input is idle, and sends expired
  cards to history. Low urgency goes straight to history by default;
  critical shows through do-not-disturb and never expires. See
  [Timeouts and urgency](./configure.md#timeouts-and-urgency).
- Moves cards to and from the bar's bell, once the bar has reported it:
  a new card grows out of it and an expired one shrinks into it, and the
  bell's badge holds the count while the card flies, then flashes its
  app's color as it lands. See
  [How cards arrive and leave](./configure.md#the-card).
- Holds do-not-disturb, by hand or by quiet hours, and keeps a history
  ring you can list, restore and clear. See
  [Do not disturb](./configure.md#do-not-disturb) and
  [History](./configure.md#history).
- Shows the history in a [notification center](./center.md) under the
  bar's bell.
- Marks the source column on the bar's [column
  minimap](../scootbar/modules.md#column-minimap) while a card is
  hovered or a center row is focused: where the card's click will go,
  before the click. A hovered card also draws that workspace's column
  map under itself, the source column lit in the card's accent.
- Draws scoot's own brief confirmations -- "Screenshot copied", a reload
  warning, a look change, the no-bar volume level -- on a corner surface,
  one line at a time. A toast drawn at a card's corner sits above the card
  for its hold; it is not part of the stack. They are not notifications:
  nothing enters the center or history, and the surface takes no input.
  Where and how long is scoot's [`[toast]`](../scoot/configure.md#toasts).
- Matches `[[rule]]` tables to hide, reroute or let through cards, or
  run a command on arrival. See [Rules](./configure.md#rules).
- Pushes do-not-disturb and the unread count to the bar. See
  [The bar feed](./configure.md#the-bar-feed).
- Takes its colors, font and effects from the active look. See
  [The look layer](./configure.md#the-look-layer).

Every pointer target has a `scootnotify msg` equivalent, `msg stack`
reports where each one is, and every flag is in the [CLI
reference](./cli.md).

## Install

The daemon rides the [install script](../start/install/#use-it-every-day)
with `--notify`. Unified `vX.Y.Z` releases carry a
`scootnotify-<version>-<arch>` binary beside the rest.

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

Any font file works with `--font PATH` instead. Distro packages (deb,
rpm, Arch) are recipes in `packaging/`, not published repositories.

Only one daemon can own `org.freedesktop.Notifications`. The installer
refuses while another one (mako, dunst, swaync) holds the name, and
names it. Stop or disable that daemon first, and keep only one daemon's
unit enabled (the packages install the user unit and the D-Bus
activation file).

## Spec conformance

For apps that send notifications, against version 1.3 of the Desktop
Notifications Specification:

| Item | Status |
|---|---|
| Bus name, object, interface (§2) | Yes, owned with `DO_NOT_QUEUE`: never replacing another daemon, never replaceable |
| D-Bus activation | A service file ships with the Nix module and the distro packages |
| `GetCapabilities` (§9.1.1) | `body`, `body-markup`, `actions`, `icon-static` (not `persistence` or `sound`) |
| `Notify` (§9.1.2) | All eight arguments. `app_name` up to 128 B, summary 1 KiB, body 8 KiB, 16 action pairs, 64 hints; a call past 4 MiB gets `LimitsExceeded` |
| `CloseNotification` (§9.1.3) | Closes with reason 3; unknown ids get the empty error |
| `GetServerInformation` (§9.1.4) | `("scootnotify", "scoot", version, "1.3")` |
| `NotificationClosed` (§9.2.1) | Reasons 1 (expired), 2 (dismissed), 3 (closed), 4 (evicted) |
| `ActionInvoked` (§9.2.2) | Clicks on buttons, and on the body for `default`; `msg invoke` too |
| `ActivationToken` (§9.2.3) | Pointer invocations, emitted before `ActionInvoked` |
| `replaces_id` (§9.1.2) | Same sender or same app, swapped in place with the expiry restarted; another app's id makes a fresh card |
| Ids (§9.1.2) | u32, 0 and live ids skipped, never reissued across a restart |
| `expire_timeout` (§9.1.2) | -1 the urgency default, 0 never, positive clamped to 1 h, counted from when the card first appears |
| Urgency (§7) | Low 5 s, normal 10 s, critical never (an explicit timeout is honored) |
| Actions (§2) | 16 pairs read, 4 shown as buttons; `default` is never a button but the body invokes it; `resident` keeps the card after an invoke |
| Body markup (§4) | `b` bold, `i` italic (slanted when the family has none), `u` underlined, `a` underlined accent text (not clickable), `img` dropped with `alt` kept; other tags stripped with their text kept; entities decoded |
| Icons and images (§5.1) | `image-data` over `image-path` over `app_icon`, plus the 1.1 spellings; theme icon names are looked up ([Icons](./configure.md#icons)), PNG only; a name in `image-path` with no `app_icon` is the app's icon |
| `image-data` (§5.2) | Validated, downscaled to 128 px on arrival |
| Hints (§8) | `urgency`, `category`, `desktop-entry`, `image-data`/`image_data`, `image-path`/`image_path`, `transient`, `resident` and `value` read; `suppress-sound`, sound, position and `action-icons` ignored; `x-` hints skipped. Unknown hints are ignored, malformed ones keep their defaults |
| `transient` (§8) | Honored: the card never enters history |
| Categories (§6), `desktop-entry` (§8) | Stored; `[[rule]]` tables match on them, JSON carries them; `desktop-entry` also supplies the icon when no other icon is found |

Cards draw at the output's real device pixels, fractional scales
included, and redraw when the scale changes. Arabic, Hebrew and
Devanagari text draws wrong (no shaping yet); Latin, Cyrillic, CJK and
[emoji in color](../scootbar/configure.md#emoji) draw correctly. The daemon plays no sound: use a rule's
[`exec`](./configure.md#rules) for one.

## Nix

Two modules, one switch. `programs.scootnotify` manages the daemon's
own file; `programs.scoot.desktop.notifications.daemon` picks the daemon
behind the keymap's binds and the bar module. The look reaches the cards
as a runtime layer; the Nix profile's
`theme.targets.notifications.enable = false` turns it off (it writes
`look = false` into `settings`; an explicit `settings.look` wins).
Stylix reaches the cards only as the `stylix` look.

| Option | Type / default | Example | Reload |
|---|---|---|---|
| `programs.scootnotify.enable` | bool, `false` (`true` with the profile) | `true` | rebuild or switch |
| `programs.scootnotify.package` | package or null, the flake's build | `inputs.scoot.packages.${pkgs.stdenv.hostPlatform.system}.scootnotify` | rebuild or switch |
| `programs.scootnotify.features` | list of strings or null, `null` | none: everything is built in, so a list does nothing and warns | |
| `programs.scootnotify.settings` | TOML table, `{ }` | `{ max_visible = 5; dnd_allows_critical = false; }` | in place (`msg reload`; never a restart) |
| `programs.scootnotify.systemd.enable` | bool, `true` | `false` to start `scootnotify daemon` some other way | rebuild or switch |

The file lands at `scoot/notify.toml` under `$XDG_CONFIG_HOME`
(home-manager) or `/etc/scoot/notify.toml` (NixOS) and holds only these
settings, verbatim. The keys are the daemon's own (see
[Configure](./configure.md)); anything else is refused by name, and
`daemon --check` says which. The profile already imports the module.

The profile runs scootnotify behind `Super+n` (dismiss),
`Super+Shift+n` (do-not-disturb toggle) and `Super+Ctrl+n` (restore);
the bar's bell opens the center on a click and toggles do-not-disturb on
a right click. The default daemon is scootnotify:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.notifications.daemon = "scootnotify";  # the default; drop the line
```

With it, `scootnotify.service` owns the bus name as a `Type=dbus` user
unit. A new config, or a look swap with `scoot look apply`, reloads the
running daemon in place, keeping cards, history and do-not-disturb. A
taken name stops the unit instead of restart-looping (exit 3). To go
back to mako, set `daemon = "mako"` and switch again; see [Migrating
from mako](../desktop/notifications/#migrating-from-mako).
`desktop.notifications.settings` is mako's dialect and does not carry
over: a non-empty one beside scootnotify warns at eval, naming
`programs.scootnotify.settings` instead.

> **Symptom:** the unit starts and stops at once, exit 3.
>
> The bus name is taken: mako (or dunst, or swaync) still runs.
> Stop it (`systemctl --user stop mako`) and remove its D-Bus
> activation file, or the bus activates it again on the next
> notification.

> **Symptom:** switching back to mako leaves no daemon at all.
>
> The daemon switch alone does not re-enable mako's file: with
> `daemon = "mako"` the profile's mako half runs again on the next
> switch. Notifications between the two switches are gone, since
> history is in memory only.
