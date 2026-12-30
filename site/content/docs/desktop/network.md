---
title: WiFi and Bluetooth
description: "The WiFi and Bluetooth pickers on Super+w and Super+b, and the bar modules."
url: /desktop/network/
sidebar_label: "WiFi and Bluetooth"
order: 12
---

`Super+w` opens the WiFi picker and `Super+b` the Bluetooth one.
Clicking the bar's network or bluetooth module opens the same picker
(the profile rebinds the bluetooth module's click from toggling power,
so a stray click never drops a Bluetooth keyboard). Both are menus
through the [launcher](./launcher.md), themed like it, over `nmcli` and
`bluetoothctl`. Nothing runs between picks.

![The WiFi picker over a live session: networks in range, saved first](/images/picker-wifi.png)

The profile installs the tools but does not enable the services:
turn on `networking.networkmanager.enable` and
`hardware.bluetooth.enable` yourself.

**WiFi.** The menu lists networks in range (saved ones first), then
saved networks out of range. Pick one:

- A saved network connects at once.
- An open network joins directly.
- A secured network asks for its key in a masked prompt, unless the
  keyring already holds it. To skip the prompt, store it once:
  `secret-tool store --label='WiFi Home' scoot-wifi 'Home'`.
  NetworkManager keeps the key after the first join.
- A wrong key fails with an error and leaves nothing saved, so the next
  pick asks again. If the network refuses the keyring's key, the prompt
  comes up; update the keyring entry yourself.
- Hidden and enterprise (802.1X) networks cannot join from the picker.
  Join them once from a terminal (`nmtui`, or `nmcli device wifi
  connect NAME hidden yes --ask`); after that they are saved networks.

The picker lists the last scan and does not rescan; the bar's network
menu scans when it opens. Clicking the bar again closes an open menu
or prompt but never cancels a join under way.

**Bluetooth.** The menu opens on a status row (*Bluetooth is on (1
connected)*) that does nothing when picked, so a stray `Enter` never
drops a device. Below it are the paired devices, starred while
connected: picking one connects or disconnects it. Then:

- *Pair a new device…* listens for 10 seconds and lists the devices
  found in pairing mode:

  ![The Bluetooth picker's pair list: two devices found in pairing mode](/images/picker-bluetooth-pair.png)

  Picking one pairs, trusts (so it reconnects on its own) and connects
  it. Pairing uses no PIN, which suits headsets, mice, speakers and
  most keyboards. A device that needs a typed PIN pairs from a
  terminal: `bluetoothctl`, then `scan on` and `pair MAC`.
- *Audio output…* (with the audio piece on) switches the default sink:
  pick the headset you just connected.
- *Turn Bluetooth off*, or while off, *Turn Bluetooth on*.

A device is matched by its name as `bluetoothctl devices` or the bar
shows it. Two devices with one name are refused; pick from `Super+b`,
which lists both.

Failures show as a notification and in the journal with the reason:
no WiFi device or radio off, NetworkManager not running, no Bluetooth
controller or BlueZ, or BlueZ's reason for a failed connect, pair or
power switch. Bluetooth calls time out (a query after 5 seconds, a
connect after 30, a pair after 60). `Escape` cancels without joining
or pairing.

The same scripts run from a terminal:

```sh
scoot-network-pick list            # the menu's rows
scoot-network-pick connect 'Home'  # join by SSID
scoot-bluetooth-pick list          # paired devices, * while connected
scoot-bluetooth-pick connect 'WH-1000XM4'   # or disconnect, pair; by name or MAC
scoot-bluetooth-pick power off
```

Changes apply on rebuild/switch, or with `scoot msg reload`:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.apps.network.enable` | bool | `true` with the profile | `nmcli` and the picker on `PATH`, `Super+w` bound, the bar's network module opening the picker |
| `desktop.apps.network.cliPackage` / `.menuPackage` | package or null | networkmanager / scootlaunch (null off Linux) | your own builds |
| `desktop.apps.bluetooth.enable` | bool | `true` with the profile | `bluetoothctl` and the picker on `PATH`, `Super+b` bound, the bar's bluetooth module opening the picker on click |
| `desktop.apps.bluetooth.cliPackage` / `.menuPackage` | package or null | bluez / scootlaunch (null off Linux) | your own builds |
| `desktop.theme.targets.network.enable` / `.bluetooth.enable` | bool | `true` | theme the picker from the look; `false` keeps the menu's own style |
| `desktop.keys.binds.network.enable` / `.bluetooth.enable` | bool | `true` | bind `Super+w` / `Super+b` (`false` leaves it unbound) |

A `menu-command`, `connect-command` or `on-click` you set in
`programs.scootbar.settings` wins per key; set
`bluetooth.on-click = "toggle"` to get the power toggle back.

## Troubleshooting

- *`Super+w` or `Super+b` does nothing.* Every failure raises a
  notification. With none, the bind never fired: the piece or the
  keymap is off, or your own `settings.binds` uses the key. To keep
  yours, set `binds.bluetooth.enable = false` and bind
  `scoot-bluetooth-pick pick` to another key.
- *"no usable Wi-Fi device".* `nmcli device` shows no `wifi` device, or
  it is `unavailable`: radio off (`nmcli radio wifi on`), rfkill, or no
  hardware.
- *"BlueZ is not answering".* Check `systemctl status bluetooth` and
  `hardware.bluetooth.enable`.
- *A device is not in the pair list.* It was not in pairing mode during
  the 10 seconds; devices paired elsewhere often are not. Put it in
  pairing mode, then pick *Pair a new device…* again.
- *"more than one device is named …"* Two devices share a name: pick
  from `Super+b`.
- *A network keeps failing with the right key.* An old saved profile
  holds a stale key: `nmcli connection delete 'Home'`, then pick it
  again.
