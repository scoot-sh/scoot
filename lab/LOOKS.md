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

## Judging a look

A look is judged in one scene shared by every look, the lab's
`wallpaper-forward` layout preset (its default): one half-width column
holding a browser over a music player, a terminal floating low beside it,
one notification and the bar, with about half the output left to the
wallpaper. The browser shows a studio-craft article, so nothing on it
repeats a wallpaper's motif. The apps take the look's palette (GTK-style),
so every look dresses the same desktop. The `classic` preset (a terminal
over a music player beside a browser, two thirds covered) is the earlier
judging scene, kept for comparison. Looks
are compared side by side in that scene, native against native, at full
size and at contact-sheet thumbnail size. A look, or a new wallpaper for
one, that is not clearly better than what it would replace does not make
the cut.

**Afterglow is scoot's default look**, and the base
`scoot look new --from-image` extends for a dark image; Linen is the base
for a light one. A retired look's name applies its replacement (see the
site's Theming page).

Range: dark (Hearth, Nocturne, Afterglow, Sumi, Frostline) and light
(Linen); calm (Hearth, Linen, Sumi) and expressive (Afterglow, Nocturne,
Frostline); landscape (Hearth, Linen, Sumi, Frostline, Nocturne) and graphic
(Afterglow, Matte Ink, Graphite); cheap hardware (Matte Ink: no radius, no
shadow, no translucency, mono text).

## Composition

