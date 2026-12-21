---
title: The login screen
description: "The greeter (ReGreet, or scootgreet), and starting the session from a TTY autologin."
---

## The greeter

`programs.scoot.desktop.greeter` is `programs.scoot.greeter` under the
profile's name, with the same options. `desktop.enable` never touches
the login screen (no default session, no autologin), so the greeter
stays an explicit opt-in. Logging in through it starts the session
described in [First session](../start/first-session.md).

The login screen has its own look, built into ReGreet's CSS,
background, dark setting and font at system build time. A live look
swap does not reach it.

| Option | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `programs.scoot.greeter.look` | null or string | `null` (follow `programs.scoot.look`) | system rebuild | the login screen's look (e.g. `"linen"`); an explicit `null` themes nothing |

```nix title="configuration.nix"
programs.scoot.desktop.enable = true;
programs.scoot.greeter.enable = true;
programs.scoot.look = "afterglow";
programs.scoot.greeter.look = "linen";  # or null for an unthemed login screen
```

The theming needs both `greeter.enable` and `desktop.enable`. An
unknown name fails evaluation, naming the catalog.
`desktop.theme.targets.greeter.enable = false` leaves the login screen
unthemed while the rest follows the look. Writing your own ReGreet CSS?
Scope card rules to `frame.background`, never bare `frame`; see
[Theming](../scoot/theming.md#what-stays-a-static-file-and-why).

While the greeter is on, logind stops each greeter session's leftover
processes, so repeated logins leave no `closing` sessions behind. It
does this by setting `KillOnlyUsers = [ "greeter" ]`, so:

- `KillUserProcesses = false` alone does not turn it off; override
  `services.logind.settings.Login.KillOnlyUsers` too. An empty list
  with the default `KillUserProcesses = true` kills every user's
  processes.
- Your own `KillOnlyUsers` replaces the greeter's list; keep
  `"greeter"` in it to keep the cleanup.

> **Symptom:** the login screen shows "You are required to change
> your password immediately" and then refuses the right password.
>
> The password has expired, and greetd cannot change one. Switch to
> another console (`Ctrl+Alt+F2`), log in there and set the new
> password, then switch back (`Ctrl+Alt+F1`) and log in.

On a machine with no GPU (no `/dev/dri/renderD*`), ReGreet renders in
software, which keeps the login screen near 170 MiB of RAM instead of
about 0.5 GiB.

| Option | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `programs.scoot.greeter.softwareRendering` | `"auto"`, `"on"` or `"off"` | `"auto"` | system rebuild, then the next greeter start | `"auto"`: software only with no render node; `"on"`: always; `"off"`: never |

```nix title="configuration.nix"
programs.scoot.greeter.enable = true;
programs.scoot.greeter.softwareRendering = "on";
```

The check runs at each greeter start, so if the GPU driver loads late,
the first greeter renders in software; set `"off"` to prevent that. A
`GDK_DISABLE` already in the greeter's environment is kept, and your
own `services.greetd.settings.default_session.command` replaces the
option.

> **Symptom:** the login screen uses about 0.5 GiB of RAM in a VM whose
> render node has only a software driver.
>
> Set `softwareRendering = "on"`.

### Which login screen

ReGreet stays the default, and stays supported. Pick between them by who
logs in:

| | ReGreet (default) | scootgreet |
|---|---|---|
| Screen readers | Yes: a GTK app, it exposes the screen to screen readers over AT-SPI | Yes: Orca reads it over AT-SPI and echoes each key (a password's as a dot), and Super+Alt+S starts Orca; a key Orca takes for one of its own commands still reaches the screen |
| Without a GPU | Renders in software (`softwareRendering`) | Draws without a GPU |
| If it fails | greetd starts it again; while it keeps failing, that console has no login | greetd's text login takes its place |
| Scripted login | No | [`scootgreet login`](../scootgreet/login.md) |

With scootgreet, Orca says each field, button and choice as focus
reaches it, what you type, and what the screen says after a wrong
password. Orca's own keyboard commands run there too, but each key also
reaches the screen, and in the password field a letter reaches Orca
only as a dot; see
[Screen readers](../scootgreet/screen.md#screen-readers). Turn on
`programs.scootgreet.screenReader.enable` for it, or install Orca for
the desktop (`services.orca.enable`), which turns it on.

### When the login screen does not come up

1. With scootgreet, wait: when the screen fails, greetd's text login
   takes its place on the same console, and the console says why. Log in
   there; the screen is tried again at your next logout.
2. Press `Ctrl+Alt+F2` for another console and log in there. It does not
   go through greetd.
3. Go back to the last login screen that worked: remove the `daemon` line
   (or the change you made) and rebuild, or pick the previous generation
   in the boot menu.

The reasons scootgreet gives are listed in
[When the text login comes up](../scootgreet/screen.md#when-the-text-login-comes-up).

### scootgreet instead of ReGreet

[scootgreet](../scootgreet/screen.md) is scoot's own login screen. It
draws without a GPU, and greetd's text login takes over whenever it fails.
ReGreet stays the default; to switch:

| Option | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `programs.scoot.greeter.daemon` | `"regreet"` or `"scootgreet"` | `"regreet"` | system rebuild, then the next greeter start | the login screen `greeter.enable` runs |

```nix title="configuration.nix"
programs.scoot.desktop.enable = true;
programs.scoot.greeter.enable = true;
programs.scoot.greeter.daemon = "scootgreet";
programs.scootgreet.settings.user-list = false;  # optional: never list accounts
```

With scootgreet:

- The look comes from `greeter.look` as before: its colors, its sans,
  with the font's file found at build time, and its wallpaper behind the
  card. `background` replaces the wallpaper, as with ReGreet. Any
  picture the session shows works: a WebP or GIF is turned into a PNG
  when the system is built (an animated one shows its first frame). Give
  a WebP or GIF as a path (`./wallpaper.webp`), not a string naming a file
  outside the Nix store: the build cannot read that, and refuses it by
  name. A PNG or JPEG string is used as it is.
  `softwareRendering` is ReGreet's and does nothing here.
- The text login, and the screen when no session file is installed, start
  the scoot session. If you set `programs.scoot.session.command`, it must
  start with an absolute path.
- Every other setting is `programs.scootgreet`'s; see
  [On NixOS](../scootgreet/screen.md#on-nixos).

To go back, remove the `daemon` line and rebuild. If neither the screen
nor the text login comes up, see
[When the login screen does not come up](#when-the-login-screen-does-not-come-up).

## A scripted login (agents and VM tests)

To log in through greetd from a script, with no screen, set greetd's
greeter command to [`scootgreet login`](../scootgreet/login.md). It
answers each PAM prompt from a file and starts the session.

## Without a greeter (TTY autologin)

The console logs itself in and the shell profile starts the session.
Enable the profile as usual, then name who logs in and let their user
manager start at boot:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
};
```

```nix title="configuration.nix"
services.getty.autologinUser = "alice";
users.users."alice".linger = true;
```

The shell profile starts the session on `tty1` only, so SSH logins
keep a shell:

```sh
if [ -z "${WAYLAND_DISPLAY:-}" ] && [ "${XDG_VTNR:-}" = 1 ]; then
  exec scoot-session
fi
```

Lingering is required: systemd gives a console autologin a light
session that never starts the user manager, and without it
`scoot-session` falls back to a bare compositor with no bar,
notifications, clipboard history or portals. The rebuild warns when
the autologin user does not linger. With autologin, the keyring cannot
unlock from the login password, so the first secrets use of each login
asks once ([Privilege prompts](./auth.md)).

> **Symptom:** the session starts with no bar, no popups, no
> clipboard history, but the compositor itself runs.
>
> The user manager never started. `loginctl show-session
> "$XDG_SESSION_ID" -p Class --value` prints `user-light`, and
> `journalctl -b -t scoot-session` gives the reason. Set the autologin
> user's `linger` as above, or log in through the greeter.
