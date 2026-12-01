# Music and lofi still-life, modeled procedurally (research)

Lane: record players, records and sleeves, cassettes, guitars, keys,
headphones, speakers, and a cozy desk by a window, as reusable parametric
props an agent places in a lit 3D still that the lab bakes to WebP.

## What the repo already decides (read first)

- **Two music looks were already cut.** `lab/LOOKS.md` records that *Music
  Desk* lost to Linen as "isometric clip-art", and *Vinyl Sunset* lost to
  Frostline, though its "room" was still "the richer texture up close". So
  flat icon props drawn as SVG are not good enough. The bar is a real 3D,
  softly lit still with depth, contact shadows and one strong light. Without
  that, this lane should not ship.
- **GL layers exist and set the pattern.** `shader` and `terrain3d`
  (`lab/src/wallpaper/gl/`) are three.js `RawShaderMaterial`s with our own
  GLSL. Their settings: no tone mapping, colors in as resolved sRGB hex,
  `preserveDrawingBuffer`, fixed MSAA, one shared context, and no clock or
  `Math.random`. Their bitmaps embed between the SVG layers in z-order, and
  the terrain's sky is transparent, so earlier layers show through it.
  Limits: at most 3 GL layers (`LIMITS.gl`, 2 before #1034), a raster budget of 8.5
  full-canvas passes (`LIMITS.raster`), a 2 s raster ceiling, and a bake at
  2560x1440 with a 3840x2160 variant. The lab ships no raw GLSL: programs
  come from a curated list, because the validator cannot bound the cost of
  arbitrary GLSL.
- **Palette roles** (`palette.ts`): sky-top, sky-mid, horizon, glow, sun,
  sun-low, haze, far, mid, near, ground, accent, accent-2, ink, star, paper,
  bg, fg, white, black. Props must use these roles, never hex.
- **Composition**: `focus` resolves to the look's third. The bar band stays
  plain sky. The "columns of light" signature (the strip's proportions in
  the art) is something these scenes can carry naturally.

## The core proposal: one new GL layer, `still`

Every scene below is the same layer type with different props. Building it
once is the whole cost of the lane. After that, each new scene is pure JSON.

### Shape of the layer

```jsonc
{
  "type": "still",
  "camera": { "kind": "perspective", "fov": 32, "eye": [0.0, 1.35, 2.6], "look": [0.15, 0.82, 0], "roll": 0 },
  // or { "kind": "ortho", "azimuth": 45, "elevation": 35, "zoom": 1.4 }  (isometric / flat-lay)
  "anchor": "focus",              // the screen x the scene's subject prop lands on (the camera pans to put it there)
  "set": {
    "floor": "none",              // none | plane
    "desk": { "w": 1.6, "d": 0.7, "y": 0.75, "top": "near", "edge": "ink", "grain": 0.4 },
    "wall": { "color": "bg", "z": -0.45 },
    "window": { "x": 0.55, "y": 1.35, "w": 0.9, "h": 1.0, "mullions": [2, 2], "frame": "ink", "glass": "rain" | "clear" | "fog", "sill": true }
  },
  "props": [ { "kind": "turntable", "at": [0.2, 0, 0.05], "yaw": -18, "seed": 3, "roles": { "plinth": "near" } }, ... ],
  "light": {
    "key":    { "from": "window", "color": "horizon", "strength": 1.0, "softness": 0.6 },
    "lamp":   { "prop": 2, "color": "glow", "strength": 0.9, "reach": 1.2 },
    "ambient":{ "sky": "sky-mid", "ground": "ground", "strength": 0.35 },
    "ao": 0.7,
    "bands": 0,                   // 0 = smooth; 3..6 = poster-banded shading (Afterglow's banded sun, in 3D)
    "warmth": 0.3                 // split-tone: shadows lean toward `ink`, lights toward `glow`
  },
  "opacity": 1
}
```

What makes this layer fit the lab:

1. **The window is a transparent hole.** Glass with `clear` leaves alpha 0,
   like terrain3d's sky. Earlier SVG layers then become the view outside:
   Afterglow's banded sun and swells, Frostline's peak, a `building` row,
   `stars`, `crescent`. No new outdoor renderer is needed, and every look's
   existing sky shows through its own room. `rain` and `fog` glass draw on
   top of the view (see the `rain` program below).
2. **Projected anchors go out to later layers.** The layer exports the 2D
   screen position of named prop points (the lamp bulb, the mug rim, the
   record spindle) into `Env`, the way land layers export `lines`. Later
   SVG layers can then say `"x": "prop:lamp", "y": "prop:lamp"`, for
   example a `glow` or `blob` halo on the bulb, or a steam wisp over the
   mug. Halation and glow reuse primitives that are already costed, so the
   GL layer stays a plain shaded render.
3. **It is a curated mesh library, not arbitrary geometry.** Prop `kind` is
   an enum and every parameter is bounded. The validator can therefore
   price a scene exactly: the vertex count per prop comes from a pure
   function, like `terrainMesh`'s `(detail+1)^2`.

### Lighting that reads as a still: "bake in JS, shade simply"

A wallpaper is a single frame, so the bake *is* the render. "Baked
lighting" here means doing the expensive, view-independent work once on the
CPU into vertex attributes. The fragment shader stays almost as cheap as
terrain3d's. This is the Three.js Journey / Cycles idea, saving the good
lighting into the geometry, without Blender in the pipeline.

| Term | How | Cost | Why this, not the stock three.js way |
|---|---|---|---|
| Ambient occlusion | Per vertex in JS, from analytic occluder proxies. Every prop declares 1 to 4 proxies (box, sphere, capped cylinder). AO is computed with iq's closed-form occlusion: a box is a sum over its 12 edges of the arc angle times the normal dot, divided by 2π, and a sphere is a one-liner. The desk and wall get a dense grid so contact darkening under each prop is smooth. | verts × proxies, about 150k × 40, roughly 100 ms in V8 | SSAO/SAO post passes are many full-screen 4K passes in SwiftShader and noisy at edges. Analytic proxies are exact, smooth and deterministic. |
| Key light shadow | One directional `shadow`-style depth pass, 2048², rendered with our own depth material. 9-tap PCF widened by `softness`. | 1 extra pass over geometry, small | A point-light shadow costs 6 passes. `RectAreaLight` casts no shadows at all (three.js docs). |
| Window light | The key light's direction comes from the window rectangle's center to the subject. An analytic **polygon form factor** (Lambert irradiance from a rectangle: 4 edge terms, the same math as the box AO) adds the soft "light from a window" falloff across the desk. | 4 edge terms per pixel | Gets the look of `RectAreaLight` without the LTC lookup textures (`RectAreaLightUniformsLib.init()`), PBR-only materials, or the tone-mapping and color pipeline that our renderer deliberately turns off. |
| Lamp | A point light with smooth inverse-square falloff and a `reach` cutoff, unshadowed. The shade's inside and the bulb are emissive (written as `glow`/`sun` at full value). A later SVG `glow` at `prop:lamp` adds the bloom. | about 1 term per pixel | Emissive plus a painted halo is how baked scenes sell a lamp. A real bloom pass would be 4–6 blurred 4K passes. |
| Ambient | A hemisphere term mixing two roles (`sky`, `ground`) by normal.y, times AO. | trivial | RoomEnvironment and PMREM give pretty IBL, but `fromScene` renders and blurs a cube map. It also looks like a product shot, not like scoot. |
| Metal and gloss | A fake environment reflection: reflect the view vector and look up a 3-stop gradient of palette roles (wall `bg` → window `horizon` → desk `near`), plus a Blinn highlight from the key. Vinyl gets an anisotropic groove sheen (below). | trivial | Chrome tonearms and headphone sliders read as metal without an env map. |
| Lofi finish | `bands` quantizes the lit term into N poster steps with a 1 px soft step. `warmth` split-tones. Grain comes from the scene's existing `grain`. Vignette comes from an existing `blob`/`glow` layer after the still. | 0 | Grain and vignette are already the lab's job. Banded shading ties the room to Afterglow's banded sun and Hearth's ember bands. That is what makes it scoot's lofi rather than a generic one. |

All terms are written straight as sRGB from role hex, like terrain3d. There
is no `MeshStandardMaterial`, so no color-management or tone-mapping drift
between three releases.

Budget sketch at 3840×2160: about 150k triangles, one 2048² depth pass, and
a fragment of about 25 ALU ops plus 9 shadow taps. That is comparable to a
terrain3d at detail 220 (which also costs 2 + 1.4 units). A plausible
starting `COST`: `gl 1.4 + stillPixel 2.2 + stillVertex × verts +
stillShadow 0.6`. Calibrate it with `lab/scripts/raster-fuzz.cjs` like
terrain3d. The JS AO bake does not touch the GL clock, but it counts
toward the 2 s ceiling, so cap `verts × proxies`. One still plus one
`shader` (rain) fills the 2-GL-layer limit, which is enough for every scene
below.

### A new curated shader program: `rain`

The `rain` program extends the existing `shader` layer, so it is still
curated GLSL. It has two parts. **Beads**: a seeded Voronoi of drops whose
size follows a noise field. Each drop is drawn as a lens that offsets and
inverts the band below it; the program only reads its own ramp, so it
fakes the refraction with a darker rim and a light highlight biased toward
`horizon`. **Streaks**: about 30 seeded trails with a slight wobble, fading
upward. The program is clipped to the window rectangle passed as top,
bottom, left and right in design px. It is fully deterministic: hash-based,
no time. Calm by default (sparse, small). Cost class: like `caustics`.

## The prop library

Every prop has a `kind`, a position `at` (meters on the desk or floor), a
`yaw`, a `scale` (0.7–1.3), a `seed` (defaults to the scene seed + index),
a `vary` (0–1, how far the seed may jitter proportions), and `roles`
(overrides for its named palette slots). Defaults map to roles every look
already defines. Proportions come from real objects, so props sit together
at believable scale. Triangle counts are at default detail.

### 1. `turntable` (the hero prop)
- **Geometry.**
  - Plinth: a rounded-rect `Shape` → `ExtrudeGeometry` with a small bevel
    (`bevelSegments 2`, `curveSegments 6`), 45 × 35 × 9 cm.
  - Platter: a `LatheGeometry` profile (rim lip, 64 segments).
  - **Record**: a `LatheGeometry` with a 2-point-thick profile, a slightly
    raised lead-in edge and a recessed label step. The grooves are **not
    geometry**. In the shader, `r = length(xz)` drives
    `sin(r * k + seedPhase)` for groove density, with 2 to 5 seeded
    **track gaps** (bands of smooth vinyl). Lines fade with `fwidth`, like
    terrain's `lines()`, so 4K never shows moire.
  - The **anisotropic sheen** is the money shot: the highlight is a bright
    wedge along the radius that faces the key light, computed from the
    tangent `t = normalize(vec3(-z,0,x))` with a Kajiya-Kay term
    `sqrt(1-dot(t,h)^2)^p`. That is what makes vinyl read as vinyl.
  - Label: a disc with a procedural print in the `accent` and `paper`
    roles (rings, a half-tone sun, or **a strip glyph**: three columns, one
    lit, scoot's minimap motif as a record label).
  - Tonearm: a `TubeGeometry` along a `CatmullRomCurve3` (the S-curve or
    straight variant comes from the seed), a cylinder counterweight, a
    box-ish headshell, and a pivot base made with `LatheGeometry`.
  - Optional: a 45 rpm adapter, a dust cover (a translucent box drawn as
    edges only, so no transparency sort), pitch slider and knobs.
- **Params**: `plinth: "wood"|"matte"|"metal"`, `arm: "s"|"straight"`,
  `armOnRecord: bool` (needle down at a seeded radius), `labelArt:
  "rings"|"sun"|"strip"|"plain"`, `tracks: 2..6`, `cover: bool`.
- **Roles**: plinth `near`, platter `fg`, record `black`→`ink`, label
  `accent`/`paper`, metal `star`.
- **Seeded variation**: plinth corner radius, tonearm curve, track gap
  positions, label pattern, knob count.
- **Anchors**: `spindle`, `needle`, `label`. About 18k triangles.

### 2. `records` (stack, crate or a leaning sleeve)
- **Geometry**: `mode: "stack"|"crate"|"lean"|"fan"`. Sleeves are thin
  boxes (31.5 cm square) instanced with a per-instance seeded tilt of
  ±1.5° and an offset. Crate is an `ExtrudeGeometry` of a U profile with
  handle holes (`shape.holes`). `fan` spreads 3 to 5 sleeves on the desk.
  A record half out of its sleeve is the turntable's record mesh at an
  offset.
- **Sleeve art** is procedural per face, from a seed and the roles
  (`accent`, `accent-2`, `paper`, `ink`, `sun`), in one shader branch.
  Five families: a banded sun, stripes, a circle grid (halftone), a big
  numeral-free geometric shape, and a two-tone split. No text, no fonts,
  no real album covers. Spine edges get a thin paper-colored line.
- **Params**: `count 1..24`, `mode`, `spineTone`, `art` (a family or
  `mixed`). About 400 triangles per sleeve.

### 3. `cassette` and `tapedeck`
- **Cassette**: a rounded-rect `ExtrudeGeometry` shell (10 × 6.4 × 1.2 cm)
  with the window cut out as a `holes` path. Two hub reels are `Lathe`s,
  and the tape pack radii differ by a seeded "played" fraction, so it
  shows where in the tape you are. A label band carries the same pattern
  families as the sleeves. Optional case: a translucent edge-only box.
  `count`/`mode: "single"|"stack"|"spill"`.
- **Tapedeck**: a box chassis, a cassette door, 2 VU meters (emissive
  `glow` with a needle at a seeded level, which gives a lamp-like glow
  anchor), piano-key transport buttons (instanced boxes) and knobs (Lathe).
- About 2k and 6k triangles.

### 4. `guitar`
- **Body**: a `Shape` built from two mirrored halves of cubic Béziers,
  driven by 6 parameters (lower bout width, upper bout width, waist,
  waist height, butt curve, shoulder) → `ExtrudeGeometry` (depth 4.5 cm
  solid / 10 cm hollow, bevel 0.6 cm). The families are `round`, `offset`
  (asymmetric waist) and `cut` (one cutaway), all parameter sets of the
  same generator. **They are deliberately not traced from any real model**.
  The seed perturbs bouts by ±6% so no two match a catalog silhouette.
- **Details**: sound hole (a `holes` path with a lathe rosette ring) or
  pickups (boxes); neck is a lofted box tapered via vertex scale; the
  headstock is its own small extruded shape; strings are 6 thin cylinders
  (or line quads with a fwidth fade). A sunburst finish is a radial ramp
  in the shader, `accent` → `ink`, centered on the bridge.
- **Placement**: `pose: "stand"|"lean"|"flat"`. A stand is a tube
  A-frame. A lean rests the headstock against the wall at a seeded angle.
- About 8k triangles.

### 5. `keys` (piano or synth)
- Two to four octaves of instanced boxes. White keys use real ratios
  (2.35 × 15 cm); black keys are 1.37 × 9.5 cm, raised and set in the
  2+3 pattern. A slight seeded unevenness (±0.3 mm in height) makes the
  edge highlights catch light like real keys. `style: "piano"|"synth"`:
  the synth gets a panel with knob rows (Lathe), 2 to 4 sliders, and an
  optional small emissive screen (`glow`) as an anchor. Optional
  `pressed: [indices]` dips keys 4 mm, a still image of a chord.
- About 3k to 10k triangles.

### 6. `headphones`
- The band is a `TubeGeometry` along a half-ellipse arc. The cups are
  `LatheGeometry` (cup shell plus pad torus). Yokes are thin tubes. The
  cable is a seeded `CatmullRomCurve3` that falls onto the desk and loops
  once. `pose: "flat"|"hung"|"on-record"` (draped over the record stack).
- About 6k triangles.

### 7. `speaker`
- A box with a 1 cm bevel (`ExtrudeGeometry`). The woofer and tweeter are
  `LatheGeometry` cone profiles with a surround roll. Optional grille
  cloth: a box with a fine woven bump in the shader. `size: "monitor"|
  "bookshelf"|"floor"`, `pair: bool` (mirrored).
- About 4k triangles.

### 8. `lamp` (the second light)
- The shade is a `LatheGeometry`, cone or dome by seed. The arm is either
  articulated (2 tube segments plus a spring hint) or a straight stem. The
  base is a lathe. The bulb and the inside of the shade are emissive.
  `kind: "desk"|"banker"|"globe"`. Binding the scene's `light.lamp` to
  this prop places the point light at the bulb, and the `prop:lamp`
  anchor feeds the halo layer.
- About 3k triangles.

### 9. `plant`
- The pot is a `LatheGeometry` with a rim and a seeded profile: cylinder,
  tapered or bowl. Leaves are instanced small `ExtrudeGeometry` leaf
  shapes (very thin, bevel 1 mm, a midrib dent in the shader), placed by
  phyllotaxis (137.5° steps) with seeded droop and size.
  `kind: "rosette"|"upright"|"trailing"`. Trailing uses tube vines down
  the shelf edge with leaves along them. Colors: `mid` → `near`,
  lightened at the tips toward `glow` when backlit by the window.
- About 5k to 15k triangles (leaf count capped at 60).

### 10. `mug`
- A `LatheGeometry` with a thickness profile, so the inner wall and the
  rim highlight exist. The handle is a partial `TorusGeometry`. A coffee
  or tea disc sits inside at a seeded fill level. An optional glaze drip
  band is a noise threshold in the shader. Anchor `steam` feeds a later
  SVG wisp: two thin blurred curves, using primitives that already exist
  or a tiny new `wisp` SVG primitive.
- About 2k triangles.

### 11. `books`
- Instanced boxes with seeded heights (18–28 cm), thicknesses and
  spine-color picks from `accent`, `accent-2`, `near`, `paper`, `ink`.
  Spines carry 1 or 2 bands and no text. `mode: "row"|"stack"|"lean"`,
  with bookends as an `ExtrudeGeometry` L.
- About 100 triangles per book.

### 12. `window`
- This is part of `set`, not a prop. The frame is an `ExtrudeGeometry`
  rectangle with one hole per pane (`mullions [cols, rows]`). Sill box.
  The glass is alpha 0 (shows earlier layers), with optional `blinds`:
  instanced slats with a tilt. Blinds put real shadow stripes through the
  shadow pass, which is "columns of light" in the room's own lighting.
- About 1k triangles plus 20 per slat.

### 13. Small extras (each cheap)
These are `candle` (an emissive anchor), `rug` (a floor plane with a
banded border pattern in the shader), `shelf` (a box on wall brackets) and
`notebook` (an open book: two curved sheets, `LatheGeometry`-free, a bent
plane).

**Validator caps (proposal)**: 24 props, 200k triangles total, 60 AO
proxies, 1 lamp, 1 window, 1 key light. The per-prop triangle function is
exported, so the cost line can state it.

## Scenes (ranked by impact over effort)

All of these follow the same rules. No people, no cat, no sleeping study
character, no Paris rooftops or anime styling, so nothing reads as a known
lofi channel or artist. The top 6–8% of the frame is plain wall, ceiling
or sky (the bar band). The subject prop sits at `anchor: "focus"`, and the
open side carries a counterweight such as the window or the lamp glow.

### 1. Side B (turntable at dusk) — impact high, effort: the core layer plus 2 props
**Image.** A low three-quarter view across a wooden desk. The turntable
sits in the subject third, its record catching a long, warm wedge of sheen
from a window behind it. The window shows the look's own sky: for
Afterglow, the banded poster sun and swells from its current scene, framed
by two mullions. The tonearm's needle rests a third of the way in, so the
track gaps are visible as smooth rings. One sleeve leans against the
plinth (sun-band art in accent/paper), and a short record stack sits at
the edge. The shading is soft, with 4 `bands` so the light falls in poster
steps across the desk. Contact AO under every foot and sleeve. Grain on
top.
- **Technique**: `still` (perspective, fov 30); the window is transparent
  over afterglow's existing `sky`, `sun`, `rings` and `waves`; key light
  `from: window`; no lamp.
- **JSON**: `camera.eye/look`, `anchor`, `props[turntable].{armOnRecord,
  labelArt, tracks, plinth}`, `props[records].{mode:"lean",count:1}`,
  `light.{bands, warmth, softness}`, `set.window.{x,w,h,mullions}`.
- **Suits**: Afterglow (the default; a candidate alternate scene for it),
  Hearth (ember sun through the window), Linen (risograph sun, paper wall,
  `bands 3`).
- **Cost/risks**: about 25k triangles; the shadow pass plus the shaded
  raster is under a terrain3d. Risk: groove moire at 4K if the `fwidth`
  fade is wrong; anisotropic highlight overflow (clamp). Determinism: none
  beyond the existing GL ones.

### 2. Night desk, rain (lamp, cassette, headphones) — high, effort: + rain program + lamp anchor
**Image.** Night. A desk faces a two-pane window streaked with calm,
seeded rain. Through the glass, the look's night sky and a soft row of
`building` silhouettes with a few lit windows, blurred by the rain's
lens. On the desk: a banker or articulated lamp throws a warm pool
(emissive shade plus a `glow` halo at `prop:lamp`), a tape deck with lit
VU meters, a cassette spilled out of its case, headphones with the cable
looping toward the deck, and a mug with a thin steam wisp. Cool `sky-mid`
ambient from the window, warm `glow` from the lamp: a two-temperature
still.
- **Technique**: `still` + `shader(program: "rain")` clipped to the window
  rect (2 of the 3 GL layers), then SVG `glow` at `prop:lamp` and a `wisp` at
  `prop:mug.steam`. The city is existing `building` / `ridges` /
  `stars` layers *before* the still.
- **JSON**: lamp `kind/color/reach`; rain `density, size, streaks`;
  deck `vu` levels; cassette `played`; headphones `pose`; window
  `mullions`.
- **Suits**: Nocturne, Graphite (cool), Hearth (warm lamp dominant).
- **Cost/risks**: 2 of the 3 GL layers. The rain program costs about a
  caustics shader over the window share only. Risk: the light pool can
  overexpose under the lamp, so clamp the sum before `bands`. Risk: busy
  rain behind windows, so keep it sparse by default and check
  `lab.critique`.

### 3. Flat lay (records, cassettes, headphones from above) — high, effort: low once the core exists
**Image.** A straight-down orthographic view of a paper-colored table:
three sleeves fanned in the subject third (procedural covers in
accent/accent-2), a record half out of one, two cassettes, folded
headphones, a mug ring stain. The light is a large soft window from the
top-left (form factor only, a long soft shadow toward the bottom right).
It reads like a risograph print, with `bands 3` and halftone grain.
- **Technique**: `still` with `camera.kind: "ortho"`, elevation 90. Shadow
  softness high. No window geometry (the light is off-frame); the table
  fills the frame.
- **JSON**: `props[records].{mode:"fan",count,art}`, `cassette.count`,
  `light.key.{azimuth,softness}`, `bands`.
- **Suits**: Linen (the light flagship needs a calm, graphic subject),
  Matte Ink (`bands 2`, no grain, no AO softness: the cheap-hardware feel
  in 3D), Graphite.
- **Cost/risks**: the cheapest scene (no perspective overdraw, about 10k
  triangles). Risk: a top-down view has no "sky" for the bar band, so the
  top edge must be plain table, enforced by the camera frame. A flat
  composition can read as clip-art again, so it needs the AO and long
  shadows.

### 4. Morning keys through blinds — high, effort: + blinds
**Image.** A low, close view along a synth or piano keyboard reaching
into the subject third. Morning light through half-tilted blinds lays
**vertical-ish stripes of light** across the keys and the wall behind.
These are scoot's "columns of light" made by real shadows. Two keys are
pressed. A small plant on the right catches backlight at its leaf tips.
Pale sky-top on the wall above, plain for the bar.
- **Technique**: `still` with `window.blinds { slats: 14, tilt: 35 }`,
  shadow map PCF at medium softness so stripes are crisp near and soft
  far. The window can be off-frame; only its shadow is seen.
- **JSON**: `keys.{octaves,style,pressed}`, `blinds.{slats,tilt}`,
  `light.key.{azimuth,elevation}`, `plant.kind`.
- **Suits**: Sumi (paper wall, ink keys, one red sun as a sleeve or a
  synth LED), Frostline (cold dawn), Linen.
- **Cost/risks**: the slats add shadow-pass geometry but little else.
  Risk: shadow-map aliasing on thin slats at 4K, so use a 2048² map
  fitted tightly to the keyboard's bounds (the fit is computed
  deterministically from prop bounds).

### 5. Practice corner (guitar, amp, lamp) — medium, effort: guitar generator
**Image.** A corner of a room at evening. An acoustic or solid-body guitar
leans on a stand in the subject third, sunburst in `accent` → `ink`. A
small speaker cabinet acts as the amp beside it, a lamp on the shelf
behind, books on the shelf, a trailing plant down its side. The window is
out of frame; light comes from the lamp (warm) and a faint cool ambient.
The guitar's top shows the lamp as a long soft highlight.
- **Technique**: `still`; lamp-only lighting plus ambient; wall and floor
  set; the guitar `Shape` generator.
- **JSON**: `guitar.{family, finish, pose, vary}`, `speaker.size`,
  `books.mode`, `plant.kind`, `lamp.kind`.
- **Suits**: Hearth (lamp warmth, clay accent), Afterglow-dark variants.
- **Cost/risks**: about 40k triangles. Design risk: a guitar silhouette
  drifting toward a trademark shape, so keep `vary ≥ 0.2` and review the
  families once by eye. Risk: an indoor scene with no sky has fewer
  connections to the look's palette, so tie the wall to `bg` and the lamp
  to `glow`.

### 6. Listening room, isometric cutaway — medium-low, effort: all props
**Image.** An orthographic isometric cutaway of a small room (two walls
and a floor) placed in the subject third: a window with the look's sky,
speakers in a pair, a turntable on a low cabinet, a crate of records, a
rug, a floor lamp. All softly AO'd with a single window light, and the
rest of the wallpaper is plain sky gradient around the floating
"diorama".
- **Why last**: this is the format that lost as *Music Desk*. It works
  only if the lighting is far better than flat clip-art, so ship it after
  1–5 have shown the lighting holds. It does make an excellent lab
  showcase of the whole prop library, and an agent stress test for the
  cost model.
- **Suits**: Graphite, Afterglow.
- **Cost/risks**: the most props (about 12), near the triangle cap. Risk:
  a floating room in a big empty sky can read as a game asset; use
  `composition` and a ground shadow to settle it.

## Determinism notes (all scenes)

- **Seeded everything**: the prop seed is `hash(sceneSeed, layerIndex,
  propIndex)` through the existing `rng`. There is no `Math.random`.
  `ExtrudeGeometry` triangulates with three's earcut, which is
  deterministic for the same input. Pin the shape `curveSegments` per
  detail level.
- **JS-side baking (AO, anchors)** uses plain IEEE arithmetic plus
  `Math.acos`/`Math.sqrt`. `Math.acos` can differ across V8 builds but is
  stable within one, which is the same premise terrain3d already relies on
  for `pow`/`exp`/`tan`. Clamp `acos` inputs to [-1, 1] as iq advises.
- **Shadow bias and PCF kernel**: these are fixed constants. Fit the
  shadow camera to prop bounds deterministically, never to the view
  frustum.
- **No transparency sorting**: the dust cover and cassette case draw as
  edges, and glass is either alpha-0 or the rain shader. Emissive halos are
  SVG layers after the still.
- **Anchors are part of the job hash input**: the same projection math
  runs in the validator (to price the scene and resolve `prop:*`) and in
  the renderer.

## Why this stays scoot's own

- The view outside the window is always the look's own existing scene.
  Each look's room is its sky, seen from indoors.
- Banded poster shading (`bands`) carries the Afterglow and Hearth banded-
  sun language into 3D.
- Blinds and mullions make "columns of light". The record label and
  cassette label carry the strip glyph (three columns, one lit), and sleeve
  art reuses the lab's own primitives' vocabulary: banded sun, halftone,
  rings.
- No figures, no pets, no hand-drawn anime styling, no real products or
  album art, and no copied guitar outlines.

## Suggested build order

1. The `still` layer: camera, set (desk, wall, window hole), the
   lighting model (shadow, form factor, ambient, `bands`, `warmth`),
   per-vertex analytic AO, anchors into `Env`, cost entries and fuzz
   calibration.
2. `turntable` + `records` → scene 1 as an Afterglow alternate.
3. The `rain` program, `lamp`, `cassette`/`tapedeck`, `headphones`,
   `mug` → scene 2.
4. Ortho camera → scene 3; blinds and `keys` → scene 4; `guitar`,
   `speaker`, `books`, `plant` → scenes 5 and 6.

## Sources read

- three.js docs, LatheGeometry (profile x = radius, y = height, segments,
  phi range): https://threejs.org/docs/pages/LatheGeometry.html
- three.js docs, ExtrudeGeometry (depth, bevel options, curveSegments,
  holes): https://threejs.org/docs/pages/ExtrudeGeometry.html
- three.js docs, RectAreaLight (PBR-only, needs
  `RectAreaLightUniformsLib.init()`, **no shadows**):
  https://threejs.org/docs/pages/RectAreaLight.html
- three.js docs, RoomEnvironment (PMREM `fromScene` for IBL):
  https://threejs.org/docs/pages/RoomEnvironment.html
- Inigo Quilez, box occlusion (closed-form AO as a sum over 12 edges ÷ 2π,
  with a sphere companion): https://iquilezles.org/articles/boxocclusion/
- Three.js Journey, "Baking and exporting the scene" (the portal scene's
  baking premise: save the good render into textures):
  https://threejs-journey.com/lessons/baking-and-exporting-the-scene
- tchayen, "Baked lighting in r3f" (combined bake, emissive lamps as
  meshes, denoise shifting light color):
  https://tchayen.github.io/posts/baked-lighting-in-r3f
- The Codrops isometric-room article returned 403, so its technique is not
  relied on here.
