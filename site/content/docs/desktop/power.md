---
title: Power
description: "Power profiles, lid and low-battery suspend, and a charge limit (opt-in)."
url: /desktop/power/
sidebar_label: "Power"
order: 14
---

Power policy is opt-in, even with the profile: lid-close suspend and
an 80% charge cap change what the machine does, which matters on a box
you drive remotely.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.power.enable = true;
```

What each default does for your battery:

| Default | Battery effect |
|---|---|
| `balanced` profile | on Intel/AMD with a driver, the middle ground; none on Apple silicon, which has no profile driver |
| lid close → `suspend` | stops all draw, but the session, SSH included, sleeps |
| docked lid close → `lock` | keeps driving the external screen, behind the lock |
| low battery (2%) → `suspend` | keeps RAM powered on a dying battery, so nothing is lost |
| charge cap 80% | longer battery life; sitting at 100% on the charger wears the cell most |

To stretch a flight on Intel/AMD, switch to `power-saver` (`Super+p`)
and dim earlier (`idle.dimTimeout = 60`). On Apple silicon the charge
cap and lid suspend are what save battery.

## Profiles

`power-profiles-daemon` runs as a system service, which applets and
shells read. Cycle it with one key:

| Press | Does |
|---|---|
| `Super+p` | cycle power-saver → balanced → performance (`scoot-power-profile cycle`) |

```sh
scoot-power-profile status
scoot-power-profile set power-saver
powerprofilesctl list
```

`cycle` steps only through the profiles the daemon offers. On Apple
silicon that is `power-saver` and `balanced`, both changing nothing,
and `set performance` fails. Where no driver honors the daemon, drop it
and its key:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.power = {
  enable = true;
  profiles.enable = false;
};
```

TLP and `auto-cpufreq` conflict with the daemon and are refused at
evaluation.

The daemon keeps whatever profile you set. To switch on plugging and
unplugging:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.power = {
  enable = true;
  profileOnAC = "performance";
  profileOnBattery = "power-saver";
};
```

Either half works alone (`null` keeps the current profile). It also
applies at boot; a manual switch lasts until the next plug event.

## Lid, power key, low battery

| Event | Default | Meaning |
|---|---|---|
| lid close | `suspend` | the laptop sleeps |
| lid close while docked or multi-output | `lock` | the session stays up on the external screen; never suspends |
| lid close on external power, no dock | `suspend` | a charger is not a screen |
| power key | `suspend` | short press (a long press is the firmware's) |
| battery at 2% | `suspend` | through UPower |

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.power = {
  enable = true;
  # Stay awake on lid close (needs the idle policy's locker to mean
  # anything), and power off instead of suspending at 2%:
  # lidSwitch = "lock";
  # lowBattery.action = "PowerOff";
};
```

With the [idle policy](./idle-lock.md), every sleep path locks the
session first. Suspend does not log you out, so agents and multiplexers
survive it, but an SSH session does not resume on its own. To keep a
remote session alive through a lid close:

```sh
systemd-inhibit --what=handle-lid-switch sleep 1d
```

The default low-battery action is suspend because hibernate needs
persistent swap and a deeper sleep state; `Hibernate` and
`HybridSleep` are accepted where the hardware has them. No idle timer
ever suspends.

## Charge limit

The battery normally stops at 80%, through
`charge_control_end_threshold` on `macsmc-battery` (Apple silicon) or
the first battery that has it (`BAT0` on most laptops).

```sh
scoot-charge status
scoot-charge toggle
scoot-charge full-once
scoot-charge limit
```

`toggle` charges to 100% once, until the next unplug. After thirty
minutes on battery (a trip), it refills to 100% automatically, and
drops back to the cap after a day straight on the charger:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.power = {
  enable = true;
  # A lower cap on a named battery, an hourly trip, a half-day trip end:
  # chargeLimit.limit = 70;
  # chargeLimit.battery = "BAT0";
  # chargeLimit.fullAfter = 3600;
  # chargeLimit.tripEndsAfter = 43200;
  # No cap at all on this box:
  # chargeLimit.enable = false;
};
```

The cap is re-applied on every AC change and every five minutes. On
hardware without the control, the service logs one line and exits, so
one config works on every machine.

To show and toggle the state on the bar, place its `charge` module:

```nix title="home.nix"
programs.scootbar.settings = {
  right = [ "charge" "battery" "clock" ];
  push.charge.on-click.exec = [ "scoot-charge" "toggle" ];
};
```

The button reads `80`, `full` or `trip`, with an explanation in its
tooltip.

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.power.enable` | bool | `false` (even with the profile) | run the profiles daemon, the lid, power-key and low-battery policy, and the charge limit |
| `desktop.power.profiles.enable` | bool | `true` | run the profiles daemon and bind `Super+p` |
| `desktop.power.profileOnAC` / `.profileOnBattery` | enum or null | `null` (hold) | profile to select on that power state (`"performance"`, `"balanced"`, `"power-saver"`); needs `profiles.enable` |
| `desktop.power.lidSwitch` | logind action | `"suspend"` | lid close (`"lock"` needs the idle policy's locker) |
| `desktop.power.lidSwitchDocked` | logind action | `"lock"` | lid close while docked or multi-output |
| `desktop.power.lidSwitchExternalPower` | logind action | `"suspend"` | lid close on external power without a dock |
| `desktop.power.powerKey` | logind action | `"suspend"` | power key |
| `desktop.power.lowBattery.percentage` | int (0–5) | `2` | battery percent that triggers the action |
| `desktop.power.lowBattery.action` | enum | `"Suspend"` | the action (`"PowerOff"`, `"Hibernate"`, `"HybridSleep"`, `"Ignore"`) |
| `desktop.power.chargeLimit.enable` | bool | `true` with the policy | cap the charge (does nothing without the hardware control) |
| `desktop.power.chargeLimit.limit` | int (percent, 1–100) | `80` | where the battery normally stops |
| `desktop.power.chargeLimit.battery` | string or null | `null` (first found) | which battery (`"BAT0"`, `"macsmc-battery"`) |
| `desktop.power.chargeLimit.fullAfter` | int (seconds) | `1800` | time on battery before the refill to 100% (`0` disables it) |
| `desktop.power.chargeLimit.tripEndsAfter` | int (seconds) | `86400` | time on the charger before the cap returns (`0` keeps 100% until unplug) |
| `desktop.keys.binds.powerProfile.enable` | bool | `true` | bind `Super+p` |

## Troubleshooting

- *`Super+p` does nothing.* It needs `power.enable`, the keymap, and
  `power.profiles.enable`. Then try `powerprofilesctl` from a terminal.
- *`performance` is refused on Apple silicon.* Expected (above); set
  `profiles.enable = false` to drop the daemon and its key.
- *Closing the lid suspends over SSH.* That is the default. Use
  `systemd-inhibit` (above), or set `lidSwitch = "lock"` (needs the
  idle policy) or `"ignore"`.
- *Closing the docked lid suspends.* Your own logind setting overrides
  the profile's.
- *Low battery never suspends.* Check `systemctl status upower` and
  that `upower -d` lists the battery with a percentage.
- *The charge never passes 80%.* `scoot-charge status` names the mode.
  If it is past the cap while in `limit`, read
  `/sys/class/power_supply/BAT0/charge_control_end_threshold` and
  `systemctl status scoot-charge-sync`.
- *The bar button is empty.* Place the module (above) and check
  `systemctl --user status scoot-charge-push`.
