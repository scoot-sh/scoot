---
title: Privilege prompts and the keyring
description: "A polkit agent to ask for passwords and a keyring to remember secrets."
url: /desktop/auth/
sidebar_label: "Privilege prompts and keyring"
order: 10
---

Mounting a disk from the file manager, changing a network setting or
opening a printer queue needs someone to ask for your password, and
apps need somewhere to keep their secrets across logins. The profile
turns on both: a polkit agent to ask, a keyring to remember.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # No privilege prompts on this box (privileged actions refuse,
  # naming the missing agent):
  # auth.enable = false;
  # No keyring on this box (every app re-prompts for secrets):
  # secrets.enable = false;
  # A different agent (default polkit-gnome):
  # auth.daemon = "lxqt";
};
```

The session starts the polkit agent once the display is known,
restarts it two seconds after it dies, and stops it with the session.
It must run inside your login session, so it is not a systemd user
unit. If you write your own session entry, set `SCOOT_POLKIT_AGENT` to
the agent's absolute path in it.

The keyring is gnome-keyring, started on the first secrets request.
`secret-tool` is on `PATH` for scripts:

```sh
secret-tool store --label='wifi' ssid MyNetwork   # any login...
secret-tool lookup ssid MyNetwork                  # ...reads back, no prompt
```

Logging in with a password through greetd (scootgreet) unlocks the
keyring, and it stays unlocked until logout. Any other login (a TTY,
SSH, autologin, another login screen), or a login password that
differs from the keyring's, unlocks on the first secrets use: a
graphical app prompts, and the command line refuses until unlocked. A
locked keyring never blocks the session.

Without an agent, privileged actions fail with polkit's error (`pkexec`
says no agent can authenticate); without a keyring, `secret-tool
lookup` fails naming the missing service. If the agent dies
mid-prompt, that prompt fails; retry it.

The session entry is rebuilt on switch, but the running agent changes
only at the next login:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.auth.enable` | bool | `true` with the profile | run the polkit agent in the session |
| `desktop.auth.daemon` | enum (`"gnome"`, `"lxqt"`, `"hyprpolkit"`) | `"gnome"` | the agent (polkit-gnome, lxqt-policykit or hyprpolkitagent; the last two add a Qt stack) |
| `desktop.auth.package` | package or null | per daemon (null off Linux) | your own agent build; null with the switch on fails evaluation |
| `desktop.secrets.enable` | bool | `true` with the profile | install the keyring and `secret-tool`, and unlock on greetd logins |
| `desktop.secrets.daemon` | enum (`"gnome-keyring"`) | `"gnome-keyring"` | the keyring |
| `desktop.secrets.package` / `.clientPackage` | package or null | gnome-keyring / libsecret (null off Linux) | your own builds; null with the switch on fails evaluation |

Use the profile's keyring rather than nixpkgs'
`services.gnome.gnome-keyring.enable`, which changes PAM for every
login, not just greetd's.

## Troubleshooting

- *A privileged action says no authentication agent.* Check
  `pgrep -a polkit-gnome` (or the lxqt or hypr binary), and that
  `grep SCOOT_POLKIT_AGENT
  /run/current-system/sw/share/wayland-sessions/scoot.desktop` finds
  the agent. An SSH session has no agent; run the action from the
  graphical session.
- *The prompt appears but the password never works.* polkit decides,
  not the agent: check the action's policy (`pkaction --verbose`) and
  your groups.
- *The keyring asks every login.* On a greetd login, `journalctl`
  should show a `gkr-pam` line and `grep gnome_keyring
  /etc/pam.d/greetd` two lines. Other logins unlock on first use, by
  design.
- *`secret-tool lookup` says no such service.* The keyring needs the
  NixOS side too; a home-manager-only setup cannot start it.
  `busctl --user list | grep -i secret` stays empty until the first
  use.
- *Two prompts stack.* Another agent runs beside this one: turn this
  one off (`auth.enable = false`) or stop the other.
- *Two keyrings fight.* Whoever owns `org.freedesktop.secrets` answers
  (KeePassXC with its secret service on, another gnome-keyring);
  `busctl --user status org.freedesktop.secrets` names it.
