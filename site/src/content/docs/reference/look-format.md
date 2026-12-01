---
title: Look format reference
description: "The look.toml schema v1: tokens, defaults, validation and rendered fragments."
---

A look is a directory of plain files. `look.toml` holds the tokens.
`validate` and `build` read that directory with the `scoot-look`
binary. No step needs Nix: a plain binary install renders the sources
with the same binary a Nix install uses at build time.

## A look is a directory

A source look is what an author writes:

```sh
ls ~/.local/share/scoot/user-looks/dusk/
# look.toml  wallpaper.png  fonts/  preview.png  apps/
```

A rendered look is the output of a build: `scoot.toml`, `bar.toml`,
`launch.toml`, `notify.toml`, `greet.toml`,
`gtk/gtk-3.0.css`, `gtk/gtk-4.0.css`, `qt/scoot-look.conf`,
`foot.ini` (only when the look has `[terminal]`), `fuzzel.ini`,
`swaylock`, `render.json`, the
daemon leaves (`mako`, `wob.ini`, `fcitx5/theme.conf`, `nightlight` when
the look names a temperature) and the terminal static leaves
(`apps/helix.toml`, `apps/nvim.lua`, `apps/btop.theme`,
`apps/starship.toml`, each only when the look carries it). A rendered
look is never edited and never a source for anything. A source look and
a rendered look never share a path.

