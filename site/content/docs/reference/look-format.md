---
title: Look format reference
description: "The look.toml schema v1: tokens, defaults, validation and rendered fragments."
url: /reference/look-format/
sidebar_label: "Look format"
order: 2
---

A look is a directory of plain files; `look.toml` holds the tokens.
`validate` and `build` read it with the `scoot-look` binary. No step needs
Nix: a plain binary install renders looks with the same binary.

## A look is a directory

A source look is what an author writes:

```sh
ls ~/.local/share/scoot/user-looks/dusk/
# look.toml  wallpaper.png  fonts/  preview.png  apps/
```

A rendered look is the output of a build: `scoot.toml`, `bar.toml`,
`launch.toml`, `notify.toml`, `greet.toml`, `gtk/gtk-3.0.css`,
`gtk/gtk-4.0.css`, `qt/scoot-look.conf`, `foot.ini` (only with
`[terminal]`), `fuzzel.ini`, `swaylock`, `render.json`, the daemon leaves
(`mako`, `wob.ini`, `fcitx5/theme.conf`, and `nightlight` when the look
names a temperature) and the terminal static leaves (`apps/helix.toml`,
`apps/nvim.lua`, `apps/btop.theme`, `apps/starship.toml`, each only when the
look carries it). Never edit a rendered look or use it as a source; the two
never share a path.

