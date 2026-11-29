# The looks

The eight shipped looks, designed here: six flagships and two alternates.
Each `looks/<name>/` holds a `look.toml` that validates as a shipped look,
the wallpaper scene spec (`wallpaper.scene.json`), the WebP rasterized from
it at 2560x1440, and the terminal static leaves (`apps/`, derived from the
palette by `scripts/look-leaves.py`). The desktop
around each (`scoot.toml`, `bar.toml`, `foot.ini`, `launch.toml`,
`notify.toml`, plus the Helix, btop, starship and ReGreet files the Nix
theme installs) is in `docs/examples/<name>/`. Proposed tokens sit in
trailing `# lab.*` comments, so each file is still a valid scoot look.

Every look is designed native-first: the "scoot-native only" render is what
ships today, and it has to stand on its own. Gap effects (listed in
[`src/fidelity.ts`](src/fidelity.ts) with their CPU cost) are polish on top.

The screenshots behind the verdicts use one scene for every look: a terminal
over a music player, a browser showing an article, one notification, the
bar, and the right third of the output left to the wallpaper. The apps take
the look's palette (GTK-style), so every look dresses the same desktop.

## Verdict: what replaced the five looks before 0.8

Judged side by side in that scene, native against native, at full size and
at contact-sheet thumbnail size. The rule: a look that is not clearly better
does not make the cut.

| Shipped look | Replaced by | Verdict | Why |
|---|---|---|---|
| Ginger Night | **Hearth** | Clearly better | Sandstone spires against a banded ember sun, in the open third: an illustration with a real subject where the cat's halftone was texture. The same warm-dark mood, one clay accent, a calm bar band. |
| Music Desk | **Linen** | Clearly better | A risograph landscape in ink blue and coral on warm paper (hills, a white house, cypresses, a halftone sun) against Music Desk's isometric clip-art. The light flagship now wins at thumbnail size, which it did not in round 1. |
| Radial Burst | **Afterglow** | Clearly better | Just as loud at thumbnail size, without the noise: one gradient, a banded poster sun ringed with ripples, swells darkening to the bottom. The accent is still computed from the gradient. |
| Vinyl Sunset | **Frostline** | Better | A rose-lit snow peak, a crescent moon and a cabin with lit windows: as warm a mood as Vinyl Sunset's room, crisper at thumbnail size, and original. Vinyl Sunset's photo-illustration through translucent terminals is still the richer texture up close. |
| Moonrise | **Sumi** | **Not clearly better** | A hanko-red sun, misty ink ridges, a pagoda and a gnarled pine. Cleaner and more its own than round 1, but Moonrise's orange sky behind a big tree silhouette still grabs more attention at thumbnail size. Keep Moonrise until Sumi's scene carries more color or a stronger foreground. |

The maintainer retired all five, Moonrise included, when these shipped
(0.8): a retired name applies its replacement (Moonrise's is Sumi). See the
site's Theming page.

**Afterglow is scoot's default look** (the maintainer's pick), and the
base `scoot look new --from-image` extends for a dark image; Linen is the
base for a light one. Ginger Night, the old default, still maps to Hearth.

**Nocturne** is new and replaces nothing: the r/unixporn tiled look (see
below). **Matte Ink** stays as the cheap-hardware alternate and **Graphite**
as the cool neutral. Cut since round 1: Mint Slate, Ember Paper, Ember Paper
Light, Monolith and Daylight (none was clearly better than a look above).

Range: dark (Hearth, Nocturne, Afterglow, Sumi, Frostline) and light
(Linen); calm (Hearth, Linen, Sumi) and expressive (Afterglow, Nocturne,
Frostline); landscape (Hearth, Linen, Sumi, Frostline, Nocturne) and graphic
(Afterglow, Matte Ink, Graphite); cheap hardware (Matte Ink: no radius, no
shadow, no translucency, mono text).

## The scoot signature