The catalog is the union of the source directories, in fixed order:
user looks, installed looks, home-manager, system, shipped. Origin
is by directory. Installed looks (someone else's) apply but never
serve as an `extends` base. A name that exists twice resolves to the
earliest in the order, and `list` marks the shadowed one.

## look.toml

`schema` is `1`. `name` matches the directory name. Every other
token is optional in one file and required after `extends`
resolves: a child with `extends = "base"` writes only its
overrides.

```toml
schema = 1
name = "dusk"
title = "Dusk"
description = "Slate navy."
polarity = "dark"
license = "MIT"

[palette]
background = "#2B3648"
foreground = "#F6EEDC"
dim = "#9C8B95"
accent = "#FFA45C"
urgent = "#E87F6A"

[fonts]
ui = "DroidSansM Nerd Font Propo"
sans = "DejaVu Sans"
mono = "FiraCode Nerd Font"
size = 10

[shape]
radius = 14
ring-width = 2

[cursor]
theme = "Mocu"
size = 24
accent = "#FF9A49"

[wallpaper]
color = "#2B3648"
```

| Section | Keys (type, default) |
|---|---|
| `palette` | Thirteen `#rrggbb` roles. Required: `background`, `foreground`, `dim`, `accent`, `urgent`. Defaults: `surface` = `background`; `hover` = `accent`; `focus` = `accent`; `border` = `dim`; `accent-fg` = `background`; `selection` = `accent`; `selection-text` = `accent-fg`; `match` = `hover`. |
| `terminal` | `colors`: exactly 16 `#rrggbb` hues, hand-placed. No table means no foot fragment, never a synthesized palette. Renders the themed fragment (`[main]` `initial-color-theme` plus `[colors-dark]`/`[colors-light]`, each with the look's `background` and `foreground` and the 16 hues; needs foot 1.26+); against an older foot the apply renders the legacy `[colors]` fragment instead, with a note. |
| `fonts` | `ui`, `sans`, `mono`: family names. `size`: points, desktop text. `popup-size`: default = `size`. `app-size`: default = `12`. `terminal-size`: default = `size`. Sizes convert to pixels as `clamp(1, 256, (pt * 4 + 1) / 3)`. `ui-weight`: 100 to 900, the weight of the bar's and the launcher's text (400 regular, 500 medium, 600 semibold); unset renders no key and the text is regular. It renders as the bar's `bar.font-weight` and the launcher's `font-weight`; the notification cards keep a regular body under their `title.weight`. Each app draws the family's nearest face: a variable font at the exact weight, else the static file named for the weight (`Inter-Medium.otf`), else the nearest weight it has, never a refusal. Afterglow (the default), Linen, Frostline, Hearth and Graphite set 500; Matte Ink, Nocturne and Sumi leave it unset. A named family that is not installed falls back with a note (the look's other families first, then fontconfig's generic answer); only a box with no usable font file at all refuses. |
| `fonts.files` | Bundled files in `fonts/`: `ui`, `sans` or `mono` to a `.ttf` or `.otf` path. License required. A bundled face wins over the fallback chain for its key. |
| `fonts.nix` | Nixpkgs attribute paths: `ui`, `sans` or `mono` to one to eight `Name.segment` paths. Resolved only with `lib.attrByPath` against `pkgs`. Nix-only; a non-Nix box resolves families with `fc-match`. |
| `opacity` | `bar`, `popups`, `terminal`: 0.0 to 1.0, each default 1.0. |
| `shape` | `radius`: 0 to 64, default 0. `ring-width`: 0 to 64, required. `ring-inactive-width`: default = `ring-width`. `ring-tint`: 0.0 to 1.0, how far the focused ring's hue turns toward its window's app hue, lightness and chroma kept (scoot's `focus_ring_app_tint`); unset renders no key. `ring-glow`: 0.0 to 1.0, a soft glow of the focused ring's color around its window, in the gaps (scoot's `focus_ring_glow`); unset renders no key (no glow). No `gap` in v1: gap is layout, not presentation (scoot's `[layout] gap`, which the bar and the notification stack follow). |
| `effects` | Depth and motion tokens, all optional and unset by default. `shadow`: `none`, `soft`, `deep` or `glow`. `fill`: `solid` or `gradient`. `motion`: `none`, `ease-out` or `spring`. `motion-duration-ms`: 0 to 1000. `motion-bounce`: 0.0 to 1.0. `scootnotify`, `scootlaunch` and `scootbar` read them. `backdrop`: `none` or `frosted`; `backdrop-tint`: 0.0 to 1.0; `backdrop-blur`: 0 to 64: the frosted backdrop, which `scootnotify` alone reads ([Frosted backdrop](../scootnotify/configure.md#frosted-backdrop)). A look that sets none renders exactly the fragments it did before. See [notification depth](../scootnotify/configure.md#depth) and [motion](../scootnotify/configure.md#motion), the [launcher's](../scootlaunch/panel.md#depth-and-motion), and the [bar's](../scootbar/configure.md#shape-opacity-and-depth). To set them for every look without editing one, use the `[effects]`, `[card]` and `[title]` tables of `notify.toml` and `launch.toml` ([notifier](../scootnotify/configure.md#effects-over-any-look), [launcher](../scootlaunch/panel.md#effects-over-any-look)), and the `[effects]` table of `bar.toml` (the [bar's own](../scootbar/configure.md#effects-over-any-look)). |
| `state` | The state ladder, optional: popup row fills, the frame's hairline and a lit top edge, each a color role at an alpha. Absent: nothing changes. See [State ladder](#state-ladder). |
| `cursor` | `theme`: name, required. `size`: 4 to 256, default 24. `accent`: `#rrggbb` or `"none"`, default = `focus`. `body`: optional `#rrggbb`; a look leaves it alone unless set. |
| `wallpaper` | One unit, never merged per key: `image` or `color`, never both. `image` is a path inside the look dir, or `https://` plus a required 64-hex `sha256`. `mode`: `fill`, `fit`, `stretch`, `center` or `tile` (image only; a color wallpaper carries no `mode` or `fill`). `fill`: default = `background`. `transition`: `none`, `fade`, `wipe`, `grow`, `bloom`, `curtain`, `dawn` or `dusk` (default `none`; see [Transitions](../scootbg/transitions.md)). With a `transition` that animates only: `duration-ms`, 0 to 60000 (default 500); `position`, `"X,Y"` fractions where a bloom or grow opens, for a look's own wallpaper its subject (the lab's export writes it from the scene); `feather`, a wipe's or grow's soft edge in pixels, 0 to 8192 (default 3 % of the shorter side; 0 is hard); `glow`, `#rrggbb` lit in the soft front, by convention the accent. The shipped looks bloom (afterglow, hearth, frostline, nocturne, sumi), drop a curtain (linen, matte-ink) or grow (graphite). |
| `icons` | `theme`: name. Default `Adwaita`. |
| `night` | `temperature`: 1000 to 10000. |
| `targets.<name>` | Overrides for your own look target of that name: quoted `palette.*` and `terminal.color0` to `terminal.color15` keys set to `#rrggbb`, `fonts.ui`/`fonts.sans`/`fonts.mono` set to a font family, and the four font sizes set to a number from 4 to 192; nothing else. Ignored when you have no such target. See [Look targets](./look-targets.md#overrides-from-a-look). |
| `apps.<app>` | Per-app overrides. Each key is the app's own dotted config key, quoted. Only allowlisted keys parse, and each key's value is checked against its kind (see below). Anything else refuses by name. `name` must match the look directory name. |

```toml
[apps.scootbar]
"workspaces.inactive-color" = "#B595AD"
```

### Per-app override keys and values

`scoot` takes its appearance, cursor and wallpaper keys, plus
per-output and per-workspace wallpaper overrides of the form
`wallpaper.output.<name>.<leaf>`,
`wallpaper.workspace.<name>.<leaf>` and
`wallpaper.output.<name>.workspace.<name>.<leaf>`, where `<leaf>`
is one of `color`, `mode`, `fill`, `transition`.
Only one `.workspace.` layer parses: a second one under a
`wallpaper.workspace.` prefix refuses.
Output and workspace names hold 1 to 64 ASCII letters, digits,
spaces and `_.+-`. Anything else in the suffix refuses, as does any
key with a newline, `=`, `[` or quote. The renderer also quotes every
key. No override names an `image`: only the top-level
`wallpaper.image`, resolved to an absolute path at build time, does.
Per-output and per-workspace images belong in the user's own file.

`scootbar` takes its six colors, bar style and per-module visual
keys, plus `bar.shadow`, `bar.fill`, `bar.motion`, `bar.motion-duration-ms`
and `bar.motion-bounce` (the `[effects]` tokens, per app). The bar's
`font` and `fallback-fonts` are not overrides: scootbar reads file
paths there, so only the tool's resolved `--ui-font-file` supplies
them, and a fragment without one carries neither key.
`scootnotify`, `scootlaunch` and `scootgreet` take the thirteen
color roles plus face, size, opacity and radius. `scootnotify`,
`scootlaunch` and `scootbar` also take `shadow` and `fill` (`scootbar` as
`bar.shadow` and `bar.fill`; the `[effects]` values, per app).
`scootnotify`, `scootlaunch` and `scootbar` also take `motion`, `motion-duration-ms`
and `motion-bounce` (`scootbar` as `bar.motion`, `bar.motion-duration-ms`
and `bar.motion-bounce`). `scootnotify` alone
takes `card.enter`, `card.exit`, `card.mark`, `card.shape`,
`card.app-accent`, `title.weight`, `title.spacing`, `backdrop`,
`backdrop-tint` and `backdrop-blur`, and `scootlaunch`
alone takes `app-accent`; the others refuse what they do not read, since they would report an unknown key on every
load.

Every allowlisted key has a value kind, checked at parse. No key's
value gets only a length check.

| Key | Value |
|---|---|
| color keys (`appearance.*_color`, `colors.*`, `wallpaper.color`, `wallpaper.fill`, `workspaces.*-color`) | exactly `#rrggbb` |
| `appearance.focus_ring_width`, `appearance.focus_ring_inactive_width`, `appearance.corner_radius` | whole number, 0 to 64 |
| `appearance.focus_ring_app_tint`, `appearance.focus_ring_glow` | number, 0.0 to 1.0 |
| `appearance.cursor_size` | whole number, 4 to 256 |
| `appearance.cursor_theme`, shell `font` | identifier (see Values) |
| `wallpaper.image` | relative image path (see below); never a URL; never an override leaf |
| `wallpaper.mode` and its leaves | `fill`, `fit`, `stretch`, `center` or `tile` |
| `wallpaper.transition` and its leaves | `none`, `fade`, `wipe`, `grow`, `bloom`, `curtain`, `dawn` or `dusk` |
| `wallpaper.duration-ms`, `wallpaper.feather` | digits as a string, 0 to 60000 and 0 to 8192; no override leaf |
| `wallpaper.position` | `"X,Y"`, two fractions 0 to 1; no override leaf |
| `wallpaper.glow` | exactly `#rrggbb`; no override leaf |
| `bar.radius`, `bar.popup-radius` | whole number, 0 to 512 at parse; `bar.radius` renders clamped to half the default bar height (14) |
| `bar.opacity`, shell `opacity` | number, 0 to 1 |
| `bar.shadow` | `none`, `soft`, `deep` or `glow` |
| `bar.fill` | `solid` or `gradient` |
| `bar.shape` | `span`, `islands` or `island` |
| `bar.chrome` | `none`, `chips` or `separators` |
| `bar.motion` | `none`, `ease-out` or `spring` |
| `bar.motion-duration-ms` | whole number, 0 to 1000 |
| `bar.motion-bounce` | number, 0 to 1 |
| `bar.font-size`, shell `font-size` | whole number, 1 to 256 |
| `bar.font-weight`, `scootlaunch` `font-weight` | whole number, 100 to 900 |
| `bar.padding`, `bar.spacing`, `bar.separator` | whole number, 0 to 1024 |
| `workspaces.item-gap` | whole number, 0 to 1024 |
| `workspaces.display` | `numbers` or `dots` |
| `workspaces.pill-shape` | `rect`, `pill`, `circle`, `square` or `underline` |
| `window-title.icon` | glyph string (see Values) |
| shell `radius` | whole number, 0 to 64 |
| `scootnotify`, `scootlaunch` `shadow` | `none`, `soft`, `deep` or `glow` |
| `scootnotify`, `scootlaunch` `fill` | `solid` or `gradient` |
| `scootnotify`, `scootlaunch`, `scootbar` `motion` | `none`, `ease-out` or `spring` |
| `scootnotify`, `scootlaunch`, `scootbar` `motion-duration-ms` | whole number, 0 to 1000 |
| `scootnotify`, `scootlaunch`, `scootbar` `motion-bounce` | number, 0 to 1 |
| `scootnotify` `card.enter`, `card.exit` | `slide`, `fade`, `scale` or `drop` |
| `scootnotify` `card.mark` | `none`, `stripe`, `dot` or `badge` |
| `scootnotify` `card.shape` | `rounded` or `pill` |
| `scootnotify` `card.app-accent` | `true` (default) or `false` |
| `scootlaunch` `app-accent` | `true` (default) or `false` |
| `scootnotify` `title.weight` | whole number, 100 to 900 |
| `scootnotify` `title.spacing` | whole number, -2 to 8 |
| `scootnotify` `backdrop` | `none` or `frosted` |
| `scootnotify` `backdrop-tint` | number, 0 to 1 |
| `scootnotify` `backdrop-blur` | whole number, 0 to 64 |

A URL wallpaper cannot be overridden per app: its `sha256` pin has
no place in an override, so per-app `image` values refuse URLs.

## State ladder

`[state]` makes every interactive state a color at an alpha over the
surface, instead of a separate hand-picked color. Today only scootbar's
popups and tooltips read it. A look without the table renders exactly
the fragments it did before. An empty `[state]` table turns the ladder
on with every default:

```toml
[state]
```

Each key is an inline table `{ role, alpha }`. `alpha` is required, 0.0
to 1.0. `role` is `foreground`, `accent`, `white` or `black`. Leave it
out to get the default role for that key.

| Key | What it paints | Default |
|---|---|---|
| `hover` | a hovered or keyboard-cursor row | `{ role = "foreground", alpha = 0.08 }` |
| `pressed` | a row while the button is held over it | `{ role = "foreground", alpha = 0.22 }` |
| `selected` | a list's current choice | `{ role = "foreground", alpha = 0.18 }` |
| `hairline` | the one-pixel frame | `{ role = "foreground", alpha = 0.10 }` |
| `highlight` | a one-pixel lit row inside the frame's top, fading out across the corners | `{ role = "white", alpha = 0.06 }` |

```toml
[state]
hover = { alpha = 0.06 }
selected = { role = "accent", alpha = 0.25 }
hairline = { alpha = 0.14 }
highlight = { alpha = 0.10 }
```

Each step renders as a tint, `#rrggbbaa`: the role's color with `alpha`
rounded to 1/255 as the last byte. The bar blends the tint over whatever
the popup drew under it, so a hovered row moves toward the role's color
on a solid fill, on each row of a `gradient` fill and on a translucent
popup alike, and the lit edge is lighter than the row under it. The
role's color comes from the colors the bar uses: an `[apps.scootbar]`
override of `colors.foreground` or `colors.accent` replaces the look's.
Under `extends`, each key a child sets replaces the base's whole
`{ role, alpha }`. Keys the child leaves out keep the base's value.

The five tints are set only through `[state]`. An `[apps.scootbar]`
override of `colors.state-hover`, `colors.state-pressed`,
`colors.state-selected`, `colors.hairline` or `colors.highlight` refuses
and names `[state]`, so every tint a look renders is one the contrast
check measured. Your own `bar.toml` can still set them
([popup and tooltip states](../scootbar/configure.md#popup-and-tooltip-states)).

On a translucent popup (`opacity.bar` below 1) each tint is one more
layer on the fill: a frame or lit-edge pixel ends at the fill's alpha
plus the tint's share of the rest, `op + alpha × (1 − op)`, so it is
never less opaque than the fill and never opaque unless the tint is.

Reload: `scoot look apply` re-renders `bar.toml`, and the bar uses the
new colors for the next popup or tooltip it draws.

> **Symptom:** a `[state]` key refuses with
> `invalid type: floating point`. Write the inline table,
> `hover = { alpha = 0.08 }`, not a bare number.

> **Symptom:** `validate` refuses `apps.scootbar[colors.hairline]` (or
> another state tint) with "set it with the look's `[state]` table".
> Move it into `[state]` as a role and alpha:
> `hairline = { alpha = 0.14 }`.

> **Symptom:** the lit edge is invisible on a light look. White at 6 %
> over a near-white background changes almost nothing. Raise it
> (`highlight = { alpha = 0.6 }`), or use `role = "black"` at a low
> alpha for a shaded edge.

## extends

`extends` names a source look. Every token inherits; `[apps.*]`
and the font carriers merge per key; `[wallpaper]` swaps as one
unit. Resolution refuses unknown names, cycles, chains deeper than
8, and an installed base. A rendered look has no `extends`.

## Values

Every string is bounded, because look strings land in line-based
app configs where some keys run code. Names (`name`, `extends`):
`[a-z0-9-]{1,32}`, and `name` must match the look directory name.
Identifiers (font families, theme names):
ASCII letters, digits, space and `-_.+`, 1 to 64 bytes, starting
with a letter or digit, so never `.` or `..`. ASCII-only in v1:
a look that needs a non-Latin family name carries the file in
`fonts.files`. Display text (`title` to 64 bytes, `description`,
`credits`, `license` to 200): no control characters and no `=`,
`[`, `]`, `"` or `\`. Glyph strings (such as
`window-title.icon`): 1 to 8 characters, no
control, format or ASCII punctuation characters. Paths: relative,
normalized (no `.`, `..`, `//` or trailing `/`), no leading `/`;
the file must sit inside the look dir. `preview`, when set, is
exactly `preview.png`. A look bundling files in `fonts/` names
their `license`, whatever its origin.
NUL refuses everywhere. The whole file caps at 64 KiB.

Wallpaper URLs take `https://` only, to 2048 bytes: printable
ASCII with no spaces or control characters, and never `?`, `#`
or `%`. The host is a DNS name with a dot: no userinfo, IP
literal (dotted, decimal, octal, hex or IPv6), port,
`localhost` or local name. The host lowercases and strips one
trailing dot before those checks. A public name can still resolve
to a private address, so someone else's look fetches at install
time, never at swap time. A URL wallpaper requires a `sha256`
pin of exactly 64 hex digits.

## Contrast

Four pairs refuse below their bar: foreground on background at
4.5, accent fill text on accent at 4.5, accent on background at
3.0, focus on background at 3.0. Four more pairs report only: `dim`
on background at 3.0, `urgent` on background at 3.0, `dim` on
`surface` at 4.5, and `border` on background at 3.0. A warning
names the pair and the ratio to two decimals. Bars compare on the
unrounded value, so a warning always means below the bar (ratios print
truncated to two decimals, so a failing pair never prints as its bar).

`dim` on `surface` is the text bar for the notification card's
app-name line and the launcher's secondary text, both of which
draw `dim` over `surface` (which defaults to `background`). With
`effects.fill = "gradient"` the card's fill shifts across its
height, so the check measures `dim` against the worse of the
gradient's two stops. A look-level `effects.fill` is what the
check reads; a per-app `fill` override is not checked.

`border` on background is the inactive focus ring (the compositor's
`focus_ring_inactive_color`), an outline that should read at
3.0 so an unfocused window has a visible edge.

A look with [`[state]`](#state-ladder) adds four refusing pairs, one for
each label a popup draws on a state fill: `foreground` on
`state-hover` and on `state-pressed` at 4.5, and `accent` (the selected
row's label) on `state-selected` and on `state-pressed` at 3.0. Each
tint is measured blended over the popup's fill in the bar's own colors
(an `[apps.scootbar]` override of `colors.background`,
`colors.foreground`, `colors.accent` or `bar.fill` included): the
background, or with a `gradient` fill whichever of its two stops the
pair reads worse on. The hairline and the lit edge are not text and
outline no control, so they are not measured.

### Translucent surfaces over any wallpaper

A translucent bar, terminal or popup (`[opacity]` below 1.0, or an
`[apps.scootbar]` `"bar.opacity"` override) shows whatever wallpaper is
under it, including a photo set later with `scootbg set`. Its text is
measured against the worst wallpaper there is: the fill at its opacity
over white, over black, or over the gray that brings it closest to the
ink. The pairs:

| Pair | Bar | Shipped looks | Installed, declared and user looks |
|---|---|---|---|
| `foreground/bar over any wallpaper` | 4.5 | refused | warning |
| `dim/bar over any wallpaper` | 3.0 | warning | warning |
| `inactive workspace/bar over any wallpaper` (when `workspaces.inactive-color` is set) | 3.0 | warning | warning |
| `foreground/terminal over any wallpaper` | 4.5 | refused | warning |
| `foreground/popup over any wallpaper` | 4.5 | refused | warning |
| `dim/popup over any wallpaper` | 4.5 | warning | warning |

So `scoot look apply`, `install` and `sync` never refuse an installed or
declared look for these pairs; they print the warning and apply it.

The bar's colors include its `[apps.scootbar]` overrides and its
`gradient` fill (the worse stop). An opaque surface adds no pairs: the
pairs above already cover it.

Each message names the least opacity that passes, in the key the surface
draws from (`[opacity] bar`, `[apps.scootbar] "bar.opacity"`,
`[opacity] popups` or `[opacity] terminal`). When no opacity is enough,
it says to move the text color further from the fill. For example,
afterglow's bar at 0.8 holds `foreground` at 8.41 and `dim` at 3.03 over
white; frostline's at 0.68 holds them at 5.45 and 3.00.

> **Symptom:** a warning that `foreground/bar over any wallpaper is 3.54
> (needs 4.5): raise [opacity] bar to at least 0.68`. Each command words it
> its own way:
>
> - `scoot look validate`: `warning: NAME: foreground/bar over any wallpaper is 3.54 (needs 4.5): raise [opacity] bar to at least 0.68`
> - `scoot look install`: `note: warning: foreground/bar over any wallpaper is 3.54 (needs 4.5): raise [opacity] bar to at least 0.68`
> - `scoot look apply` and `sync`: `note: contrast: foreground/bar over any wallpaper is 3.54 (needs 4.5): raise [opacity] bar to at least 0.68`
> - `scoot-look validate`: `warning: foreground/bar over any wallpaper is 3.54 (bar 4.5): raise [opacity] bar to at least 0.68`
>
> A bright wallpaper, such as a photo, would wash out the bar's text. Set
> `[opacity] bar` to the value named, or darken the bar's fill. For a
> shipped look the same pair is an `error:` and the look does not validate.

Who a failure of a refusing pair stops depends on who chose the
look: shipped and installed looks refuse, with the pair and the
ratio named, except the over-any-wallpaper pairs, which refuse shipped
looks only and warn for installed ones
([above](#translucent-surfaces-over-any-wallpaper)). A look the user's own configuration produced warns
and never refuses. The report-only pairs warn for everyone, so
existing looks keep installing and applying; they only gain
warnings.

## Rendered fragments

`scoot.toml` carries the compositor colors and widths, cursor,
corner radius and the wallpaper unit. `bar.toml` carries the six
bar colors, radius (clamped to half the default bar height, 14),
`popup-radius` (only when the target binary
has the `popup` feature), opacity, font size, `font-weight` (only when the
look sets `fonts.ui-weight`), and the depth and motion
tokens the look sets (`shadow`, `fill`, `motion`, `motion-duration-ms`,
`motion-bounce`). A look with `[state]` also gets five `[colors]` keys
when the bar has the `popup` feature: `state-hover`, `state-pressed`,
`state-selected`, `hairline` and `highlight`, each a `#rrggbbaa` tint.
No other fragment changes. `font` appears
only with `--ui-font-file`: scootbar reads a file path there, and
without one the bar falls back to its well-known font paths.
Per-app overrides merge into those tables: each section renders
once, with the override winning, so every fragment reparses.
`gtk/gtk-3.0.css` carries the look's selection as direct rules (a
`:root` block breaks its parser and `@define-color` has no effect on
it). `gtk/gtk-4.0.css` carries the look's accent and surfaces as the
named colors libadwaita paints with, plus the matching `:root` vars
(plain GTK 4 widgets keep the stock accent). `qt/scoot-look.conf` carries the
Qt color scheme.
`foot.ini` carries `[main]` with `initial-color-theme` from the look's
polarity, and the look's `background` and `foreground` plus the 16
`[terminal]` hues as `regular0-7` then `bright0-7` in both
`[colors-dark]` and `[colors-light]` (foot 1.28
has no `[colors]`), each with `alpha` from `opacity.terminal`. Both
themes hold the same hues, so new terminals match whatever theme is
in effect.
`fuzzel.ini` carries the seven launcher colors as a `[colors]`
table in fuzzel's `rrggbbaa` spelling. It sets no font, so the launcher
keeps the user's own. `swaylock` carries the fourteen locker colors as
`key=value` lines in swaylock's `rrggbb` spelling. Both are
next-launch: fuzzel reads its config on every start, swaylock on
every lock. Neither file is a whole config: each app replaces the
user's file when pointed at another (`--config`, `-C`), so the apps
layer these leaves over the user's own instead -- fuzzel as CLI flags
read out of the file at launch, swaylock as the file's lines first
with the user's lines after (later lines win). The user's own keys
always survive a swap; the look only fills the colors.

`launch.toml` carries the launcher panel's look: the thirteen shell-app
color roles as a `[colors]` table, the look's UI family as `font` and,
when the tool resolved one, the file it resolved to as `font-file` (see
below), its popup size as `font-size`, `fonts.ui-weight` as `font-weight` (only
when the look sets it), the popups opacity as `opacity`, the shape
radius as `radius`, and the icon theme as `[icons] theme`. `notify.toml`
carries the same thirteen roles and dotless keys for the notification
cards. An `[apps.scootlaunch]` (or `[apps.scootnotify]`) `colors.*` key
replaces the derived role, and a dotless key (`font`, `font-size`,
`opacity`, `radius`) replaces the top-level value, so each is emitted
once. `font-file` is the tool's own key, like the bar's `font`: the
file `scoot look apply` resolved `fonts.ui` to (`fc-match`'s answer, or the
look's `[fonts.files]` entry; the fallback file its note names when the
family is not installed, as for the bar's `font`), an absolute path the apps read without
walking any font directory. It is not an override (`[apps.*]` refuses it)
and it is left out when the app overrides `font`, or when no file was
resolved (no `fc-match`); the apps then look the family up by file name.
`scoot-look build` writes it from `--ui-font-file`, as for the bar.
A look that sets `[effects]` adds top-level `shadow`, `fill`,
`motion`, `motion-duration-ms` and `motion-bounce` keys to `notify.toml`
and `launch.toml`, and a `[card]` table for `card.enter` and `card.exit`
overrides to `notify.toml` only; `greet.toml` never carries them. The
notifier's other card keys (`card.mark`, `card.shape`, `card.app-accent`) join that `[card]`
table and `title.weight` and `title.spacing` a `[title]` table, each only
when the look sets them. scootlaunch reads its fragment at every open; scootnotify reads
its own at start and on `msg reload --look` (which `scoot look apply`
sends live). `greet.toml` carries the
login screen's look, read at system build time only. `scoot look
validate` and `scoot look build` (and the underlying `scoot-look
validate` / `scoot-look build`) render and check all three beside the
first-party fragments: a refused `[apps.scootlaunch]` key fails the
build the same way a bad bar key does.

`render.json` names the source, its hash and the resolved inputs
(font files, wallpaper path). The inputs come from the environment:
the tool resolves font files and the wallpaper's absolute path, and the
Nix build passes the font packages. The fragments must pass the apps'
own strict parsers; that check lives in the caller. The daemon leaves need only the look's tokens:
`mako` the notification colors, `wob.ini` a complete OSD config
without a `timeout` line (the hide timeout is desktop configuration,
not a look token), `fcitx5/theme.conf` the classic UI theme,
`nightlight` one `temperature=` line. Every interpolated value is a
`#rrggbb` token the renderer re-checks, so no format ever receives a
raw newline, `=` or section header from a look.
The terminal static leaves are never rendered from tokens: each is
the author's `apps/` file copied verbatim (shape-checked: size,
text, well-formed TOML, btop theme lines, or a `colors_name`-setting
Lua colorscheme), inherited through
`extends` unless the child names its own. Installed looks (someone
else's) drop them without `--trust`, which prints each kept leaf
first; every other origin keeps them. User-owned targets render
beside them under `targets/` — see [Look targets](./look-targets.md).

## Validate and build

```sh
scoot-look validate ./dusk --origin user
scoot-look contrast ./dusk --origin user   # every contrast pair and the opacity floors, as JSON
scoot-look build ./dusk --out /tmp/dusk --wallpaper-abs /tmp/dusk/wallpaper.png --ui-font-file /usr/share/fonts/TTF/DejaVuSans.ttf
```

`validate` refuses malformed files, unknown keys, values outside
the grammar, non-allowlisted `[apps.*]` keys, per-key value
mismatches, a `name` that does not match the directory, and
contrast shortfalls per origin. The `name` check is CLI-only: the
library exposes `check_name_matches_dir`, and the tool resolves
the directory through `canonicalize` first, so `validate .`
checks the real directory name. A Nix store path
(`<hash>-<name>`) strips its hash prefix; `--name NAME` checks
against that instead of the directory for callers that lay the
source down under another name. `--trust` keeps an installed
look's `apps/` leaves (like `scoot look validate --trust`).

`contrast` prints every contrast pair of a look without `extends` (name,
foreground, background, ratio, bar, whether it refuses, and the fix for a
pair under its bar) and the least bar, popup and terminal opacity that
keeps the translucent surfaces' text legible over any wallpaper (`null`
where the look's own is enough), as one JSON document.

`validate` skips contrast for a
look with `extends`: without the catalog only single-file looks
resolve here. `build` takes a single source without `extends`
and refuses one with it; resolve the catalog first. `--no-popup`
renders the bar fragment without the `popup` feature's keys (for
minimal bar builds); `--catalog DIR` resolves font files and the
wallpaper against that tree instead of the live directories. `build`
writes `scoot.toml`, `bar.toml`, `gtk/gtk-3.0.css`, `gtk/gtk-4.0.css`,
`qt/scoot-look.conf`, `foot.ini` (only when the look has
`[terminal]`), `fuzzel.ini`, `swaylock`, `launch.toml`, `notify.toml`,
`greet.toml`, `render.json`, the daemon leaves and the
terminal static leaves into the output dir
(never through a symlink, and never beside files it did not write). Both
read `look.toml` only through a regular file opened without blocking:
symlinks, directories, devices, FIFOs and sockets refuse. The static
leaves read the same way (an installed look's drop first, unless
`--trust`). On Nix the same binary
runs inside the render derivation with the look's font packages
as build inputs. Exit nonzero names the field and the reason.

## Generate from pixels

```sh
scootbg sample-image wallpaper.jpg > wallpaper.ppm
scoot-look from-pixels wallpaper.ppm                 # the generation as JSON
scoot-look from-pixels wallpaper.ppm --light --toml --name dusk > look.toml
```

`from-pixels` runs the generator behind `scoot look new --from-image`
(see [From your own wallpaper](../looks/index.md#from-your-own-wallpaper))
over a binary pixel map: `P6`, at most 256 pixels a side, maxval 255, no
comments, which is what `scootbg sample-image` writes. It prints the
palette, terminal colors, clusters and bar-band measurement as JSON, or
with `--toml` the `look.toml` (named `--name`, default `from-pixels`,
with a color wallpaper since it has no image to copy). It is always a
complete look: `from-pixels` reads no catalog, so it extends nothing,
unlike `scoot look new --from-image`. `--dark` and
`--light` force the polarity. The same pixels always give the same output.

## Import from base16

```sh
scoot-look import-base16 scheme.yaml --out ~/.local/share/scoot/user-looks/solarized-dark
scoot-look import-base16 scheme.yaml --extends hearth --out ~/.local/share/scoot/user-looks/solarized-green
scoot-look import-base16 scheme.yaml --name my-look --out /tmp/my-look
```

One mapping turns any base16 scheme (or the base24 superset) into a
source look. It does for a plain install what Stylix does for a Nix
user: plain files in and out, no Nix. It reads base16 YAML and the
JSON form the Nix side serializes, with or without a leading `#`, any
case, `palette:`-nested or flat. A leading UTF-8 BOM strips first.
The input caps at 64 KiB. The YAML subset refuses tabs for indent,
lists, flow collections, aliases/anchors, block scalars and tags with
a named error.

| Token | Slot |
|---|---|
| `background`, `surface` | `base00` |
| `foreground` | `base05` |
| `dim`, `border` | `base03` |
| `accent`, `hover`, `focus` | `base0D` |
| `urgent` | `base08` |
| `accent-fg` | `base00` |
| `selection`, `selection-text` | `base02`, `base05` |
| `match` | `base0A` |
| `[terminal]` | ANSI 0-15 as `base00, base08, base0B, base0A, base0D, base0E, base0C, base05, base03, base08, base0B, base0A, base0D, base0E, base0C, base07` (base16's terminal order: foot `regular0-7` then `bright0-7`), only without `--extends` |

This matches the Nix modules for the slots they use. Companion data
applies when present: `variant` (or `polarity`) sets dark or
light, else `base00` against `base05` decides. `fonts` maps `sansSerif`
to `sans` and `ui`, `monospace` to `mono`. `sizes` maps `desktop`,
`popups`, `applications` and `terminal` to the four point sizes.
`opacity` maps `popups` and `terminal`; the bar's stays unset. `cursor`
maps `name` and `size`. Without `--extends` the output is complete
(title, polarity, fonts, ring width, Mocu cursor, flat background
wallpaper, terminal hues). With it the output is a child: palette plus
companion fonts, sizes, opacity and cursor when given, inheriting
terminal, shape and wallpaper from the base. `--extends` accepts any
`[a-z0-9-]{1,32}` name and is never checked against a catalog here.
Generated text (`title`, `description`, `license`, `credits`) sanitizes
to the grammar and never refuses. The output always
re-parses; a contrast shortfall warns (to stderr) and never refuses,
since the look is the user's own choice, except a child skips the
contrast check here (the base is unknown without the catalog).
A missing or malformed slot refuses naming
it. `--name` wins over the scheme's slug; `--origin` defaults to
`user`. Without `--out` the `look.toml` goes to stdout (warnings still
go to stderr, so stdout parses as TOML). With `--out DIR` the directory
must match the look name or the command errors.

> **Symptom:** `build` says an image wallpaper needs its resolved absolute path.
>
> Pass `--wallpaper-abs` with the image's absolute path. A color
> wallpaper needs no flag.
