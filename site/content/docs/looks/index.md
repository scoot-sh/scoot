---
title: Looks
description: "Pick a look, swap it live, and see what changes now and what changes on next launch."
url: /looks/
sidebar_label: "Pick and apply"
order: 1
section_title: "Looks"
section_order: 3
section_hint: "Colors, fonts and wallpaper"
---

List, inspect and swap the desktop's looks. A look is presentation only
(colors, fonts, opacity, shape, cursor, the wallpaper): one choice themes
the compositor, the bar and the wallpaper together. The format is
[documented](../reference/look-format.md); the two shipped looks are
listed under [Theming](../scoot/theming.md), with the [retired
names](../scoot/theming.md#retired-looks) they replace. Nothing
here needs Nix: a plain binary install lists, previews, applies and
authors looks with these commands alone.

The catalog is the union of the look directories, searched in order:
your own looks, installed looks, home-manager looks, system looks, then
the shipped ones. Shipped looks come from `$SCOOT_LOOKS_DIR`, then
`share/scoot/looks` beside the binary (where a release tarball puts
them), then `/usr/local` and `/usr`. A name that exists twice resolves
to the earliest; `list` marks the later one shadowed. With an empty
catalog, `list` prints `no looks found` and every other command names
the fix (set `SCOOT_LOOKS_DIR`, or install a look as below).

There are no per-command help pages (`scoot look apply --help`
refuses): this page and `scoot look --help` list every command and
flag.

```sh
scoot look list                       # the catalog, in search order
scoot look show afterglow             # tokens, wallpaper, fonts, contrast
scoot look apply afterglow            # render, validate, swap, reload
scoot look next                       # step through the catalog (wraps)
scoot look prev                       # step back through the catalog
scoot look random                     # a look other than the active one
scoot look pick                       # choose a look and wallpaper in the picker
scoot look apply afterglow --wallpaper linen  # afterglow, wearing linen's wallpaper
scoot look apply afterglow --for 20   # preview 20 seconds, then revert
scoot look current                    # the active look and shadowed keys
scoot look wiring                     # the one-time setup still missing
scoot look validate ./my-look         # check a directory without touching anything
scoot look build ./my-look --out /tmp/my-look   # render without applying
scoot look sync                       # follow the Nix declared default (below)
scoot look new my-look --from afterglow   # start a user look extending afterglow
scoot look watch ./my-look             # validate and apply on every save
scoot look preview my-look --capture   # screenshot the look into preview.png
scoot look auto --light linen --dark afterglow --schedule 07:00/19:00   # switch by the clock
scoot look auto --light linen --dark afterglow --sun --latitude 51.5074 --longitude -0.1278   # switch at sunrise and sunset
scoot look auto --light linen --dark afterglow --follow-portal            # follow the desktop's light/dark setting
```

Global flags, on every command:

- `--json` prints the reply as JSON on stdout, notes on stderr (shapes
  under [Exit codes and JSON](#exit-codes-and-json)).
- `--state DIR` sets the state directory (default: `$SCOOT_LOOK_STATE`,
  then `$XDG_STATE_HOME/scoot`, then `~/.local/state/scoot`).
- `--socket PATH` sets the compositor socket (default: `$SCOOT_SOCKET`,
  then `$XDG_RUNTIME_DIR/scoot.sock`).

## Cycle and preview

`next` and `prev` step through the catalog in `list` order, wrapping at
either end. `random` picks a look other than the active one.
`Super+Shift+T` steps to the next look and `Super+Shift+P` opens the
[look picker](../scootlaunch/looks.md); neither works while the session
is locked. Each step applies like `apply`, with the same reloads and
rollback. A look that refuses to apply is skipped, and the step lands on
the next one that applies; skipped looks are reported through a desktop
notification, since a key press has no terminal.

`apply NAME --for SECONDS` (1 or more) previews a look and reverts
after the delay. A newer `apply` cancels the revert, so a preview never
undoes a newer choice; previews over previews revert one step each. The
timer survives closing the terminal and restarting the compositor.
`scoot look apply --keep` keeps the preview; `apply NAME --keep` applies
for good and cancels any pending preview; bare `--keep` with nothing
pending refuses.
If the revert itself fails (say the previous look was removed), the
preview stays and scoot posts a desktop notification saying why;
`scoot look current` reports it too until you apply another look or keep
the preview.

## Switch automatically

`scoot look auto` swaps between a light look and a dark look on its own.
It installs a systemd user unit that runs `scoot look apply` and exits;
there is no daemon. It needs a systemd user manager. Pick one trigger:

- `--schedule` swaps at two times of day.
- `--sun` swaps at sunrise and sunset for a place you give.
- `--follow-portal` swaps when the desktop's light/dark setting changes.

```sh
scoot look auto --light linen --dark afterglow --schedule 07:00/19:00
scoot look auto --light linen --dark afterglow --sun --latitude 51.5074 --longitude -0.1278
scoot look auto --light linen --dark afterglow --follow-portal
scoot look auto                # show what is installed
scoot look auto --off          # remove everything it created
```

Setting up one trigger removes the others. Both looks must exist when
you run `auto`. A look removed later makes that run fail; `systemctl
--user status scoot-look-auto.service` and `journalctl --user -u
scoot-look-auto` show why. Each setup applies the look due now, so the
screen matches at once.

A look you pick by hand stays until the next boundary, which applies
the due look again. A boundary does nothing when its look is already
active, and it cancels a pending `--for` preview.

### On a schedule

`--schedule LIGHT_FROM/DARK_FROM` takes two different times as `HH:MM`
(`00:00` to `23:59`, two digits each). `linen` applies from 07:00 to
19:00 and `afterglow` from 19:00 to 07:00; either window may cross
midnight. Times are local. On a daylight-saving day, a boundary in the
skipped hour does not fire and one in a repeated hour fires once. A
boundary missed while the machine was off or you were logged out runs
at the next start, applying the look due then.

### At sunrise and sunset

`--sun --latitude N --longitude E` applies `--light` while the Sun is up
at that place and `--dark` after it sets. Both coordinates are required,
in plain decimal degrees: latitude `-90` to `90` (north positive),
longitude `-180` to `180` (east positive), no `+`, exponent or `N`/`W`.
Write a negative longitude as `--longitude=-0.1278` or as a separate
word.

```sh
scoot look auto --light linen --dark afterglow --sun --latitude 40.7128 --longitude=-74.006
scoot look auto            # shows the place, the side due now and the next boundary
```

- The place comes only from these flags; nothing reads the Nix
  `nightlight.latitude`/`longitude`, a location service or the network.
  Pass the same numbers to both to turn them over together.
- Sunrise and sunset are the almanac times (the Sun's upper edge at the
  horizon, with refraction), within a minute of the US Naval
  Observatory's; your local hills are not modelled. Time zones and
  daylight saving do not move them.
- In polar day or night, the side stays put until the Sun next rises or
  sets.
- `scoot-look-auto.timer` runs daily at 00:05 and 30 seconds after
  login, and arms a one-shot `scoot-look-auto-next.timer` (in
  `$XDG_RUNTIME_DIR/systemd/user`) for the next boundary. A boundary
  missed while asleep is made up at the next run.

### Following the desktop setting

`--follow-portal` follows the dconf key
`/org/gnome/desktop/interface/color-scheme`, which GTK 4, libadwaita
and the portal read. `--light` must name a light look and `--dark` a
dark one.

- It compares polarity, not names: a hand-picked look stays while its
  polarity matches the setting. Applying a look of the other polarity
  writes `color-scheme` to match, so the setting follows. With `scoot
  look toolkit off` or `apply --no-toolkit` nothing writes the setting,
  so the next dconf write swaps back: change the desktop setting
  instead.
- `'prefer-dark'` is dark; `'prefer-light'` and `'default'` are light.
  Unset or anything else does nothing.
- It runs when `~/.config/dconf/user` changes (the default dconf
  profile only; another `DCONF_PROFILE` is not followed), and the
  directory need not exist yet. Most runs find nothing to do.
- It does not run at login: a change made while logged out is picked
  up at the next dconf write. Run `scoot look auto` with the same
  arguments to catch up.
- `dconf` must be on the user manager's `PATH`; otherwise runs fail
  with `no dconf on PATH`.

### Every trigger

- The service runs in the user manager's environment (`systemctl
  --user show-environment`), not your shell's. `dconf` must be on its
  `PATH` for the toolkit keys, and a schedule needs `date`.
  `SCOOT_LOOKS_DIR` is not carried over (`auto` warns when it is set).
- It runs in every login of that user, not only scoot sessions. Use
  `--off` if you also use another desktop.
- With Nix, the declared `programs.scoot.look` wins again only when you
  change it (the [`sync` rule](#scoot-look-sync)).
- Re-running with the same arguments changes nothing; new ones rewrite
  and restart the trigger. `--state DIR` moves the state it swaps.
- `--json` prints `enabled`, `trigger` (`schedule`, `sun` or `portal`),
  the two looks, the unit files written and replaced, and `apply_error`
  when the first swap failed; `sun` adds `latitude` and `longitude`.

Files go in `$XDG_CONFIG_HOME/systemd/user` (`~/.config/systemd/user`):
`scoot-look-auto.service` and either `scoot-look-auto.timer` or
`scoot-look-auto.path`, each starting with `# Managed by scoot look
auto`. A file of that name without the marker (a home-manager link, a
unit you wrote) is never overwritten or removed: `auto` refuses and
names it, and `--off` leaves it. The unit runs the `scoot` you ran it
with, through your profile link when there is one, so upgrades keep
working. If that path disappears, `scoot look auto` warns; rerun it
with the same arguments to repair the unit.

> **Symptom:** `no systemd user manager answers (...): `scoot look auto` runs
> as a user timer or path unit and needs one`.
> The session has no user manager (a container, a login without
> systemd). Nothing was written. Use `scoot look apply`, or your own
> scheduler.

> **Symptom:** `systemd cannot run an executable at a path containing `'`
> (/home/o'brien/.local/bin/scoot)`.
> systemd refuses `"`, `'`, `\` and `$` in a unit's program path. Nothing
> was written. Install or link `scoot` at a plain path, such as
> `~/.local/bin/scoot`, and run `scoot look auto` from there.

> **Symptom:** `.../scoot-look-auto.timer exists and was not written by
> `scoot look auto`` (or `.path`, or `.service`).
> Another file holds the name, often a home-manager link. Move it aside
> and run `auto` again.

> **Symptom:** `unknown look `NAME` (available: ...)`.
> `--light` or `--dark` names a look not in the catalog. Nothing was
> written; `scoot look list` shows the names.

> **Symptom:** `invalid --schedule time (want HH:MM, 00:00 to 23:59, two
> digits each): `7:5``.
> Write two digits each, such as `07:05`; use `00:00`, not `24:00`.

> **Symptom:** `invalid --latitude (want decimal degrees from -90 to 90, like
> 51.5074): `91``.
> Latitude comes first; a value past 90 usually means they are swapped.
> Nothing was written.

> **Symptom:** `XDG_RUNTIME_DIR is not set to an absolute path: --sun keeps
> its next-boundary timer there`.
> Run `auto` from a normal login session, not `su`, `sudo` or a
> container. Nothing was written.

> **Symptom:** `--sun` is on, but the look changes at the wrong time.
> `scoot look auto` prints the next boundary in UTC; compare it with an
> almanac. Swapped coordinates or a west longitude without its minus
> sign move the times by hours. `journalctl --user -u scoot-look-auto`
> logs one `sun:` line per run.

> **Symptom:** `` `afterglow` is a dark look: --follow-portal needs a light look there``.
> The names are the wrong way round (`scoot look list` shows each
> polarity). Nothing was written.

> **Symptom:** `--follow-portal` is on, but changing the desktop setting
> does nothing.
> Check `dconf read /org/gnome/desktop/interface/color-scheme` (nothing
> printed means unset), then `journalctl --user -u scoot-look-auto`,
> which logs one `follow-portal:` line per run. A desktop that keeps the
> setting outside dconf is not followed.

> **Symptom:** `auto` says on, but the look never changes.
> `scoot look auto` shows the trigger's state; if it is not `active`,
> run `scoot look auto` with the same arguments to start it again.

## Pick and apply

`list` shows the catalog, one row per look; `list --names` prints one
name per line, for scripts.

`apply NAME` renders the look, validates it, records the choice, and
reloads every running app's look: the compositor, every bar, and the
notification daemon, OSD, input method and night light. Apps that are
not running are skipped; with nothing running, the next session starts
on the new look. A font the look names that is not installed falls
back to the look's other families, then fontconfig's generic answer,
with a note.

The bar cannot start without a font, so a look that leaves it none is
refused. The message says which case it is:

- **No usable font file was found:** install or reinstall DejaVu Sans
  (`fonts-dejavu-core` on Debian and Ubuntu, `dejavu-sans-fonts` on
  Fedora, `dejavu-fonts` on openSUSE, `ttf-dejavu` on Arch), or on NixOS
  set `fonts.packages = [ pkgs.dejavu_fonts ];` and
  `fonts.fontDir.enable = true;`.
- **The bar cannot use a font file, which it names:** if the look brings
  that file, replace it, or remove its `[fonts.files]` entry to use an
  installed font. Otherwise uninstall it, then install or reinstall DejaVu
  Sans as above.

Then apply again.

`scoot look pick` (`Super+Shift+P`) opens [scootlaunch's look
picker](../scootlaunch/looks.md): a column per look with its wallpapers
under it, the focus previewed live, Enter to keep and Escape to put
back what was there. Without scootlaunch it picks through fuzzel. The
bar's `looks` module shows the active look and opens the catalog as a
popup ([modules](../scootbar/modules.md#looks)).

```sh
scoot look pick                 # choose in the look picker (fuzzel without scootlaunch)
scoot look list --names         # names in catalog order, for scripting
```

`pick` needs a live Wayland display and `scootlaunch` or `fuzzel` on
`PATH`. A cancel restores what you had and prints nothing
(`{"applied": null, "cancelled": true}` under `--json`); a kept choice
prints `applied: NAME`. Without a display (over ssh, after a
compositor restart) it fails instead of applying.

### Another look's wallpaper

`--wallpaper LOOK` wears another catalog look's wallpaper, keeping
everything else:

```sh
scoot look apply afterglow --wallpaper linen  # afterglow's colors, linen's picture
scoot look apply afterglow                    # still linen's: kept with afterglow
scoot look apply linen                        # linen starts on its own
scoot look apply afterglow --wallpaper own    # back to afterglow's own
```

| Value | Wears | Default |
|---|---|---|
| `LOOK` | that look's wallpaper: image, color, mode, fill and transition `position`; the applied look keeps its own `transition`, `duration-ms`, `feather` and `glow` | no flag: what the recorded look wears |
| `own` (or the look's own name) | the applied look's own wallpaper | |

The choice is recorded with the look (`scoot look current` shows it):
re-applying the same look, `sync`, a `--for` revert and a restart keep
it; any other look starts on its own wallpaper. A name not in the
catalog, or a look with no wallpaper, refuses before anything changes.
If the lending look later leaves the catalog, `sync` falls back to the
applied look's own wallpaper with a note.

> **Symptom:** `cannot apply afterglow: --wallpaper: no look named ...`.
> The name is not in the catalog: `scoot look list` shows the names.

A swap reports what reloaded, what was skipped, and every shadowed key
(a key in your own files that overrides the look). When the screen
disagrees with the reply, check `current`.

Nothing half-applies. An invalid look refuses before anything changes.
If an app refuses its reload, the swap rolls back to the previous look
and the reply names the refusal (`ROLLED BACK WITH ERRORS` if the
rollback also failed). The exception is the very first apply, which has
nothing to roll back to.

## What is live and what is next-launch

| Change | When it shows |
|---|---|
| Compositor ring colors and glow | Live, on apply; they cross-fade with the wallpaper (below) |
| Compositor background, ring width, corners, cursor | Live, on apply |
| Bar colors | Live, on apply; they cross-fade with the wallpaper (below) |
| Bar radius, opacity, fonts | Live, on apply |
| Wallpaper image or color | Live, through the look's own transition (`transition` in its `[wallpaper]`; `"none"` swaps at once). See [Transitions](../scootbg/transitions.md). |
| Dark mode, GTK theme, icons, cursor, app font (`color-scheme`, `gtk-theme`, `icon-theme`, `cursor-theme`, `cursor-size`, `font-name`) | Live, on apply (see below) |
| GTK `gtk.css` colors | Next launch: GTK 3 selection and libadwaita accent and surfaces follow; plain GTK 4 keeps its stock accent |
| Qt style variant and palette | Next launch; under the Adwaita style, QWidget apps keep Adwaita's fixed palette |
| Notification colors (mako, scootnotify) | Live, on apply (scootnotify keeps its cards) |
| OSD colors (the wob fallback; the bar's toast takes the look's surface live) | Live, on apply (the unit restarts) |
| Input-method candidate theme (fcitx5) | Live, on apply |
| Night-light temperature | Live, on apply (the unit restarts) |
| Launcher, picker and lock colors (`fuzzel.ini`, `swaylock`) | Next launch |
| Launcher panel and notification cards (`launch.toml`, `notify.toml`) | Next open of the panel; live for scootnotify |
| Running terminals | Keep their palette; new terminals use the look's |
| Cursor size in already-running apps | Next launch |
| Login screen (colors, background, font) | System build time, never live |

A swap never applies unsaved edits to your own config files: those
wait for your own `scoot msg reload` (or `scootbar msg reload`).

### The chrome fades with the wallpaper

On `scoot look apply`, `scoot msg look-apply` and `scoot look auto`,
the focus ring colors, the focused ring's glow and the bar's colors
fade from the old look to the new over the new look's wallpaper
transition, with the same duration and curve. A text or ring color that
flips between light and dark switches where it reads best instead of
passing through an unreadable gray.

- A look with `transition = "none"`, or no `[wallpaper]`, changes the
  chrome at once.
- The timing comes from the look you apply, even when your own
  `scoot.toml` replaces its wallpaper.
- `scoot msg reload` changes colors at once; if it picks up a different
  look, the ring fades but the bar does not.
- Only colors and the glow fade. Ring width, corners, the background,
  the cursor, bar radius, opacity, fonts and open bar popups change at
  once.
- Nothing keeps running after the fade.

To turn the transition off, set `transition = "none"` in the
`[wallpaper]` of a look you author. A `[wallpaper]` section in your own
`scoot.toml` replaces the look's whole wallpaper, so it cannot drop
only the transition.

## Third-party daemons

Each swap also renders configs for mako, wob, fcitx5 and night light
from the look and signals each daemon. A daemon that is not installed
or running is a note, never an error; a headless or `--private-look`
session signals none. On Nix this is wired for you. Without Nix:

- mako: add `include=~/.local/state/scoot/look/mako` ahead of your own
  keys in `mako/config`.
- wob: run `wob -c ~/.local/state/scoot/look/wob.ini`.
- fcitx5: link `~/.local/share/fcitx5/themes/scoot-look/theme.conf` at
  the fragment and keep `Theme=scoot-look` in `classicui.conf`.
- night light: read `temperature=` (Kelvin) from
  `<state>/look/nightlight` in your warmer's startup.

Your own settings win: mako and fcitx5 keys you set override the
fragment, an explicit night temperature beats the look's, and the OSD
timeout and day temperature stay yours. A theme target turned off
keeps the look away from that app.

## Files and flags

The choice is per-session state: `<state>/look.json` plus a `look` link
to the rendered look. Renders live in
`$XDG_CACHE_HOME/scoot/rendered/<name>-<hash>/`, keeping the active,
the previous and the four most recent. An unwritable state directory
refuses.

The rendered look holds `fuzzel.ini` and `swaylock` to layer over your
own configs. Don't pass either as the whole config (`fuzzel --config`,
`swaylock -C`): you would lose your own settings. Nix wires the merge
for the launcher, pickers and lock screen. Without Nix:

```sh
# Fuzzel: your config stays; the look's seven colors arrive as flags.
flags=$(awk '/^\[colors\]/{s=1;next} /^\[/{s=0} s&&/=/ {k=$0;sub(/=.*/,"",k);v=$0;sub(/[^=]*=/,"",v); if((k=="background"||k=="text"||k=="prompt"||k=="match"||k=="selection"||k=="selection-text"||k=="border") && v~/^[0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F]$/) printf " --"k"-color="v}' ~/.local/state/scoot/look/fuzzel.ini)
fuzzel $flags

# Swaylock: the look's lines first, your config after, as one file.
cat ~/.local/state/scoot/look/swaylock ~/.config/swaylock/config > "$XDG_RUNTIME_DIR/scoot-swaylock-config"
swaylock -C "$XDG_RUNTIME_DIR/scoot-swaylock-config"
```

(`~/.local/state/scoot` is the default state directory; `--state` and
`$SCOOT_LOOK_STATE` move it.)

A headless session keeps a private copy of the choice, so its swaps
never touch the desktop. `--tty` and `--nested` sessions share the
desktop's choice.

## Dark mode and the toolkit step

`apply` also sets the GTK and Qt theme, with no daemon. It writes these
dconf keys under `org.gnome.desktop.interface`: `color-scheme`
(`prefer-dark`/`prefer-light`), `gtk-theme` (`Adwaita-dark`/`Adwaita`),
`icon-theme`, `cursor-theme`, `cursor-size` and `font-name`. GTK 4 and
libadwaita follow through the portal; GTK 3 follows theme, icons,
cursor and font. It also owns these files under `~/.config`: the two
`gtk.css` files, the two `settings.ini` files, `qt6ct/qt6ct.conf` and
the fontconfig default.

It takes a key or file over on the first apply and afterwards changes
it only while it still holds what scoot last wrote. Files it did not
write (hand-made, or linked by home-manager) are left alone and named.
Without `dconf` you get a note, not a refusal.

Qt apps under the Adwaita style keep Adwaita's fixed palette; a style
that honors `custom_palette` takes the look's. Running Qt apps keep
their palette; new ones read the new one.

- `scoot look apply --no-toolkit` skips the step for one apply.
- `scoot look toolkit off` turns it off for good and restores each key
  scoot changed to its value before scoot's first write, unless someone
  changed it since (including the desktop's own light/dark toggle) or
  home-manager owns it. Files stay in place. `scoot look toolkit` shows
  the state.
- Headless and `--private-look` sessions never run it.

## Terminal (foot)

`apply` renders the look's `[terminal]` colors into a `foot.ini`
fragment, with `alpha` from `opacity.terminal`. New terminals follow
the look once your `foot.ini` includes it (one-time setup):

```ini title="foot.ini"
include=~/.local/state/scoot/look/foot.ini
```

Running terminals keep their colors until restarted. `validate` and
`build` check the fragment with foot's own parser; `build --out`
writes `foot.ini` beside the other fragments.

The fragment needs foot 1.26 or newer. With an older foot (Debian 13
ships 1.21.0) the apply writes the older `[colors]` form instead, with
a note.

## Helix, Neovim, btop and starship

Each shipped look carries `apps/helix.toml`, `apps/nvim.lua`,
`apps/btop.theme` and `apps/starship.toml`, copied into the rendered
look as written. On apply, running Helix and btop reload theirs
(`SIGUSR1` and `SIGUSR2`), Neovim recolors itself within about a
second, and starship picks it up at the next prompt.

These files must be regular files: a symlink inside the look directory
(the directory itself may be a link) refuses, naming it:

```text
refused: ~/.local/share/scoot/user-looks/afterglow/apps/helix.toml is a symlink
```

Copy the file into the look instead.

New editors follow the look once each file is wired (one-time setup):

- Helix: `~/.config/helix/themes/scoot-look.toml` →
  `~/.local/state/scoot/look/apps/helix.toml`, with `theme =
  "scoot-look"` in `config.toml`.
- Neovim: `~/.config/nvim/colors/scoot-look.lua` →
  `~/.local/state/scoot/look/apps/nvim.lua`; select it once with
  `:colorscheme scoot-look`.
- btop: `~/.config/btop/themes/scoot-look.theme` →
  `~/.local/state/scoot/look/apps/btop.theme`, with `color_theme =
  "scoot-look"` in `btop.conf`.
- starship: `STARSHIP_CONFIG` or `~/.config/starship.toml` →
  `~/.local/state/scoot/look/apps/starship.toml`.

Flags:

- `--no-helix` and `--no-btop` skip that app's reload for one apply.
- `--no-leaves` skips every daemon reload and your look targets'
  reload commands for one apply (as the picker's live preview does);
  files still render.
- Installed looks (someone else's) drop these files, since starship and
  Neovim configs can run code. `apply`, `build` and `validate` take
  `--trust` to keep them, printing each kept file first. Trust lasts one
  apply; the next sync, cycle or revert drops them again.

## One-time setup (no Nix)

A swap renders every fragment but wires none of them into your own
files. `scoot look wiring` checks each app against the live files and
prints the exact missing step, with real paths. It changes nothing.

```sh
scoot look wiring                  # every step, with the exact fix
scoot look wiring --json           # the same report as JSON
```

Each item is `wired`, `missing` (with the fix), `manual` (a command to
run: wob, night light, the fuzzel flags, the swaylock merge) or
`absent` (the look has nothing for that app). The steps:

- foot: add the printed `include=...` line to `foot.ini`.
- mako: add the printed `include=...` line to `mako/config`, then
  `makoctl reload`.
- wob: run the printed `wob -c ...` command.
- fcitx5: link the theme as printed and keep `Theme=scoot-look` in
  `classicui.conf`.
- Helix, Neovim, btop, starship: link the files as printed (above).
- fuzzel, swaylock: use the merges [above](#files-and-flags).
- night light: read the printed `temperature=` file in your warmer's
  startup.

It exits 0 once the report prints, even with missing items, and
refuses when no look has been applied yet.

## The Nix catalog

`programs.scoot.looks` lists the catalog (default: every shipped look;
add paths to your own look directories or [look packs](#look-packs)).
Each look renders at build time into `~/.local/share/scoot/looks/<name>`
and `~/.local/share/scoot/rendered/<name>`. `programs.scoot.look` is the
declared default (`afterglow` with the profile, `null` for none),
written to `~/.config/scoot/look-default`.

Each activation runs `scoot look sync`: with no state it starts on the
declared default; when the default changed, the declaration wins; when
the live choice left the catalog it falls back and says so; otherwise
it keeps the live choice. A null default removes the look, rolling back
like any swap.

`sync` runs the toolkit step too, but leaves alone the
`org.gnome.desktop.interface` keys your home-manager `dconf.settings`
sets. On a NixOS-module-only machine the catalog installs system-wide,
the default lands in `/etc/scoot/look-default`, and the session runs
`scoot look sync` at login.

### Look packs

A look pack is a directory whose subdirectories are looks, each with a
`look.toml`. Listed in `programs.scoot.looks`, it expands to one entry
per look, in directory-name order. A flake shares a pack as its
`lookPacks.<name>` output:

```nix title="flake.nix"
# the sharing flake
outputs = { self, ... }: {
  lookPacks.default = ./looks;   # ./looks/dusk/look.toml, ./looks/dawn/look.toml
};
```

```nix title="home.nix"
# your configuration
programs.scoot.looks = [
  "afterglow"
  inputs.friend.lookPacks.default
  ./my-looks/afterglow-green        # a single look directory still works
];
```

scoot's own flake exports its shipped looks as `lookPacks.shipped`.
`nix flake check` and `nix flake show` warn `unknown flake output
'lookPacks'`; that is expected.

A directory with a `look.toml` is one look; one without is a pack. Each
look's `name` (1 to 32 characters from `a-z`, `0-9` and `-`), not its
directory name, is its catalog name.

- Plain files and directories starting with `.` are skipped.
- A subdirectory without a `look.toml`, or a symlink, fails evaluation.
- A pack with no look fails.
- Two looks with one name fail when either comes from a pack (within a
  pack, against a shipped look or a path entry). Among plain entries,
  the first listed wins.

Pack looks install without `scoot look install`'s `--trust` review, so
a pack is as trusted as the flake input that supplies it: pin the
input. An entry is a path (`./looks`, `inputs.<name>.lookPacks.<pack>`)
or an absolute string (`"${inputs.friend}/looks"`). A derivation output
not yet built is built during evaluation, which fails where import from
derivation is disabled. An entry can also be an add-on look package
(`pkgs.scoot-look-evergreen`, from the overlay): evaluation fails with
nixpkgs' unfree refusal unless you allow it
([Add-on looks](../scoot/theming.md#add-on-looks)), and any other package
fails.

> **Symptom:** ``programs.scoot.looks: look name `twin` is declared twice
> with different sources: /nix/store/...-source/dup/one and
> /nix/store/...-source/dup/two (a look pack never shadows or is shadowed;
> rename one look's `name`)``.
> Rename one look's `name`, or drop an entry. Two third-party packs that
> share a name, or a third-party look named like a shipped one, cannot
> be combined: drop one or fork the pack.

> **Symptom:** ``programs.scoot.looks: look pack /nix/store/...-source:
> subdirectory `junk` is not a look (no look.toml)``.
> Remove the directory from the pack, or add its `look.toml`.

> **Symptom:** ``programs.scoot.looks: look pack /nix/store/...-source:
> `link` is a symlink (a pack holds look directories, not links to them)``.
> Replace the link with the directory it points to.

> **Symptom:** ``programs.scoot.looks: /nix/store/...-source is neither a
> look (no look.toml) nor a look pack (no subdirectory holds a look)``.
> Check that the flake input and the `lookPacks` name point where you
> meant.

### `scoot look sync`

`scoot look sync [--no-toolkit] [--json]` applies the rule above. It
reads the declared default (`~/.config/scoot/look-default`, else
`/etc/scoot/look-default`); with no file it does nothing and exits 0.
The first sync after an `apply` lets the declaration win. A refused
sync fails the home-manager switch; at login the session logs the
refusal and starts on the recorded choice instead.

`--no-toolkit` skips the dconf keys and toolkit files for that run.
Exit status: 0 synced (or nothing to do), 1 refused, 2 the invocation
was wrong.

Theme targets you turn off in Nix (`desktop.theme.targets`, such as
`cursor` and `fonts`) are listed in `look-nix-targets` beside the
default, and sync leaves those pieces out. A manual `apply` themes
everything until the next sync.

## Authoring

Start from a catalog look, then watch the directory while you edit it.
Your own looks live in `~/.local/share/scoot/user-looks/<name>/`.

```sh
scoot look new my-green --from afterglow  # writes user-looks/my-green/look.toml
scoot look new dusk --from-image dusk.jpg # a whole look from your wallpaper
scoot look watch ./my-green --no-toolkit  # validate and apply on every save
scoot look preview my-green --capture     # screenshot the look into preview.png
```

`new NAME --from BASE` writes a look with `extends = "BASE"`, inheriting
every token. `BASE` is a shipped, declared or user look, never an
installed one. A name already taken refuses, and nothing is written.
If `new` fails or is interrupted, nothing is left behind.

### From your own wallpaper

`new NAME --from-image PATH` builds a look from an image: the palette,
the sixteen terminal colors and the wallpaper, over a designed look's
fonts, bar and shape. By default it extends `afterglow` for a dark image
and `linen` for a light one. It needs `scootbg` (which decodes the
image) and cannot be combined with `--from`.

```sh
scoot look new dusk --from-image ~/Pictures/dusk.jpg          # polarity from the image
scoot look new dusk-light --from-image ~/Pictures/dusk.jpg --light
scoot look new dusk-glass --from-image ~/Pictures/dusk.jpg --base afterglow
scoot look new dusk-plain --from-image ~/Pictures/dusk.jpg --no-base
scoot look apply dusk
```

- `PATH`: a PNG, JPEG, GIF or WebP, at most 32 MiB, copied into the
  look and shown with `mode = "fill"`. Transparent pixels count as
  black; flatten the image first if that matters.
- `--dark`, `--light`: force the polarity (by default, a mostly light
  image gives a light look).
- `--base LOOK`: extend this look instead (a shipped, declared or user
  look). The new look keeps its fonts, bar shape, radii, opacity,
  effects, cursor, `[state]` ladder and module settings, and takes the
  image's polarity, palette, terminal colors and wallpaper. The base's
  other colors map onto the new palette by role. Opacity is raised only
  as far as needed for text to [read over any
  wallpaper](../reference/look-format.md#translucent-surfaces-over-any-wallpaper).
- `--no-base`: write a complete look with scoot's default fonts and
  shape. Cannot be combined with `--base`.
- `--json`: the generated palette, terminal colors and validation
  result as one document.

The colors favor where the wallpaper shows (the bar band and the edges
count more than the center windows cover). The accent is the most vivid
color that can be made readable; an image with no vivid color gets a
faint accent from its overall tint. The result passes every contrast
check `validate` applies, and the same image gives the same look on the
same scoot build. Edit it like any other look afterwards.

> **Symptom:** `warning: NAME: the image is busy behind the bar (local
> lightness spread 0.18, calm is under 0.06) and the bar is 90 % opaque`.
> The top of the image has fine detail where the translucent bar's text
> sits. The look is still valid. Pick or crop an image with a calmer top
> edge, or set `[opacity] bar = 1.0` in its `look.toml`.

> **Symptom:** ``scoot: `--from-image` needs `scootbg` (it decodes the
> image): install scootbg beside scoot or on PATH``.
> Install scootbg beside `scoot` or on `PATH`. Nothing was written.

`watch DIR` validates and applies the directory on every save until
interrupted, once per save. The watched directory wins over a catalog
look of the same name. An invalid save is refused with the file and
reason, and the last good look stays. `--no-toolkit` skips the toolkit
step per save; `--origin` sets how the directory validates (as for
`validate`).

`preview [NAME]` reports the look's `preview.png` (beside `look.toml`)
and whether it exists; with no name, the active look's. `--capture`
renders the look in a private headless session and writes the
screenshot (beside `look.toml`, or `--out FILE`), without touching your
session, home or cache. `--width`/`--height` size it (default
1600x1000); `--timeout` bounds the wait (default 60 seconds). Capture
runs on Linux only.

To write a look by hand, create a directory with a `look.toml` (see the
[format](../reference/look-format.md)), then run `scoot look validate
DIR` and `scoot look build DIR --out OUT`. `validate` checks contrast,
fonts (a missing family falls back with a note), the wallpaper, and the
bar fragment against the installed bar. It refuses a wallpaper file the
look names (its image, each variant's image, each `aspects` file, the
`[apps.scoot]` image) that is missing, not a regular file, or a symlink.
`validate NAME` checks a catalog look the same way, and `build DIR`
refuses what `validate DIR` refuses. `apply` does not: a look already
in your catalog keeps applying, and scootbg falls back to the base
image. Both take `--origin shipped|declared|user|installed`. The Nix
modules' build (`scoot-look build`) does not refuse either: it leaves a
missing `[apps.scoot]` image out with a warning.

## Sharing

Hand a look over as a tarball, or install one from a file or a git
repository.

```sh
scoot look export afterglow --out afterglow.tar # a tarball of the source look
scoot look install ./handed-over                # a directory or a tarball
scoot look install https://example.org/me/my-look   # a git repository
scoot look target add ./pack                    # review a pack of app targets
scoot look save my-tweak                        # your own files as a user look
```

`export NAME` writes a `.tar` of the look (`<name>.tar` unless `--out
FILE`), every file under one `<name>/` directory (symlinks skipped with
a note). It installs back unchanged.

`install PATH` takes a directory or tarball into
`~/.local/share/scoot/installed-looks/`. Only regular files of the
kinds a look uses (`look.toml`, `preview.png`, image wallpapers,
`fonts/*.ttf|otf`, the `apps/` files, `LICENSE*`, `COPYING*`,
`README.md`) are accepted, the file count and size are capped, and
`license` is required. An installed look cannot take the name of a
shipped, declared or user look, and can be applied but not extended.
It refuses a look whose wallpaper files `validate` refuses, and leaves
nothing behind.
Its `apps/` files drop unless `--trust` keeps them. A wallpaper given
by URL is fetched and checked against its `sha256` now, so a later
swap needs no network.

### Install from git

`install GIT-URL` clones a repository and installs the look at its
root, with the same checks and `--trust` rule as a directory.

```sh
scoot look install https://example.org/me/my-look
scoot look install ssh://git@example.org/me/my-look.git --trust
```

The argument alone decides whether it is a URL or a path:

- A word starting with `/`, `./` or `../` is a path.
- Otherwise, a word containing `://` is a URL. Only `https://` and
  `ssh://` install; `http://`, `git://`, `file://` and the rest refuse.
- Otherwise, `host:path` shorthand refuses; use `ssh://git@host/path`.
- Anything else is a path.

A URL has no query, fragment, password or IPv6 host; `https://` takes
no user name and `ssh://` a bare one (`git@`). The default branch's
latest commit installs; there is no branch or tag choice.

- `git` 2.32 or later must be on `PATH`.
- Nothing from the repository runs: no hooks, filters, LFS, submodules
  or symlinks. More than 64 files, a file over its cap, or a path no
  look uses refuses.
- Your git config and credential helpers are not used, so `https://`
  is anonymous and redirects are not followed. ssh uses your keys,
  agent and `Host` blocks but never prompts, and never forwards your
  agent.
- The clone stops after 120 seconds or 256 MiB.

The repository root is the look directory, so a `.gitignore`,
`.gitattributes`, `.gitmodules` or `.github/` there refuses the
install. Remove them, or install a tarball made with `scoot look
export`.

> **Symptom:** ``cannot install from a git URL: no `git` on PATH``.
> Install git, or clone the repository yourself, remove its `.git`
> directory, and run `scoot look install DIRECTORY`.

> **Symptom:** ``refused: `git@example.com` is a git remote shorthand``,
> or ``refused: `http://` is not installable``.
> Spell the first as `ssh://git@host/path`; use the `https://` URL for
> the second.

> **Symptom:** `git failed ... Host key verification failed` or
> `Permission denied (publickey)` on an `ssh://` URL.
> Connect once with `ssh git@host` to accept the host key, and load your
> key into your agent (`SSH_AUTH_SOCK`).

> **Symptom:** `git failed ... terminal prompts disabled` or `Repository
> not found` on a private `https://` repository.
> `https://` installs are anonymous. Use the `ssh://` URL.

> **Symptom:** `git failed ... The requested URL returned error: 301`.
> Redirects are not followed. Use the URL the host now serves.

> **Symptom:** `git 2.30 is too old` or `cannot tell which git this is`.
> Install git 2.32 or later, or clone it yourself and install the
> directory.

> **Symptom:** `refused: .gitignore is not a file a look uses`.
> Ask the author to remove extra files from the root, or install a
> tarball made with `scoot look export`.

`target add PATH` adds a pack of app targets (templates that theme apps
scoot has no renderer for) to your own `look-targets/`. See [Look
targets](../reference/look-targets.md#add-a-pack).

`save NAME` saves your own appearance and color settings (the
compositor's `[appearance]` and `[wallpaper]`, the bar's `[colors]`) as
a user look extending the active look (apply one first). Ring colors
you set (`focus_ring_active_color`, `focus_ring_inactive_color`) save
exactly, alpha included, so the active look's calmer ring and faint window
edge don't replace them. A color with alpha is saved for the ring alone,
not as the look's `focus` or `border`.

A look that extends the saved one keeps those ring colors even if it sets
`palette.focus` or `palette.border`. To change them, set
`"appearance.focus_ring_active_color"` or its `inactive` twin under
`[apps.scoot]`.

## Exit codes and JSON

Exit status: 0 the command ran (`wiring` even with missing items), 1
the run failed (an unknown look, a refused value or reload, `toolkit`
with no applied look, bare `--keep` with no pending preview), 2 the
invocation was wrong (an unknown command, flag or value).

Every command takes `--json`: the reply as JSON on stdout, notes on
stderr.

| Command | `--json` document |
|---|---|
| `list` | `{"looks": [{`name`, `title`, `polarity`, `origin`, `source`}], "shadowed": [{`name`, `source`}], "notes": [...]}` (`--names`: a bare array of names) |
| `current` | `{"active": {`name`, `rendered`, `generation`, `chosen_by`, `toolkit`, `wallpaper`} or null, "link": ..., "consistent": ..., "shadowed": [...], "notes": [...]}` |
| `show` | the merged tokens (`palette`, `terminal`, `fonts`, `opacity`, `shape`, `cursor`, `wallpaper`, `icons`, `night`, `extends`) plus `contrast`, `warnings` and `refusals` |
| `validate` | `{"target": ..., "valid": ..., "errors": [...], "warnings": [...], "notes": [...]}` |
| `build` | `{"source": ..., "name": ..., "out": ..., "warnings": [...], "notes": [...]}` |
| `apply`, `next`, `prev`, `random`, `sync` | `{"applied": ..., "wallpaper": LOOK or null, "rendered": ..., "generation": ..., "reloaded": [...], "skipped": [...], "shadowed": [...], "invalid": [...], "preview": {`revert_to`, `revert_wallpaper`, `from_generation`} or null, "notes": [...]}` (a refusal prints `{"target", "applied": false, "error", "rolled_back_to", "rollback_errors"}` instead; `sync` adds `"target"` and `"removed"`) |
| `pick` | through the look picker: `{"applied": NAME, "wallpaper": LOOK or null}`, or `{"applied": null, "cancelled": true}` on Esc; through fuzzel: the apply document above, or the same cancel |
| `toolkit` | `{"toolkit": ..., "color_scheme": ..., "keys": {...}}` |
| `new` | `{"created": ..., "name": ..., "extends": ..., "valid": ..., "errors": [...], "warnings": [...], "notes": [...]}` |
| `watch` | one document per save: `{"applied": ..., "generation": ..., "rendered": ..., "reloaded": [...], "skipped": [...], "shadowed": [...], "invalid": [...], "notes": [...]}` (a refused save prints `{"applied": null, "error": ...}`) |
| `preview` | `{"name": ..., "preview": ..., "exists": ...}` (with `--capture`: `{"name", "preview", "width", "height", "bytes"}`) |
| `install` | `{"installed": ..., "dir": ..., "dropped": [...], "kept": [...], "fetched": ... or null, "notes": [...]}` |
| `target add` | `{"added": ..., "targets": [{`name`, `output`, `reload` ({`argv`, `timeout_secs`} or null), `template_file`, `template`}], "notes": [...]}` (`added` is false without `--trust`, which exits 1 after printing the review) |
| `export` | `{"exported": ..., "tarball": ..., "files": [...], "notes": [...]}` |
| `save` | `{"saved": ..., "dir": ..., "extends": ..., "tokens": [...], "notes": [...]}` |
| `auto` | `{"enabled": ..., "trigger": "schedule"\|"sun"\|"portal", "light": ..., "dark": ..., "active": ..., "exe": ..., "exe_exists": ..., "timer": {`active`, `enabled`, `next`}}` plus `light_from`, `dark_from` and `due` (schedule), or `latitude`, `longitude`, `due`, `next_change` ({`kind` (`sunrise`\|`sunset`), `at_utc`, `unix`} or null) and `next_timer` ({`active`, `next`} or null) (sun), or `watch` and `color_scheme` (portal); off: `{"enabled": false}`; installing prints the `apply` document when a swap was needed, then `{"enabled": true, ..., "wrote": [...], "unit_dir": ..., "apply_error": null or the swap's error}`; `--off`: `{"enabled": false, "removed": [...], "next_timer_removed": ..., "left": [...], "manager_skipped": ...}` |
| `wiring` | `{"active": {`name`, `rendered`, `generation`}, "items": [{`app`, `status`, `detail`}], "notes": [...]}` (`status` is `wired`, `missing`, `manual` or `absent`) |

`--from-compositor` and `--only-if-generation` are internal (the
compositor and timed-preview reverts pass them); you never need them.

> **Symptom:** `apply` answers applied and nothing changes.
> A key in your own files shadows the look. `scoot look current` names
> each one; remove or change yours.

> **Symptom:** `apply` refuses with `the compositor predates scoot look:
> update scoot and restart the session`.
> Update scoot and restart the session; the swap rolled back.

> **Symptom:** `apply` refuses with `the running bar predates the
> look-scoped reload: restart it`.
> Restart the bar and apply again.
