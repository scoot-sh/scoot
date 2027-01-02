# The looks

The two shipped looks, designed here: Afterglow (dark, the default) and
Linen (light). Each `looks/<name>/` holds a `look.toml` that validates as
a shipped look, its credited wallpaper photo cropped per output shape
(`wallpaper.webp` and its aspect files, with `credits.json`), and the
terminal static leaves (`apps/`, derived from the palette by
`scripts/look-leaves.py`). The desktop
around each (`scoot.toml`, `bar.toml`, `foot.ini`, `launch.toml`,
`notify.toml`, plus the Helix, btop and starship files the Nix
theme installs) is in `docs/examples/<name>/`. Proposed tokens sit in
trailing `# lab.*` comments, so each file is still a valid scoot look.

Every look is designed native-first: the "scoot-native only" render is what
ships today, and it has to stand on its own. Gap effects (listed in
[`src/fidelity/gaps/`](src/fidelity/gaps/) with their CPU cost) are polish on top.

## Judging a look

A look is judged in one scene shared by every look, the lab's
`wallpaper-forward` layout preset (its default): one half-width column
holding a browser over a music player, a terminal floating low beside it
(one gap from the column, and smaller on an output narrower than about
1600 px), one notification and the bar, with about half the output left
to the wallpaper. When the wallpaper's subject sits in the left third
(the look's `[apps.scootlock] text-side` is `right`, or it states no
`text-side` and its scene is composed `left`), the desktop is mirrored:
the column on the right, the terminal on its left. A `text-side` wins
over the scene, but composing a scene over a look (`lab.composeWallpaper`,
the Scene tab, `lab.generateLook` with a scene) drops the look's
`text-side`, which described the picture it replaces, and says so in its
result (`textSide.dropped`) and the Scene tab's status. So a scene
composed `left` over afterglow or linen mirrors the desktop and moves
the lock text right. A scene that replaces the look's own scene with its
subject in the same third (an edit, a Seeds redraw, one of its variants)
is still that picture, and keeps the side. The same rule keeps or drops
the look's `credits` and `license`: an exported look credits only the
picture it holds. The rule judges "the same picture" by the subject's
third alone, so a wholly different scene composed in the same third
keeps a scene's credit: remove it by hand if the new scene is not that
artist's work. Composing over a solid color drops nothing (no picture had
a credit), and a wallpaper color or image set in the Look tab drops them
when it replaces an image. The browser shows a
studio-craft article, so nothing on it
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

Range: one dark look (Afterglow, expressive: a painted sunset) and one
light (Linen, calm: a photographed sky). Both wear credited pictures, not
generated scenes; the generator below is for a user's own looks.

## Composition

