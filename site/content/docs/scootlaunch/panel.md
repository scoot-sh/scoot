---
title: The panel
description: "Open, type, pick: keys, mouse, config, and theming for the scootlaunch panel."
url: /scootlaunch/panel/
sidebar_label: "The panel"
order: 2
---

![The launcher panel in a navy look, with a terminal PNG icon, a browser SVG icon, and a letter tile](/images/scootlaunch-moonrise.png)

Bare `scootlaunch` opens the panel: an overlay centered on the output,
taking the keyboard, 40 em wide with up to 10 rows by default. Type to
filter; Enter picks. Nothing runs while it is closed.

```sh
scootlaunch                          # open the panel
scootlaunch --font /path/to/font.ttf # open with an explicit typeface
scootlaunch --check                  # validate the config file and exit
printf 'a\nb\n' | scootlaunch --dmenu --prompt='pick: '  # pick a line, print it
scootlaunch --run                    # the panel over executables on $PATH
scootlaunch --windows                # the panel over open windows; Enter focuses one
```

Picking launches the chosen entry and exits 0; dismissing exits 1.
Ctrl+Enter runs the typed text as a command. A dmenu pick prints
instead of launching; run mode launches executables by basename. Flags,
the stdin/stdout contract and exit codes are in the [CLI
reference](./cli.md). The panel needs `libxkbcommon.so.0`; a scoot
desktop already carries it. It draws at the output's real device pixels,
fractional scales included; sizes on this page are logical pixels.

## Size

The panel is as tall as the rows it shows: one row per match, at least
three (or `rows`, if lower), at most `rows`. Typing narrows the list and
the panel shrinks; the search field stays where a full-height panel puts
it. A click below a short panel counts as outside it.

Only apps and run mode shrink. `--dmenu` keeps the height its `--lines`
asks for.

## Icons

Each row shows one icon before its name. The entry shows the
selected row's icon, so the two texts stay aligned.

| Key | Type / default | Example |
|---|---|---|
| `Icon` (desktop entry) | theme name or absolute path, none (letter tile) | `Icon=firefox` |

