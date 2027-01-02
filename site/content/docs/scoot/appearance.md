---
title: Appearance
description: "Focus ring, background, corners, cursor, and client decorations."
url: /scoot/appearance/
sidebar_label: "Appearance"
order: 5
---

scoot draws no titlebars. A focused window gets a colored ring drawn
*around* it, in the layout's gap, over a solid background. This table
controls the ring, the background and the built-in pointer cursor.
Everything here re-applies live with `scoot msg reload`.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `focus_ring_width` | integer (pixels) | `3` | Ring thickness around the focused window, drawn around what the window actually draws (a window smaller than its slot is ringed where its content ends). Clamped to at most half of `gap`. |
| `focus_ring_inactive_width` | integer (pixels) | unset (same as `focus_ring_width`) | Ring thickness around every window that is not focused. `0` draws no ring at all on unfocused windows. |
| `focus_ring_active_color` | `"#rrggbb"` / `"#rrggbbaa"` | `#6ba6fa` (accent blue) | Ring color around the focused window. A fully transparent color (alpha `00`) counts as no ring, exactly as width `0`: nothing is drawn and the corners keep 1px steps (see [smooth corners](#smooth-corners)). A look sets it from `focus`, softened by `shape.ring-chroma` where the look sets one. |
| `focus_ring_inactive_color` | `"#rrggbb"` / `"#rrggbbaa"` | `#595961` (muted gray) | Ring color around every other window. Alpha `00` counts as no ring, as above. A translucent color draws a faint edge that takes on the wallpaper's tone: every shipped look sets a 1 px edge of its text color at 20 to 24 % (look key `shape.ring-edge`). The edge is subtle on purpose, about 2:1 on Afterglow and 1.5:1 on Linen: it only marks where a window ends, and the focused ring, held to 3:1, shows which window has focus. |
| `focus_ring_app_tint` | float, `0.0` to `1.0` | `0.0` | How far the focused window's ring turns toward its app's hue (the hue that app's notification cards, launcher tile and bar title dot carry). Only the hue turns; the ring keeps its lightness and contrast. `0.0` is the plain `focus_ring_active_color`, `1.0` the app's hue. Out of range clamps. Afterglow sets `0.25` and Linen `0.35` (look key `shape.ring-tint`). |
| `focus_ring_glow` | float, `0.0` to `1.0` | `0.0` (no glow) | A soft glow of the focused ring's color around the focused window, fading out about 13 logical pixels past its edge. It shows in the gaps, never over a neighbor. `1.0` is the strongest, about 29 % of the ring color at the edge. Drawn only around a focused, non-fullscreen window that has a ring, in the ring's color (app tint included). Out of range clamps. A look swap with an animated wallpaper fades it with the ring colors (see [Looks](../looks/index.md#the-chrome-fades-with-the-wallpaper)). Most shipped looks set `0.3` or `0.35` (look key `shape.ring-glow`). |
| `agent_color` | `"#rrggbb"` / `"#rrggbbaa"` | `#a99bff` (violet) | What an [agent at work](../agents/index.md#show-what-an-agent-does) is marked in: the ring and glow around the window it acts on, its pointer and its chip in the bar. The ring is as wide as the window's own, at least 2 px, and the glow at least `0.6`. Alpha `00` draws no ring and no pointer. A look sets it from `palette.agent`. |
| `window_shadow` | `"none"` / `"soft"` / `"deep"` / `"glow"` | `"none"` | A shadow under every window, in the gaps. `"soft"` falls 4 px down with a 12 px blur at 36 % black, `"deep"` 10 px down with a 28 px blur at 55 % black, and `"glow"` is a 16 px halo of `focus_ring_active_color` at 51 %, the same presets the bar, notifications and launcher use. It never shows under the window itself, so a translucent window looks the same, and a neighbor or the window above covers it. Fullscreen windows cast none, nor a window too small to hold its rounded corners plus the shadow's offset, nor a window that draws its own frame while `corner_radius` is `0` (its own shadow shows instead). Any other value logs a warning and uses `"none"`. A look sets it from `effects.shadow`; a look swap changes it at once, without a fade. |
| `background_color` | `"#rrggbb"` / `"#rrggbbaa"` | `#141419` (near-black) | Cleared behind all window content (the frame clear color). Shows wherever [wallpaper](../scootbg/index.md) shows nothing. |
| `corner_radius` | integer (pixels) | `0` (square) | Window corner radius in logical pixels. Rounds window content and ring together; clamped per window to half its smaller dimension. Corners with a ring around them are anti-aliased; a window with no ring keeps 1px steps (see [smooth corners](#smooth-corners)). Also clips each window to its window geometry, so a client's own frame or shadow drawn outside it does not show (see [client frames outside the window](#client-frames-outside-the-window)). Popups stay square and are never clipped. |
| `corner_profile` | `"circular"` / `"continuous"` | `"circular"` | The curve rounded corners follow. `"continuous"` is a superellipse that flows into the straight edge with no visible seam, the corner shape macOS and iOS draw; its bend starts about 1.5 times further from the corner. The ring follows the same curve. No effect while `corner_radius` is `0`. Any other value logs a warning and uses `"circular"`. Not settable by a look. |
| `cursor_size` | integer (pixels) | `16` | The **logical** size of the built-in pointer cursor, both dimensions (clamped `4..=256`; drawn only under `--tty`). It is drawn at `round(cursor_size × output scale)` physical pixels, so it stays sharp and the same size on a high-DPI output; a cursor theme likewise contributes its image nearest that size. `XCURSOR_SIZE` exports the logical size. Where no theme is installed, scoot draws Mocu itself (see [the built-in cursors](#the-built-in-cursors) below). |
| `cursor_color` | `"#rrggbb"` / `"#rrggbbaa"` | `#fcfcfc` (Mocu white) | Fill color of the built-in cursors. The outline follows Mocu's pairing: `#222222` around a light fill, `#f9f9f9` around a dark one, both at the fill's own alpha. So the default is Mocu's white theme and `"#111111"` is its black theme. A translucent fill composites, and the outline and shadow follow its alpha. No effect inside a real theme's artwork. |
| `cursor_theme` | string | unset | Which installed xcursor theme named cursor shapes are drawn from. Unset follows `$XCURSOR_THEME`, then `default`. It is a name, not a path. A name matching nothing installed is not an error: named shapes come from scoot's own drawn set. |
| `cursor_hide_after_ms` | integer (milliseconds) | `0` (never hides) | How long the pointer sits still over a covering fullscreen window before scoot hides it. Hiding it also lets a fullscreen window be shown directly where the pointer would otherwise force compositing (see [Backends](./backends.md#which-renderer-draws-the-frames)). Next motion, button or scroll shows it again. Never hides behind the session lock. |
| `prefer_no_csd` | boolean | `true` | Answer decoration requests with `ServerSide`, so a well-behaved client stops drawing its own titlebar (which would double up with the ring). |

```toml title="config.toml"
[appearance]
focus_ring_width = 4
focus_ring_inactive_width = 2
focus_ring_active_color = "#ffaa00"
focus_ring_inactive_color = "#333333"
focus_ring_app_tint = 0.35
focus_ring_glow = 0.35
agent_color = "#a99bff"
window_shadow = "soft"
background_color = "#101014"
corner_radius = 8
corner_profile = "continuous"
cursor_size = 16
cursor_color = "#111111"   # Mocu's black theme
```

The ring and background defaults have no exact hex spelling, so leave a
color field unset to get the default and set it only to change it.

A look sets most of these keys too (see [the look layer](#the-look-layer));
a value you write here always wins. `settings.appearance.background_color
= "#123456"` beside a look in [the desktop
profile](../desktop/look.md#pick-a-look) replaces that one color and keeps
the rest.

### Smooth corners

scoot smooths a rounded corner by blending the window's edge toward the
ring color around it, on both renderers. Under a translucent ring (the
faint edge the shipped looks draw around unfocused windows) the edge blends
toward the ring over whatever lies behind the window, wallpaper included.
A window with no ring around it
has nothing to blend toward, so its corners keep 1px steps. That is every window when `focus_ring_width = 0`,
and every unfocused window when `focus_ring_inactive_width = 0`. A ring
color with alpha `00` counts as no ring too.

> **Symptom:** rounded corners look stepped on unfocused windows only.
> **Fix:** `focus_ring_inactive_width` is `0`, or `focus_ring_inactive_color`
> has alpha `00`. Set the width to `1` or more and give the ring a visible
> color to get smooth corners there too. Over a plain background with no
> wallpaper, a `focus_ring_inactive_color` equal to `background_color`
> keeps that ring invisible and the corners smooth.

### Client frames outside the window

A client that draws its own decorations (Chrome with its default custom
frame, GTK with client-side shadows) can paint outside its
`xdg_surface` window geometry: a 1px border, a drop shadow, resize handles.
With `corner_radius` above `0`, scoot shows only what lies inside the
window geometry, so those pixels never show in the gap or past the rounded
corners. This applies to every non-fullscreen Wayland window. X windows are
rounded but keep their margin, and popups and menus extend past the
geometry.

With `corner_radius = 0` the window is drawn unclipped, so a client's frame
stays visible over the ring's inner edge.

> **Symptom:** with `corner_radius = 0`, a thin light line follows the
> window's edge, drawn over the focus ring.
> **Fix:** set `corner_radius` above `0`, or turn off the client's own frame
> (Chrome: Settings, Appearance, "Use system title bar and borders").

## The look layer

A look can supply any key in this table except `cursor_hide_after_ms`,
`prefer_no_csd` and `corner_profile`, plus the `[wallpaper]` section,
merged under your file key by key. A key set here always wins, an unset key
takes the look's value, and anything neither sets takes the Default column
above.

Two exceptions. `[wallpaper]` merges as one unit: any `[wallpaper]` key
set here keeps the whole section yours, otherwise the look's whole
section applies. `[wallpaper.times]` alone is not such a key: it keeps
the look's section, its variants and output shapes (`aspects`) included,
and sets when each time of day starts ([Variants by time of
day](../scootbg/index.md#variants-by-time-of-day)). Nor is a key that
is misspelled or of the wrong type: it is refused by name, and the look's
wallpaper keeps showing. A look cannot set `times`. And
`focus_ring_inactive_width` follows the layer that
set `focus_ring_width`: setting only the active width drops the look's
inactive width, so the ring follows yours.

The reload reply lists every key of yours that overrides the look
(`shadowed`). A bad color value here falls back to the look's value for
that key, and is listed as `invalid`. A look with a forbidden key or a bad
value is refused whole: startup runs without it and logs, and a reload
answers an error and keeps everything.

The active look is `$XDG_STATE_HOME/scoot/look/scoot.toml` (usually
`~/.local/state/scoot/look/scoot.toml`, or under `$SCOOT_LOOK_STATE` when
that is set), where `look` is a link to the rendered look. With no link
there is no look layer and this file alone applies. A look swap runs a
look-scoped reload (see [Reloading the
config](./configure.md#reloading-the-config)).

## The built-in cursors

Where no cursor theme is installed (a webtop or minimal container),
scoot draws its own cursors: [Mocu](https://github.com/sevmeyer/mocu-xcursor),
Severin Meyer's "modest xcursor theme", released under CC0 1.0. Its
sources are built into scoot and drawn at each output's pixel size: white
fill, dark outline, a faint drop shadow. The busy spinners show the first
frame of the animation. `cursor_color` picks the fill (see above).

With the desktop profile you rarely see these. The profile installs Mocu
as real XCursor theme files too (same art, white at its native 24 px with
`Mocu-Black` beside it), names it in `cursor_theme` and exports it for X11
apps, so theme and fallback are the same family. See [the desktop profile](../desktop/look.md#app-theme).

Mocu is drawn on a 24-pixel grid. The default 16px is downscaled with each
shape fitted to the pixel grid, so edges stay crisp. Each output gets
cursors drawn at its own scale.

![The built-in cursors](/images/cursor-family.png)

Every CSS cursor name draws Mocu's cursor of the same name: `default`,
`context-menu`, `help`, `pointer`, `progress`, `wait`, `cell`, `crosshair`,
`text`, `vertical-text`, `alias`, `copy`, `no-drop`, `not-allowed`,
`grab`, `grabbing`, the eight edge resizes (`n-`, `e-`, `s-`, `w-`, `ne-`,
`nw-`, `se-`, `sw-resize`), `ns-`, `ew-`, `nesw-`, `nwse-`, `col-` and
`row-resize`, `all-scroll`, `zoom-in`, `zoom-out` and `dnd-ask`. Two names
Mocu has no file for take its own alias: `move` draws `grabbing`, and
`all-resize` draws `all-scroll`. Any name newer than these draws `default`.

> **Symptom:** the pointer is a plain arrow everywhere.
> A real cursor theme answered first: `cursor_theme` (or `$XCURSOR_THEME`)
> resolved, and the theme supplies that shape. Unset the theme to see the
> built-in cursors.