Each scene names the third of the output its subject sits in
(`composition`); how that decides when the subject shows, and the
keep-clear rules around the bar, are in the scene schema's `composition`
and `keepClear` descriptions (README, [The scene format](README.md#the-scene-format)). Both shipped
looks keep their subject on the right, the side the first columns leave
open:

| Look | Side | Why |
|---|---|---|
| Afterglow | right | The default look and the first desktop most people see. A painting (ESO's Proxima b), mirrored so the sun sits low in the right third over the ridge, where one window or the wallpaper-forward layout leaves it showing; the rock spur fills the left. The lock text goes left (`[apps.scootlock] text-side`). |
| Linen | right | The light flagship and the `--from-image` base for light images. A photo (Rodion Kutsaiev's cloudy sky), mirrored so the big cumulus sits in the right third, smaller clouds to its left. The lock text goes left. |

## The scoot signature

Elements every flagship shares, so a screenshot reads as scoot without a
logo. Each is cheap because it touches few pixels, or none per frame.

- **A subject in its own third.** Every flagship wallpaper has one subject
  (Afterglow's sun, Linen's big cumulus) in the right third, and the bar
  band stays plain sky. A generated scene names its third in
  `composition`. The looks do not
  all use the same side (see [Composition](#composition)). The generator
  knows the bar geometry and resolves `focus` to the chosen third.
- **A change that opens from the subject** (native: scootbg's `bloom`).
  A look change arrives from the new wallpaper's subject, the look's
  `[wallpaper] position` (the lab's export writes it from the scene, and
  a test pins each look's to its scene), and spreads outward with its
  front pulled ahead where the picture is bright, so it follows the
  picture's own light; the look's accent glows in the soft front
  (`glow`). Afterglow blooms (1.1 s); Linen, the calm one, drops a
  curtain from the top (0.7 s). A look can also grow from the center with
  a soft edge.
  Dawn and dusk (led by the picture's light) are kept for a change of
  light, the day/night switch. About a fade's cost per frame or less,
  nothing at idle (`src/transition/field.ts`, twin
  `src/scootbg/field.blood`).
- **Columns of light.** The strip's own proportions in the art: the
  `columns` primitive and vertical aurora rays, for a generated scene.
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
  under every window so it lights the gaps and never a neighbor. A
  translucent `#rrggbbaa` ring glows fainter by its alpha, and one at
  alpha `00` not at all. Both shipped looks set it to 0.35. No inner line: it would
  paint over the client's own edge pixels.
- **Calm ring, faint edge** (native: `shape.ring-chroma`,
  `shape.ring-edge`). The focused ring keeps 2 px but only 70 % of the
  accent's OKLCH chroma, at the accent's lightness and hue (twins
  `scale_chroma` / `scaleChroma`, pinned by
  `tests/fixtures/ring-chroma-sweep.json`), so the glow carries focus and
  the ring stops shouting; it still clears 3:1 on the background
  (`ring/background`, refusing). Every unfocused window
  wears a 1 px edge of the look's foreground at a low alpha
  (`focus_ring_inactive_color = "#rrggbbaa"`): 0.24 in Afterglow, about
  2:1 on its background, since an unfocused terminal sits at the dusk
  sky's own tone and the edge is what outlines it; 0.2 in Linen, about
  1.5:1, quiet as a hairline. Subtle on purpose: the edge shows no state,
  so it is held under the focused ring's 3:1, not to it. Translucent, so over a picture it
  takes the picture's tone: it shows where a window and the wallpaper
  share a tone, and steps back where they already differ.
- **Window glass** (`gap:window-glass`, cheap). Translucent terminals and
  app panels show the pre-blurred wallpaper. Exact for tiled windows, which
  never overlap; the blur is baked once per wallpaper set. Natively the same
  windows use foot's alpha over the sharp wallpaper (0.86 to 0.92).
- **Source-aware notifications** (`gap:notify-origin`, free). A tiny strip
  glyph in the card header marks the sender's column.
- **Agent presence** (native). A ring and glow in the agent color
  (`palette.agent`) on the window an AI agent acts on, a pointer in the same
  color where it points, and a bar chip saying what it is doing.
- **Rings for work that goes on** (native). In the bar's center, a small
  ring for each notification that tells its progress, in the app's color
  with its letter; the result is a card.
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
- **Frosted cards and center** (native). Both shipped looks set
  `[effects] backdrop = "frosted"`: the notification cards, their deck,
  the pill and the center show the blurred wallpaper under their fill at
  `backdrop-tint` (Afterglow 0.82, Linen 0.86), blurred by
  `backdrop-blur` (30 and 28 px). It is the wallpaper, baked once per
  change by scootbg, never the windows behind the card. A look that wants
  a flat, opaque surface sets `backdrop = "none"`. Text is held at
  4.5:1 over the worst wallpaper: the quiet ink is settled against the
  frosted fill over white (dark looks) or black (light ones), plain and
  hovered, and a card's body falls back to the foreground where the wash
  or the lift would take `dim` under (measured over the photo set; record
  in `dev/benches/frosted-backdrops/`). `[accessibility] reduce-transparency`
  in scoot's config makes every one opaque.
- **Motion is the look's, stillness the user's.** A look sets
  `[effects] motion`; `[accessibility] reduce-motion` in scoot's config wins
  over it on every surface of the session. The look's tokens do not change,
  so a look must read as well at rest as it does moving.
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
the chrome. Pairs with Afterglow for a day/night switch.

- Mac: recognizes a calm, bright desktop with real depth and a light
  theme that is not an afterthought. Gains scrolling columns with a
  minimap, the lit ring, agent presence, and a desktop that runs smoothly
  with no GPU.
- Hyprland/Omarchy: recognizes a Flexoki-grade paper theme. Gains a light
  look with a picture worth keeping, and the same structure as its dark
  twin.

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
wallpaper, white included (`scoot-look contrast`). Polarity is `dark`: it
describes the chrome, and the lock scrim follows the near-black
background. The public lab draws the fill `#dfdfdf` where the photo would
be (`addon-wallpaper-fill`).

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

No shipped look wears a scene: afterglow and linen wear credited photos.
The generator is for your own looks. The lab renders scenes live as SVG
(aspirational mode, `gap:procedural-wallpaper`), so palette edits repaint
the wallpaper. Natively a look loads the WebP the lab's export rasterizes
from the same spec, 1920 px wide (2560 or 3840 when asked).

`gap:procedural-wallpaper` is a future scootbg that renders a spec itself
at wallpaper-set time, per output, once, on its worker. The raster budget
(the scene schema's root description; README, [The scene format](README.md#the-scene-format))
bounds that cost to about eight canvas-sized blurs. What it buys: one small
text file per look instead of a WebP per resolution, exact pixels at any
output size, and a wallpaper that follows the palette. What it costs: a
vector rasterizer in scootbg (tiny-skia or resvg) and a second or two of
CPU on a 4K wallpaper change.

### Variant sets

One scene can be a family: its `variants` patch the base by layer `id`
(params, pins, role remaps, a `time` preset) for a time of day, a scheme or
a season, and every merged variant must validate as a scene of its own.
The Scene tab's variant choice, and `lab_compose_wallpaper`'s and
`lab_sweep`'s `variant`, draw one. The lab's export bakes the base alone.
A look whose `look.toml` names variant files of its own
(`[wallpaper.variant.<variant>]`, `time` and/or `scheme`) gets the one
that matches now from scootbg, by the rule the lab's tests and scootbg's
share (`tests/fixtures/wallpaper-variants.json`): every condition holds,
the heaviest match wins (season 4, time 2, scheme 1), else the base.
[`scene-variants`](src/fidelity/approximations/scene-variants.ts) names what only the lab does.

### Output shapes

A scene drawn for 16:9 is cover-cropped on any other shape: a 21:9
ultrawide loses its top and bottom, a 9:16 portrait most of its width. A
scene's `outputs.aspects` (16:9 first, then any of 16:10, 21:9, 9:16 or
another `W:H`) has the validator run its keep-clear checks at each listed
shape too. The layers place in fractions of the output, so each shape is
the same composition re-laid, not a crop; a `terrain3d` keeps its vertical
field of view (`outputs.fit: "horizontal"` keeps the 16:9 frame's
horizontal one instead). The lab's export bakes one file, at the lab
output's shape.
`look.toml` lists the same shapes (`[wallpaper] aspects = "16:9,16:10,21:9,9:16"`)
and scootbg shows each output the file nearest its own shape, by the rule
the lab's tests, scoot-look's and scootbg's share
(`tests/fixtures/wallpaper-aspects.json`); the lab desktop picks the same
way for its 2560x1080 output. Afterglow and linen, the two defaults, ship
them as crops of their photos (0.1 to 0.33 MB each); a look without them
keeps its one file, cover-cropped. [`wallpaper-aspects`](src/fidelity/approximations/wallpaper-aspects.ts) names what differs.

## The scene library

The lab ships no scene library, and no shipped look wears a scene. The
scenes it once offered were agent-made art, and scoot's wallpapers are
human-made only. The Scene tab starts from a scene you write or paste (or
a catalog look's own, when one wears a scene), and the Generate tab from
the slot's own scene once one is composed into it. The scene engine's
tests draw small hand-written scenes, built only to exercise what each
test checks.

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
shipped looks use only 500 and 600 (a look that leaves `fonts.ui-weight`
unset draws 400).

## Notifications

Every look draws scootnotify's Wash card (spec `NATIVE_CARD` in
`src/tokens/notify.ts`, the twin of `src/scootnotify/stack.blood`;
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
`src/scootnotify/panel.blood`) carries the same language into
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

scootgreet's login screen is the lock screen asking for one thing at a
time: the same date, clock, card, blurred wallpaper and motion. The card
says "Sign in" and asks for a username; once it has one it shows it with the
initial's tile and asks whatever PAM asks, in the same field. The power row
sits in the bottom corner away from the text, 24 px in (bottom-right, or
bottom-left when the text takes the right). With two or more people on the
machine, the user row takes the avatar's place over the field and its menu
picks who signs in; with two or more sessions installed, the session chip
leads the power row and its popup picks what starts. In scoot-native mode the
lab draws exactly that (`src/scene/greet/login.ts`, the user row in the
card's who slot and the row and chip in its power slot), from the scenarios
below.

In lab mode the surface draws a fuller design that does not ship yet
([`gap:greeter`](src/fidelity/gaps/greeter.ts) names each part): the user
list where natively nobody is listed, the chip under the field and the
directions. The rest of this
section describes it. It follows the input-components UX brief
(`https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf`, direction C and
"Greeter in the same grammar"). Its widgets are the auth kit's
([`src/scene/auth/`](src/scene/auth/)), the same components the lock screen
draws: the clock, the password field and its message row, the user and
session pickers and the power row. `lab.setGreeter({ open: true, ... })` or the **Greeter** surface
toggle shows it; every state is switchable there and from the controls
that appear beside the toggle.

**The default: Editorial.** The text column sits in the third opposite the
wallpaper's subject, read from the scene's `composition` or the look's
`[apps.scootlock] text-side`: right (and a scene that states none; the
photo looks Afterglow and Linen name the side) puts it at the left, left
at the right, as on the lock screen, 8 % of the width in (152 px at 1920, capped at 240). From the top: the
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

- **Who.** greet.toml's `user-list` (on by default, as the lab opens;
  its "User list" toggle). Off, a typed `Username` field: nobody is
  listed, named or prefilled, and nothing reads `/etc/passwd`, so neither
  the screen nor its log names an account that was not typed. The session
  chip still works, but shows the machine's last session (or the default),
  never the typed person's own, and greetd starts what it shows: a chip
  that changed with the name typed would tell which accounts have logged
  in here. On, the kit's user picker shows
  them (a menu in the editorial and column directions, an avatar row in the
  centered ones), each by its full name, the login name in its place when
  the full name is empty, with an initials circle in the user's own color (`app_color` of the login name:
  one user, one color). When a row's name or login looks like another
  row's name or login, or like "Other…" (`nameKey`: case, invisibles and
  fillers folded), every row involved shows its login under the name, on
  the closed row as well as in the menu. That login line never strips a
  character: an invisible, format, bidi, control or whitespace character
  draws as `‹U+200B›` (`revealText`, the twin of scootui's `reveal_into`),
  and so does a login's own `…`, so a `…` there is always a cut. Too wide
  for its row, the line is cut around what tells it apart: its first six
  characters, then each place it first differs from another flagged login
  and its first escape, two characters before each, as many as fit in 21
  characters, each skipped run one `…` (`login-line.ts`, the twin of
  scootui's `login_line`). The lines are checked as they will draw: if
  two flagged rows would still draw the same line (many look-alikes, or
  logins made of invisibles), the picker lists nobody and shows the typed
  `Username` field instead (`fitLines`). A login listed twice (NSS can
  return one user from two sources) is one row, the first.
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
  again." or, after a typed name, "Wrong username or password.
  Try again."), `lockout` (the greeter's own, below), `info` (an info line
  with PAM's wording, bounded, while the field stays idle), `otp` (the same
  field with `echo` on and the prompt "Verification code", after a checked
  "Password" row) and `expired` (the same field with the prompt "Retype new
  password", after "Current password" and "New password" rows, and PAM's text
  as an info line) and `fingerprint` (the field closed while PAM waits for a
  finger, with PAM's text; natively Escape does nothing then, since greetd
  cannot answer until the reader is done).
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
  Natively the chip leads the power row in its corner and opens upward.
  The pick is the session greetd starts, kept per person and through a
  wrong password; picked before anyone is named, it is whoever's is named,
  until picked again. Opening up, the popup shows the sessions that fit
  between the chip and the screen's top inset (24 px) and scrolls the rest,
  the cursor kept in view.
- **Power.** The kit's power row: Suspend, Restart and Shut down as 40 px
  frosted circles. Each swaps the row for its confirm, "Shut down now?"
  [Cancel] [Shut down] (40 px text buttons), Suspend's too, Cancel
  focused, no countdown, reverting after 10 s without input. The action
  ignores an activation in its first 400 ms. While open, the confirm takes
  every key but Tab; focus leaving it closes it, and when it closes with
  focus inside, focus returns to the button that opened it. Focus follows
  the visual order: the user row, the field, the session chip, Suspend,
  Restart, Shut down, then round again, each stop skipped when it is not
  drawn, and Shift+Tab the other way. With nothing after the field (no
  chip, no power action) Tab stays in it: the user row above is no reason
  to leave. Shift+Tab from the password (or any later question) goes back
  to the username, a typed name kept (the person the screen named is not:
  the field is empty) and the attempt dropped, except for a person picked
  on the user row: then Shift+Tab and Escape both move to the row, the
  person still picked. A key that would type, pressed on the closed user
  row, the chip or a button, goes into the field with focus; letters are
  type-ahead only in the open user menu. A focused
  button's label shows over it, not under: the row is 24 px from the
  bottom edge, nearer than a label under it would reach. At the row's ends
  the label lines up with the end button's outer edge instead of reaching
  past it, so in the corner it keeps the 24 px inset. An action logind
  does not offer (`CanSuspend`, `CanReboot`, `CanPowerOff` answering
  anything but `yes` or `challenge`) is drawn disabled. When logind refuses
  one, the row says so under itself (13 px, right-aligned, at most 400 px, room for the longest on one line):
  "Can't shut down right now. Another session is blocking it."
  (`lab.setGreeter({ refused: "poweroff" })`). Where the wallpaper hides that
  line it stands on a plate of `background` (8 px and 4 px past the words,
  radius 12), as strong as the words need. By the same rule the buttons, the
  chip and its list are more solid than usual where a look with little
  contrast needs it, in `background` where its `surface` is not enough; one
  that is off then keeps its fill and only its sign is pale. Native: scootui's
  `PowerActions` and `PowerPainter`, placed and called by scootgreet's
  `screen/power/`. Natively nothing in the corner covers the clock, the
  card or the lines it can say under its field, and the card's text keeps
  its text-scale. Short of room, the row gives way: drawn at the output's
  own scale, then in the top corner (an upright phone or tablet; labels,
  chip and popup under it), then the focus labels and the confirm's
  question go and a refusal moves to the card's message row; with no room
  left the row and the chip are not drawn (`gap:greeter`).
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
What of it does not ship is listed under `gap:greeter`.

## Lock screen

Every look draws scootlock's editorial lock (spec `https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234`,
mock `src/scene/lock/`), the Nix desktop profile's default locker, in both
modes. The text column takes the side the look's `[apps.scootlock]
text-side` names, else the third opposite the scene's `composition`, the
same side table as above: left for Afterglow and Linen. A scene composed
over the look drops that `text-side` (see "Judging a look"), so the lock
takes the new scene's side, as native does for the exported look, whose
look.toml then states none and whose `wallpaper.scene.json` sits beside
the image. A centred subject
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
width). Where that still does not read, the scrim first holds to where the
text ends (a small screen, where the field runs past 36 %). A look that
needs more has no contrast to spare: the bloom goes, the colon and the hint
take full `foreground`, and the scrim's steps start again, now up to 255/255,
where the text stands on the plain `background`. No shipped look comes there.
All five rows a message may take count, said or not, so the scrim stays as
it is when one comes. A hint is at 86 %, and in full `foreground` where that
does not read 4.5:1 (both shipped looks over some mid-grey pictures, linen
over the most). The kicker draws in full foreground, and the time in the font's
display optical size where it has one (Inter's opsz axis). The field
moves as the kit's does on the look's curve (spring with its
`motion-bounce`, else ease-out): it lifts as it activates, turns its
spinner once a check has run 300 ms and shakes on a failure; a look with no
`[effects] motion` or `motion = "none"` is
reduced motion there, as natively, where `greet.toml` carries the curve; so is
`[accessibility] reduce-motion` in scoot's config.
Nothing from the session shows. `lab.setLock({ state, caps, layout, message, lockoutSeconds, output, login, picture })`
draws each field state, the avatar with or without a picture, (`lockoutSeconds: 0` is a lockout that has run out:
"You can try again now.") and the clock-only view of other outputs.

## Window switcher

Alt+Tab (or Super+Tab) is scoot's own: the compositor keeps the focus
history and the keys, and `scootlaunch --switcher` draws what it says
(`src/scene/Switcher.vue`, tokens in `src/tokens/switcher.ts`, the twin of
`src/scootlaunch/cards.blood` and `switcher.blood`). It is the
launcher's panel, so the two read as one family in every look: the same
fill, 2 px `focus` border, radius and shadow, centered on the output. One
180 by 174 px card per window, most recent first, the previous window selected:
a picture of the window that fits 160 by 100 px, its corners cut at 6 px under a
hairline of the ink, with the app's letter tile (or icon) at 32 px in its lower
left corner (at 56 px in the middle while there is no picture), the title cut with an ellipsis, and
under it what only scoot can show, where the window sits: its workspace
number and one bar per column of that strip, its own lit in the app's
color, the bar's minimap in miniature. The selected card lifts 20/255 toward
the ink, carries the app's wash (lowered until its title reads at 4.5:1) and
a 2 px ring in the exact color the window's focus ring takes when it lands
(`shape.ring-tint` included), so the card and the window agree. A quick tap
shows nothing: the strip appears only after 130 ms. Not mocked: the lab
orders cards from the scene rather than real recency (`LAB_APPROXIMATIONS`).

## The question before quitting

Super+Shift+e asks before it ends the session. The compositor draws the
card itself (`src/scene/Quit.vue`, tokens in `src/tokens/question.ts`, the
twin of `src/scoot/question.blood`), so it is there with no bar or launcher
running and needs no font. It belongs to every look without a token of its
own: the paper is scoot's background, the inks are that color taken toward
white or black, and the frame is the focused window's ring, glow, shadow and
corners. Its letters are single strokes with round ends, drawn in one weight
for each size (`src/scoot/strokes.blood`, which the lab reads too).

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
wallpaper pixel, on the focused column's lift too, its plain text at the launcher's `fonts.ui-weight` and its
labels bold; the quiet ink steps toward the foreground until it reads
too (`inks.ts`, the twin of `src/scootlaunch/looks/inks.blood`). The
focused look previews live after 150 ms; Enter keeps it, Esc restores the
look and wallpaper it opened on.

## Honest gaps to the bar

- No shipped look sets `bar.shape` or `bar.chrome` yet: every look keeps
  the full-width bar. Capsules and chips are native (scootbar
  `chrome.blood`); the editor's Bar tab generates a design per look.
- Window glass in the lab blurs the sharp wallpaper live; it ignores the
  parallax offset, so a scrolled strip would show the glass slightly off.
  scootbg's baked product would carry the same offset as the wallpaper.
- The app windows are lab drawings themed through the palette, the way a
  GTK theme generated from the look would color them. Real apps follow the
  GTK theme only as far as they honor it (Firefox's content does not).
- Launcher icons are letter tiles in the lab; real scootlaunch draws icon
  theme icons.
