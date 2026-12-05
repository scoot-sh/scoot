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
| Ginger Night | **Hearth** | Clearly better | Sandstone spires against a banded ember sun: an illustration with a real subject where the cat's halftone was texture. The same warm-dark mood, one clay accent, a calm bar band. |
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

## Composition

Each scene names the third of the output its subject sits in
(`composition`: `right` by default, `left` or `center`). scoot opens new
columns from the left edge at 1/2 width, so the side decides when the
subject shows: `right` with one window open, `left` only on an empty
workspace (the first window covers it), `center` half covered by the first
window. `lab.critique()` reports each subject against those layouts
(`wallpaper.layouts`), and `lab.validateWallpaper` warns about a subject
the one-window layout covers before anything renders. Crisp layers stay out
of the bar band and 0.03 of the height below it (the validator's
`keepClear` rule). A counterweight can follow the subject with
`x: { "mirror": "subject" }`. The shipped looks use both outer sides, so the set
does not read as one picture recolored:

| Look | Side | Why |
|---|---|---|
| Afterglow | right | The default look and the first desktop most people see. Its poster sun is the whole picture, so it stays where one window leaves it showing. |
| Linen | right | The light flagship and the `--from-image` base for light images; same reason as Afterglow. Its house and cypresses stand beside the sun. |
| Matte Ink | right | Its halftone field grows out of the lower right; no subject layer, so the side only documents where the mass sits. |
| Hearth | right | The spires and banded sun need the side the first columns leave open: on the left they only show through the window gaps, and the scene has no right-side counterweight (a moon, a tree) to carry the open half. |
| Frostline | left | The snow peak and the lit cabin on the left, mirrored, with the moon moved to the upper right (x 0.78) as a counterweight: one window open still shows the moon over the pines. |
| Sumi | left | The sun and pagoda on the left; the gnarled pine stays at the right edge as the counterweight, so the scene frames both sides. |
| Nocturne | right | The landmark tower at the focus, where the first windows leave the wallpaper open, the moon beside it (focus - 0.13). The city and the aurora run the whole width, so the covered side still has towers and curtains behind the windows. |
| Graphite | none | No focal subject: an indigo bloom over a dot grid. |

## The scoot signature

Elements every flagship shares, so a screenshot reads as scoot without a
logo. Each is cheap because it touches few pixels, or none per frame.