Each scene names the third of the output its subject sits in
(`composition`); how that decides when the subject shows, and the
keep-clear rules around the bar, are in the README's
[Designing with an agent](README.md#designing-with-an-agent). The shipped
looks use both outer sides, so the set does not read as one picture
recolored:

| Look | Side | Why |
|---|---|---|
| Afterglow | right | The default look and the first desktop most people see. A painting (ESO's Proxima b), mirrored so the sun sits low in the right third over the ridge, where one window or the wallpaper-forward layout leaves it showing; the rock spur fills the left. The lock text goes left (`[apps.scootlock] text-side`). |
| Linen | right | The light flagship and the `--from-image` base for light images. A photo (Rodion Kutsaiev's cloudy sky), mirrored so the big cumulus sits in the right third, smaller clouds to its left. The lock text goes left. |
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
  in the accent. An empty workspace keeps the capsule's room and draws
  nothing in it.
- **Parallax strip** (`gap:wallpaper-parallax`, cheap). The wallpaper moves
  at 0.15× the column scroll.
- **Lit ring** (native: `shape.ring-glow`, scoot's `focus_ring_glow`). A
  soft bloom of the focused ring's color around its window: the window's
  rounded rect grown 1 px and blurred 12 px, at 0.55 × the strength, drawn
  under every window so it lights the gaps and never a neighbor. Every
  shipped look but Matte Ink sets it: 0.35 in Afterglow, Linen, Hearth and
  Frostline, 0.3 in Graphite, Nocturne and Sumi. No inner line: it would
  paint over the client's own edge pixels.
- **Calm ring, faint edge** (native: `shape.ring-chroma`,
  `shape.ring-edge`). The focused ring keeps 2 px but only 70 % of the
  accent's OKLCH chroma, at the accent's lightness and hue (twins
  `scale_chroma` / `scaleChroma`, pinned by
  `tests/fixtures/ring-chroma-sweep.json`), so the glow carries focus and
  the ring stops shouting; it still clears 3:1 on the background
  (`ring/background`, refusing). Matte Ink keeps its one amber at full
  strength and Sumi's paper ring has no hue to calm. Every unfocused window
  wears a 1 px edge of the look's foreground at a low alpha
  (`focus_ring_inactive_color = "#rrggbbaa"`): each look's alpha puts the
  edge at about 1.45:1 on its own background (0.14 in Afterglow,
  Frostline, Graphite and Hearth, 0.16 Sumi, 0.17 Nocturne, 0.19 Matte
  Ink, 0.2 Linen), quiet as a hairline. Translucent, so over a picture it
  takes the picture's tone: it shows where a window and the wallpaper
  share a tone, and steps back where they already differ.
- **Window glass** (`gap:window-glass`, cheap). Translucent terminals and
  app panels show the pre-blurred wallpaper. Exact for tiled windows, which
  never overlap; the blur is baked once per wallpaper set. Natively the same
  windows use foot's alpha over the sharp wallpaper (0.86 to 0.92).
- **Source-aware notifications** (`gap:notify-origin`, free). A tiny strip
  glyph in the card header marks the sender's column.
- **Agent presence** (`gap:agent-presence`, cheap). An agent-colored ring
  and "Agent" tag on the window an AI agent acts on, a second cursor, and a
  bar chip saying what it is doing.
- **One app, one color** (native). One OKLCH hue per app name
  (`scoot_look::app_color`, twin `src/tokens/app-color.ts`), searched per
  look to a readable lightness: the notification tile, halo, wash and
  first button, the notification center's group tile, halo and block
  wash, the launcher's letter tiles and its selected row's wash, chat
  avatars in the lab, and the focused window's ring. The ring's OKLCH hue
  turns toward the app's hue along the shorter way round, at the accent's
  own lightness and chroma (`shape.ring-tint`, twins `rotate_toward_hue` /
  `rotateTowardHue`), so it never passes through gray and its contrast
  stays within a few percent of the accent's. Each look takes the
  strongest tint where every hue still reads as a variant of the look,
  chosen on the twelve-hue sweep: Afterglow 0 (its gold ring stays gold:
  turned toward foot's or Firefox's hue it read as the red the photo does
  not have), Linen 0 (its violet ring stays violet over the lilac sky). The bar's active workspace and the launcher
  caret keep the plain accent.
- **One surface language** (native). Every floating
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
  or the lift would take `dim` under (measured over the photo set; record
  in `dev/benches/frosted-backdrops/`). `[accessibility] reduce-transparency`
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
- **One gap** (native). The desktop sits on one
  space, scoot's `[layout] gap` (12 by default): between windows, around
  them, under the bar, the bar's own inset (`margin = "gap"`) and the
  notification stack's (an unset `margin_px`), so the cards' top and right
  edges line up with the windows'. Setting `gap` once moves all of them;
  `0` is a flush desktop. One setting drives every surface, measured
  (`scripts/gap-measure.mjs`), not matched by hand.

## Flagships

Each flagship lists what a macOS user and a Hyprland/Omarchy user would
recognize, and what they would gain.

### Hearth

Warm graphite (`#1c1b1a`, text `#ece8e1`), one clay accent (`#d97a54`) for
the focus ring and the active workspace, Inter in the shell, a capsule bar.
Wallpaper: desert spires against a banded ember sun, the first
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

The light flagship, its palette drawn from its wallpaper: Rodion
Kutsaiev's photo "Purple sky" (CC0 1.0 from Unsplash's 2016 terms, credited in `look.toml`
and `credits.json`), a lilac sky with rose-white cumulus and violet-blue
shadows, cropped per output shape and mirrored so the big cumulus sits in
the right third. Cloud-white windows with a breath of
rose (`#f5f1f4`), deep violet ink for text (`#241f33`), one violet-indigo
accent deepened from the sky's shadows (`#4b4588`, 8.4:1 for white text)
and a raspberry urgent from the clouds' pink (`#b03e5c`); the terminal
colors are the same family, each at least 4.5:1 on the paper for the
normal set. 1 px hairline rings on every window, terminals at 0.9 (the
clouds show faintly through foot; the text stays at 12.5:1 or better over
the darkest cloud shadow behind it), a
paper capsule bar that reads as cloud against the mid-lilac sky (about
1.9:1, plus its shadow). The ring keeps the plain accent (`ring-tint` 0)
and the bar's title dot and app-colored minimap are off
(`window-title.app-dot`, `minimap.app-colors`), so no app hue lands in
the chrome. Pairs with Hearth for a day/night switch.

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
water breaks every lit window into streaks. Aspirational adds a
periwinkle-to-violet gradient ring and window glass.

- Mac: recognizes little (on purpose); it is the look for people who rice.
- Hyprland/Omarchy: recognizes the grammar at once (gaps, borders, Tokyo
  Night, aurora wallpaper). Gains scrolling columns, the minimap, agent
  presence, and a look that needs no blur or GPU to look finished.

### Afterglow

The wallpaper is a photo-real painting: M. Kornmesser's impression of the
surface of Proxima b for ESO (eso1629a, CC BY 4.0, credited in `look.toml`
and `credits.json`), a gold sun low over a rust ridge under a violet
night, mirrored so the sun sits in the right third (the side the columns
leave open longest, the shipped looks' signature). The palette is taken from it, every role checked against the picture
(the swatch sheet on the PR shows each beside its nearest pixel): a
violet-night charcoal straight from the upper sky (`#15131a`, with
`surface` and `border` its neighbors), a gold accent from the sun (`#f2b35c`, also focus and match),
and an ember urgent (`#e2775f`) that reads as alarm without the stock red.
Nothing in the chrome is red: the ring keeps the plain gold (`ring-tint`
0), and the bar's title dot and app-colored minimap are off
(`window-title.app-dot`, `minimap.app-colors`). Dark cards float on it on
the one 12 px gap; the bar is a full-width capsule at 0.8 opacity, and
terminals are at 0.82, so the sun shows through foot while the text holds
9:1 over it.
Notification cards and the center are frosted (tint 0.82, 30 px blur).
There is no night variant: the picture is already dusk. It ships at four
shapes (16:9, 16:10, 21:9 and 9:16; [Output shapes](#output-shapes)), each
a mirrored crop of the 8000 px original, so an ultrawide shows more ridge and a
portrait output keeps the sun.

- Mac: recognizes a vivid wallpaper behind calm dark windows. Gains an
  accent that follows the wallpaper, columns, minimap.
- Hyprland/Omarchy: recognizes a hero-wallpaper look with the palette
  pulled from the picture. Gains an exact, tested derivation instead of
  pywal guesswork, and glass that costs nothing per frame.

### Sumi

Kanagawa ink (`#1f1f28`, paper `#dcd7ba`, gold `#c0a36e`), a hanko-red sun,
misty ridges receding into gold light, a pagoda and a gnarled pine framing
the right edge. A paper-colored ring, a floating capsule bar, foot at 0.9.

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
text and inactive workspaces legible over any wallpaper. The cards and the center are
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

## Add-on looks

Add-on looks live in `../addons/looks/`, outside the shipped catalog,
because their wallpaper's licence is not free. None is ever a default.

### Evergreen

A hybrid: dark, high-contrast chrome over a bright photo. The photo is
"snowy pine" by Cristina Gottardi (Unsplash License): a lone fir on white
snow, in black and white. Every crop (16:9, 16:10, 21:9, 9:16) puts the
tree in the right third, clear of two 1/3 columns from the left.

The chrome is near-black (`#121212`, surface `#1a1a1a`): the bar, the
frames, the popups, the launcher and the cards. Text is the snow at its
brightest (`#ebebeb`, 15.7:1). The photo has no color, so the one green
(`#5cc58a` accent, `#2b8a55` ring) is the color the pine would have.
Foot is at 0.9, so fg reads at least 12.2:1 behind a window over any
wallpaper, white included (`scoot-look contrast`). Polarity is `dark`: it describes the chrome, and the lock scrim
follows the near-black background. The public lab draws the fill
`#dfdfdf` where the photo would be (`addon-wallpaper-fill`).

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
is the 2560×1440 one (`--sizes` prints the sizes at 1080p, 1440p and 4K).

`gap:procedural-wallpaper` is a future scootbg that renders a spec itself
at wallpaper-set time, per output, once, on its worker. The raster budget
(README, [Designing with an agent](README.md#designing-with-an-agent))
bounds that cost to about eight canvas-sized blurs. What it buys: one small
text file per look instead of a WebP per resolution, exact pixels at any
output size, and a wallpaper that follows the palette. What it costs: a
vector rasterizer in scootbg (tiny-skia or resvg) and a second or two of
CPU on a 4K wallpaper change.

### Variant sets

One scene can be a family: its `variants` patch the base by layer `id`
(params, pins, role remaps, a `time` preset) for a time of day, a scheme or
a season, and every merged variant must validate as a scene of its own.
`scripts/wallpapers.cjs` bakes each variant but a season one beside the
base (`wallpaper.<variant>.webp`), `look.toml` names it
(`[wallpaper.variant.<variant>]`, `time` and/or `scheme`), and scootbg
shows the one that matches now by the rule the lab's tests and scootbg's
share (`crates/scootbg/src/variant/cases.json`): every condition holds,
the heaviest match wins (season 4, time 2, scheme 1), else the base. The
Scene tab's variant choice, and `lab_compose_wallpaper`'s and
`lab_sweep`'s `variant`, draw one. A variant is worth shipping only when
it looks as good as the base in the full-desktop picture; a look without a
convincing one ships none. `src/fidelity.ts` (`scene-variants`) names what
only the lab does.

### Output shapes

A scene drawn for 16:9 is cover-cropped on any other shape: a 21:9
ultrawide loses its top and bottom, a 9:16 portrait most of its width. A
scene's `outputs.aspects` (16:9 first, then any of 16:10, 21:9, 9:16 or
another `W:H`) has `scripts/wallpapers.cjs` bake the same scene at each
other shape too, the base and each variant: `wallpaper.16x10.webp` at
2560x1600, `wallpaper.21x9.webp` at 3440x1440, `wallpaper.9x16.webp` at
1440x2560, `wallpaper.night.21x9.webp`, each with its manifest. The layers
place in fractions of the output, so each shape is the same composition
re-laid, not a crop; a `terrain3d` keeps its vertical field of view
(`outputs.fit: "horizontal"` keeps the 16:9 frame's horizontal one instead).
The validator runs its keep-clear checks at each listed shape too.
`look.toml` lists the same shapes (`[wallpaper] aspects = "16:9,16:10,21:9,9:16"`)
and scootbg shows each output the file nearest its own shape, by the rule
the lab's tests, scoot-look's and scootbg's share
(`crates/scootbg/src/aspect/cases.json`); the lab desktop picks the same
way for its 2560x1080 output. Afterglow and linen, the two defaults, ship
them as crops of their photos (0.1 to 0.33 MB each); the other looks keep
the cover-cropped 16:9 file. `src/fidelity.ts` (`wallpaper-aspects`) names what differs.

## The scene library

Wallpapers that belong to no look, in [`src/scenes/`](src/scenes/): they
name only roles, so each takes the colors of whatever look composes it. The
fifteen WebGL scenes (all but Observatory, the five cities, Harbor bridge and Rooftop dusk) are built on the WebGL layers and keep the signature: a subject in the
right third (the default composition), a calm band under the bar. Their sky is the same four stops,
from roles (the `blue` and `magenta` terminal hues mixed toward the sky,
`glow`, then `yellow`). The "Under afterglow" and "Under linen" columns
below were written under those looks' earlier palettes (afterglow coral on
charcoal, linen ink blue and coral on paper), before both took their
colors from their photos; under today's palettes the same roles read
violet, ember and gold under afterglow and violet ink and rose under
linen, so read the columns for value and structure, not exact hue.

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
| **Cloud deck** | A broken cloud deck in perspective (`shader`, `clouds`, at `resolution` 0.5) over three misty ridges at dusk: the clouds crowd toward the horizon, their sides toward the low sun lit, their cores in shadow, thin cloud near the sun glowing; the band under the bar is clear sky | coral-lit clouds with lavender cores on the four-stop sky | peach-lit clouds with dusty-blue cores on a blush sky | 3.09 |
| **Valley mist** | A morning valley: a far range with a peak beside the low sun rises out of a bank of fog (`shader`, `mist`, at `resolution` 0.5) that lies between it and the near hills, its ragged top lit warm on the sun's side and the range's feet lost in it; SVG ridges in front and behind | a copper bank glowing under the sun between mauve ranges on a dark sky | a pale blush bank between dusty-blue ranges under a red sun | 3.14 |
| **Northern lights** | Three aurora curtains (`shader`, `aurora`, `blend: "add"`) over a dark range at night: sharp green hems folding in S-bends, combed into rays, fading up through green into a magenta crown, a thin moon and stars showing through; the hems stay below the bar band | pale green hems and rays over a near-black sky, the range in dark umber | (a night scene: added light on linen's pale sky washes toward white, which is not what it is for) | 7.57 |
| **Deep sky** | A deep night sky over a lone peak (`shader`, `nebula`): a faint violet nebula laid out as a band, a dust lane through it, stars from faint specks to a few bright crosses, and a shaded crescent moon with earthshine above the peak | a near-black sky with a dim violet band, the peak in cold blue | the sky turns a quiet gray with a pale band and darker dust; the peak in blue | 8.28 |
| **Rooftop dusk** | A city roof in the foreground (`rooftop`) at the edge beyond the focus: a wooden water tower, a vent stack, two AC boxes and a string of warm bulbs between two poles, a thin lit rim on the parapet; the sun going down behind three misty ridges; afterglow's four-stop sky | a black roof and a warm bulb string against the coral sky | an ink-blue roof on a blush sky, the bulbs faint | 0.83 |

Cost is the raster budget's full-canvas passes (the budget is 8.5).
`node scripts/wallpapers.cjs --scenes DIR` bakes each one.

No library scene is a look's wallpaper: each was judged against the looks
it suits and was not clearly better. What those comparisons taught, for
the next scene:

- **A room is darker than a sky.** Side B and Night desk are convincing lit
  stills, but their left two thirds, where the first windows open, are a
  wall and a desk darker than any look's sky, so a dark look's windows sit
  on a darker wallpaper, and the sky, each look's strongest color, shrinks
  to a window. A room suits an alternate wallpaper, not a look's own.
- **A subject carries the picture by being bright and simple.** Side A's
  record reads as a record first and a sun second: its grooves and label
  darken the disc, where Afterglow's banded poster sun carries the whole
  picture at thumbnail size.
- **A flat, graphic look stays graphic.** Hearth's crisp poster spires beat
  3D mesas on its own sky, and Dune sea is a lit, photographic picture
  where Afterglow is a graphic one. A 3D scene suits a look whose own
  wallpaper is already a landscape: Alpenglow under Frostline, the golden
  Ember range under Hearth, Snowfield as a minimal winter alternate.
- **A shipped look's scene keeps half the budget free** (4.25), so a remix
  has room, and the default look's scene has no GL layer, since
  `lab.generateLook` starts from it and refuses a GL scene in a page
  without WebGL2. That keeps Glitter sea out of Afterglow.
- **Skies come from the look's sky roles, not its raw derived roles**:
  under Afterglow the raw roles are near black, so dark windows sit on a
  dark wallpaper.

Night desk's lamp is bound to its prop (`light.lamp.on`), warm (`yellow`
mixed toward `sun-low`, since a dark look's `glow` can be cool) and clamped
before its poster bands, so the pool never burns out. Its rain is drawn
before the scene3d layer, clipped to the glass's box at the default
composition, widened to cover 16:9, 16:10 and 21:9. Under a left or center
composition the camera trucks and the glass moves off that box; use the
`set:window.tl` and `set:window.br` anchors there, which price the rain as
full-canvas and need a cheaper scene3d layer.

The city scenes are SVG only, one per skyline archetype: five cities of
scoot's own, none a real place, none of their towers modeled on a real
building. Each keeps its landmark in the right third, beside the windows
on the default desktop. Harbor's night twin is Nocturne's own wallpaper.

Left out while tuning, and why: a full-canvas gradient mesh (generic next
to Afterglow's poster sun); a 3D valley in contour lines (noise at desktop
size); dunes taller than their spacing allows (the slip faces stood near
vertical and the grid striped them); mesas from sharp ridged noise
(jagged spikes in front of the caps); a snowfield whose hollows took `low`
outright (the near ground went one flat blue). Mesa dusk keeps its cliffs
at least three grid steps wide (a narrower one pleats along its rim), and
Dune sea its wavelength 5 times its height, so its tallest crests still
have slip faces.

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

Left out, and why: a flat peak (heavy under afterglow, washed out under
linen) and a flat wave (its curl reads as a hook at desktop size); a
duotone drawn in the look's own roles (under linen every tone sat in the
light half of the ramp, so it was nearly white: draw the source in grays);
a tritone ending in `paper` (the white sun was the loudest thing on the
desktop); a dither under the bar (critique flags the band as busy: keep a
flat level there); a duotone of Ember range (black under afterglow); and
hatching crossed by a ringed sun (it read as railway tracks).

### Style-chain scenes

Scenes that end with a [style chain](README.md#the-style-chain).

| Scene | Chain | What | Under afterglow | Under linen | Cost |
|---|---|---|---|---|---|
| **Film dusk** | `film` | A low sun over three misty ridges, then `film`: bloom 0.6 over a 0.7 threshold, a `red` halation, grain 0.05 at 1.2 design px, a 0.1 vignette | a glowing pale sun with a warm halo over rust ridges, a fine grain, the corners a little darker | a coral sun in a pale, slightly hazy sky (the whole sky is over the threshold, so it lifts a little), ink-blue ridges | 4.24 |
| **Paper hills** | `paper` | A paper sun over four ridges and dunes, then `paper` lit from `thirds.tl`: shadow 0.4 over 18 design px, softness 6, edge 0.4, fiber 0.06 | brown card ridges under a pale paper sun, thin lit edges, a faint fiber; the shadows are dark on dark and quiet | ink-blue card sheets on cream, the sun throwing a soft shadow down and to the right, lit cut edges, a visible paper tooth | 3.82 |
| **Stipple dusk** | `quantize` | A sunset over four misty ridges, then `quantize` to four roles (`ground`, a lavender sky mix, `glow`, a light `sun` mix) with a blue-noise dither at 2 design px cells, spread 0.8 | a lavender and coral stipple print, near-black ridges, a pale sun | a dusty-blue and salmon print, ink-blue ridges, a coral sun | 2.76 |

Film's grain, like a dither, makes its WebP larger than a smooth scene's.
Paper reads best under a light look (its shadows are `ink` on a light
sheet); under a dark one its edges and fiber carry it.
Under a light look most of the sky is over `threshold`, so bloom lifts it
evenly as a faint haze; raise `threshold` for a crisper light scene.

A dither compresses worse than smooth gradients, so its WebP is several
times a smooth scene's. The bar band keeps the flat sky color (`quiet`
0.6). Left out: three roles only (under afterglow the sky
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
`title.weight` 600 (a real SemiBold face) over a regular body (a line break
starts a line, blank lines dropped; one in a summary reads as a space); a 44 px image in its own column at the right; quiet buttons, the
first tinted; a meta line last ("foot · now", said once for a burst); a lit
top edge on dark looks; a 1 px ring (urgent, with a `!` tile, for critical);
and a "N more · Clear all" pill. A non-critical card whose latest update
carries a `value` is the one-row capsule instead: a 24 px tile, one summary
line and a 20 px progress ring, with any buttons, the close and the source
map where the card keeps them (an empty summary borrows the body's first line,
else the app's name; the ring's track is the foreground at 22%); the update
that drops `value` grows it into the full card (natively on the motion layers,
at the pill's width, in height only; a snap in the lab).
`lab.setNotifyHover(0)` rests the pointer on a card: it lifts, the meta line
reads "Go to foot →", and the close button shows. The hovered card also draws its source workspace's column map under
itself, the source column lit (native since YAC-524; it shows in every
direction). `lab.notify-direction = "deck"` draws the opt-in `stack = "deck"`
(`lab.setNotifyFan(true)` fans it out); `"tether"` names the same native map.
The samples are the thesis's: a
build updating in place, a compositor screenshot event, an agent waiting, a
critical battery. Native but not mocked here: the exit motions (dismissed
slides to the edge, expired glides up toward the bar).

The notification center (spec `NATIVE_CENTER`, twin of
`crates/scootnotify/src/center/layout.rs`) carries the same language into
its groups: each app is one block on the one 12 px gap, with no hairlines
(the panel's fill lifted half a hover step, the app's wash, a lit top edge
on dark looks), led by the card's glowing tile (the app's icon where one is found, else its initial;
the lab shows the Power sample's with `lab.setCenter({ icons: true })`), with the app and its count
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
"Greeter in the same grammar"). Its widgets are the auth kit's
([`src/scene/auth/`](src/scene/auth/)), the same components the lock screen
draws: the clock, the password field and its message row, the user and
session pickers and the power row. `lab.setGreeter({ open: true, ... })` or the **Greeter** surface
toggle shows it; every state is switchable there and from the controls
that appear beside the toggle.

**The default: Editorial.** The text column sits in the third opposite the
wallpaper's subject, read from the scene's `composition` or the look's
`[apps.scootlock] text-side`: right (Hearth, Matte Ink, Graphite, which
states none, and the photo looks Afterglow and Linen, which name the side)
puts it at the left, left (Frostline, Sumi) at the right, as on the lock screen, 8 % of the width in (152 px at 1920, capped at 240). From the top: the
date as a small-caps kicker, the clock (output height × 0.15 on the 8 px
step, 160 px at 1080, weight 300 on dark looks and 400 on light), then the
form. A scrim of `background` is baked over the sharp wallpaper, strongest
behind the text (0.55 dark, 0.30 light) and lightest over the subject (0.25,
0.10), with the auth kit's `accent` bloom behind the clock (51/255 dark,
28/255 light, 1.3 times the clock's width), so the subject stays
vivid and no panel is drawn. Power sits in the subject's corner, 24 px in,
far from the field. A centered composition (no shipped look has one) and an output
narrower than 1.25:1 fall back to the hero direction.

Why it is the default: it is the one layout no reference uses (macOS,
GNOME, Windows and hyprlock all center), it keeps the look's wallpaper as
the hero beside the type the way every scoot scene is composed around the
strip, and it costs the least natively (no panel, no blur; per keystroke
only the field repaints). A Mac user still finds a big clock and an
obvious field focused at once.

**The alternates** (`variant`): `hero` (centered, the clock first, the
avatar, name and field below, a flat scrim), `card` (the clock over a
frosted card holding the user and field) and `column` (the form in a
frosted 1/3 column on the one gap at the left edge, where the session's
first column opens). Hero is the most Mac-like and the editorial
direction's fallback; card reads as a polished GDM; column is strong on any
photo since its panel carries the contrast, but it covers a third of the
wallpaper and costs a baked blur. A bar-like capsule layout is out: it
reads as a desktop already running.

What every direction shows (`src/greet.ts`, pinned by `tests/greet.test.ts`):

- **Who.** By default a typed `Username` field: nothing enumerates
  `/etc/passwd`. When `greet.toml` lists users, the kit's user picker shows
  them (a menu in the editorial and column directions, an avatar row in the
  centered ones), each by its full name, the login name in its place when
  the full name is empty, with an initials circle in the user's own color (`app_color` of the login name:
  one user, one color). When a row's name or login looks like another
  row's name or login, or like "Other…" (`nameKey`: case, invisibles and
  fillers folded), every row involved shows its login under the name, on
  the closed row as well as in the menu. That login line never strips a
  character: an invisible, format, bidi, control or whitespace character
  draws as `‹U+200B›` (`revealText`, the twin of scootui's `reveal_into`).
  "Other…" is last and asks for a typed name. The
  chosen user is its raw login (`lab.setGreeter({ user: "sam" })`), Other…
  is `"\u0000other"`. A name counts as typed when it was typed (no list, or
  Other…), never by how many users are listed.
- **The field.** A 360×48 capsule (320×44 on an 800-class output) with the
  auth kit's props, shared with the lock screen: `state` (`idle`, `typing`,
  `checking`, `failed`, `lockout`, `disabled`), `echo` (a PAM visible prompt:
  the typed name, an OTP) and `prompt` (PAM's prompt, the placeholder).
  `idle` is quiet (40 % fill, no ring); `typing` has the 2 px `accent` ring
  with a `background` halo; `failed` zeroes the entry, shakes once and rings
  `urgent`; `checking` rings `dim` with a spinner. Dots are 8 px circles, the
  caret is solid, and a trailing slot holds the layout chip (only with more
  than one keymap group), Caps Lock, the failure `!` or the spinner.
- **Messages.** Under the field, the kit's MessageLines, in `foreground`
  (the ring carries the color): a failure or the lockout first, then "Caps
  Lock is on" (only on a focused field that is not echoed) or "Signing in…"
  while checking, then PAM's notes.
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
  so the greeter's text shows in its place: the lockout line is always the
  greeter's own countdown. Once the time is up the field is live again and
  the row says "You can try again now." until the next key, as on the lock
  screen: never "Try again in 0 seconds". (This
  overrides the
  [scootgreet design](https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a)'s
  "Lockout and rate limits are PAM's job" and, for a typed name, the UX
  brief's pam_faillock lockout text.)
- **Untrusted text.** PAM messages, GECOS names and session names go
  through the kit's one sanitizer (`src/scene/auth/text.ts` `boundText`, the
  twin of `scootui::bound_text`): control, bidi and invisible characters
  removed, cut at a character boundary with "…", messages at 512 bytes,
  names at 128. At most 4 PAM messages show, the newest, each row clamped
  to two lines. No markup is interpreted.
  `lab.setGreeter({ scenario: "info", pam: [...] })` feeds arbitrary messages
  through the same bounds.
- **Session.** A quiet "scoot ▾" chip under the field, only when more than
  one session is installed; it opens a popup in the bar-popup language.
- **Power.** The kit's power row: Suspend, Restart and Shut down as 40 px
  frosted circles. Suspend acts at once; Restart and Shut down swap the row
  for "Shut down now?" [Cancel] [Shut down] (40 px text buttons), Cancel
  focused, no countdown, reverting after 10 s without input. The action
  ignores an activation in its first 400 ms. While open, the confirm takes
  every key but Tab; focus leaving it closes it, and when it closes with
  focus inside, focus returns to the button that opened it. Native:
  scootui's `PowerActions` and `PowerPainter`.
- **Keyboard focus.** The user picker, the session chip and each power
  button draw the kit's focus ring only when a key moves focus there.

The screen's own sizes and colors (the scrim, the directions' placement,
the panels) are in `src/tokens/greet.ts`; the components' are the kit's
(`src/tokens/auth.ts`).

Native cost: the wallpaper, scrim, glow and (for the panel alternates) the
blur are baked once per output size into one buffer; per keystroke only the
field's rect repaints; at idle only the clock's rect, once a minute. A lockout
is not idle: while one is active its countdown wakes once a second with a
minute or less left, and above that at whole minutes measured back from the
lockout's end, on its own timer rather than the clock's (`lockoutWakeMs`).
Each native effect it needs is listed under `gap:greeter`.

## Lock screen

Every look draws scootlock's editorial lock (spec `https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234`,
mock `src/scene/lock/`), the Nix desktop profile's default locker, in both
modes. The text column takes the side the look's `[apps.scootlock]
text-side` names, else the third opposite the scene's `composition`, the
same side table as above: left for Afterglow, Linen, Hearth, Matte Ink,
Nocturne and Graphite, right for Frostline and Sumi; a centred subject
(no shipped look has one) falls back to a centred hero clock. Natively
`scoot look apply` resolves the side into `greet.toml`'s `text-side`. In
aspirational mode a photo over the look leaves the text on the left (its
subject is unknown); natively and in native mode the look's side stands
(`gap:lock-subject-side`). An output narrower than 1.25:1 takes the hero
clock in both. A look's `fonts.display` names the clock's family on both
sides. Down that one edge: the date in spaced
capitals, the clock at 15 % of the output height (light weight on dark
looks, regular on light ones), the user's avatar beside the name (their
AccountsService picture, else their initials tile in the login's own
color, scootui's `AvatarPainter` on the native side), and the auth kit's
password field (the 360x48 capsule
and its two-line message row, scootui's on the native side). The
backdrop is the pre-blurred wallpaper under a scrim of the look's
background that is heaviest behind the text and lightest over the subject
(the auth kit's: 140/255 to 64/255 on dark looks, 77/255 to 26/255 on light
ones, held to 36 % across and falling to 72 %; the text side raised in
13/255 steps until every ink of the column reaches its contrast over the
pixels under it, up to 204/255, then high contrast's 217/255), plus a faint
accent bloom behind the clock (51/255 dark, 28/255 light, 1.3 times its
width). The kicker draws in full foreground, and the time in the font's
display optical size where it has one (Inter's opsz axis). The field
moves as the kit's does on the look's curve (spring with its
`motion-bounce`, else ease-out): it lifts as it activates, turns its
spinner once a check has run 300 ms and shakes on a failure; a look with no
`[effects] motion` (Graphite, Matte Ink, Sumi) or `motion = "none"` is
reduced motion there, as natively, where `greet.toml` carries the curve.
Nothing from the session shows. `lab.setLock({ state, caps, layout, message, lockoutSeconds, output, login, picture })`
draws each field state, the avatar with or without a picture, (`lockoutSeconds: 0` is a lockout that has run out:
"You can try again now.") and the clock-only view of other outputs.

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
  the full-width bar. Capsules and chips are native (scootbar
  `render/shape.rs`); the editor's Bar tab generates a design per look.
- Window glass in the lab blurs the sharp wallpaper live; it ignores the
  parallax offset, so a scrolled strip would show the glass slightly off.
  scootbg's baked product would carry the same offset as the wallpaper.
- The app windows are lab drawings themed through the palette, the way a
  GTK theme generated from the look would color them. Real apps follow the
  GTK theme only as far as they honor it (Firefox's content does not).
- Launcher icons are letter tiles in the lab; real scootlaunch draws icon
  theme icons.
