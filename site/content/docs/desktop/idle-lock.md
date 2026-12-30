---
title: Idle and lock
description: "Dim, lock and sleep on a schedule, with the locker and its PAM setup."
url: /desktop/idle-lock/
sidebar_label: "Idle and lock"
order: 3
---

Idle and lock come on with the profile. After this long without input:

| At | What |
|---|---|
| 2 min | the panel dims to 10% (restored on activity) |
| 4 min | the session locks, before the screens go off, so no unlocked frame shows on wake |
| 5 min | every output powers off, back on at the first input; with [display profiles](./displays.md), outputs a profile disables stay off |
| sleep | locks first, then sleeps |
| docked lid close | locks, does not suspend |

To lock now, press `Super+Escape`, or click the power button at the end
of the bar and choose **Lock**. Lock runs at once, with no second click.
Both run `idle.lock.command`. With the locker off, the key works
differently: see [Lock with idle off](#lock-with-idle-off).

The menu has no Lock while the locker is off (`idle.lock.enable` or
`idle.enable` is `false`), or when you set up the bar yourself
(`bar.enable = false`). A bar set up only in `configuration.nix` has no
Lock either: the idle policy runs from your home configuration, so set up
the profile there too, or set `lock-command`. To run something else, or to choose the rows:

```nix title="home.nix"
programs.scootbar.settings.power = {
  lock-command = [ "my-locker" ];        # replaces the profile's command
  # rows = [ "logout" "poweroff" ];      # only these rows, so no Lock
};
```

Anything playing audio holds the whole sequence off, so music or a
call never dims the panel. Any input restarts every timer. The same
timeouts apply on AC and battery.

The locker is [scootlock](../scootlock/index.md), scoot's own lock
screen: the time, your name and a password field over your wallpaper,
blurred. It takes its colors and font from the look, and each output
locks to its own current wallpaper: the one you set with `scootbg set`,
a slideshow's current image, or the one `scoot look apply` brought ([the
format](/scootbg/#a-picture-for-your-lock-screen)). No rebuild is
needed. An output with no picture locks to the look's background color;
it always locks.

The lock paths wait until scootlock reports the lock up (its
[`--ready-fd`](../scootlock/index.md#options)): locked, and the lock
screen on every output. They wait up to 5 seconds when locking and 30
before sleep. logind stops waiting for sleep after its
`InhibitDelayMaxSec` (5 seconds by default), so if scootlock has not
locked by then, **the machine sleeps unlocked** and the lock comes up
after resume.

If you set `desktop.idle.lock.package`, it must match
`desktop.idle.lock.daemon`: scootlock and swaylock take different flags.
A `package` whose program is not `scootlock` beside the default daemon
fails the rebuild, naming the fix: before scootlock was the default,
setting only `package` to a swaylock was enough; now also set
`daemon = "swaylock-effects"` (or `"swaylock"`).

Unlock checks your password through PAM: scootlock uses the `scootlock`
service, both swaylock daemons use `swaylock`. The scoot NixOS module
declares both. On NixOS without the scoot module:

```nix title="configuration.nix"
security.pam.services.scootlock = {};
security.pam.services.swaylock = {};
```

### Home-manager on another distro

The lockers the profile installs come from Nix, and on a distro that is
not NixOS they cannot check your password, even with
`/etc/pam.d/scootlock` (or `/etc/pam.d/swaylock`) in place. A Nix-built
locker loads its PAM modules from the Nix store, and the store's
`pam_unix` asks `/run/wrappers/bin/unix_chkpwd` to read your password
hash. Only NixOS provides that helper, so every password is refused.
This holds for scootlock and for swaylock from nixpkgs alike.

A locker your distribution installs uses the system's PAM, and its own
PAM file is enough. Install your distribution's swaylock and point the
profile at it:

```nix title="home.nix"
programs.scoot.desktop.idle.lock = {
  daemon = "swaylock";
  package = pkgs.writeShellScriptBin "swaylock" ''exec /usr/bin/swaylock "$@"'';
};
```

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.idle.enable` | bool | `true` with the profile | run the policy (dim, lock, screens off, sleep lock, audio hold); `false` turns all of it off |
| `desktop.idle.dimTimeout` | int (seconds) | `120` | inactivity before dimming; `0` disables the step |
| `desktop.idle.dimLevel` | int (percent, 1-100) | `10` | brightness the dim step sets |
| `desktop.idle.lockTimeout` | int (seconds) | `240` | inactivity before locking; `0` disables the step (sleep still locks) |
| `desktop.idle.offTimeout` | int (seconds) | `300` | inactivity before outputs power off; `0` disables the step |
| `desktop.idle.mediaInhibit.enable` | bool | follows `idle.enable` with the profile | hold idle while audio plays (needs PipeWire or PulseAudio) |
| `desktop.idle.lock.enable` | bool | follows `idle.enable` with the profile | lock through the locker below |
| `desktop.idle.lock.command` | string | `loginctl lock-session` | the lock action that the timeout, `Super+Escape` and Lock in the bar's power menu run, each through a shell, so spaces, double quotes and `&&` work; a single quote, or a newline before the end, fails the rebuild. Lid close and sleep start the locker directly |
| `desktop.idle.lock.daemon` | enum (`"scootlock"`, `"swaylock-effects"`, `"swaylock"`) | `"scootlock"` | the locker: scootlock, swaylock-effects (blurred screen, always-visible indicator, unlock message), or stock swaylock (indicator only while typing, no message); see [Use swaylock](#use-swaylock) |
| `desktop.idle.lock.settings` | attrset of string | `{ }` | with a swaylock daemon, extra swaylock lines over the themed ones, winning per key; scootlock ignores them with a warning |
| `desktop.theme.targets.lock.enable` | bool | `true` | with a swaylock daemon, theme it from the look; `false` keeps swaylock's own style. scootlock always follows the look |

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # Later to bed: lock at 10 min, screens off at 15.
  idle.lockTimeout = 600;
  idle.offTimeout = 900;
  # Turn all of it off:
  # idle.enable = false;
  # Or only pieces:
  # idle.lock.enable = false;
  # idle.mediaInhibit.enable = false;
};
```

## Lock with idle off

With `idle.enable = false` or `idle.lock.enable = false`, nothing locks
by itself: not after a while, not before sleep and not on a docked lid
close. The profile installs no locker, and nothing answers
`loginctl lock-session`.

`Super+Escape` then runs scoot's own `lock`, which starts `scootlock`. If
it cannot start, the session stays unlocked and scoot's log says why. To
keep the key working, point it at the locker `idle.lock.daemon` names,
which this also installs:

```nix title="home.nix"
{ config, lib, ... }:
{
  programs.scoot.desktop.idle.enable = false;
  programs.scoot.settings.lock.command =
    lib.getExe config.programs.scoot.desktop.idle.lock.package;
}
```

The locker also needs its PAM service, which the scoot NixOS module
declares for scootlock and swaylock. Any other locker works too, if the
command is the locker itself: `loginctl lock-session` here locks nothing
([Lock in the compositor reference](../scoot/configure.md#lock)).

If something of your own listens for `loginctl lock-session`, set the
command yourself. The key then runs it, whatever the idle options say.
While the profile's locker is off, each press also logs that nothing in
the profile answers it:

```nix title="home.nix"
programs.scoot.desktop.idle.lock.command = "loginctl lock-session";
```

## Use swaylock

To lock with swaylock-effects instead, set the daemon in your home
configuration. Set it in `configuration.nix` too to install
swaylock-effects system-wide instead of scootlock.

```nix title="home.nix"
programs.scoot.desktop.idle.lock.daemon = "swaylock-effects";
```

Every lock path runs it, through the `swaylock` PAM service. It follows
the look: the blurred wallpaper behind an always-visible indicator and
a message saying what to do. Values in `lock.settings` win per key;
`theme.targets.lock.enable = false` drops the themed style.
`"swaylock"` runs stock swaylock the same way, with its indicator shown
only while you type and no message.

![The swaylock-effects lock screen in linen: the blurred wallpaper behind the always-visible indicator ring and an unlock message](/images/idle-lock-screen.png)

Per output, swaylock falls back in this order, and it always locks:

1. scootbg's picture of that output's wallpaper.
2. The blur of the wallpaper of the look you configure in Nix.
3. The look's `color` (a navy screen with a white ring without a
   look).

The built blur shows everywhere when `theme.targets.lock.enable` is
`false` or `lock.settings` sets its own `image`. A solid-color
wallpaper locks to a flat screen of that color. A wrong password says
`Wrong password. Try again.` A locker that meets a key it does not know
stops reading its config there, which can lock to a flat color with no
message.

## Troubleshooting

> **Symptom:** Lock screen rejects the right password.
>
> The locker's PAM service is missing (`scootlock` for scootlock,
> `swaylock` for both swaylock daemons), so PAM denies everything. Add
> the service as above. With home-manager on a distro that is not NixOS,
> the service is not enough: see [Home-manager on another
> distro](#home-manager-on-another-distro). A running scootlock reads it at the next
> attempt. A running swaylock reads PAM only at launch: kill it
> (`pkill -x swaylock`); the session stays locked behind a red screen,
> and the next lock reads the new service. Check Caps Lock too; the
> lock screen shows it.

- *Screens never dim or power off.* Check `systemctl --user status
  scoot-idle`, and that a hand-started session reaches
  `scoot-session.target` with `WAYLAND_DISPLAY` imported ([on the
  desktop page](./index.md#which-sessions-start-the-units)). The
  generated config is `~/.config/swayidle/config`. Dimming needs the
  active seat: it logs EPERM over ssh or from a timer.
- *The timeout passes and the session never locks.* The locker probably
  exits at once: run `scootlock` (or `swaylock -f -C
  ~/.config/swaylock/config`) by hand and read its error.
- *`loginctl lock-session` does nothing visible.* `scoot-idle` is not
  running, or `idle.enable` or `lock.enable` is off.
- *`Super+Escape` does nothing visible.* With the locker on, check
  `systemctl --user status scoot-idle`. With it off, scootlock is
  probably not installed: see [Lock with idle off](#lock-with-idle-off).
- *The rebuild says `idle.lock.enable` needs `idle.enable`.* You turned
  the policy off but set `idle.lock.enable = true` yourself. Remove that
  line. The same goes for `idle.mediaInhibit.enable`.
- *Music dims the panel.* Check `systemctl --user status
  scoot-audio-inhibit`; without a running audio server it stays
  stopped.
- *Closing the docked lid suspends.* Your own logind setting overrides
  the profile's docked-lid rule.

Without the flake, scoot locks by itself: `Super+Escape` and `[lock]
idle_timeout` run scootlock, and swayidle switches the screens off; see
[Lock in the compositor reference](../scoot/configure.md#lock). With the
profile, `Super+Escape` runs `lock.command` instead of scoot's own bind,
unless [the locker is off](#lock-with-idle-off).