The catalog is the union of the source directories, in this order: user
looks, installed looks, home-manager, system, shipped. Origin is by
directory. Installed looks (someone else's) apply but never serve as an
`extends` base. A name that exists twice resolves to the earliest, and
`list` marks the shadowed one.

## look.toml

`schema` is `1`. `name` matches the directory name. Every other token is
optional in one file and required after `extends` resolves, so a child
with `extends = "base"` writes only its overrides.

`polarity`, `dark` or `light`, describes the chrome: light text on dark
panels, or the reverse. It says nothing about the wallpaper, so a dark
look can wear a bright photo (the [evergreen
add-on](../scoot/theming.md#add-on-looks) is near-black chrome over
snow). Dark mode for apps, the terminal's color theme and a wallpaper
`variant`'s `scheme` follow it; the lock screen's scrim follows
`background`, dark under dark chrome.

```toml title="look.toml"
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
| `palette` | Thirteen `#rrggbb` roles. Required: `background`, `foreground`, `dim`, `accent`, `urgent`. Defaults: `surface` = `background`; `hover` = `accent`; `focus` = `accent`; `border` = `dim`; `accent-fg` = `background`; `selection` = `accent`; `selection-text` = `accent-fg`; `match` = `hover`. Beside them, `agent`: what an [agent at work](../agents/index.md#show-what-an-agent-does) is marked in (the compositor's `agent_color`); unset, scoot's own `#a99bff`. |
| `terminal` | `colors`: exactly 16 `#rrggbb` hues. Without the table there is no foot fragment. Renders `[main]` `initial-color-theme` plus `[colors-dark]` and `[colors-light]` (foot 1.26+); an older foot gets the legacy `[colors]` fragment, with a note. |
| `fonts` | `ui`, `sans`, `mono`: family names. `size`: points, desktop text. `popup-size`: default `size`. `app-size`: default `12`. `terminal-size`: default `size`. Points convert to pixels as `clamp(1, 256, (pt * 4 + 1) / 3)`. `ui-weight`: 100 to 900, the weight of the bar's and launcher's text; unset means regular. `display`: a family name for the lock screen's clock; unset, the clock uses `ui` at its display optical size, where the font has one. Notification bodies stay regular under `title.weight`. Each app draws the nearest face the family has. A family that is not installed falls back with a note (the look's other families first, then fontconfig); only a box with no usable font file refuses. |
| `fonts.files` | Bundled files in `fonts/`: `ui`, `sans` or `mono` to a `.ttf` or `.otf` path. Needs `license`. A bundled face wins over the fallback chain. |
| `fonts.nix` | `ui`, `sans` or `mono` to one to eight nixpkgs attribute paths (`Name.segment`), resolved with `lib.attrByPath` against `pkgs`. Nix only; elsewhere families resolve with `fc-match`. |
| `opacity` | `bar`, `popups`, `terminal`: 0.0 to 1.0, default 1.0. |
| `shape` | `radius`: 0 to 64, default 0. `ring-width`: 0 to 64, required. `ring-inactive-width`: default `ring-width`. `ring-tint`: 0.0 to 1.0, how far the focused ring's hue turns toward its window's app hue (the compositor's `focus_ring_app_tint`); unset renders nothing. `ring-glow`: 0.0 to 1.0, a soft glow of the focused ring's color in the gaps (`focus_ring_glow`); unset means no glow. `ring-chroma`: 0.0 to 1.0, how much of `focus`'s color strength the focused ring keeps, at the same lightness and hue, so the ring can be calmer than the accent; unset draws `focus` itself. `ring-edge`: 0.0 to 1.0, draws the inactive ring as a faint edge, `foreground` at this opacity (rendered as `#rrggbbaa`), so an unfocused window stays outlined over any wallpaper; unset draws `border`. Both shipped looks set a 1 px edge (0.24 in Afterglow, about 2:1 on its background; 0.2 in Linen, about 1.5:1) and a ring chroma of 0.7. The edge is subtle on purpose and the validator does not measure it: it shows no state, so the 3:1 bar for controls and focus indicators (WCAG 1.4.11) is not applied to it; the focused ring is, as `ring/background`. There is no `gap`: set it in the compositor's `[layout] gap`. |
| `effects` | All optional and unset by default. `shadow`: `none`, `soft`, `deep` or `glow`. `fill`: `solid` or `gradient`. `motion`: `none`, `ease-out` or `spring`. `motion-duration-ms`: 0 to 1000. `motion-bounce`: 0.0 to 1.0. scootnotify, scootlaunch and scootbar read these, and scoot draws `shadow` under every window (`window_shadow`, [Appearance](../scoot/appearance.md)); scootlock reads `motion` and `motion-bounce` for its password field ([scootlock](../scootlock/index.md#motion)). `backdrop`: `none` or `frosted`; `backdrop-tint`: 0.0 to 1.0; `backdrop-blur`: 0 to 64; scootnotify alone reads these ([Frosted backdrop](../scootnotify/configure.md#frosted-backdrop)). See [notification depth](../scootnotify/configure.md#depth) and [motion](../scootnotify/configure.md#motion), the [launcher's](../scootlaunch/panel.md#depth-and-motion) and the [bar's](../scootbar/configure.md#shape-opacity-and-depth). To set them for every look, use the `[effects]`, `[card]` and `[title]` tables of `notify.toml` and `launch.toml` ([notifier](../scootnotify/configure.md#effects-over-any-look), [launcher](../scootlaunch/panel.md#effects-over-any-look)) and the `[effects]` table of `bar.toml` ([bar](../scootbar/configure.md#effects-over-any-look)). |
| `state` | Optional state ladder: popup row fills, the frame's hairline and a lit top edge, and the notification cards' ring, hover fills and first button, each a color role at an alpha. See [State ladder](#state-ladder). |
| `cursor` | `theme`: name, required. `size`: 4 to 256, default 24. `accent`: `#rrggbb` or `"none"`, default `focus`. `body`: optional `#rrggbb`, left alone unless set. |
| `wallpaper` | One unit, never merged per key: `image` or `color`, never both. `image` is a path to a regular file inside the look dir (`validate` refuses one that is missing, a directory or a symlink), or `https://` plus a required 64-hex `sha256`. `mode`: `fill`, `fit`, `stretch`, `center` or `tile` (image only). `fill`: default `background` (image only). `transition`: `none`, `fade`, `wipe`, `grow`, `bloom`, `curtain`, `dawn` or `dusk`, default `none` ([Transitions](../scootbg/transitions.md)). Only with an animating `transition`: `duration-ms`, 0 to 60000, default 500; `position`, `"X,Y"` fractions where a bloom or grow opens; `feather`, a wipe's or grow's soft edge in pixels, 0 to 8192, default 3 % of the shorter side, 0 for a hard edge; `glow`, a `#rrggbb` lit in the soft front, usually the accent. With a file `image`, up to eight `variant.<name>` tables (a lowercase letter, then up to 31 lowercase letters, digits or hyphens): `image`, a file beside the base image in the look dir (the same rule as `image`); `time`, `dawn`, `day`, `dusk` or `night`; `scheme`, `dark` or `light`; at least one of the two, and no two variants alike. scootbg shows the variant that matches the local time and the look's polarity ([Variants by time of day](../scootbg/index.md#variants-by-time-of-day)). `times` is the user's alone and refused here. With a file `image`, `aspects`, `"W:H,..."` (2 to 8 shapes, sides 1 to 100, the image's own first, no two of one ratio): each other shape is a file beside the image and beside each variant's, named for its shape (`wallpaper.21x9.webp`, `wallpaper.night.21x9.webp`) and held to the same rule as `image`, and each output shows the nearest ([A file per output shape](../scootbg/index.md#a-file-per-output-shape)). |
| `icons` | `theme`: name, default `Adwaita`. |
| `night` | `temperature`: 1000 to 10000. |
| `targets.<name>` | Overrides for your own look target of that name: quoted `palette.*` and `terminal.color0` to `terminal.color15` keys set to `#rrggbb`, `fonts.ui`, `fonts.sans` or `fonts.mono` set to a family, and the four font sizes set to 4 to 192. Ignored when you have no such target. See [Look targets](./look-targets.md#overrides-from-a-look). |
| `apps.<app>` | Per-app overrides: the app's own dotted config key, quoted. Only allowlisted keys parse, each checked against its value kind (below); anything else refuses by name. |

```toml title="look.toml"
[apps.scootbar]
"workspaces.inactive-color" = "#B595AD"
```

### Per-app override keys and values

`scoot` takes its appearance, cursor and wallpaper keys, plus per-output
and per-workspace wallpaper overrides: `wallpaper.output.<name>.<leaf>`,
`wallpaper.workspace.<name>.<leaf>` and
`wallpaper.output.<name>.workspace.<name>.<leaf>`, where `<leaf>` is
`color`, `mode`, `fill` or `transition`. Only one `.workspace.` layer
parses. Output and workspace names hold 1 to 64 ASCII letters, digits,
spaces and `_.+-`; anything else refuses, as does any key with a newline,
`=`, `[` or quote. No override names an `image`: only the top-level
`wallpaper.image` does. Put per-output and per-workspace images in your own
`scoot.toml`.

`scootbar` takes its six colors, bar style and per-module visual keys,
plus `bar.shadow`, `bar.fill`, `bar.motion`, `bar.motion-duration-ms` and
`bar.motion-bounce`, and `window-title.app-dot` and `minimap.app-colors`
to keep the app colors out of the bar. Its `font` and `fallback-fonts` are file paths, not
overrides: only `--ui-font-file` supplies them.

`scootnotify`, `scootlaunch` and `scootgreet` take the thirteen color
roles plus face, size, opacity and radius. `scootnotify` and
`scootlaunch` also take `shadow`, `fill`, `motion`, `motion-duration-ms`
and `motion-bounce`. Only `scootnotify` takes `card.enter`, `card.exit`,
`card.mark`, `card.shape`, `card.app-accent`, `title.weight`,
`title.spacing`, `backdrop`, `backdrop-tint` and `backdrop-blur`; only
`scootlaunch` takes `app-accent`. Each app refuses keys it does not read.

`scootlock` takes one key, `text-side`: which side of the lock screen
holds the clock and the password field. It wins over the wallpaper
scene's subject ([scootlock](../scootlock/index.md#which-side-the-text-takes)).
The lock screen's colors and font are `scootgreet`'s.

| Key | Value |
|---|---|
| color keys (`appearance.*_color`, `colors.*`, `wallpaper.color`, `wallpaper.fill`, `workspaces.*-color`) | exactly `#rrggbb` |
| `appearance.focus_ring_width`, `appearance.focus_ring_inactive_width`, `appearance.corner_radius` | whole number, 0 to 64 |
| `appearance.focus_ring_app_tint`, `appearance.focus_ring_glow` | number, 0.0 to 1.0 |
| `appearance.window_shadow` | `none`, `soft`, `deep` or `glow` |
| `appearance.cursor_size` | whole number, 4 to 256 |
| `appearance.cursor_theme`, shell `font` | identifier (see [Values](#values)) |
| `wallpaper.image` | relative image path to a regular file in the look dir (`scoot look validate`, `scoot-look validate` and `scoot look install` refuse one that is missing, a directory or a symlink); never a URL; never an override leaf. It renders as that file's absolute path in the look that sets it (a base's, when inherited). If the file is gone when the look applies, the key is left out with a note and the look's own `image` shows. A look wearing another's wallpaper (`--wallpaper LOOK`) sets the key aside with a note, and the other look's picture shows |
| `wallpaper.mode` and its leaves | `fill`, `fit`, `stretch`, `center` or `tile` |
| `wallpaper.transition` and its leaves | `none`, `fade`, `wipe`, `grow`, `bloom`, `curtain`, `dawn` or `dusk` |
| `wallpaper.duration-ms`, `wallpaper.feather` | digits as a string, 0 to 60000 and 0 to 8192; no override leaf |
| `wallpaper.position` | `"X,Y"`, two fractions 0 to 1; no override leaf |
| `wallpaper.glow` | exactly `#rrggbb`; no override leaf |
| `bar.radius`, `bar.popup-radius` | whole number, 0 to 512; `bar.radius` renders clamped to half the default bar height (14) |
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
| `window-title.icon` | glyph string (see [Values](#values)) |
| `window-title.app-dot`, `minimap.app-colors` | `true` or `false` |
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
| `scootlock` `text-side` | `left`, `right` or `center` |

A URL wallpaper cannot be overridden per app: its `sha256` pin has no
place in an override.

## State ladder

`[state]` makes each interactive state a color at an alpha over the
surface. scootbar's popups and tooltips read it, and so do scootnotify's
cards. Without the table both draw the defaults below. What the table
adds is the bar's own capsules: with it they carry the hairline and lit
row too. An empty table does that with every default:

```toml title="look.toml"
[state]
```

Each key is an inline table `{ role, alpha }`. `alpha` is required, 0.0 to
1.0. `role` is `foreground`, `accent`, `white` or `black`; leave it out for
the key's default role.

| Key | What it paints | Default |
|---|---|---|
| `hover` | a hovered or keyboard-cursor row | `{ role = "foreground", alpha = 0.08 }` |
| `pressed` | a row while the button is held over it | `{ role = "foreground", alpha = 0.22 }` |
| `selected` | a list's current choice | `{ role = "foreground", alpha = 0.18 }` |
| `hairline` | the one-pixel frame | `{ role = "foreground", alpha = 0.10 }` |
| `highlight` | a one-pixel lit row inside the frame's top, fading across the corners | `{ role = "white", alpha = 0.06 }` |

```toml title="look.toml"
[state]
hover = { alpha = 0.06 }
selected = { role = "accent", alpha = 0.25 }
hairline = { alpha = 0.14 }
highlight = { alpha = 0.10 }
```

Each step renders as a `#rrggbbaa` tint that the bar blends over whatever
the popup drew under it, on solid, gradient and translucent fills alike.
A notification card resolves its ring and hover tints over its own
`surface` once, when the card is laid out, so the card paints an opaque
color and the tint reads the same on a solid, gradient or frosted fill.
The role's color is the surface's own where the tint is drawn: the bar
takes an `[apps.scootbar]` override of `colors.foreground` or
`colors.accent`, and a card takes `[apps.scootnotify]`'s. Where a surface
fills a row with the step's alpha over the foreground (the notification
center's rows), only the alpha enters and the role color is not drawn.
Under `extends`, each key a child sets replaces the base's whole
`{ role, alpha }`; keys it leaves out keep the base's.

The five tints are set only through `[state]`. An `[apps.scootbar]`
override of `colors.state-hover`, `colors.state-pressed`,
`colors.state-selected`, `colors.hairline` or `colors.highlight` refuses.
Your own `bar.toml` can still set them
([popup and tooltip states](../scootbar/configure.md#popup-and-tooltip-states)).

scootnotify's cards read three of the five: `hairline` (the card's ring),
`hover` (a hovered quiet button, close or image placeholder) and
`selected` (the first button's fill over the app color, or `urgent` on a
critical card). An `[apps.scootnotify]` override
of `colors.hairline`, `colors.state-hover` or `colors.state-selected`
refuses for the same reason. `pressed` and `highlight` still render into
the bar's fragment; a card draws nothing with them.

On a translucent popup (`opacity.bar` below 1) a frame or lit-edge pixel
ends at `op + alpha × (1 − op)`: never less opaque than the fill.

`scoot look apply` re-renders `bar.toml`; the bar uses the new colors for
the next popup or tooltip it draws.

> **Symptom:** a `[state]` key refuses with
> `invalid type: floating point`. Write the inline table,
> `hover = { alpha = 0.08 }`, not a bare number.

> **Symptom:** `validate` refuses `apps.scootbar[colors.hairline]` (or
> another state tint) with "set it with the look's `[state]` table".
> The same applies to `apps.scootnotify[colors.hairline]`,
> `[colors.state-hover]` and `[colors.state-selected]`.
> Move it into `[state]` as a role and alpha:
> `hairline = { alpha = 0.14 }`.

> **Symptom:** the lit edge is invisible on a light look. Raise it
> (`highlight = { alpha = 0.6 }`), or use `role = "black"` at a low
> alpha for a shaded edge.

## extends

`extends` names a source look. Every token inherits; `[apps.*]` and the
font carriers merge per key; `[wallpaper]` swaps as one unit. A child
that sets `[wallpaper]` drops the base's `credits`, `license` and
`[apps.scootlock] text-side` unless it sets its own, since they describe
the base's picture. Resolution
refuses unknown names, cycles, chains deeper than 8, and an installed
base. A rendered look has no `extends`.

## Values

Look strings land in line-based app configs, so every string is bounded.

- Names (`name`, `extends`): `[a-z0-9-]{1,32}`; `name` matches the
  directory name.
- Identifiers (font families, theme names): ASCII letters, digits, space
  and `-_.+`, 1 to 64 bytes, starting with a letter or digit. ASCII only:
  a look that needs a non-Latin family carries the file in `fonts.files`.
- Display text (`title` to 64 bytes; `description`, `credits`, `license`
  to 200): no control characters and no `=`, `[`, `]`, `"` or `\`.
- Glyph strings (such as `window-title.icon`): 1 to 8 characters, no
  control, format or ASCII punctuation characters.
- Paths: relative, normalized (no `.`, `..`, `//` or trailing `/`), inside
  the look dir. `preview`, when set, is exactly `preview.png`. A look that
  bundles files in `fonts/` names their `license`.
- NUL refuses everywhere. The whole file caps at 64 KiB.

Wallpaper URLs take `https://` only, to 2048 bytes: printable ASCII with
no spaces, and never `?`, `#` or `%`. The host is a DNS name with a dot:
no userinfo, IP literal, port, `localhost` or local name. Someone else's
look fetches its wallpaper at install time, never at swap time. A URL
wallpaper requires a `sha256` of exactly 64 hex digits.

## Contrast

Four pairs refuse below their bar: foreground on background at 4.5,
`accent-fg` on accent at 4.5, accent on background at 3.0, focus on
background at 3.0. Four more only warn: `dim` on background at 3.0,
`urgent` on background at 3.0, `dim` on `surface` at 4.5 (the notification
card's app name and the launcher's secondary text), and `border` on
background at 3.0 (the inactive focus ring). A warning names the pair and
the ratio, truncated to two decimals. With `effects.fill = "gradient"` the
check measures against the worse of the gradient's two stops; a per-app
`fill` override is not checked.

A look with [`[state]`](#state-ladder) adds four refusing pairs:
`foreground` on `state-hover` and on `state-pressed` at 4.5, and `accent`
on `state-selected` and on `state-pressed` at 3.0. Each tint is measured
over the popup's fill in the bar's own colors, `[apps.scootbar]`
overrides included. The hairline and lit edge are not measured.

Who a refusing pair stops depends on who chose the look. Shipped and
installed looks refuse, except for the over-any-wallpaper pairs below. A
look your own configuration produced only warns.

### Translucent surfaces over any wallpaper

A translucent bar, terminal or popup (`[opacity]` below 1.0, or an
`[apps.scootbar]` `"bar.opacity"` override) shows whatever wallpaper is
under it. Its text is measured against the worst case: the fill at its
opacity over white, over black, or over the gray closest to the ink.

| Pair | Bar | Shipped looks | Installed, declared and user looks |
|---|---|---|---|
| `foreground/bar over any wallpaper` | 4.5 | refused | warning |
| `dim/bar over any wallpaper` | 3.0 | warning | warning |
| `inactive workspace/bar over any wallpaper` (when `workspaces.inactive-color` is set) | 3.0 | warning | warning |
| `foreground/terminal over any wallpaper` | 4.5 | refused | warning |
| `foreground/popup over any wallpaper` | 4.5 | refused | warning |
| `dim/popup over any wallpaper` | 4.5 | warning | warning |

`scoot look apply`, `install` and `sync` never refuse an installed or
declared look for these pairs; they print the warning and apply it. The
bar's colors include its `[apps.scootbar]` overrides and the worse stop of
a `gradient` fill. An opaque surface adds no pairs.

Each message names the least opacity that passes, in the key the surface
reads (`[opacity] bar`, `[apps.scootbar] "bar.opacity"`,
`[opacity] popups` or `[opacity] terminal`). When no opacity is enough, it
says to move the text color further from the fill.

> **Symptom:** a warning that `foreground/bar over any wallpaper is 3.54
> (needs 4.5): raise [opacity] bar to at least 0.68`. Each command words it
> its own way:
>
> - `scoot look validate`: `warning: NAME: foreground/bar over any wallpaper is 3.54 (needs 4.5): raise [opacity] bar to at least 0.68`
> - `scoot look install`: `note: warning: foreground/bar over any wallpaper is 3.54 (needs 4.5): raise [opacity] bar to at least 0.68`
> - `scoot look apply` and `sync`: `note: contrast: foreground/bar over any wallpaper is 3.54 (needs 4.5): raise [opacity] bar to at least 0.68`
> - `scoot-look validate`: `warning: foreground/bar over any wallpaper is 3.54 (bar 4.5): raise [opacity] bar to at least 0.68`
>
> A bright photo would wash out the bar's text. Set `[opacity] bar` to the
> value named, or darken the bar's fill. For a shipped look the pair is an
> `error:` and the look does not validate.

## Rendered fragments

- `scoot.toml`: the compositor colors and widths, cursor, corner radius
  and the wallpaper unit.
- `bar.toml`: the six bar colors, radius (clamped to 14), `popup-radius`
  (only when the bar has the `popup` feature), opacity, font size,
  `font-weight` (only with `fonts.ui-weight`), and the `[effects]` tokens
  the look sets. With `[state]` and the `popup` feature it also gets five
  `[colors]` tints: `state-hover`, `state-pressed`, `state-selected`,
  `hairline` and `highlight`. `font` appears only with `--ui-font-file`;
  without it the bar falls back to its well-known font paths.
- `launch.toml` and `notify.toml`: the thirteen color roles as `[colors]`,
  `font` (the UI family), `font-file` (the file `scoot look apply`
  resolved it to, when it resolved one), `font-size` (popup size),
  `font-weight` (launcher, only with `fonts.ui-weight`), `opacity`
  (popups), `radius`, and `[icons] theme`. A look with `[effects]` adds
  top-level `shadow`, `fill`, `motion`, `motion-duration-ms` and
  `motion-bounce`. `notify.toml` also gets a `[card]` table (`enter`,
  `exit`, `mark`, `shape`, `app-accent`) and a `[title]` table (`weight`,
  `spacing`) for the keys the look sets, and, with `[state]`, three
  `[colors]` tints: `state-hover`, `state-selected` and `hairline`.
  scootlaunch reads its fragment at
  every open; scootnotify at start and on `msg reload --look`, which
  `scoot look apply` sends.
- `greet.toml`: the login screen's look, read at system build time only,
  and the lock screen's, read by scootlock each time it locks. Four keys
  are the lock screen's own: `text-side` (from `[apps.scootlock]
  text-side`, else away from the subject of the `wallpaper.scene.json`
  beside the look's wallpaper image; absent, the left), `display-font`
  (from `fonts.display`), and `motion` and `motion-bounce` (from
  `[effects]`, each only when the look sets it). None is an
  `[apps.scootgreet]` override, and no other `[effects]` key reaches the
  fragment.
- `gtk/gtk-3.0.css`: the look's selection as direct rules.
  `gtk/gtk-4.0.css`: the accent and surfaces as libadwaita's named colors
  plus matching `:root` vars (plain GTK 4 widgets keep the stock accent).
- `qt/scoot-look.conf`: the Qt color scheme.
- `foot.ini`: `[main]` `initial-color-theme` from the polarity, and
  `background`, `foreground` and the 16 hues as `regular0-7` and
  `bright0-7` in both `[colors-dark]` and `[colors-light]`, with `alpha`
  from `opacity.terminal`.
- `fuzzel.ini`: the seven launcher colors in fuzzel's `rrggbbaa`, with no
  font. `swaylock`: the fourteen locker colors as `key=value` lines. Both
  take effect at the next launch or lock, and both layer over your own
  config rather than replace it: your keys always survive a swap.
- The daemon leaves: `mako` (notification colors), `wob.ini` (a complete
  OSD config without `timeout`), `fcitx5/theme.conf` (the classic UI
  theme) and `nightlight` (one `temperature=` line).
- `render.json`: the source, its hash and the resolved inputs (font files,
  wallpaper path).

An `[apps.*]` key replaces the derived value, so each key renders once.
`font-file` is not an override (`[apps.*]` refuses it) and is left out
when the app overrides `font`; the apps then look the family up by name.

The terminal static leaves are the author's `apps/` files copied verbatim,
after a shape check, and inherited through `extends` unless the child names
its own. Installed looks drop them unless you pass `--trust`, which prints
each kept leaf first. Your own targets render beside them under
`targets/`; see [Look targets](./look-targets.md).

## Validate and build

```sh
scoot-look validate ./dusk --origin user
scoot-look contrast ./dusk --origin user   # every contrast pair and the opacity floors, as JSON
scoot-look build ./dusk --out /tmp/dusk --wallpaper-abs /tmp/dusk/wallpaper.png --ui-font-file /usr/share/fonts/TTF/DejaVuSans.ttf
```

`validate` refuses malformed files, unknown keys, values outside the
grammar, non-allowlisted `[apps.*]` keys, per-key value mismatches, a
`name` that does not match the directory, and contrast shortfalls per
origin. `validate .` checks the real directory name. A Nix store path
(`<hash>-<name>`) drops its hash prefix; `--name NAME` checks against
that name instead. `--trust` keeps an installed look's `apps/` leaves.

`contrast` prints every contrast pair of a look without `extends` (name,
foreground, background, ratio, bar, whether it refuses, and the fix for a
pair under its bar) and the least bar, popup and terminal opacity that
keeps the translucent surfaces' text legible over any wallpaper (`null`
where the look's own is enough), as one JSON document.

`validate` skips contrast for a look with `extends`: without the catalog
only single-file looks resolve here. `build` takes a single source
without `extends` and refuses one with it; resolve the catalog first.
`--no-popup` renders the bar fragment without the `popup` feature's keys
(for minimal bar builds); `--catalog DIR` resolves font files and the
wallpaper against that tree instead of the live directories. `build`
writes every [rendered fragment](#rendered-fragments) into the output
dir, never through a symlink and never beside files it did not write.
Both read `look.toml` only as a regular file: symlinks, directories,
devices, FIFOs and sockets refuse. A nonzero exit names the field and
the reason.

> **Symptom:** `build` says an image wallpaper needs its resolved absolute path.
>
> Pass `--wallpaper-abs` with the image's absolute path. A color
> wallpaper needs no flag.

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
with a color wallpaper since it has no image to copy). It reads no
catalog, so the look is always complete and extends nothing. `--dark`
and `--light` force the polarity. The same pixels always give the same
output.

## Import from base16

```sh
scoot-look import-base16 scheme.yaml --out ~/.local/share/scoot/user-looks/solarized-dark
scoot-look import-base16 scheme.yaml --extends afterglow --out ~/.local/share/scoot/user-looks/solarized-green
scoot-look import-base16 scheme.yaml --name my-look --out /tmp/my-look
```

Turns any base16 scheme (or the base24 superset) into a source look, as
Stylix does for a Nix user. It reads base16 YAML or JSON, with or
without a leading `#`, any case, nested under `palette:` or flat, up to
64 KiB.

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
| `[terminal]` | ANSI 0-15 as `base00, base08, base0B, base0A, base0D, base0E, base0C, base05, base03, base08, base0B, base0A, base0D, base0E, base0C, base07`, only without `--extends` |

Companion data applies when present: `variant` (or `polarity`) sets dark
or light, else `base00` against `base05` decides. `fonts` maps
`sansSerif` to `sans` and `ui`, `monospace` to `mono`; `sizes` maps
`desktop`, `popups`, `applications` and `terminal`; `opacity` maps
`popups` and `terminal`; `cursor` maps `name` and `size`.

Without `--extends` the output is a complete look. With it the output is
a child: the palette plus any companion fonts, sizes, opacity and
cursor, inheriting the rest from the base (the name is not checked
against a catalog). A contrast shortfall warns on stderr and never
refuses, since the look is your own choice. A missing or malformed slot
refuses, naming it. `--name` wins over the scheme's slug; `--origin`
defaults to `user`. Without `--out` the `look.toml` goes to stdout. With
`--out DIR` the directory must match the look name.