Elements every flagship shares, so a screenshot reads as scoot without a
logo. Each is cheap because it touches few pixels, or none per frame.

- **A subject in the open third.** Every flagship wallpaper is composed for
  the strip: its subject (sun, spires, peak, pagoda, house) sits where the
  default columns leave the wallpaper visible, and the bar band stays plain
  sky. The generator knows the bar and column geometry (`focus`).
- **Columns of light.** The strip's own proportions in the art: Hearth's
  rock spires, Nocturne's aurora curtains (vertical rays), the `columns`
  primitive.
- **Column minimap** (native: scootbar's `minimap` module, placed after
  the workspaces in each look's `bar.toml`). A slim map of the strip in the
  bar: columns at their widths, the viewport outlined, the focused column
  in the accent.
- **Parallax strip** (`gap:wallpaper-parallax`, cheap). The wallpaper moves
  at 0.15× the column scroll.
- **Lit ring** (`gap:ring-glow`, cheap). The focus ring plus a 1 px inner
  line and a soft bloom of the ring color.
- **Window glass** (`gap:window-glass`, cheap). Translucent terminals and
  app panels show the pre-blurred wallpaper. Exact for tiled windows, which
  never overlap; the blur is baked once per wallpaper set. Natively the same
  windows use foot's alpha over the sharp wallpaper (0.86 to 0.92).
- **Source-aware notifications** (`gap:notify-origin`, free). A tiny strip
  glyph in the card header marks the sender's column.
- **Agent presence** (`gap:agent-presence`, cheap). An agent-colored ring
  and "Agent" tag on the window an AI agent acts on, a second cursor, and a
  bar chip saying what it is doing.
- **One app, one color** (`gap:app-accents`, free). An OKLCH hash of the
  app name colors launcher tiles, notification badges and chat avatars.
- **One shape language.** Status and inputs are capsules (bar, launcher
  field, notification pill, agent chip); content is a rounded rectangle with
  concentric nested radii (`gap:concentric-radii`, free); the floating bar
  sits half a window gap from the top and aligns with the windows.

## Flagships

Each flagship lists what a macOS user and a Hyprland/Omarchy user would
recognize, and what they would gain.

### Hearth

Warm graphite (`#1c1b1a`, text `#ece8e1`), one clay accent (`#d97a54`) for
the focus ring and the active workspace, Inter in the shell, a capsule bar
of islands. Wallpaper: desert spires against a banded ember sun, the first
stars, dunes with print dots. Native: 16 px gaps, 2 px clay ring and 1 px
inactive rings, foot at 0.9 alpha.

- Mac: recognizes the bar on top with the clock at the right, a centered
  launcher (Super+d) with a large field, notifications top right, soft
  depth. Gains scrolling columns with a minimap, the lit ring, agent
  presence, and a desktop that runs smoothly with no GPU.
- Hyprland/Omarchy: recognizes tiled windows, tasteful gaps, a 2 px ring,
  one file theming bar, launcher, cards and terminal. Gains columns instead
  of static tiles, the minimap, source-aware notifications, and an original
  wallpaper composed for the layout.

### Linen

The light flagship: warm paper (`#f7f2ea`), ink text (`#1d2433`) and one
ink-blue accent (`#2f5596`, 7:1 for white text), 1 px hairline rings on
every window, a paper capsule bar. Wallpaper: risograph hills in ink blue on
paper, a coral sun with print dots and rings, a white house and cypresses on
the ridge, birds. Pairs with Hearth for a day/night switch.

- Mac: recognizes a calm, bright desktop with real depth and a light
  theme that is not an afterthought. Gains the same columns, minimap and
  agent presence as Hearth.
- Hyprland/Omarchy: recognizes a Flexoki-grade paper theme. Gains a light
  look with an illustration worth keeping, and the same structure as its
  dark twin.

### Nocturne

The r/unixporn tiled look: deep indigo (`#16161f`), periwinkle accent
(`#7da6ff`) and a Tokyo Night-derived terminal palette, crisp 2 px rings on
every window, 10 px gaps, a floating mono bar, terminals at 0.86 alpha.
Wallpaper: green-to-magenta aurora curtains (columns of light again) over a
crisp low-poly range with lit crest lines, a crescent moon, and a lake
mirroring all of it. Aspirational adds a periwinkle-to-violet gradient ring
and window glass.

- Mac: recognizes little (on purpose); it is the look for people who rice.
- Hyprland/Omarchy: recognizes the grammar at once (gaps, borders, Tokyo
  Night, aurora wallpaper). Gains scrolling columns, the minimap, agent
  presence, and a look that needs no blur or GPU to look finished.

### Afterglow

The wallpaper owns one gradient, lavender to coral to amber
([`gradient.json`](../looks/afterglow/gradient.json), pinned into the scene
spec and tested), with a banded poster sun ringed with ripples and swells
darkening toward the bottom. The accent (`#fd8c60`) is computed from it.
Dark cards float on it with 24 px gaps; the bar is a full-width capsule at
0.8 opacity natively, baked glass (`gap:wallpaper-preblur`) in aspirational.

- Mac: recognizes a vivid wallpaper behind calm dark windows. Gains an
  accent that follows the wallpaper, columns, minimap.
- Hyprland/Omarchy: recognizes a hero-wallpaper look with the palette
  pulled from the picture. Gains an exact, tested derivation instead of
  pywal guesswork, and glass that costs nothing per frame.

### Sumi

Kanagawa ink (`#1f1f28`, paper `#dcd7ba`, gold `#c0a36e`), a hanko-red sun,
misty ridges receding into gold light, a pagoda and a gnarled pine framing
the right edge. A paper-colored ring, a floating capsule bar, foot at 0.9.
It replaced Moonrise (see the verdict).

- Mac: recognizes a quiet, painterly desktop. Gains the strip and the
  signature.
- Hyprland/Omarchy: recognizes the Kanagawa palette Omarchy users know.
  Gains an original ink-wash scene in that palette, columns and minimap.

### Frostline

Alpine dusk: navy (`#151b2e`), a rose-peach accent (`#ffb199`), a frosted
pill bar. Wallpaper: a snow peak lit rose by the last light, a crescent moon
and stars, two rows of pines, and one cabin with its windows lit. Natively
foot at 0.88 over the scene; aspirational adds baked glass under the bar and
the windows.

- Mac: recognizes the airy, glassy feel of a modern desktop. Gains it
  without a GPU, plus columns and minimap.
- Hyprland/Omarchy: recognizes a frosted-glass rice. Gains glass that is
  baked once, not blurred per frame.

## Alternates

| Look | Mood | Palette | Wallpaper | To ship |
|---|---|---|---|---|
| **Matte Ink** | Stealth, mono, square | `#121212`, `#bebebe`, amber `#e68e0d` | an amber halftone sun | Native today; the cheapest look with character |
| **Graphite** | Linear-grade neutral | `#0f1011`, `#f7f8f8`, indigo `#7170ff` | an indigo bloom over a dot grid | Inter; `font-weights` for the 510 weight |

## Wallpapers: the procedural generator

Every lab wallpaper is a scene spec rendered by the generator in
[`src/wallpaper/`](src/wallpaper/): layered primitives (ridgelines with
atmospheric perspective, sun and moon with halos and bands, faceted peaks,
rock spires, forests, gnarled pines, buildings, aurora, water reflections,
halftone, patterns, noise textures, light columns), colored by palette roles
derived from the look, composed against the bar and column geometry. The
same spec re-themes with any look, including one the three-seed generator
made. It is original work under the repository's MIT license.

The lab renders scenes live as SVG (aspirational mode, `gap:procedural-wallpaper`),
so palette edits repaint the wallpaper. Natively a look loads the WebP that
`scripts/wallpapers.cjs` rasterizes from the same spec; the shipped file
is the 2560×1440 column. Sizes from that script (WebP quality 0.9, with
grain):

| Look | SVG | 1920×1080 | 2560×1440 | 3840×2160 |
|---|---|---|---|---|
| Hearth | 90 KiB | 172 KiB | 277 KiB | 590 KiB |
| Linen | 52 KiB | 163 KiB | 252 KiB | 521 KiB |
| Nocturne | 84 KiB | 99 KiB | 152 KiB | 297 KiB |
| Afterglow | 71 KiB | 409 KiB | 721 KiB | 1599 KiB |
| Sumi | 50 KiB | 220 KiB | 382 KiB | 843 KiB |
| Frostline | 190 KiB | 180 KiB | 290 KiB | 576 KiB |
| Matte Ink | 168 KiB | 210 KiB | 298 KiB | 492 KiB |
| Graphite | 1 KiB | 75 KiB | 127 KiB | 271 KiB |

A future scootbg could render a spec itself at wallpaper-set time instead of
loading a WebP (`gap:procedural-wallpaper`): per output, once, on its worker.
In Chromium's rasterizer the flagship scenes take 0.3 to 0.6 s at 1080p and
1 to 2 s at 4K, dominated by the Gaussian blurs and turbulence filters.
The spec bounds that cost: every layer costs the share of the canvas each
of its fills, gradients, patterns, masks and filters covers, a water mirror
doubles everything before it, and the total may not pass 8.5 full-canvas
passes. Calibrated against 300 random valid specs, no valid spec
rasterizes slower than eight canvas-sized blurs (about 0.6 s at 1080p, 2.5 s
at 4K in software), within 1.08x (`lab/scripts/raster-fuzz.cjs`). It also
caps filtered layers at 12, water layers at 2 and estimated elements at
40,000. A CPU vector
rasterizer (tiny-skia or resvg) would be the same order; after that it costs
nothing per frame. What it buys: one small text file per look instead of a
WebP per resolution, exact pixels at any output size, and a wallpaper that
follows the palette. What it costs: a vector rasterizer in scootbg and a
second or two of CPU on a 4K wallpaper change.

## Notifications

Every look draws scootnotify's own header-first card, inspired by Hokum
(github.com/anomalyco/hokum, MIT; spec `NATIVE_CARD` in
`src/tokens/notify.ts`): a 20 px header (the app tile in its OKLCH accent,
the name, the absolute time, close), a hairline rule, the summary in bold
over the body, quiet 26 px buttons with the first tinted by the app's
accent, a 1 px hairline ring (urgent for critical, with a `!` tile), and a
"N more · Clear all" pill. The looks set `width_px = 400`, `border_px = 1`
and radius 20 (the look's own radius when smaller, so Matte Ink stays
square). `lab.notify-card = "header"` (`gap:notify-header-card`) adds the
thesis card's extras, native since 2026-11-29: a 550 title, a 44 px image
at the right, a lit top edge, a contact shadow and the app-color wash,
with relative times said once. `lab.notify-direction` mocks the three
directions of `dev/design/notification-thesis.md`: `list`, `deck` (the
default scootnotify ships; `lab.setNotifyFan(true)` fans it out) and
`spatial` (cards name the column their window sits in). The samples are
the thesis's: a build updating in place, a compositor screenshot event, an
agent waiting on its column, a critical battery.

## Honest gaps to the bar

- Window glass in the lab blurs the sharp wallpaper live; it ignores the
  parallax offset, so a scrolled strip would show the glass slightly off.
  scootbg's baked product would carry the same offset as the wallpaper.
- The app windows are lab drawings themed through the palette, the way a
  GTK theme generated from the look would color them. Real apps follow the
  GTK theme only as far as they honor it (Firefox's content does not).
- Launcher icons are letter tiles in the lab; real scootlaunch draws icon
  theme icons.
- The capture machine has no color emoji font, so emoji render as small
  monochrome glyphs in the screenshots.