Lookup follows the Icon Theme spec: the configured theme, its
`Inherits` chain, `hicolor`, then `~/.icons`, `$XDG_DATA_HOME/icons`,
each `$XDG_DATA_DIRS/icons` and `/usr/share/pixmaps`. A name with a slash
is an absolute path. A PNG of the right size wins; SVG is drawn when no
PNG is found, in a build with the default-on `svg` feature. When nothing
resolves or decodes, or the image is fully transparent, the row draws a
letter tile: the entry's first letter or digit on the app's color (see
[App colors](#app-colors)). A corrupt or oversized file, or a missing
theme, falls back to the tile.

## Keys

| Key | Action |
|---|---|
| typing | filters the list |
| Up / Down, Ctrl+P / Ctrl+N, Shift+Tab / Tab | move the selection |
| Page Up / Page Down, Ctrl+Home / Ctrl+End | by page, to the ends |
| Enter | launch the selection, focus it when it is a [window](#windows-and-session-commands), open it when it is a [file](#files), or copy it when it is an [answer](#sums-and-units) or an [emoji](#emoji) |
| Ctrl+Enter | run the typed text as a command (windows mode and emoji: nothing) |
| Escape, or a click outside the panel (below a short one included) | dismiss (exit 1); with a [motion](#motion) set, Escape fades out first |

Left/Right, Home/End, BackSpace, Delete, Ctrl+W, Ctrl+U and Ctrl+A
edit the query. In dmenu mode Enter prints the selection (or the
typed text when nothing matches, unless `--only-match` says
otherwise) and Ctrl+Enter always prints the typed text. A click picks
the row; the wheel scrolls.

On scoot, a click anywhere outside the panel (the desktop, a window, a
bar, another output, the panel's shadow) dismisses it, and the click then
goes on to what is under it. Touch does not dismiss. Other compositors may
leave the panel open; Escape or a second invocation closes it. **A second
`scootlaunch` while the panel is open dismisses it, so one bind toggles.**
If the panel's output is unplugged, the panel exits.

## Sums and units

Type a sum and its answer is the first row. Enter, or a click, copies it
and closes the panel. Programs that match what you typed are still listed
below it.

| Type | Answer |
|---|---|
| `12 * 7.5 + 4` | `94` |
| `200 + 15%` | `230` |
| `20% of 80` | `16` |
| `80 - 25%`, `25% off 80` | `60` |
| `2^10`, `sqrt 2`, `sin(pi/2)` | `1024`, `1.4142135624`, `1` |
| `10 km in miles` | `6.213712 mi` |
| `72 f to c` | `22.222222 °C` |
| `1.5 GiB in MB` | `1610.612736 MB` |
| `255 in hex`, `0xff` | `0xff`, `255` |

- Sums take `+ - * / ^`, `mod`, brackets, percentages, `pi` and `e`, and
  the functions `sqrt`, `cbrt`, `abs`, `round`, `floor`, `ceil`, `exp`,
  `ln`, `log` (the same as `log10`), `log2`, `sin`, `cos`, `tan`, `asin`, `acos` and `atan` (angles in
  radians).
- Units are of length, weight, temperature, volume, time, data, speed and
  area, by symbol or by name. Write `in`, `to` or `as` between them.
- `mb` and `MB` are megabytes; `Mb` and `mbit` are megabits.
- A comma groups thousands (`1,250 * 3`); a point starts the decimals.
- A number alone is not a sum, so `7` still finds 7-Zip.

Currencies are not converted: the launcher never goes online. Answers
appear in the apps panel only, not in `--run`, `--windows`, `--dmenu` or
`--query`.

The copied text stays on the clipboard until you copy something else. On
Wayland whoever copied must answer each paste, so a small `scootlaunch
--copy` process stays until then. The compositor must offer
`ext-data-control-v1` or `wlr-data-control-unstable-v1`; scoot, sway and
most others do.

> **Symptom:** the panel says `cannot copy` and stays open.
> Usually the compositor offers neither protocol. Run `scootlaunch --copy
> test` in a terminal to see the reason.

## Windows and session commands

Once you type, the apps panel also finds your open windows and five
commands. Each word you type must be in the title or name in one piece. The
end of each row says what it is.

| Row | Found by | Enter |
|---|---|---|
| an open window | its title or its app's name | focuses it |
| `Lock` | `lock` | locks the screen at once |
| `Log out` | `log out`, `sign out`, `quit`, `exit` | asks, then ends the scoot session |
| `Suspend` | `suspend`, `sleep` | asks, then suspends the machine |
| `Restart` | `restart`, `reboot` | asks, then restarts it |
| `Shut down` | `shut down`, `power off`, `halt` | asks, then turns it off |

Commands that ask change their row to `Shut down? Enter again`. A second
Enter or click within 5 seconds does it. Typing, moving to another row or
waiting takes the question back, and a key held down or a double click
does not count as the second one. Such a command is never the first row
while an app or a window also matches.

A command that cannot work here is not listed:

- `Lock` and `Log out` need the panel to be on a scoot desktop.
- `Suspend`, `Restart` and `Shut down` need logind (or elogind) to allow
  them. If it wants a password first, the panel closes to make way for
  that prompt.
- Once you have confirmed, Escape only closes the panel; the command still
  runs.

Windows need `wlr-foreign-toplevel-management`, as
[windows mode](#windows) does; without it the panel lists none. Neither
appears in `--run`, `--windows`, `--dmenu` or `--query`.

> **Symptom:** the panel says `logind refused`.
> Your user may not do that now, or no password prompt (a polkit agent) is
> running. `loginctl poweroff` in a terminal shows the reason. After the
> panel has closed for a password, a refusal goes to stderr only.

## Emoji

Type `:` and a word, such as `:party`, and the panel lists emoji alone.
Enter, or a click, copies the chosen one and closes the panel, ready to
paste.

- Words find an emoji by its name or by what else people call it: `:lol`,
  `:red heart`, `:flag uk`, or `:tada:` as in chats. Names and words are English.
- With only `:` typed, those you chose before come first, the most used on
  top, then all others in the order of a phone's keyboard.
- Skin tones come after the rest. Add the tone to have them first:
  `:wave dark`, `:thumbs up medium`. One that you chose before is listed
  with the others. Pairs of two different tones are not listed.
- `scootlaunch --emoji` opens the same list with no colon to type. To have
  it on a key, add a bind to scoot's `config.toml`:

```toml title="config.toml"
[binds]
"super+semicolon" = "spawn scootlaunch --emoji"
```

They are drawn in color when an [emoji font](../scootbar/configure.md#emoji)
is installed.

## Files

From two letters on, the apps panel also finds files and folders in your
home folder by name, below everything else. The end of each row says which
folder it is in. Enter opens it with `xdg-open`, so in the program set for
its kind; a folder opens in your file manager.

- Each word you type must be in the name in one piece: `tax 2026` finds
  `Tax return 2026.pdf`, `txrtn` does not.
- A name that is what you typed comes first, then names that begin with it,
  then those with a word that does, then the rest; of names alike in that, the
  newest. Up to 12 are listed.
- A slow disk may answer in parts. A file already on the first row stays
  there, so Enter opens what you saw.
- The folders are read again each time, from the first letter you type
  until the panel closes. Nothing is indexed and nothing stays running.

Left out:

- hidden files and folders (names that begin with a dot);
- `node_modules`, `__pycache__`, `venv` and `site-packages`, folders marked
  as caches (`CACHEDIR.TAG`), and `target`, `build`, `dist` and `vendor` in
  a git repository;
- network disks mounted below your home folder, and other file systems that
  may hang, such as FUSE mounts;
- files and folders whose name is not valid UTF-8;
- what links lead to (the link itself is found);
- anything more than 12 folders deep, or past the first 100,000 files or 10 seconds of
  reading.

Without `xdg-open` on `PATH` no files are listed. They never appear in
`--run`, `--windows`, `--dmenu` or `--query`.

## Config

`$XDG_CONFIG_HOME/scoot/launch.toml` beside the bar's, or `--config
PATH`. Every key is optional; a missing file is the built-in
defaults. A bad file does not keep the panel shut: it opens with the
built-in defaults and says where the file is wrong, on stderr and in place
of "Type to search". `--check` validates without opening and exits 1 for a
bad file.

| Key | Type / default | Example |
|---|---|---|
| `font` | path, none (the look's family, else the first well-known file) | `font = "/usr/share/fonts/TTF/DejaVuSans.ttf"` |
| `width_em` | integer 10–200, `40` | `width_em = 50` |
| `rows` | integer 1–64, `10`; the most rows the panel shows | `rows = 8` |

Unknown keys are refused, never ignored.

The file also takes an `[effects]` table, which wins per key over the
look: see [Effects over any look](#effects-over-any-look).

## What a pick launches

Enter (or a click) on an entry launches it, then the panel closes:

- **Activation.** The app is handed an activation token
  (`XDG_ACTIVATION_TOKEN`, and `DESKTOP_STARTUP_ID` for X clients), so a
  running single-instance app comes forward instead of starting over.
  Entries marked `DBusActivatable` are activated over D-Bus first,
  falling back to `Exec`.
- **Environment.** The app starts in the entry's `Path=` (else `$HOME`)
  with stdin from `/dev/null`, and the pick is recorded for frecency.
- **Scope.** Each launch gets its own systemd user scope,
  `app-scootlaunch-<id>-<random>.scope` under `app.slice`, so the app
  outlives the panel and shows up per app in `systemctl --user status`.
  With no session bus the app starts detached instead.

A spawn failure shows its error in the panel for 2 s and the panel stays
open. Ctrl+Enter runs the typed text split on spaces, under the same
rules.

## Windows

`scootlaunch --windows` opens the same panel over the windows that are
open now, one row each. Type to filter, then Enter (or a click) focuses
the window and the panel closes. It is a switcher for when a bar or a
keybind does not get you there; it does nothing else to a window (no
close, minimize or move).

```sh
scootlaunch --windows
```

There is no default key. Bind it in your compositor like any other
command; on scoot, in `config.toml` (then `scoot msg reload`):

```toml title="config.toml"
[binds]
"super+slash" = "spawn scootlaunch --windows"
```

A second `scootlaunch --windows` (or a bare `scootlaunch` or `--run`)
while one is open dismisses the first, so one bind toggles.

What a row shows:

| Part | From |
|---|---|
| Name | the window's title; the `app_id` when the title is empty; `Untitled` when both are |
| Searchable text | the title and the `app_id` (typing `firefox` finds a Firefox window whatever its page is called) |
| Icon | the desktop entry the `app_id` names; see below |
| Order | by title, A to Z, then by the order the compositor listed them (windows have no usage history; the list is not in focus order) |

The icon comes from the first desktop entry that matches the `app_id`,
in this order: a desktop id equal to `app_id` plus `.desktop`, a
`StartupWMClass` equal to the `app_id`, then the same two ignoring
letter case. An entry that matches but has no `Icon=` shows the letter
tile. With no match the `app_id` is tried as an icon name, and a name
the theme does not have shows the tile. Entries hidden from the apps
list (`NoDisplay=true`) still give their windows an icon.

With a [motion](#motion) set, the panel fades out before the window is
activated, so focus moves up to `motion-duration-ms` after Enter.

The list is read once, when the panel opens. A window that closes
meanwhile stays in the list; picking it prints `that window closed before
it could be activated` and exits 1.

The mode needs `wlr-foreign-toplevel-management` (scoot, sway and other
wlroots compositors). The panel's flags, config, [theming](#theming) and
[motion](#depth-and-motion) apply as in the other modes; there is no
frecency. Exit codes: 0 after the window was activated, 1 on dismiss or a
failure.

> **Symptom:** `the compositor does not offer
> zwlr_foreign_toplevel_manager_v1, which windows mode needs`.
> The compositor does not serve the protocol, so it can neither list nor
> activate windows. Nothing opened. Apps, run and dmenu mode are not
> affected.

> **Symptom:** the panel says `No windows`.
> The compositor listed no toplevel windows. Layer-shell surfaces (a bar,
> a wallpaper) and the launcher itself are not windows.

> **Symptom:** a window is in the list but its icon is a letter tile.
> Its `app_id` matches no desktop entry. Run the window's app, then check
> its `app_id` (`scoot msg windows` on scoot, `swaymsg -t get_tree` on
> sway) against the entry's file name or its `StartupWMClass=` line.

## Theming

The panel reads `<state>/look/launch.toml` at every open: the
thirteen shell-app color roles plus `font`, `font-size`, `font-weight`,
`opacity`, `radius`, `[icons] theme`, `app-accent` and the optional depth and motion keys (see
[Depth and motion](#depth-and-motion)), merged per key as flags, then this file,
then the look, then the built-ins. A refused key keeps its default
and is reported; a missing layer is the defaults with one warning.

| Element | Role |
|---|---|
| Panel fill | `surface` (default `background`), at `opacity.popups` |
| Input and row text | `foreground` |
| Placeholder | `dim` |
| Matched characters | `match` (default `hover`) on plain rows; on the selected row the `match` ink when it contrasts with the fill (at least 3:1), else the inverted chip (row-text ink behind, `accent` over it) |
| Selected row fill / text | `selection` / `selection-text` (defaults `accent` / `background`); `selection` fills only that row |
| Panel border | `focus` (default `accent`) |
| Caret, entry focus ring, select-all | `accent` (select-all text in `accent-fg`), never `selection` |
| Letter tile | the app's own color (see [App colors](#app-colors)); with `app-accent = false`, `accent` with `accent-fg` ink, inverted on the selected row (`selection-text` fill, the row fill as ink) |
| Selected row wash | the app's color across the row's left (see [App colors](#app-colors)) |
| Corners | `radius` (default 8, the shared surface radius), for the panel, the selection highlight, the search field's focus ring and the inverted match chip (at most half a row) |
| Size | `font-size` (the look's popup size) |
| Weight | `font-weight` (the look's `fonts.ui-weight`, default 400; see below) |
| Spacing | derived from `font-size` and `radius`: no keys |
| Shadow, fill | `shadow`, `fill` (see [Depth](#depth)) |
| Entrance, fade-out, sliding selection | `motion`, `motion-duration-ms`, `motion-bounce` (see [Motion](#motion)) |
| Icon theme | `[icons] theme` (default `Adwaita`) |

Padding, row height and icon size scale with `font-size` and `radius`.

**The font** is, in order: `--font PATH`; the file `font` names in your
own `launch.toml`; the file `scoot look apply` resolved the look's family
to (`font-file` in the layer); the look's family, found by file name in
the usual font directories (listed under
[Fonts](../scootnotify/configure.md#fonts)); then the first usable
well-known file, else DejaVu Sans or Noto Sans in those directories. A
file it cannot use is a warning on stderr and the next choice. The panel
draws no bold.

`font-weight` (100 to 900, default 400, from the look's `fonts.ui-weight`)
is drawn in the family's nearest face: a variable font set to the exact
weight, a collection's own face, else the file named for the weight beside
the regular one (`Inter-Medium.otf` for 500, `Inter-SemiBold.otf` for
600). A weight the family has no face for draws the nearest it has.
`[apps.scootlaunch] font-weight = 600` in the look overrides it for the
launcher alone.

A light look draws the same panel from the same roles:

![The launcher panel in a light look, with a terminal PNG icon, a browser SVG icon, and a letter tile, light look](/images/scootlaunch-music-desk.png)

### App colors

Each app has one color, the same one its window rows, its notification
cards and its notification-center group carry. In the launcher:

- a letter tile (an entry with no icon) is filled with the app's color, the
  letter in whichever of the look's `foreground` or `surface` reads better
  on it;
- the selected row carries the app's color across its left, fading out
  58% of the way across, over the `selection` fill.

The color comes from the app's desktop id (the last part of a
reverse-DNS id: `org.gnome.Nautilus.desktop` keys on `nautilus`), so an
app is the same color in the launcher, on its window rows and on its
cards, in every look and on every machine. A run-mode row keys on its
command, a window row on its desktop entry or `app_id`, and a
notification on its `desktop-entry` hint, else its app name. The
lightness and the wash are adjusted per look so text stays readable.

Type: boolean. Default: `true`. Set it in the look's `[apps.scootlaunch]`
table; it takes effect at the next open.

```toml title="look.toml"
[apps.scootlaunch]
app-accent = false   # tiles in accent, plain selected row
```

> **Symptom:** an app's launcher tile and its notification cards differ in
> color. The app sends notifications without a `desktop-entry` hint and an
> app name unlike its desktop id (`Files` against `org.gnome.Nautilus`).

> **Symptom:** every letter tile is the same color and the selected row has
> no tint. The look sets `app-accent = false`.

## Depth and motion

A look can give the panel a shadow, a gradient fill and motion. All are
off by default. Set them in `look.toml`:

```toml title="look.toml"
[effects]
shadow = "soft"           # none | soft | deep | glow
fill = "gradient"         # solid | gradient
motion = "spring"         # none | ease-out | spring
motion-duration-ms = 160  # 0 to 1000
motion-bounce = 0.6       # 0 to 1, spring only
```

To change one for the launcher alone, put the key in the look's
`[apps.scootlaunch]` table (`"motion-duration-ms" = 220`). The look
renders them as top-level keys in `launch.toml`, only when it sets them. A
value outside its list or range is refused by `scoot look validate`; a
hand-edited `launch.toml` with one is reported on stderr and ignored, and
that key keeps its default. The keys apply to every mode. A `--dmenu`
panel gets the shadow, the fill and the opening, but no closing fade and no
sliding highlight: a pick or Escape prints and exits at once, so a script
that waits on `scootlaunch --dmenu` never waits on motion. Notification
cards read the same `[effects]`; see their
[depth](../scootnotify/configure.md#depth) and
[motion](../scootnotify/configure.md#motion).

### Effects over any look

To turn a shadow or a spring on for every look, set it in `launch.toml`
instead of copying a look. The `[effects]` table wins per key over the
active look:

```toml title="launch.toml"
[effects]
shadow = "soft"
motion = "spring"
motion-duration-ms = 160
```

| Key | Value |
|---|---|
| `shadow` | `none`, `soft`, `deep` or `glow` |
| `fill` | `solid` or `gradient` |
| `motion` | `none`, `ease-out` or `spring` |
| `motion-duration-ms` | whole number, 0 to 1000 |
| `motion-bounce` | number, 0 to 1 |

All keys are optional and unset by default, and mean what they do in the
look. A key the file does not set stays the look's. Any other key in
`[effects]` (`font-size`, a color), and a `[card]` or `[title]` table (the
notifier's), refuses the file like any other typo.

A value outside its list or range does not refuse the open: the panel
warns on stderr, `launch.toml: ... refused ...: value ignored`, and that key
keeps the look's value. `--check` prints the same warning and exits 0. The
panel reads the file at every open, so an edit shows on the next one. The
window switcher reads it only when it starts (see
[Switcher mode](./cli.md#switcher-mode)).

With the Nix profile, `programs.scoot.desktop.theme.overrides.effects`
writes this table (see
[Look and theme](../../desktop/look/#look-independent-effects)).

> **Symptom:** `--check` says `config refused: [effects] has no key`.
> `[effects]` takes only `shadow`, `fill`, `motion`, `motion-duration-ms`
> and `motion-bounce`.

### Depth

| `shadow` | What it draws | Room around the panel |
|---|---|---|
| `none` | Nothing. The default. | none |
| `soft` | A low shadow: 4 px down, 12 px blur, 36% black. | 12 px at the sides, 16 px above and below |
| `deep` | A heavy shadow: 10 px down, 28 px blur, 55% black. | 28 px at the sides, 38 px above and below |
| `glow` | A 16 px halo, centered, in the `focus` color, at 51%. | 16 px on every side |

| `fill` | What it draws |
|---|---|
| `solid` | The `surface` color, flat. The default. |
| `gradient` | Light at the top. On a dark `surface` the top edge is lightened about 10% toward white and fades to `surface` at the bottom; on a light one the bottom is darkened about 8%. The panel keeps the look's `opacity.popups`. |

The panel stays centered where it is without a shadow. A click on the
shadow is a click outside the panel. On an output too small for the
shadow, the shadow shrinks; the panel never moves.

`soft` and `deep` are black, so they show over light and mid-tone
backgrounds and nearly vanish over a near-black wallpaper; `glow` reads on
any background.

### Motion

| Key | Value | Default | What it does |
|---|---|---|---|
| `motion` | `none`, `ease-out` or `spring` | `none` | The curve every move follows. `none` moves nothing and costs nothing. |
| `motion-duration-ms` | whole number, 0 to 1000 | `160` | How long one move takes. `0` is the same as `none`. |
| `motion-bounce` | number, 0 to 1 | `1` | How far a `spring` overshoots: `0` is `ease-out`, `1` is the compositor's own spring. Ignored by `ease-out`. |

With a motion set, the panel moves three ways:

- **Opening.** The panel grows from 96% of its size and fades in. Keys
  and clicks work from the first frame, before it has finished.
- **Closing.** Escape, a second `scootlaunch` and a launch fade the panel
  out before the process exits. The keyboard is released at the first
  frame of the fade, and a launch runs before it starts. The process exits
  after the fade, so a script that waits on `scootlaunch` waits up to
  `motion-duration-ms` longer. A click outside closes at once with no
  fade, and `--dmenu` never fades out.
- **Selection.** The highlight slides to the new row when the selection
  moves. Typing, which reorders the rows, snaps it.

An open panel at rest costs nothing. To turn motion off everywhere, set
[`[accessibility] reduce-motion`](../scoot/configure.md#reduced-motion) in
scoot's config. For the panel alone, set `motion = "none"` in the look's
`[apps.scootlaunch]`, then `scoot look apply`. The next open reads either.

`afterglow`, the default look, sets a `deep` shadow and a 240 ms spring.
A look with `motion = "none"` and `shadow = "none"` opens flat and still.

> **Symptom:** a look sets `shadow` and the panel has none.
> The panel warns on stderr, `shadow is not a shadow style` for a value
> outside `none`, `soft`, `deep` and `glow`. Check
> `<state>/look/launch.toml` for a `shadow` line.

> **Symptom:** a click next to the panel closes it.
> The shadow is part of the surface but not of the panel: a click on it
> dismisses, like a click anywhere else outside. With `shadow = "none"`
> there is no such margin.

> **Symptom:** the panel takes a moment to go away after Escape.
> That is the fade, `motion-duration-ms` long. Shorten it or set
> `motion = "none"`.

> **Symptom:** a look sets `motion` and the panel still appears at once.
> The panel warns on stderr, `motion is not a motion` for a value outside
> `none`, `ease-out` and `spring`. Check that `motion-duration-ms` is not
> `0` and `<state>/look/launch.toml` has a `motion` line.

## Troubleshooting

> **Symptom:** the panel opens on the wrong monitor.

The panel opens on the output under the pointer, the same rule new
windows use. Move the pointer onto that monitor first: the output is
picked when the panel opens and does not change afterwards.

> **Symptom:** the panel refuses to start over a font.

Give it a file with `--font PATH` (a `.ttf` or `.otf`, such as
DejaVuSans.ttf). Without one it tries the configured `font` (one that
cannot be used is named and passed over), then the look's `font-file`,
its family, then well-known paths, refusing with what it tried.

> **Symptom:** the panel ignores the look.

The panel warns once per fallback on stderr: a dangling or missing
link means no look layer, and a refused key names itself. `scoot look
apply` re-renders the layer; the next open reads it.

> **Symptom:** rows show letters instead of icons.

Letters are the fallback: no `svg` feature (SVG-only names), no icon
theme, or nothing resolved or decoded. With the feature, an SVG-only
entry still needs its theme installed. Check `Icon=` with
`scootlaunch --list --json`, and the theme in
`<state>/look/launch.toml` under `[icons]`.

> **Symptom:** an app starts outside its scope.

`systemctl --user status 'app-scootlaunch-*'` shows which scope an
app landed in. No scope at all means the move was refused or timed out
(no systemd user manager, say): the app keeps running, and stderr says
why. With no session bus at all the app starts detached.
