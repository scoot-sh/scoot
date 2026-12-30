---
title: The login screen
description: "scootgreet's graphical login screen for greetd: setting it up by hand, its settings in greet.toml, what it shows, and the text login behind it."
url: /scootgreet/screen/
sidebar_label: "The login screen"
order: 2
---

scootgreet's login screen asks for your username and password and starts your
session through greetd. It looks like scoot's lock screen and draws without
a GPU. It runs under [cage](https://github.com/cage-kiosk/cage), a compositor
that shows one program. If the login screen cannot start, crashes or stops
responding, greetd's text login takes its place.

On NixOS, a module sets it up: see [On NixOS](#on-nixos). Elsewhere, install
the `scootgreet` package ([From a package](#from-a-package)) or set it up by
hand. You pick who logs in and which session starts on the screen, as
[Who it offers](#who-it-offers) says.

A screen reader can read it, and Super+Alt+S starts one: see
[Screen readers](#screen-readers).

## From a package

The deb, rpm and Arch recipes in `packaging/` build a `scootgreet` package
(no repository publishes it yet). It pulls in greetd and cage, recommends
scoot (the session its text login starts), and installs:

| File | What it is |
|---|---|
| `/usr/bin/scootgreet` | the login screen and `scootgreet login` |
| `/usr/bin/scootgreet-greeter` | greetd's command: the screen under cage, then the text login if it fails |
| `/usr/bin/scootgreet-fallback` | the text login, greetd's `agreety`; it starts `/usr/bin/scoot-session` |
| `/usr/lib/tmpfiles.d/scootgreet.conf` | creates `/var/lib/scootgreet` for greetd's greeter user |
| `greetd-config.toml.example` in the package's docs | greetd's config with the greeter script as its command |

The package never edits greetd's config, so installing it changes nothing
until you pick it. To pick it:

1. Make sure of a way back in, as in [Set it up](#set-it-up).
2. Copy the example to `/tmp` and check its `vt`. It is the console your
   distribution's greetd uses (7 on Debian and Ubuntu, 1 on Fedora and
   Arch, `next` on openSUSE). If your `/etc/greetd/config.toml` names
   another, use that one: two programs on one console leave it without a
   login.
3. Keep the old config, put the example in its place and restart greetd:

```sh
cp /usr/share/doc/scootgreet/greetd-config.toml.example /tmp/greetd.toml
grep '^vt' /etc/greetd/config.toml /tmp/greetd.toml   # the same number?
sudo cp /etc/greetd/config.toml /etc/greetd/config.toml.old
sudo cp /tmp/greetd.toml /etc/greetd/config.toml
sudo systemctl restart greetd
```

On openSUSE the example is under `/usr/share/doc/packages/scootgreet/`.
The example names your distribution's greeter user (`_greetd` on Debian
and Ubuntu, `greetd` on Fedora, `greeter` on openSUSE and Arch). To undo
it, put the old file back and restart greetd.

### The text login's session

The text login starts `/usr/bin/scoot-session`. To start something else,
write it in `/etc/scootgreet/fallback.env`, one line, with no quotes
around the command:

```sh
SCOOTGREET_SESSION=/usr/bin/sway --unsupported-gpu
```

The command must start with an absolute path, and the line with
`SCOOTGREET_SESSION=`: a line that does not, or that is indented or starts
with `export`, is ignored, and the text login says so on the console. The
program is the command's first word, so its path cannot hold a space,
escaped or not: such a session gives the login shell. The file is read, never
run as a script. When the session's program is not installed (scoot
removed, say), a login starts the user's login shell instead, so the
console always has a login that works.

Removing the package keeps `/var/lib/scootgreet`; purging the deb
removes it.

## Set it up

This replaces how you log in to the machine. Before you start, make sure of a
way back in that does not go through greetd:

- **Another console.** Press `Ctrl+Alt+F2` and log in there once. Most
  distributions start a login on it. `Ctrl+Alt+F1` switches back.
- **The text login.** It takes over when the login screen fails, and needs
  greetd too.

You need greetd with its `agreety`, and cage.

1. Take the binary out of the [package](../reference/packaging.md) for your
   distribution (the whole package does all of this for you, see
   [From a package](#from-a-package)) and install it:

   ```sh
   sudo install -m 755 usr/bin/scootgreet /usr/local/bin/
   ```

2. Both scripts in `resources/scootgreet` start with lines such as
   `cage=@cage@`. Replace each `@name@` with an absolute path:

   | Name | Value |
   |---|---|
   | `@scootgreet@` | `/usr/local/bin/scootgreet` |
   | `@cage@` | where cage is, e.g. `/usr/bin/cage` |
   | `@fallback@` | `/usr/local/bin/scootgreet-fallback` |
   | `@log@` | `/var/lib/scootgreet/fallback.log` |
   | `@agreety@` | where agreety is, e.g. `/usr/bin/agreety` |
   | `@session@` | what the text login starts, e.g. `/usr/bin/scoot-session` |

   Then install them, with a directory for the log:

   ```sh
   sudo install -m 755 scootgreet-greeter scootgreet-fallback /usr/local/bin/
   sudo install -d -o greeter -g greeter /var/lib/scootgreet
   ```

3. Set the first script as greetd's command. Keep a copy of the old file:

   ```toml title="/etc/greetd/config.toml"
   [terminal]
   vt = 1

   [default_session]
   command = "/usr/local/bin/scootgreet-greeter"
   user = "greeter"
   ```

4. Restart the machine, or greetd. Restarting greetd ends your session.

To undo it, log in on the other console, put the old `config.toml` back and
restart greetd.

## On NixOS

With the scoot desktop, turn on its greeter:

```nix title="configuration.nix"
programs.scoot.greeter.enable = true;
```

That wears the greeter look and starts the scoot session; see
[The greeter](../desktop/login.md#the-greeter).
Without the scoot desktop, import the flake's `nixosModules.scootgreet`
and name the session the text login starts:

```nix title="configuration.nix"
imports = [ inputs.scoot.nixosModules.scootgreet ];
programs.scootgreet = {
  enable = true;
  fallbackSession = "/run/current-system/sw/bin/sway";
};
```

| Option | Type | Default | Meaning |
|---|---|---|---|
| `programs.scootgreet.enable` | bool | `false` | greetd runs scootgreet; this replaces the login screen |
| `programs.scootgreet.fallbackSession` | absolute command | none (required) | what the text login starts; the scoot desktop sets it to the scoot session |
| `programs.scootgreet.settings` | attribute set | `{ }` | `/etc/scoot/greet.toml`, as in [Settings](#settings); only the keys you set are written |
| `programs.scootgreet.look` | null or path | `null` | a look's `greet.toml`; the scoot desktop sets it from `greeter.look` |
| `programs.scootgreet.font.package` | null or package | `pkgs.dejavu_fonts.minimal` | the screen's font, installed and opened by file |
| `programs.scootgreet.font.family` | string | `"DejaVu Sans"` | its family |
| `programs.scootgreet.package` | null or package | the flake's build | scootgreet itself |
| `programs.scootgreet.cagePackage` | package | `pkgs.cage` | cage |
| `programs.scootgreet.screenReader.enable` | bool | `services.orca.enable` | Super+Alt+S starts Orca on the login screen ([Screen readers](#screen-readers)) |
| `programs.scootgreet.screenReader.start` | bool | `false` | Orca starts with the login screen |
| `programs.scootgreet.screenReader.package` | package | `pkgs.orca` | the screen reader |

`settings.user-list` must be a bool, `settings.session` a session's
name and `settings.startup-timeout` a number from 1 to 600: anything else
stops the rebuild, so it never reaches the login screen. The module also:

- sets greetd's command to the `scootgreet-greeter` script, which holds
  the text login, and creates `/var/lib/scootgreet` for the `greeter`
  user alone;
- gives both scripts `date`, `sleep` and the system's programs, so a
  session's `TryExec` is found, and your `services.xserver.xkb` layout;
- writes the look with the font's file in it, so the screen opens the
  font directly. Leave `fonts.fontconfig.enable` on: it is how the screen
  finds a font if that file cannot be opened;
- turns on polkit (`security.polkit.enable`), which logind asks before
  the screen may offer suspend, restart and power off. Turned off, the
  screen hides those buttons and still logs in;
- with `screenReader.enable`, turns on the accessibility bus
  (`services.gnome.at-spi2-core`) and speech-dispatcher
  (`services.speechd`), and keeps Orca's settings in
  `/var/lib/scootgreet/screen-reader`. Orca on the desktop
  (`services.orca.enable`) turns it on.

With greetd's autologin (`services.greetd.settings.initial_session`),
NixOS does not restart greetd, so the text login never ends without a
login: it asks again 10 seconds after an error, and takes as many wrong
passwords as it is given.

## Logging in

If the screen already shows your name, type your password. If it lists
people, pick yourself first. Otherwise type your username and press Enter,
then answer what the machine asks: a password, and a one-time code if your
account needs one.

You cannot change an expired password here, because greetd does not support
it. Log in on another console (`Ctrl+Alt+F2`), which asks for the new one, then
switch back.

- **Escape** or **Shift+Tab** goes back to the username, from the password
  or any later question, and during the wait after wrong passwords. Use
  it to log in as someone other than the person shown: the field is
  empty for their username. A username you typed stays in the field to
  correct. Either way the login so far is dropped: Enter starts a new one.
  With a list of people, Escape and Shift+Tab from the password of someone
  picked on it move to the list instead, with that person still picked:
  open the list to pick someone else, or type to go on with the password.
  While a password is being checked, or the screen waits for a finger,
  the login service takes nothing else until that is over, and the line
  under the field says so. You can type the next username meanwhile, or the
  password of someone you picked: it is used for them as soon as the service is
  free, and never for the login before. If the password being checked turns out
  to be right, that person's session starts all the same. While the login service is unreachable, Shift+Tab
  still goes back, and Enter starts the new login once the service is back.
- **Tab** on a typed username enters it, as Enter does. Anywhere else it
  moves on in the order the screen draws: the session, the power buttons,
  then the list of people and back to the field. Where the session has
  its own line under the buttons (in a top corner), the buttons come
  first, then the session. It skips what is not
  shown, stays in the field when nothing after it is (the list sits
  above), and never sends a password. Shift+Tab goes the other way.
- You can type your password before it is asked for, and press Enter. If the
  machine asks for something else first, such as a one-time code, that
  password is dropped.
- If something takes away a password you are still typing (another question, a
  finger the machine waits for, a lost connection), the line under the field
  says "Press Enter to start over." Until you do, your keys go nowhere: they
  are neither shown nor sent. That Enter sends nothing either. Escape, Ctrl+U,
  or picking someone (the same person too), works as well. If nobody types for
  five minutes, the next key starts over by itself.
- A password you stop typing is wiped after 10 seconds, and the field stays
  open: type it again from its beginning.
- If the login service reports an error, the screen stays with the same
  person. Press Enter to try again, or Escape for another username. The same
  goes for a login that breaks the connection to the service three times in a
  row; until then the screen tries again by itself.
- **Caps Lock** shows as an arrow in the field and a line under it. The
  layout shows in the field when you have more than one.
- After a wrong password the screen waits before the next try: 1 s at first,
  then twice as long each time, up to 16 s.
- While the machine waits for your finger on a fingerprint reader, the
  field is closed: greetd cannot stop that wait. It ends by itself, and then
  you can type your password. Escape lets you type another username
  meanwhile, which is used when the wait is over.
- If the machine does not answer for 45 seconds, the screen says so. Escape
  then leaves for the text login from wherever the focus is (an open list or
  power confirm closes first), and after 6 minutes the screen does that by
  itself. The text login may have to wait for the same answer. Another console
  (`Ctrl+Alt+F2`) does not.

The clock shows 12 or 24 hours by the `LC_TIME` or `LANG` greetd runs with.
A new time zone shows within the minute.

On several screens, every screen shows the wallpaper and the clock, and one
shows the field.

## Screen readers

Press **Super+Alt+S** on the login screen to start the screen reader, and
again to stop it. It is Orca unless you set another. A screen reader
hears:

- each field by what it asks ("Username", "Password", a one-time code's
  question), the list of people, the session, the power buttons and
  their question, which opens on Cancel;
- where focus is, each time it moves (by Tab, Shift+Tab, the arrows or
  a click): it hears the move, not the key;
- what the line under the field says, such as a wrong password or
  "Going back once this check is done.", and Caps Lock turning on,
  without focus moving.

- each key you type, as a GTK text field says it: the username as you
  type it, and the password as one dot (●) per character, so it hears
  how long the password is and never what it is. Backspace and Delete
  are said too, and a wrong password clearing the field.

The password's characters never reach the screen reader. Its field's
text is only the dots. Each key that types into it goes out as a dot,
pressed and released at once, even when focus leaves the field
(Escape, Shift+Tab, a new prompt) before you let go of the key. Every key that types nothing goes as
itself, among them Backspace, Delete, Insert, Home, End, Page Up, Page
Down, the arrows, Tab, Enter, Escape, Print Screen, Pause, Scroll Lock,
Menu, Num Lock, the function keys, Ctrl, Alt, Super, Meta, Hyper, the
media keys, and on the keypad Enter, Tab, F1 to F4 and, while Num Lock
is off, the navigation keys. Shift, Caps Lock, AltGr, Compose, the dead
keys, the input-method keys and Shift+Tab are not handed on at all.
So what does go out is how many characters the password has, when each
was typed, and the keys that type nothing. That is what GTK 3 tells a
screen reader of a password field.
Any program on the login screen's accessibility bus can see it, and
only the greeter user's own programs, such as Orca, are on that bus.

The screen hands each key to the screen reader as it goes to the field,
so Orca can echo it. Orca runs its own commands on the keys it is
handed, but cannot keep a key from the screen: the key goes to the field
as well, so a command on a letter also types the letter. In the password
field a key that types reaches Orca only as a dot, and Caps Lock not at
all, so there Orca's commands on letters do not run, nor any that use
Caps Lock as the Orca key. Move with the screen's
keys (Tab, the arrows, Enter, Escape), and Orca says where you are.
Selecting the whole password and typing over it with as many characters
says nothing new, since the dots are the same.

The screen needs at-spi2-core installed (`at-spi-bus-launcher` and its
registry), a session bus for the greeter user (`DBUS_SESSION_BUS_ADDRESS`,
else `$XDG_RUNTIME_DIR/bus`), and Orca with speech-dispatcher. Orca keeps
its settings in the greeter user's home, which must be writable, or in
`XDG_CONFIG_HOME` and `XDG_DATA_HOME` set in its command. Without the
bus the screen works as before, says once in the journal why no screen
reader can read it, and Super+Alt+S starts a screen reader that hears
nothing. A bus that never answers holds up nothing either: the screen
draws and takes keys while it waits. If the registry restarts, the
screen joins the new one. On NixOS,
`programs.scootgreet.screenReader.enable` sets all of this up
([On NixOS](#on-nixos)).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `screen-reader.start` | bool | `false` | Start the screen reader with the login screen, for a machine whose people need one. Super+Alt+S still stops it. |
| `screen-reader.command` | list of strings | `["orca"]` | What Super+Alt+S starts, the program first, found on greetd's `PATH`. It runs as the `greeter` user with the screen's display and session bus, never greetd's socket, and ends when the login screen does. |

```toml title="/etc/scoot/greet.toml"
[screen-reader]
start = true
```

## Who it offers

The screen shows a person by name when it knows who is likely to log in:

- the last person who logged in here, if they are still on the machine;
- else the only person on the machine;
- else nobody, and you type a username.

"On the machine" means a line in `/etc/passwd` with a user ID between
`UID_MIN` and `UID_MAX` of `/etc/login.defs` (1000 and 60000 by default)
and a shell that is not `nologin` or `false`. Accounts from LDAP or other
directories are not listed; type their username. The person shown has their
full name and the picture in `/var/lib/AccountsService/icons/NAME`, which
the `greeter` user must be able to read. A typed username shows only what
you typed, so the screen never tells whether an account exists.

With two or more people on the machine, a list of them takes the place of
the name above the field, with the last person to log in already picked.
Click it, or Tab to it and press Enter, Space or Down, to open it. Up and
Down move, a letter jumps to the next name starting with it, Enter picks and
Escape closes. Once you pick someone, the field asks for their password.
On the closed list, typing goes into the field, so a password typed there
is never taken for a name. "Other…", last on the list, asks for a typed
username, for an account the list does not show. Without the list, press
Escape and type the username.

To keep the machine's accounts private, set `user-list = false`. The
screen then asks for a username every time: there is no list, and the last
person is neither shown nor filled in. It doesn't read `/etc/passwd` or the
pictures, so neither the screen nor its log names an account you didn't
type. The session list still works, but it shows the same session whoever
is typed: the session last started on this machine, or the `session`
setting before then. A session remembered for each person would tell, before
any password, which usernames have logged in here, so none is kept.

With two or more sessions installed, the session that starts shows beside
the power buttons. Click it, or Tab to it and press Enter or Space, and pick
another; Up and Down change it without opening the list. A long list
shows what fits above it and scrolls. The pick holds through a wrong
password, and the screen remembers it for the person who logs in. Picked
before anyone is named, it is for whoever logs in, until you pick again.
If you pick another person, or "Other…", while a password is still being
checked and it turns out right, that person gets the session shown for them,
whatever you have picked since.
Each person gets the session they started last time, if it is still
installed; the `session` setting is for everyone the screen has not
remembered yet. The session never covers the clock or the card: when a name
does not fit beside the power buttons, or beside them would push a
button's label onto the text, it moves to its own line above them (under
them in a top corner), shortened with "…" if it still does not fit. Sessions are the
`wayland-sessions/*.desktop` files in `$XDG_DATA_DIRS` (by default
`/usr/local/share`, then `/usr/share`); the first directory with a given
file name wins, and `Hidden`, `NoDisplay` and a missing `TryExec` program
hide it.

The screen remembers the last person and each person's session (with
`user-list = false`, only the last session started) in
`/var/lib/scootgreet/state`: usernames and session names only, readable by
the `greeter` user alone. It writes the file after greetd accepts a login, so the `greeter` user must own
`/var/lib/scootgreet` (step 2 above). If it cannot, it still logs you in
and says why in the log. Delete the file to forget everything, or a
person's `session` line to forget only their session. It reads the file
again just before it writes, so an edit made while the login screen shows,
from another console or over SSH, is kept. If it cannot read the file
then (its permissions changed, or something else took its place), it
leaves the file alone, does not remember that login, and says why in the log.

If no session is installed, the screen starts `fallback-session` if you set
it. Otherwise it says where it looked, and Escape leaves for the text login.

## Settings

`/etc/scoot/greet.toml`, read each time the login screen starts. Every key is
optional, and so is the file. A setting that cannot be used keeps its
default, and the screen names it and still logs you in.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `session` | desktop-file id | `scoot`, else the first installed | The session to start: `wayland-sessions/NAME.desktop`. A person's last session wins over it. |
| `fallback-session` | command | none | What to start when no session is installed, e.g. `"scoot-session"`. It runs through `sh`, like a session's `Exec` line. |
| `output` | output name | the first | The screen that shows the field, e.g. `"eDP-1"`. |
| `text-scale` | number, 1 to 2 | `1` | Draws everything this much larger, as far as the screen has room. The text always keeps this size. Where the power buttons and the session do not fit beside text this large, they are drawn at their usual size, or moved to the top corner, or on a small screen left out ([Power buttons](#power-buttons)). |
| `high-contrast` | bool | `false` | Plain black and white, with strong borders. |
| `user-list` | bool | `true` | List the machine's people to pick from. `false` always asks for a typed username and shows nobody ([Who it offers](#who-it-offers)). |
| `wallpaper.image` | absolute path | none | A PNG or JPEG behind the field, blurred. The `greeter` user must be able to read it. |
| `startup-timeout` | seconds | `15` | How long the screen may take to appear before the text login takes over. |

```toml title="/etc/scoot/greet.toml"
text-scale = 1.25

[wallpaper]
image = "/usr/share/backgrounds/hills.jpg"
```

### Power buttons

Suspend, Restart and Shut down sit in the bottom corner away from the text.
Each asks systemd-logind whether the action is allowed. A button is off when
logind says no. It is on when logind says yes, or yes after a password:
the login screen cannot ask for that password, so if logind then wants one,
the screen says "Can't shut down from the login screen on this system."
A button with a command of its own is always on. Each asks first, "Suspend now?", "Restart now?" or "Shut down now?", with
Cancel selected, so a Tab then Enter typed from habit only opens the
question, and a second Enter closes it.

Tab moves from the field to the session, Suspend, Restart, Shut down, the
list of people and back to the field, skipping what is not shown. In a top
corner with the session on its own line under the buttons, it goes to
Suspend, Restart and Shut down first, then the session.
Shift+Tab goes the other way from the username, and from a later question
goes back to the username first, unless you picked the person from the
list: then it moves to the list, as Escape does. On a button, Enter or Space presses
it, Escape goes back, and any other key goes back to the field with what
you typed, closing any open question. While the field takes no typing
(a password being checked, a finger waited for, the wait after wrong
passwords), the key still goes back to the field, and what you typed is
dropped. If logind refuses,
the screen says why under the buttons, for example "Can't shut down right
now. Another session is blocking it." Over a wallpaper that would hide the
words, they stand on a plate of the look's background color.

The buttons keep working while a login waits, for example on a
fingerprint reader.

The buttons, the session and the question never cover the clock, the card
or anything the card says under the field. The text always keeps its
size; where the corner is short of room, the buttons give way instead, in
this order:

1. With `text-scale` above 1, they are drawn at their usual size.
2. They move to the top corner on the same side, the session beside or
   under them and its list opening downward, as on a phone or a tablet
   held upright. A refusal is then said under the field.
3. A focused button's label is left out, the question shows only Cancel
   and the action's button, and a refusal is said under the field instead
   of under the buttons.
4. Where nothing fits, neither the buttons nor the session are shown: on
   the smallest screens (320 × 240, or 640 × 480 at scale 3), and with a
   large `text-scale` on small ones (800 × 600 at 2, for example). The
   session that starts is the remembered or configured one, and the
   journal says why the buttons are missing.

To use your own commands instead of logind, give each as a list of words,
the program first. It runs as the `greeter` user, without a shell, from
`/`, with the login screen's environment less greetd's socket and the
display. Anyone who can edit `greet.toml` chooses what runs, so keep the
file writable by root only:

| Key | Type | Default | Meaning |
|---|---|---|---|
| `power.suspend-command` | list of strings | none: logind's `Suspend` | Run for Suspend. |
| `power.reboot-command` | list of strings | none: logind's `Reboot` | Run for Restart. |
| `power.poweroff-command` | list of strings | none: logind's `PowerOff` | Run for Shut down. |

```toml title="/etc/scoot/greet.toml"
[power]
poweroff-command = ["/usr/local/bin/site-poweroff", "--now"]
```

If a command fails, or has not finished after a minute, the screen says so
under the buttons. A command still running then is killed.

The colors and fonts come from a look. Copy its login-screen file to
`/etc/scoot/look/greet.toml`:

```sh
scoot look build linen --out /tmp/linen
sudo install -D -m 644 /tmp/linen/greet.toml /etc/scoot/look/greet.toml
```

The same keys in `greet.toml` itself win over the look's. They are listed
in [the look format](../reference/look-format.md). With no look, the colors
are afterglow's.

With no look font, the screen draws in DejaVu Sans, else Noto Sans, found
in the usual places or in the
[font directories](../scootnotify/configure.md#fonts). On NixOS that
includes every `fonts.packages` entry, so nothing needs copying. With no
font at all, the screen still takes a login, but shows only the field: no
clock, labels or power buttons.

## What it says, and where

Anything the screen has to say (a setting it did not use, a missing font, a
power command that failed) goes to the journal, tagged `scootgreet`:

```sh
journalctl -b -t scootgreet
```

Each line has its level: errors (the screen could not go on), warnings,
and notes such as the power confirm opening and closing, which
`journalctl -p warning` leaves out. So does why the text login came up,
and the console's line then points at the journal. Without systemd, or
with `--journal` naming no socket, everything stays on the console, behind
the screen.

## When the text login comes up

The console says why, and so do `/var/lib/scootgreet/fallback.log` and
the journal (`journalctl -b -t scootgreet`).

| It says | Why |
|---|---|
| `no first frame within 15 s` | Nothing was drawn in time. This is also what happens with no screen connected. |
| `cannot run` | cage or scootgreet is not where the script says. |
| `was killed by signal` | The program crashed or was stopped. |
| `greetd does not answer` | The login service was busy for 6 minutes, or you pressed Escape after the screen said so. The log says only `exited with status 1`. |
| `greetd keeps closing the connection` | The login service failed six times in a row. The log says only `exited with status 1`. |
| `no session is installed` | No `wayland-sessions` file and no `fallback-session`, and you pressed Escape. The log says only `exited with status 1`. |

Log in there as usual. The login screen is tried again at the next logout.