- **A subject in its own third.** Every flagship wallpaper has one subject
  (sun, spires, peak, pagoda, house) in the third its scene's
  `composition` names, and the bar band stays plain sky. The looks do not
  all use the same side (see [Composition](#composition)). The generator
  knows the bar geometry and resolves `focus` to the chosen third.
- **A change that opens from the subject** (native: scootbg's `bloom`).
  A look change arrives from the new wallpaper's subject, the look's
  `[wallpaper] position` (the lab's export writes it from the scene, and
  a test pins each look's to its scene), and spreads outward with its
  front pulled ahead where the picture is bright, so it follows the
  picture's own light; the look's accent glows in the soft front
  (`glow`). Afterglow, Hearth, Frostline, Nocturne and Sumi bloom (1.0 to
  1.2 s); the editorial looks, Linen and Matte Ink, drop a calm curtain
  from the top (0.7 s); Graphite grows from the center with a soft edge.
  Dawn and dusk (led by the picture's light) are kept for a change of
  light, the day/night switch. About a fade's cost per frame or less,
  nothing at idle (`src/transition/field.ts`, twin
  `crates/scootbg/src/transition/field.rs`).
- **Columns of light.** The strip's own proportions in the art: Hearth's
  rock spires, Nocturne's aurora curtains (vertical rays), the `columns`
  primitive.
- **Column minimap** (native: scootbar's `minimap` module, placed after
  the workspaces in each look's `bar.toml`). A slim map of the strip in the
  bar: columns at their widths, the viewport outlined, the focused column
  in the accent.
- **Parallax strip** (`gap:wallpaper-parallax`, cheap). The wallpaper moves
  at 0.15× the column scroll.
- **Lit ring** (native: `shape.ring-glow`, scoot's `focus_ring_glow`). A
  soft bloom of the focused ring's color around its window: the window's
  rounded rect grown 1 px and blurred 12 px, at 0.55 × the strength, drawn
  under every window so it lights the gaps and never a neighbor. Every
  shipped look but Matte Ink sets it: 0.35 in Afterglow, Linen, Hearth and
  Frostline, 0.3 in Graphite, Nocturne and Sumi. The lab's earlier 1 px
  inner line is dropped: it painted over the client's own edge pixels.
- **Window glass** (`gap:window-glass`, cheap). Translucent terminals and
  app panels show the pre-blurred wallpaper. Exact for tiled windows, which
  never overlap; the blur is baked once per wallpaper set. Natively the same
  windows use foot's alpha over the sharp wallpaper (0.86 to 0.92).
- **Source-aware notifications** (`gap:notify-origin`, free). A tiny strip
  glyph in the card header marks the sender's column.
- **Agent presence** (`gap:agent-presence`, cheap). An agent-colored ring
  and "Agent" tag on the window an AI agent acts on, a second cursor, and a
  bar chip saying what it is doing.
- **One app, one color** (native since design-push 2u). One OKLCH hue per
  app name (`scoot_look::app_color`, twin `src/tokens/app-color.ts`),
  searched per look to a readable lightness: the notification tile, halo,
  wash and first button, the notification center's group tile, halo and
  block wash, the launcher's letter tiles and its selected row's wash, and chat
  avatars in the lab, and (since design-push 2w) the focused window's ring:
  its OKLCH hue turns toward the app's hue along the shorter way round, at
  the accent's own lightness and chroma (`shape.ring-tint`, twins
  `rotate_toward_hue` / `rotateTowardHue`), so it never passes through gray
  and its contrast holds: across the twelve hues, against the inactive
  hairline, the window and the background, it stays within 4% of the
  accent's in Afterglow (1.5% below to 3.7% above) and within 5.4% in
  Linen (4.8% below to 5.4% above; against the hairline 5.00-5.53:1 where
  the accent has 5.25:1). Chosen on the
  twelve-hue sweep as the strongest tint where every hue still reads as a
  variant of the look: Afterglow 0.25 (coral to amber, gold or pink; at
  0.35 the teal-side hues reach an olive gold the gradient does not have),
  Linen 0.35 (ink blue to violet or teal; at 0.5 the warm-side hues turn
  plum). The bar's active workspace and the launcher caret keep the plain
  accent.
- **One surface language** (native since design-push 2u). Every floating
  surface takes its spacing and radii from `scootui::surface` (twin
  `src/tokens/surface.ts`): an 8 px step, 16 px pad on cards and the
  center, 8 px on bar popups and dmenu, radius 8 when the look names none,
  rows at radius 8 inset 6, buttons at radius 7, the 22% app wash fading
  out 58% across, and the frosted backdrop's default (`FROSTED`: 30 px
  blur, fill at 80%).
- **Frosted cards and center** (native). Six looks set `[effects]
  backdrop = "frosted"`: the notification cards, their deck, the pill and
  the center show the blurred wallpaper under their fill at
  `backdrop-tint` (Afterglow 0.82, Frostline 0.74, Linen, Hearth, Nocturne
  and Sumi 0.86), blurred by `backdrop-blur` (24 to 30 px). It is the
  wallpaper, baked once per change by scootbg, never the windows behind
  the card. Graphite and Matte Ink stay flat and opaque (`backdrop =
  "none"`): their whole point is the quiet, matte surface. Text is held at
  4.5:1 over the worst wallpaper: the quiet ink is settled against the
  frosted fill over white (dark looks) or black (light ones), plain and
  hovered, and a card's body falls back to the foreground where the wash
  or the lift would take `dim` under; measured over the photo set, every
  card and center ink reads 4.5:1 or more at its worst pixel (record in
  `dev/benches/frosted-backdrops/`). `[accessibility] reduce-transparency`
  in scoot's config makes every one opaque.
- **One shape language.** Status and inputs are capsules (bar, launcher
  field, notification pill, agent chip); content is a rounded rectangle with
  concentric nested radii (`gap:concentric-radii`, free).
- **The lock and greeter, composed for the look** (`gap:auth-*`, the auth
  kit in `src/scene/auth/`). The date, clock, user and field stand on one
  edge in the third opposite the wallpaper's subject (centered for a look
  with no side), over the blurred wallpaper with a scrim strongest behind
  the text and lightest over the subject, solved per wallpaper until
  `foreground` reads 4.5:1, and a faint bloom of the accent behind the
  clock. The field is the only filled surface; a capsule of dots with a
  solid caret and the lit two-tone ring. No ring indicator, no banner.
- **One gap** (native since design-push 2w). The desktop sits on one
  space, scoot's `[layout] gap` (12 by default): between windows, around
  them, under the bar, the bar's own inset (`margin = "gap"`) and the
  notification stack's (an unset `margin_px`), so the cards' top and right
  edges line up with the windows'. Setting `gap` once moves all of them;
  `0` is a flush desktop. Inspired by Hokum's calm spacing; scoot's own
  part is that one setting drives every surface, measured
  (`scripts/gap-measure.mjs`), not matched by hand.

## Flagships

Each flagship lists what a macOS user and a Hyprland/Omarchy user would
recognize, and what they would gain.

### Hearth

Warm graphite (`#1c1b1a`, text `#ece8e1`), one clay accent (`#d97a54`) for
the focus ring and the active workspace, Inter in the shell, a capsule bar
(islands proposed: `bar.shape` is native now, and the generated bar design
picks the shipped shape). Wallpaper: desert spires against a banded ember sun, the first
stars, dunes with print dots. Native: the one 12 px gap, 2 px clay ring and 1 px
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
every window, opaque paper terminals (a photo wallpaper stays around the
windows, never behind the text), a paper capsule bar. Wallpaper: risograph hills in ink blue on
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
every window, the one 12 px gap, a floating mono bar, terminals at 0.86 alpha.
Wallpaper: an invented harbor city at night (`skyline`, archetype
`harbor`, 4 bands, the farthest a hazy sprinkle of lights) under
green-to-magenta aurora curtains (columns of light again). Its landmark
tower stands in the right third, set back from one side under a slanted top,
lit in whole floors with a cyan rim. A crescent moon sits beside it, and the
water breaks every lit window into streaks. The `rain` archetype was tried
here too; its dense layers buried the aurora and the moon. Aspirational adds a periwinkle-to-violet gradient ring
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
Dark cards float on it on the one 12 px gap, the focused ring turns its
hue a quarter of the way toward its app's; the bar is a full-width capsule at
0.8 opacity natively, baked glass (`gap:wallpaper-preblur`) in aspirational.
Notification cards and the center are frosted (tint 0.82, 30 px blur).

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
foot is opaque (the look sets no `terminal` opacity, so 1.0) and the bar
is at 0.68, the least that keeps its
text and inactive workspaces legible over any wallpaper (it was 0.55,
which a bright photo washed out to 3.5:1). The cards and the center are
frosted natively, the most of any look (tint 0.74, 28 px blur);
aspirational adds baked glass under the bar and the windows.

- Mac: recognizes the airy, glassy feel of a modern desktop. Gains it
  without a GPU, plus columns and minimap.
- Hyprland/Omarchy: recognizes a frosted-glass rice. Gains glass that is
  baked once, not blurred per frame.

## Alternates

| Look | Mood | Palette | Wallpaper | To ship |
|---|---|---|---|---|
| **Matte Ink** | Stealth, mono, square | `#121212`, `#bebebe`, amber `#e68e0d` | an amber halftone sun | Native today; the cheapest look with character |
| **Graphite** | Linear-grade neutral | `#0f1011`, `#f7f8f8`, indigo `#7170ff` | an indigo bloom over a dot grid | Inter at `fonts.ui-weight = 500` (Linear's 510 is between Inter's static faces, so the lab and a static install would draw 600 for it) |

## Wallpapers: the procedural generator

Every lab wallpaper is a scene spec rendered by the generator in
[`src/wallpaper/`](src/wallpaper/): layered primitives (ridgelines with
atmospheric perspective, sun and moon with halos and bands, faceted peaks,
rock spires, forests, gnarled pines, buildings, a city skyline with lit windows, bridges, aurora, water reflections,
halftone, patterns, noise textures, light columns, and three WebGL layers: a
fragment shader from a curated list of programs (the groove sun among them), a 3D terrain, and a lit 3D
still of props in a room), colored
by palette roles derived from the look, composed against the bar and column
geometry. The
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
| Nocturne | 237 KiB | 174 KiB | 246 KiB | 423 KiB |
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

## The scene library

Wallpapers that belong to no look, in [`src/scenes/`](src/scenes/): they
name only roles, so each takes the colors of whatever look composes it. The
eleven WebGL scenes (all but Observatory, the five cities, Harbor bridge and Rooftop dusk) are built on the WebGL layers and keep the signature: a subject in the
right third (the default composition), a calm band under the bar. Their sky is the same four stops,
from roles chosen to land on afterglow's own gradient (the `blue` and
`magenta` terminal hues mixed toward the sky, `glow`, then `yellow`): under
afterglow it reads lavender to coral to amber like the look's own wallpaper;
under linen, dusty blue to blush to peach, the light look's ink blue and
coral.

| Scene | What | Under afterglow | Under linen | Cost |
|---|---|---|---|---|
| **Ember range** | A snow-capped range in 3D (`terrain3d`, solid, `hour: "golden"`): a low sun from the right rakes the slopes and casts long shadows down the valley, fog pooling in it and glowing toward the sun | warm umber slopes over dark shadowed ground, the sky's coral carried into the land | a pale, sunlit snowfield with blue shadows on a pale sky | 8.10 |
| **Alpenglow** | The same range at blue hour (`hour: "blue"`): the sun has set for all but the snow on the peaks, which keeps a pink rim, violet fog in the valleys, a crescent moon | a violet range under a deep lavender sky | a blue range under a pale blue sky, the peaks pink | 7.99 |
| **Gridline** | A wireframe valley (`terrain3d`, wireframe) runs flat to a banded sun between ridges: the strip's grid drawn to the horizon | coral lines on a dark floor, the retro grid | ink-blue lines on paper, a blueprint | 8.32 |
| **Dune sea** | Crescent dunes in 3D (`terrain3d`, `shape: "dunes"`, `hour: "golden"`) under Ember range's sky: a low sun from the right lights each windward face and leaves the slip faces in shadow, the crests bending into crescents toward the horizon | copper dunes under a lavender-to-coral sky, the strongest of the three shapes | pale dunes, white where the sun reaches and blue in shadow | 7.96 |
| **Mesa dusk** | Flat-topped mesas in 3D (`shape: "mesas"`, golden): three terraces of banded cliffs step down to a valley that runs to the sun, haze on the floor | rust cliffs with darker strata under a lavender-to-coral sky | pale benches in blue shadow, the far rims lit pink | 8.22 |
| **Snowfield** | A wind-smoothed snowfield in 3D (`shape: "snowfield"`, `hour: "blue"`) under Alpenglow's sky: only the highest drifts keep a pink light, the hollows lie in blue shadow, a crescent moon above | pink drifts over violet snow under a dusky violet sky | pink drifts on pale blue under a pale sky | 7.24 |
| **Silk** | Streaked silk clouds (`shader`, warp stretched along the horizon) over receding ridges, the sun setting behind the farthest one | coral and lavender silk | blush and mauve silk | 6.45 |
| **Side B** | A turntable on a wooden desk at dusk (`scene3d`): the record's grooves, track gaps and a warm sheen wedge, the strip glyph on its label, a sleeve leaning back beside the deck and a short stack, lit through a window whose glass shows the scene's own banded sun; the light falls in 4 poster bands, with contact occlusion under every foot and sleeve | a dusky mauve room, a cream deck on warm wood, a pale banded sun in the window | a pale mauve room, an ink-blue deck and sleeve on light tan wood | 6.14 |
| **Night desk** | A desk at night facing a two-pane window streaked with calm rain (`shader` rain, clipped to the glass) over a row of towers with a few lit windows; a desk lamp (`scene3d`) throws a warm pool in 4 poster bands across a tape deck with lit VU meters, a cassette spilled from its case, headphones whose cable loops toward the deck and a mug with a thin steam wisp: cool window light against the warm lamp | under nocturne an indigo room, the warm pool and meters against a blue city; under hearth all amber | (a night scene: under linen it turns into a pale room, which is not what it is for) | 8.42 |
| **Side A** | The groove sun (`shader`, grooves): a record, tilted a little, setting into the swells, its grooves catching a bow-tie of light, a label in `accent-2` | a peach record with a lavender label in the coral dusk | a terracotta record with a plum label in the blush dusk | 2.01 |
| **Observatory** | A white dome with its slit open and a warm beam rising (`building`, observatory) on the highest ridge, star trails (`stars`, `trails` 0.42) circling a pole in the open third above it, dusk glowing behind the range; SVG only | warm-tinted trails over a lavender-to-coral horizon, the range in mauve | ink trails on a paper sky, like a plate exposure | 1.41 |
| **Harbor** | A city at dusk across the harbor (`skyline`, archetype `harbor`): lit windows in runs, water towers and masts, the landmark against the low sun, all of it mirrored in the water | dark plum towers with amber and coral windows on the lavender-to-coral sky | blue-gray towers on a blush sky, the reflection in pale violet | 2.74 |
| **Rain city** | A rain megacity at night (`rain`): tall slabs in four layers, mist between them, masts with beacons, the landmark slab | near-black slabs with cyan and magenta windows | pale slabs in a soft haze | 4.59 |
| **Desert city** | A low, warm city at dusk (`desert`): flat roofs and small domes, a needle tower with a lit deck beside a banded sun, dunes in front | ember dusk, black dunes | peach dusk, blue dunes | 1.16 |
| **Riverside** | An old riverside town at dusk (`riverside`): stone rows with gables, domes and spires, a domed hall with a lantern, the river mirroring it | dark rows on the coral sky | blue-gray rows on blush | 2.04 |
| **Alpine town** | A small town at night under a faceted mountain (`alpine`): steep gables, a slender tower with a pyramid roof, snow in front, the moon | dark gables under a gray range | pale town under a pale range | 0.52 |
| **Harbor bridge** | A suspension bridge (`bridge`) across a bay at dusk in the right third, its deck lamps lit, the sun setting by the main tower behind two low misty ridges, all of it mirrored in still water; afterglow's four-stop sky | a black bridge and a warm lamp line on the coral and lavender sky | an ink-blue bridge on a blush sky | 2.35 |
| **Glitter sea** | A low sun over an open sea in perspective (`shader`, `sea`), its light broken into a path of glitter under it, the far water fading into the horizon's glow | a coral path on lavender water | a peach path on pale blue water under a red sun | 4.86 |
| **Rooftop dusk** | A city roof in the foreground (`rooftop`) at the edge beyond the focus: a wooden water tower, a vent stack, two AC boxes and a string of warm bulbs between two poles, a thin lit rim on the parapet; the sun going down behind three misty ridges; afterglow's four-stop sky | a black roof and a warm bulb string against the coral sky | an ink-blue roof on a blush sky, the bulbs faint | 0.83 |

Cost is the raster budget's full-canvas passes (the budget is 8.5). The
WebP each bakes to at 2560x1440 (`scripts/wallpapers.cjs --scenes`): Ember
range 278 / 283 KiB, Alpenglow 267 / 187 KiB, Gridline 344 / 319 KiB, Dune
sea 274 / 278 KiB, Mesa dusk 275 / 277 KiB, Snowfield 261 / 262 KiB, Silk
261 / 182 KiB, Glitter sea 216 / 173 KiB, Side A 376 / 370 KiB (afterglow / linen), Side B 420 / 428 KiB (416 KiB
under hearth); Observatory 257 / 252 KiB (and 248 KiB under Nocturne, 267 KiB under Frostline). Harbor 273 / 247 KiB, Rain city 394 / 302, Desert city 153 / 152, Riverside 216 / 209, Alpine town 160 / 138, Harbor bridge 238 / 222, Rooftop dusk 146 / 146.

Side B is the first `scene3d` scene: a record player on a desk, framed so
the deck fills the subject third and reads at thumbnail size, with the
window's light falling across the wood in long bars. It stays a library
scene. Judged at thumbnail and full size against each look's wallpaper by
the bar above, it does not clearly beat any of them: the left two thirds,
where the first windows open, are the room's wall and desk, darker than a
look's sky, so a dark look's windows sit on a darker wallpaper than today,
and the sky, each look's strongest color, is the window's share of the
canvas. It is a convincing lit still (real depth, contact shading, one
strong light), which Music Desk's isometric clip-art was not, and the
candidate for an alternate wallpaper (Afterglow or Hearth) if a look wants
a room instead of a landscape.

Night desk is the second `scene3d` scene and the first with two light
temperatures: the window's cool fill and ambient (`sky-mid`) against a
lamp bound to its prop (`light.lamp.on`), which sits at the bulb, points
along the shade with a 60-degree cone and a warm color (`yellow` mixed
toward `sun-low`, since a dark look's `glow` can be cool: nocturne's is
periwinkle). The light is clamped before its poster bands, so the pool
never burns out. The lamp is the subject in the right third with the
window behind it; the left two thirds are a dark, plain wall over the
desk, calm behind windows. The rain is drawn before the scene3d layer,
so the wall around the opening hides it outside the glass. Its rectangle
is the glass's box at the default composition, widened to cover the box at
16:9, 16:10 and 21:9 (16:10 reaches furthest left). Under a left or center composition the camera
trucks and the glass moves off that box; use the `set:window.tl` and
`set:window.br` anchors there, which price the rain as full-canvas and
need a cheaper scene3d layer. It stays a library scene: judged against
nocturne's, graphite's and hearth's wallpapers it is a convincing still,
but the room is darker than each look's own sky, so a dark look's windows
would sit on a darker wallpaper than today (Side B's finding), and it was
not judged on full-desktop shots.

**Side A against Afterglow's own wallpaper** (2026-12-01): not clearly
better, so Afterglow keeps its poster sun. The record reads as a record
first and a sun second: its grooves and label pull the eye inward and darken
the disc, where the banded poster sun is the brightest thing on the desktop
and carries the whole picture at thumbnail size. Side A is the calmer
picture and the music-inspired one; it ships as a library scene.

Observatory was also tried under Nocturne and Frostline, the looks whose
night skies suit it. On the full default desktop it holds the open third
well, but it is not clearly stronger than either look's own wallpaper
(Nocturne's aurora and lake, since replaced by the harbor city, and
Frostline's lit cabin), so it ships as a
library scene and no look changes.

The city scenes are SVG only (no WebGL), one per skyline archetype: five
cities of scoot's own, none a real place, none of their towers modeled on a
real building. Harbor and Riverside use the WebGL scenes' sky roles, so
under afterglow they sit on the look's own gradient. Each keeps its
landmark in the right third, the side the first windows leave open; on the
default desktop it shows beside the browser. Harbor's night twin is
Nocturne's own wallpaper (above), which replaced Nocturne's low-poly peaks:
on the full default desktop the lit city under the aurora carries the open
third far better than the peaks did, where only the aurora showed beside
the windows.

Harbor bridge is SVG only too: a suspension bridge (`bridge`) with its main
tower in the right third. In the default desktop the main tower, the sun and
the side span show to the right of the windows; the second tower is under
them. `lab.critique()` reports the same issues as each look's own wallpaper
(afterglow's bar-over-wallpaper APCA notes improve from Lc 35.6 to 39.8: the
bar sits over the darker sky top). `lab_sweep` keeps it calm under the
windows: 48 hangers hold afterglow's busiest layout (two columns) at a Sobel
mean of 57 against the advisory 60, where 72 measured 65 (the comb and its
reflection are the edges there). It ships as a library scene, not a look's
wallpaper.

Rooftop dusk is SVG only: a roof in the foreground (`rooftop`) at the edge
beyond the focus. In the default desktop the roof, the water tower and the
bulbs show to the right of the windows, under the sun. `lab.critique()`
reports the same issues as each look's own wallpaper, and `lab_sweep` keeps
its Sobel mean under the windows at 6 to 22 (advisory 60) across `props`,
`top` and seeds. It ships as a library scene, not a look's wallpaper.

Candidates rendered and left out: a full-canvas gradient mesh with a ringed
sun (`mesh`; pleasant but generic next to afterglow's own poster sun), a 3D
valley in contour lines (the lines read as noise at desktop size), a sky of
the look's raw derived roles (near black under afterglow, so the dark
windows sat on a dark wallpaper) and water caustics below the horizon (the
caustic field clipped to a white band; the `caustics` program has since been
removed for its license). A library scene reaches scoot as the WebP of a
look that composes it. The lit hours suit two looks' next wallpapers: Alpenglow
under frostline (a 3D successor to its SVG peak: navy sky, pink peaks) and
the golden Ember range under hearth (warm umber land under its ember sky).

The terrain shapes (2026-12-01) were judged against the looks they suit,
and none replaces a look's wallpaper. Hearth was the natural candidate for
mesas: Mesa dusk was recomposed on hearth's own sky, glow and banded sun
and compared with its spires. The 3D mesas read softer and muddier at
desktop size than the crisp silhouettes, and the flat poster with print
dots is hearth's identity, so hearth keeps it. Dune sea is the strongest
of the three, a candidate for an afterglow alternate, but it is a lit,
photographic picture where afterglow's banded sun and flat ridges are a
graphic one. Snowfield is too empty to replace frostline's peak and cabin;
it suits a minimal winter alternate. Rejected while tuning: dunes taller
than their spacing allows (their slip faces stood near vertical and the
grid striped them; the slip face now keeps sand's angle of repose), mesas
from sharp ridged noise (jagged spikes in front of the caps) and a
snowfield whose hollows took `low` outright (the flattened ground near the
camera turned one flat blue). Mesa dusk's cliffs are kept at least three
grid steps wide (a narrower one pleats along its rim), which softens them
at the detail the budget allows; broader features (scale 14) keep its
buttes clean. Dune sea keeps its wavelength 5 times its height, so its
tallest crests still have slip faces.

The glitter sea was also tried in two looks' own scenes, and neither
switched. In afterglow it replaced the sine swells under the banded sun (a
coral path on lavender water, `sea` at 4 octaves): the strongest
afterglow render so far, but its scene costs 7.93 against the 4.25 a
shipped look may spend (half the budget, so a remix has room; the layers
besides the swells already cost 3.45, and a GL layer adds at least 1.4),
and a GL layer in the default look's scene would make `lab.generateLook`,
which starts from it, refuse in a page without WebGL2. In nocturne a moon
path replaced the mirrored lake under the peaks: the moon had to drop
toward the horizon to cast a path (at its own height the path falls below
the screen), which pulls it off the centered composition, and the mirror of
the peaks is the look's own. A look can still compose Glitter sea, or a sea
of its own, as its wallpaper.

### Flat, duotone, line-art and pixel-art scenes

Six more, at least one per style, built on the flat, line-art and filter
layers (`fill`, `emblem`, `linework`, `duotone`, `pixelate`, `outline`).
Every subject sits at the focus in the right third, and the band under the
bar stays one flat color. The duotone and pixel scenes draw their picture in
grays (`black` and `white` mixed), so its tones are the same under every
look, and only the filter's ramp takes the look's roles.

| Scene | Style | What | Under afterglow | Under linen | Cost |
|---|---|---|---|---|---|
| **Flat planet** | flat | A ringed planet in flat fills, a flat highlight and a hard offset shadow, on a field of the `blue` hue over a darker ground band | a peach planet on afterglow's lavender, the bar's own hue | a coral planet on a bold ink-blue field | 0.24 |
| **Pixel planet** | pixel, flat | Flat planet through `pixelate` (12 px cells, color mode), crisp stars drawn after it | the same planet as 16 px pixel art at 2560 | the same, coral on blue | 2.69 |
| **Duotone range** | duotone | A misty range and a setting sun in grays, a texture over them, then `duotone` from `ground` to `glow` | black to coral, a print of a sunset | ink blue to salmon, the classic blue and peach duotone | 2.69 |
| **Ink range** | line art | A sky, a sun and five ridges traced by `outline` on a flat ground, the sun filled in `accent` after it | light lines on a dark ground, a coral sun | ink-blue lines on paper, a blue sun | 3.67 |
| **Engraving** | line art | Six ridgelines as `linework` strokes with six fading hatch lines each, nearer land hiding the hatching behind it, a small `accent` sun above | an etching in light lines | an etching in ink blue | 0.69 |
| **Pixel dusk** | pixel | A sunset over four ridges in grays, then `pixelate` (10 px cells) to a ramp from `ground` through `glow` to `sun` with a Bayer dither, stars over it | black, rust and coral dithered bands, a peach sun | blue, mauve and salmon bands | 4.66 |

The WebP each bakes to at 2560x1440 (afterglow / linen): Flat planet 60 /
49 KiB, Pixel planet 11 / 12 KiB, Duotone range 465 / 279 KiB, Ink range
87 / 80 KiB, Engraving 216 / 209 KiB, Pixel dusk 172 / 222 KiB.

Candidates rendered and left out: a flat peak and a flat wave (the peak
read heavy under afterglow's near-black ground and washed out under linen;
the wave's curl reads as a hook at desktop size), a duotone of dunes drawn
in the look's own roles (under linen every tone sat in the light half of
the ramp, so the duotone was nearly white: drawing the source in grays fixed
it), a tritone of the duotone range (`ground`, `glow`, `paper`: the white
sun was the loudest thing on the desktop), a pixel sunset quantized from the
look's raw roles (near black under afterglow, a blank blush under linen),
the same sunset with a dither under the bar (`lab.critique()` flagged the
bar band as busy; Pixel dusk's sky now holds a flat level there), a
duotone of Ember range (it composes with the GL layer, but under afterglow
the range went to black: dark windows on a dark wallpaper) and a hatched
range with a ringed sun crossing the ridgelines (the hatching read as
railway tracks).

### Style-chain scenes

Scenes that end with a [style chain](README.md#the-style-chain).

| Scene | Chain | What | Under afterglow | Under linen | Cost |
|---|---|---|---|---|---|
| **Stipple dusk** | `quantize` | A sunset over four misty ridges, then `quantize` to four roles (`ground`, a lavender sky mix, `glow`, a light `sun` mix) with a blue-noise dither at 2 design px cells, spread 0.8 | a lavender and coral stipple print, near-black ridges, a pale sun | a dusty-blue and salmon print, ink-blue ridges, a coral sun | 2.76 |

Its WebP at 2560x1440 is 1206 / 508 KiB (afterglow / linen): a dither
compresses worse than smooth gradients. The bar band keeps the flat sky
color (`quiet` 0.6). Left out: three roles only (under afterglow the sky
went one flat mauve), a fifth `far` role (a brown band took over the
ridges under afterglow), and `mix(yellow, white)` for the sun (under linen
it matched the glow and the sun vanished).

## Type

Shell text has the look's weight: `fonts.ui-weight` (500, medium, in every
look that sets one) is the bar's and the launcher's text, drawn in the
family's nearest face by CSS's matching rule in the lab and in scootui
alike: Inter's Medium file, or a variable Inter instanced at 500. The
notification card keeps a regular body under its 600 summary, so the
hierarchy holds; `<b>` draws the Bold face and `<i>` the Italic one (a
family with no italic is slanted, as a browser slants it). The center draws
its summaries at the same `title.weight`, its header and tiles bold. The
lab loads Inter's static 400 to 700, so a weight between them draws the
face that rule picks (LAB_APPROXIMATIONS `weight-between-faces`); the
shipped looks use only 500 and 600 (Matte Ink, Nocturne and Sumi leave
`fonts.ui-weight` unset, so 400).

## Notifications

Every look draws scootnotify's Wash card (spec `NATIVE_CARD` in
`src/tokens/notify.ts`, the twin of `crates/scootnotify/src/view/layout.rs`;
the decision is in `https://linear.app/yackey-labs/document/notifications-in-scoot-design-thesis-4743ed8309d9`): no header row and
no rule; a 36 px app tile with a soft halo of the app's OKLCH accent at the
left; the accent washed faintly across the card's left; the summary at
`title.weight` 600 (a real SemiBold face, the one every Inter install and the
lab's web fonts have) over a regular body; a 44 px image in its own column at the right; a rounded progress bar; quiet buttons, the
first tinted; a meta line last ("foot · now", said once for a burst); a lit
top edge on dark looks; a 1 px ring (urgent, with a `!` tile, for critical);
and a "N more · Clear all" pill. `lab.setNotifyHover(0)` rests the pointer
on a card: it lifts, the meta line reads "Go to foot →", and the close button
shows. `lab.notify-direction = "deck"` draws the opt-in `stack = "deck"`
(`lab.setNotifyFan(true)` fans it out); `"tether"` adds a column map under
each card (`gap:notify-tether`, not native). The samples are the thesis's: a
build updating in place, a compositor screenshot event, an agent waiting, a
critical battery. Native but not mocked here: the exit motions (dismissed
slides to the edge, expired glides up toward the bar).

The notification center (spec `NATIVE_CENTER`, twin of
`crates/scootnotify/src/center/layout.rs`) carries the same language into
its groups: each app is one block on the one 12 px gap, with no hairlines
(the panel's fill lifted half a hover step, the app's wash, a lit top edge
on dark looks), led by the card's glowing tile, with the app and its count
on a head line beside it. Its rows read title, body, progress, then a meta
line with the time; under the pointer the meta line says "Go to foot →"
and the row's dismiss button shows, so where a click goes and how to
dismiss are never confused. A critical row sits on a faint urgent tint
with a "!" badge. A dismissed row slides toward the near edge as it fades,
and the rows under it close the gap once it is half out. `lab.setCenter`
picks among three directions: `wash` (native), `islands` (each group its
own floating card) and `rail` (a plain panel, a spine in the app's color
per group).

## The greeter

scootgreet's login screen, mocked in the lab before any native UI exists
(`gap:greeter` in [`src/fidelity.ts`](src/fidelity.ts): nothing of it ships
yet). It follows the input-components UX brief
(`https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf`, direction C and
"Greeter in the same grammar"); the field, pickers, power confirm and clock
are placeholders for the scootui input components and swap in when they
land. `lab.setGreeter({ open: true, ... })` or the **Greeter** surface
toggle shows it; every state is switchable there and from the controls
that appear beside the toggle.

**The default: Editorial.** The text column sits in the third opposite the
wallpaper's subject, read from the scene's `composition`: right (Afterglow,
Linen, Hearth, Matte Ink, and Graphite, which states none) puts it at the
left, left (Frostline, Sumi) at the right, as on the lock screen, 8 % of the width in (152 px at 1920, capped at 240). From the top: the
date as a small-caps kicker, the clock (output height × 0.15 on the 8 px
step, 160 px at 1080, weight 300 on dark looks and 400 on light), then the
form. A scrim of `background` is baked over the sharp wallpaper, strongest
behind the text (0.55 dark, 0.30 light) and lightest over the subject (0.25,
0.10), with one faint `accent` bloom behind the clock, so the subject stays
vivid and no panel is drawn. Power sits in the subject's corner, 24 px in,
far from the field. A centered composition (no shipped look has one) and an output
narrower than 1.25:1 fall back to the hero direction.

Why it wins over the alternates, judged on the full screen in Afterglow and
Linen: it is the one layout no reference uses (macOS, GNOME, Windows and
hyprlock all center), it keeps the look's wallpaper as the hero beside the
type the way every scoot scene is composed around the strip, and it costs the
least natively (no panel, no blur; per keystroke only the field repaints).
A Mac user still finds a big clock and an obvious field focused at once; a
Hyprland or Omarchy user sees a composed screen rather than a stack of
widgets.

**The alternates** (`variant`): `hero` (B: centered, the clock first, the
avatar, name and field below, a flat scrim), `card` (A: the clock over a
frosted card holding the user and field) and `column` (the form in a frosted
1/3 column on the one gap at the left edge, where the session's first column
opens). Hero is the most Mac-like and the editorial direction's fallback;
card reads as a polished GDM; column was this pass's own idea, strong on any
photo since its panel carries the contrast, but it covers a third of the
wallpaper and costs a baked blur. A fifth, a bar-like capsule on top with the
form as one capsule at the bottom, was tried and dropped: it read as a
desktop already running.

What every direction shows (`src/greet.ts`, pinned by `tests/greet.test.ts`):

- **Who.** By default a typed `Username` field: nothing enumerates
  `/etc/passwd`. When `greet.toml` lists users, each shows by its full name,
  the login name in its place when the full name is empty and under it when
  two users share one, with an initials circle in the user's own color
  (`app_color` of the login name: one user, one color). "Other…" is last.
- **The field.** A 360×48 capsule (320×44 on an 800-class output) with the
  auth kit's props, shared with the lock screen: `state` (`idle`, `typing`,
  `checking`, `failed`, `lockout`, `disabled`), `echo` (a PAM visible prompt:
  the typed name, an OTP) and `prompt` (PAM's prompt, the placeholder).
  `idle` is quiet (40 % fill, no ring); `typing` has the 2 px `accent` ring
  with a `background` halo; `failed` zeroes the entry, shakes once and rings
  `urgent`; `checking` rings `dim` with a spinner. Dots are 8 px circles, the
  caret is solid, and a trailing slot holds the layout chip (only with more
  than one keymap group), Caps Lock, the failure `!` or the spinner.
- **Messages.** Under the field, a MessageLine of kind `info`, `error` or
  `lockout`, in `foreground` (the ring carries the color), after the
  greeter's own lines: "Caps Lock is on" (weight 500, never `urgent`, only on
  a focused field that is not echoed) and "Signing in…" while checking.
- **Scenarios** (`lab.setGreeter({ scenario })`, presets over the field):
  `idle`, `typing`, `checking`, `failed` ("That password didn't work. Try
  again." or, after a typed name, "That username and password didn't match.
  Try again."), `lockout` (the greeter's own, below), `info` (an info line
  with PAM's wording, bounded, while the field stays idle), `otp` (the same
  field with `echo` on and the prompt "Verification code", after a checked
  "Password" row) and `expired` (the same field with the prompt "Retype new
  password", after "Current password" and "New password" rows, and PAM's text
  as an info line).
- **Lockout.** scootgreet applies its own uniform backoff after every failed
  attempt, whatever the cause (a wrong password, an unknown user,
  pam_faillock), on top of PAM, and owns the countdown. The text is the same
  in every case, so it never tells whether an account exists. With a typed
  name, pam_faillock's own "account locked" wording would confirm the account,
  so the greeter's text shows in its place. Once the time is up the line goes
  and the field is live again: never "Try again in 0 seconds". (This replaces
  `https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a`'s "Lockout and rate limits are PAM's job", which
  the scootgreet crate PR updates, and, for a typed name, the input-components
  UX brief's verbatim pam_faillock lockout text in §1.5 and §4.)
- **Untrusted text.** PAM messages, GECOS names and session names are
  stripped of control characters (C0, DEL, C1, and the bidi embedding,
  override and isolate controls) and cut at a character boundary with "…":
  messages at 512 bytes, names at 128. At most 4 PAM messages show, the
  newest, each row clamped to two lines. No markup is interpreted.
  `lab.setGreeter({ scenario: "info", pam: [...] })` feeds arbitrary messages
  through the same bounds.
- **Session.** A quiet "scoot ▾" chip under the field, only when more than
  one session is installed; it opens a popup in the bar-popup language.
- **Power.** Suspend, Restart and Shut down as 40 px frosted circles.
  Suspend acts at once; Restart and Shut down swap the row for "Shut down
  now?" [Cancel] [Shut down], Cancel focused, no countdown, reverting after
  10 s without input.

Tokens (`src/tokens/greet.ts`): `GREET` (clock scale and clamp, kicker, field,
avatar, rows, chip, power, ring, shake, busy timings, editorial x), `SCRIM`
per polarity, `GLOW_ALPHA`, and `greetColors` (field fill: the surface lifted
half a hover step at FROSTED's tint; selected: the ladder's selected step;
hairline; the text on an `urgent` fill). The component sizes are the ones the
brief proposes for `surface.ts`; they move there with the scootui input
components.

Native cost: the wallpaper, scrim, glow and (for the panel alternates) the
blur are baked once per output size into one buffer; per keystroke only the
field's rect repaints; at idle only the clock's rect, once a minute. A lockout
is not idle: while one is active its countdown wakes once a second with a
minute or less left, and above that at whole minutes measured back from the
lockout's end, on its own timer rather than the clock's (`lockoutWakeMs`).
Each native effect it needs is listed under `gap:greeter`.

## Lock screen

Every look draws scootlock's editorial lock (spec `https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234`,
mock `src/scene/lock/`; `gap:scootlock` until the crate lands, so native
mode still shows swaylock-effects). The text column takes the third
opposite the scene's `composition`, the same side table as above: left for
Afterglow, Linen, Hearth, Matte Ink, Nocturne and Graphite, right for
Frostline and Sumi; a centred subject (no shipped look has one) or an output
narrower than 1.25:1 falls back to a centred hero clock. Down that one edge: the date in spaced
capitals, the clock at 15 % of the output height (light weight on dark
looks, regular on light ones), the user's initials tile in their own color
beside the name, the 360x48 capsule field and a two-line message row. The
backdrop is the pre-blurred wallpaper under a scrim of the look's
background that is heaviest behind the text and lightest over the subject
(0.55 to 0.25 on dark looks, 0.30 to 0.10 on light ones, raised until every
ink of the column, the 80 % kicker included, reaches its contrast over the
pixels under it), plus a faint accent bloom behind the clock. Nothing from
the session shows. `lab.setLock({ state, caps, layout, message, output })`
draws each field state and the clock-only view of other outputs.

## Window switcher

Alt+Tab (or Super+Tab) is scoot's own: the compositor keeps the focus
history and the keys, and `scootlaunch --switcher` draws what it says
(`src/scene/Switcher.vue`, tokens in `src/tokens/switcher.ts`, the twin of
`crates/scootlaunch/src/switcher/model.rs` and `paint.rs`). It is the
launcher's panel, so the two read as one family in every look: the same
fill, 2 px `focus` border, radius and shadow, centered on the output. One
136 px card per window, most recent first, the previous window selected: the
app's letter tile (or icon) in its color, the title cut with an ellipsis, and
under it what only scoot can show, where the window sits: its workspace
number and one bar per column of that strip, its own lit in the app's
color, the bar's minimap in miniature. The selected card lifts 20/255 toward
the ink, carries the app's wash (lowered until its title reads at 4.5:1) and
a 2 px ring in the exact color the window's focus ring takes when it lands
(`shape.ring-tint` included), so the card and the window agree. A quick tap
shows nothing: the strip appears only after 130 ms. Not mocked: the lab
orders cards from the scene rather than real recency (`LAB_APPROXIMATIONS`).

## The look picker

`scoot look pick` (Super+Shift+p) opens `scootlaunch --looks`, mocked in
`src/scene/picker/` (Alt+Shift+p in the lab). One column per look, in
catalog order: a mini desktop drawn in that look's palette over its wallpaper,
its name and two lines of description, then the wallpapers it can wear
(its own first, then every other installed look's). The pane is as tall
as one column, so no band sits empty under the others; the strip scrolls
to keep the focused column centered once the looks outgrow the output.
The pane is the launcher's surface over scootbg's blurred lock picture,
tinted to the opacity that holds the foreground at 4.5:1 over the worst
wallpaper pixel, its plain text at the launcher's `fonts.ui-weight` and its
labels bold; the quiet ink steps toward the foreground until it reads
too (`inks.ts`, the twin of `crates/scootlaunch/src/looks/inks.rs`). The
focused look previews live after 150 ms; Enter keeps it, Esc restores the
look and wallpaper it opened on.

## Honest gaps to the bar

- No shipped look sets `bar.shape` or `bar.chrome` yet: every look keeps
  the full-width bar. Capsules and chips are native now (scootbar
  `render/shape.rs`); the generated bar design (`bar-design-generator`,
  the editor's Bar tab) picks per look.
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
