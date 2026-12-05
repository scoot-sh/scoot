---
title: Notifications
description: "scootnotify on the overlay layer, do-not-disturb, history, and moving over from mako."
---

Notifications come on with the profile. The daemon is
[scootnotify](../scootnotify/index.md), a user unit owning
`org.freedesktop.Notifications` on the session bus:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # No daemon at all on this box:
  # notifications.enable = false;
};
```

Popups sit on the `overlay` layer, so they show above fullscreen
windows (a blue ring for normal, the urgent ring for critical).
Overriding `anchor` moves the stack's corner; the layer stays
`overlay`.

![A critical notification over a fullscreen terminal: the popup draws above the fullscreen window](../../../assets/notifications-fullscreen.png)

While the session is locked, no notification content shows: popups
wait in the daemon and appear on unlock.

![The session lock with a notification queued: only the lock screen shows, no popup content reaches the locked frame](../../../assets/notifications-locked.png)

Do-not-disturb and the unread count reach the bar through its
`notifications` module, which the profile defines but does not place.
Place it with one line in your bar config:

```toml
right = ["notifications", "clock"]
```

The module shows a hollow circle while idle, a solid dot beside the
unread count, and a crescent moon while do-not-disturb holds
notifications. Clicking it toggles do-not-disturb.

![The notification module while idle: a hollow circle](../../../assets/notifications-bar-idle.png)

![The notification module with three unread: a solid dot beside the count](../../../assets/notifications-bar-unread.png)

![The notification module with do-not-disturb on: a crescent moon beside DND](../../../assets/notifications-bar-dnd.png)

The default icons are in DejaVu Sans, the bar's default font. Each is
empty or a single glyph; two or more fail evaluation. An empty
`unread` or `dnd` leaves the `idle` icon showing. A Nerd Font glyph
works wherever `bar.fallback-fonts` provides one:

```nix title="home.nix"
programs.scoot.desktop.notifications.bar.icons = {
  idle = "○"; # "" shows nothing while idle
  unread = "●"; # beside the unread count
  dnd = "☾"; # while do-not-disturb is on
};
```

The daemon's own settings (`max_visible`, timeouts, `[[rule]]` tables,
history) go in `programs.scootnotify.settings` (see
[scootnotify](../scootnotify/index.md#nix)). The three notification
binds run `scootnotify msg`. A look swap reloads the running daemon,
keeping cards, history and do-not-disturb.

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.notifications.enable` | bool | `true` with the profile | run the daemon |
| `desktop.notifications.daemon` | enum (`"scootnotify"`, `"mako"`) | `"scootnotify"` | which daemon (see [Migrating from mako](#migrating-from-mako)) |
| `desktop.notifications.settings` | attrset of string | `{ }` | extra mako lines over the generated ones, winning per key; read only with `daemon = "mako"` |
| `desktop.notifications.bar.icons.idle` | string: empty or one glyph | `"○"` | the bar's icon while idle; `""` shows nothing |
| `desktop.notifications.bar.icons.unread` | string: empty or one glyph | `"●"` | the icon beside the unread count |
| `desktop.notifications.bar.icons.dnd` | string: empty or one glyph | `"☾"` | the icon while do-not-disturb is on |
| `desktop.theme.targets.notifications.enable` | bool | `true` | theme the daemon from the look; `false` keeps its own style (an explicit `programs.scootnotify.settings.look` wins) |

## Migrating from mako

One line brings mako back:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.notifications.daemon = "mako";
```

With mako, the daemon reads mako's flat config
(`notifications.settings`: `anchor`, `layer`, timeouts), still with
`layer=overlay` generated so popups stay above fullscreen. The binds
and the bar's click run `makoctl`, and a `scoot-notify-sync` user unit
feeds the bar. `programs.scootnotify.settings` has no effect beside
mako, and `notifications.settings` has no effect beside scootnotify (a
non-empty one warns at evaluation).

Switching from mako to scootnotify stops mako's unit with
home-manager's default `startServices = true`. If mako is still
running (`startServices = "suggest"`, or mako reactivated over D-Bus),
it keeps the bus name and scootnotify exits with status 3. Stop it
(`systemctl --user stop mako`, or log out and in) and check
`systemctl --user status scootnotify`.

## Troubleshooting

Full diagnosis is in [scootnotify
troubleshooting](../scootnotify/troubleshooting.md) and the [Symptom
index](../troubleshooting/index.md).

- *No popups at all.* Check `systemctl --user status scootnotify` (or
  `mako`), and that `busctl --user list | grep -F Notifications` names
  the daemon.
- *Popups vanish under fullscreen.* With mako, something set `layer`
  back to `top`; the first line of `~/.config/mako/config` is the
  layer.
- *The bar shows nothing.* Place the module (the line above); the bar
  needs the `push` feature. With mako, check `systemctl --user status
  scoot-notify-sync`.
- *Do-not-disturb is stuck on.* `scootnotify msg dnd status` shows it;
  `scootnotify msg dnd off` clears it (`makoctl mode -r
  do-not-disturb` with mako).
- *A popup stayed up for hours.* mako has no timeout unless set:
  `makoctl dismiss -a` clears them, or set
  `notifications.settings.default-timeout = "10000";` (milliseconds).
- *Two daemons fight over popups.* Only one can own the bus name: turn
  this one off or uninstall the other.
- *scootnotify exits as soon as it starts.* Another daemon (often
  mako) owns the name; the journal names it and the exit status is 3.
  Stop it and remove its D-Bus activation file, or it comes back on the
  next notification.
- *A custom icon shows as a box.* The glyph is in neither the bar's
  font nor its fallbacks: add a symbol font to `bar.fallback-fonts`.
