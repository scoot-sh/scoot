---
title: scootlock
description: "The screen locker: locks every output and unlocks after PAM accepts your password."
url: /scootlock/
sidebar_label: "Overview"
order: 1
section_title: "scootlock"
section_order: 11
section_hint: "Lock screen"
---

scootlock locks the session and keeps it locked until you type your
password. It locks every output at once through the `ext-session-lock-v1`
protocol, so the compositor itself hides your windows and routes input
only to the lock screen. The lock screen shows the time, your picture and name, and a
password field over a blurred copy of your wallpaper, in the colors of
your look.

```sh
scootlock               # lock now; returns after you unlock
```

With the scoot Nix desktop profile, scootlock is the locker for idle,
sleep, lid close and `Super+Escape`, and the scoot NixOS module
declares its PAM service (see [Idle and lock](../desktop/idle-lock.md);
[Use swaylock](../desktop/idle-lock.md#use-swaylock) switches back).

Without the profile, scoot runs scootlock itself: `Super+Escape`, `scoot
msg lock`, and after `[lock] idle_timeout` seconds without input ([Lock](../scoot/configure.md#lock)).
It stays in the foreground until you unlock, so an idle daemon that waits
for each command to exit (swayidle with `-w`) must start it in the
background. To know when the lock is up, pass `--ready-fd`: scootlock
writes a newline to that file descriptor once the session is locked and
the lock screen is on every output, then closes it. If scootlock exits
first, the descriptor closes with nothing written and the exit status
says why:

```sh
# Wait until the lock is up, at most 5 seconds, then go on.
exec 3< <(exec scootlock --ready-fd 3 3>&1 >&2)
read -r -t 5 _ <&3 && echo locked
```

An output that shows nothing (one that is powered off) delays the
newline by at most 2 seconds after the compositor confirms the lock; the
compositor's own lock backdrop covers that output, and scootlock logs
its name.

## Set up PAM first

scootlock checks your password through PAM, service `scootlock`. Without
that service PAM uses its `other` service, which on most systems refuses
every password.

On NixOS:

```nix title="configuration.nix"
security.pam.services.scootlock = { };
```

Elsewhere, create `/etc/pam.d/scootlock` with your system's usual login
stack, for example:

```text
auth    include  login
account include  login
```

Your distribution's swaylock or hyprlock file is a good model; copy it and
keep the name `scootlock`. This is enough for a scootlock built against
your system's PAM. A scootlock from Nix on a distro that is not NixOS
cannot check passwords even with the file: see [Home-manager on
another distro](../desktop/idle-lock.md#home-manager-on-another-distro).

Then run `scootlock --check`. It locks nothing, and it fails when no rule
for `auth` or `account` could let anybody in: an empty file, only
`pam_deny`, an `include` of a file that is not there, Windows line
endings, or a last line that ends with a backslash. It only fails when a
refusal is certain. It cannot tell whether a module accepts your password,
and it does not work out every rule in brackets (`[success=1 ...]`), so try
a real lock once too.

## Use it

- Type your password and press Enter. Escape or Ctrl+U clears the field.
- Every keyboard layout works, including dead keys and Compose. The field
  shows Caps Lock, and the active layout when you have more than one.
- The field is on the output `--output NAME` names. Without it, or when
  that output is not there, is unplugged, or has its screen off, the
  field is on the output with keyboard focus, or else the first lit output.
  On scoot the keyboard follows the pointer, so to move the field to
  another output, move the pointer there; an output that is off does not
  take it. It goes back to the named output when that output
  returns or its screen comes back on, keeping what you typed. Typing
  reaches the field wherever it is. Other outputs show the date and time.
  scootlock learns which screens are off through
  `wlr-output-power-management`; on a compositor without it, a named
  output whose screen is off keeps the field, and typing still unlocks.
- A half-typed password is cleared after 10 seconds without a key.
- Messages from PAM (for example pam_faillock's "The account is locked
  due to 3 failed logins") stay on screen after the attempt fails, wrapped
  to two lines.
- After three wrong passwords in a row, Enter is ignored for 2 seconds,
  then 4, 8 and so on up to 30 seconds. You can keep typing meanwhile.
  The field counts the wait down and says "You can try again now." when
  it ends.
  Restarting scootlock resets this count; `pam_faillock`, if your system
  uses it, is the limit that persists.
- An input method never sees the password: scootlock does not use one.

## Screen readers

scootlock tells the screen reader running in your session (Orca, or any
AT-SPI screen reader) what the lock screen shows. When the
session locks, Orca says the lock screen and its password field, then
speaks each new line under the field as it appears: a wrong password, a
PAM module's message (such as "Touch your security key"), a lockout as
it starts, "You can try again now." when it ends, and Caps Lock as you
turn it on. Your name, the clock and the keyboard layout (when you have
more than one) are there to read too. The lock screen has no buttons.

As you type, Orca echoes each key as a dot (●), as it does in any GTK
password field. The field's text is only those dots, one per character,
so a screen reader hears how long the password is and never what it is.
Backspace is said too.

What goes out while a screen reader listens: how many characters the
password has, when each was typed, and the keys that type nothing. Each
key that types goes as a dot, pressed and released at once, so how long
you held it does not go out. Every key that types nothing goes as
itself, among them Backspace, Delete, Insert, Home, End, Page Up, Page
Down, the arrows, Tab, Enter, Escape, Print Screen, Pause, Scroll Lock,
Menu, Num Lock, the function keys, Ctrl, Alt, Super, Meta, Hyper, the
media keys, and on the keypad Enter, Tab, F1 to F4 and, while Num Lock
is off, the navigation keys. Shift, Caps Lock, AltGr, Compose, the dead
keys, the input-method keys and Shift+Tab are not handed on at all. That is what GTK 3 tells a screen
reader of a password field. Any program in your session
can join the accessibility bus and see it, while the screen is locked
too. While nothing listens on that bus, no key goes out.

scootlock reaches the screen reader the way any app in your session does,
through the accessibility bus on your session bus. It needs at-spi2-core
installed and a session bus (`DBUS_SESSION_BUS_ADDRESS`, else
`$XDG_RUNTIME_DIR/bus`). On NixOS, `services.orca.enable` sets both up,
as does `services.gnome.at-spi2-core.enable`.

The screen reader never slows the lock. scootlock connects to it only
after the lock screen is up, and never waits on it: with no session bus,
no accessibility service, or a bus that stops answering, it locks and
unlocks exactly as it does without one. With a session bus but no
accessibility service, it logs one line saying so.

### Start one from the lock screen

When a screen reader is installed, press **Super+Alt+S** on the lock
screen to start it, and again to stop it. It is Orca unless you set
another, found on your `PATH` (on NixOS, `services.orca.enable` puts it
there). There is nothing to turn on. The reader runs as you, in your
session, in a systemd scope of its own (`app-scootlock-screenreader-PID.scope`),
so it keeps running after you unlock, even when an idle daemon's service
started the lock screen and later stops; the next lock screen it reads
like any other. Without systemd's user manager it runs where scootlock
does, ends when that service does, and scootlock logs a line saying so.

- With no screen reader installed, Super+Alt+S does nothing.
- If a screen reader is already running when you press it, scootlock
  starts no second one and tells the running one so. Super+Alt+S stops
  only a reader this lock screen started. scootlock counts anything that
  listens on the accessibility bus as a running screen reader: it cannot
  tell a screen reader from another assistive tool there.
- Pressed again while the last reader is still shutting down, it starts
  a new one as soon as the old one has ended (at most 2 seconds: a
  reader that has not ended by then is killed).
- Super+Alt+S stops the program `command` names and the processes it
  started. A wrapper script that starts the real reader in the
  background and exits, instead of `exec`ing it, leaves that reader out
  of reach: end it with `exec`. So does a child that starts a process
  group or session of its own, as a daemon does.
- If the reader cannot start (it is set to on in `lock.toml` but not
  installed, or it fails to run), the line under the field says "The
  screen reader could not start." The lock is not affected. While a
  password is being checked or a lockout counts down, that line keeps its
  own words and the message is only spoken.
- Starting or stopping it never holds up the lock screen: scootlock looks
  for the reader and reads `lock.toml` in a process of its own, and never
  waits for the reader.

Once a screen reader runs, it can read a GTK notifier's popups (such as
swaync's) aloud while the session is locked; see the limits below.
scootnotify's popups are not read.

To turn the key off, or start another reader, set it in
`~/.config/scoot/lock.toml` (`$XDG_CONFIG_HOME/scoot/lock.toml`). Every
key is optional; scootlock reads the file each time you press the key.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `screen-reader.key` | bool | on when `command` is installed | `false` turns Super+Alt+S off on the lock screen. `true` keeps it on and says on screen when the reader cannot start |
| `screen-reader.command` | list of strings | `["orca"]` | What Super+Alt+S starts, the program first, found on your `PATH` (or a path to it) |

```toml title="lock.toml"
[screen-reader]
key = false
```

A file scootlock cannot read or use is logged and the defaults apply.

Limits:

- scootlock hands Orca each key so it can echo it. Orca runs its own
  commands on the keys it is handed, but cannot keep a key from the lock
  screen: the key goes to the password field as well. A key that types
  reaches Orca only as a dot, and Shift and Caps Lock not at all, so
  Orca's commands on letters do not run, nor any that use Caps Lock as
  the Orca key (its laptop layout). The keys that type nothing go as
  themselves (listed above), so an Orca command on one of those may run
  while the key also does what it does on the lock screen: the keypad's Enter, Orca's "where am I", also
  unlocks with what you have typed. Orca still says where focus is and
  each new line, which is all the lock screen needs.
- While the session is locked, scoot sends keys only to the lock screen,
  so your other apps lose focus and Orca follows the lock screen. Orca may
  still speak what an app behind the lock sends it on its own, such as a
  notification: that is up to Orca.
- A notification daemon built on GTK, such as swaync, is visible to Orca,
  so Orca can read its popups aloud while the session is locked. To keep
  them quiet, turn on its do-not-disturb before you lock
  (`timeout 1 swaync-client --dnd-on; scootlock; swaync-client --dnd-off`,
  so the lock never depends on the notifier).
  scootnotify, the default, has no accessibility tree, so Orca does not
  read its popups.

## Options

| Option | What it does |
|---|---|
| `--font PATH` | Draw text with this font file instead of the look's |
| `--output NAME` | Show the field on the output named NAME (as `scoot msg outputs` lists it), whichever output has the keyboard. If no output has that name, or it is unplugged or its screen is off, the field goes to the output with the keyboard, or else the first lit output, and comes back when NAME does |
| `--ready-fd FD` | Write a newline to file descriptor FD (3 or more) once the lock is up, then close it. A descriptor that is not open for writing is a bad command line (status 2) |
| `--check` | Lock nothing: try the password checker, see whether PAM's rules for the service `scootlock` can let anybody in, and say what would keep scootlock from working (status 1). A missing font is only a warning. The last line lists the PAM files it looked at. No password is asked for |
| `--help` | Print help |
| `--version` | Print the version |

There is no option or environment variable that changes how the password
is checked.

## Exit status

| Status | Meaning |
|---|---|
| 0 | Unlocked: PAM accepted the password |
| 1 | Did not lock: scootlock stopped before asking the compositor for the lock (no compositor, no lock protocol, no account). The session is as it was |
| 2 | Bad command line. Nothing was locked |
| 3 | Another locker already holds the lock |
| 4 | Stopped after asking for the lock, without unlocking. The session stays locked: run scootlock again to unlock (see [If scootlock crashes](#if-scootlock-crashes)) |

A scootlock killed by a signal (SIGTERM, SIGKILL) has no status of its
own; the session stays locked then too.

## If scootlock crashes

The session stays locked. scoot paints the screen red so you can tell a
crashed locker from a lock screen. Switch to a text console
(Ctrl+Alt+F2), log in, and run scootlock again on the same display:

```sh
WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR=/run/user/$(id -u) scootlock
```

The new scootlock takes over the lock. Switch back (usually Ctrl+Alt+F1 or
F7) and unlock.

## Limits

- Every output takes the same side: the look's. A photo you set with
  `scootbg set` keeps the look's side too.
- scootlock needs glibc 2.34 or later and Linux-PAM 1.0 or later.
- An account with an empty password cannot unlock: scootlock refuses an
  empty field and asks PAM to refuse an empty password. Set a password
  before using scootlock as the idle locker.
- If a PAM module hangs (a network module with no timeout), the screen
  stays on "Still checking…" and Escape cannot cancel it. Recover from
  another console: kill scootlock and start a new one, as in
  [If scootlock crashes](#if-scootlock-crashes).

## The backdrop

When scootbg runs, scootlock shows scootbg's blurred picture of each
output's wallpaper. Otherwise it shows the look's background color. It
never takes a screenshot, so nothing from your windows appears on the
lock screen.

Over the picture, scootlock darkens the side the clock and the password
field sit on (or lightens it, on a light look) and adds a faint glow of
the look's accent behind the clock. It darkens that side further when
the picture under the text is too bright for the text to read at 4.5:1.
A look with little contrast between its `foreground` and its
`background` can need more than that over a bright wallpaper: the glow
goes, and the wallpaper fades behind the text, at most until the text is
on the look's plain `background`.

So the clock and messages stay legible on any wallpaper, as long as the
look's `foreground` reads at 4.5:1 on its `background`. `scoot look
validate` says when it does not (see [Contrast](../reference/look-format.md#contrast)).
The login screen does the same behind its clock and password field, and
makes its buttons, its list of sessions and the line under the buttons
as solid as their words need.

When the font has a display optical size (Inter's variable file does),
the clock uses it. Other text uses the font's normal size. A look can name
another family for the clock with `fonts.display` (see [look.toml](../reference/look-format.md#looktoml));
if that family is not installed, the clock keeps the look's own font and
scootlock logs a line saying so.

## Which side the text takes

The date, clock and password field sit in a column on one side, leaving
the wallpaper's subject clear on the other. scootlock picks the side
once, when it locks:

1. The look's own choice: `[apps.scootlock] text-side = "left"`,
   `"right"` or `"center"` (`center` stacks everything in the middle).
2. Otherwise, the side away from the wallpaper's subject, when the look's
   wallpaper comes with a `wallpaper.scene.json` that says where its
   subject is. Both shipped looks name their side (the left), so this
   step is for a look you generate.
3. Otherwise, the left.

An output narrower than 5:4 (a portrait screen) always stacks the text in
the middle.

The colors, the font and the side come from your look's login-screen fragment
(`~/.local/state/scoot/look/greet.toml`), so the lock screen matches the
login screen. With no look, the built-in colors are afterglow's.

## Motion

The password field moves with your look's `[effects] motion`: it lifts
as you start typing, a spinner turns once a check has taken 300 ms, and
the field shakes when a password is refused. `spring` moves it with the
look's `motion-bounce`; `ease-out` without overshoot. A look with
`motion = "none"`, or no `motion` at all, or
[`[accessibility] reduce-motion`](../scoot/configure.md#reduced-motion) in
scoot's config keeps the field still: no lift, spinner or shake, and its fades take at
most 120 ms. "Unlocking…" and the failure message show either way.

Motion never slows unlocking: keys and the password check go on while
the field moves.

## Your picture

scootlock shows the picture you chose for your account in GNOME Settings,
KDE's Users page or any other tool that sets it through AccountsService.
It reads `/var/lib/AccountsService/icons/YOUR-LOGIN` once, when it locks,
and crops it to a circle. PNG and JPEG pictures of up to 4 MiB and 4
megapixels (2048 by 2048, at most 8192 on a side) are shown; the tools
above save far smaller ones. A JPEG is drawn as stored, without its rotation
tag.

With no picture, or one scootlock cannot read, it shows your initials on
a tile in a color picked from your login name. A
picture it cannot read logs one line saying why; it never stops the
lock.

## Troubleshooting

> **Symptom:** the right password is refused ("That password didn't work",
> or "Permission denied").

PAM has no `scootlock` service, or the service does not check passwords
the way your login does. Add it as in [Set up PAM first](#set-up-pam-first).
PAM's own messages are in the journal:

```sh
journalctl -b --since -10min | grep -i pam
```

> **Symptom:** "A PAM module asked for something scootlock cannot answer".

A module in the `scootlock` service shows a visible prompt (a one-time
code, a user name). scootlock answers only hidden password prompts. Remove
that module from `/etc/pam.d/scootlock`.

> **Symptom:** scootlock exits with status 3 at once.

Another locker (swaylock, a second scootlock) holds the lock. Unlock that
one first.

> **Symptom:** Super+Alt+S on the lock screen does nothing.

No screen reader is installed, `screen-reader.key = false` is set, or a
screen reader is already running (it says "A screen reader is already
running."). scootlock logs which:

```sh
journalctl --user -b --since -10min | grep 'scootlock: screen reader'
```

> **Symptom:** "the compositor does not offer ext-session-lock-v1".

The compositor does not support the lock protocol. scoot, sway, Hyprland
and niri do.
