# Nature and atmosphere: research for the scene lab (three.js and GLSL)

Lane: skies, clouds, aurora, fog, water, terrain shapes, vegetation, weather
stills, night sky, golden and blue hour. Research only: nothing built or run.

## What the lab can already do, and the limits these ideas work within

Read: `lab/src/wallpaper/{spec,cost,catalog}.ts`, `gl/{programs,draw,jobs,terrain}.ts`,
`looks/*/wallpaper.scene.json`, `lab/src/scenes/*.scene.json`, `lab/LOOKS.md`,
and the design direction in `dev/handoff/2026-11-29-design-push.md`.

- **Two WebGL layer types.** `shader` runs one program from a curated list
  (`warp`, `contours`, `caustics`, `mesh`). Each program is a `shade(p)` over a
  shared prelude: a PCG integer hash seeded by `uSeed`, quintic gradient noise,
  an fbm capped at 6 octaves, and a 2–5 color ramp built from palette roles.
  The layer covers a `top`/`bottom` band with a feather. `terrain3d` is a
  seeded heightfield mesh (fbm mixed with ridged noise, plains, a valley) drawn
  with three.js `RawShaderMaterial` under a `PerspectiveCamera`. It has
  `solid`, `wireframe` and `contour` styles, fog and one directional light.
- **Hard budget.** A scene may hold at most 3 GL layers (`LIMITS.gl`, 2 before #1034), and its
  raster cost is capped at 8.5 full-canvas passes. A shader layer costs
  `1.4 + 0.22 × (fixed evals over the canvas + perOctave × octaves × band
  fraction)`. That leaves roughly **20–25 noise evaluations per pixel** for one
  shader layer once a sky and a few SVG layers are paid for. Every idea below
  is sized against that limit.
- **Determinism rules** (from `programs.ts`): no time, no random uniforms,
  constant loop bounds, integer hash, highp, and baking in SwiftShader. No
  textures are loaded, so normal maps and noise textures, as in three.js
  `Water`, are out. Every pattern must be procedural in the shader.
- **Programs output opaque color** inside their band (band alpha only). Nothing
  can yet draw a *density* (a cloud or mist whose own alpha lets the SVG ridges
  behind it show through). Ideas 2 and 5 need that. It is the single most
  useful enabler in this lane.
- **Existing SVG nature primitives** cover the flat versions: `sky`, `sun`,
  `crescent`, `stars`, `ridges` with mist, `lowpoly`, `peak`, `dunes`, `forest`,
  `aurora` (blur-filtered), `water` (mirror) and `waves`. The ideas below add
  what SVG cannot do: lit volume, specular light, perspective-correct fields and
  thousands of instanced objects.

## A license problem found in this lane (fix before anything else ships)

The current **`caustics` program matches a Shadertoy original closely**:
5 iterations of `i = q + vec2(cos(t - i.x) + sin(t + i.y), sin(t - i.y) + cos(t + i.x))`,
`inten = 0.005`, `c = 1.17 - pow(c, 1.4)`, `pow(abs(c), 8.0)`. That is the
well-known "Tileable Water Caustic" (Shadertoy `MdlXz8`). The Godot port of it
credits that origin and carries **CC BY-NC-SA 3.0**, which is Shadertoy's
default license when an author states none. CC BY-NC-SA is incompatible with
scoot's MIT license and with the CLAUDE.md rule that borrowed code must be
license-checked. LOOKS.md says caustics shipped in no look or scene ("the
caustic field clipped to a white band"), so the exposure is the source file
itself. Recommend replacing the body with the clean-room Voronoi caustic in
idea 4, or deleting the program. Sources:
https://godotshaders.com/shader/water-caustic/ (credits
`shadertoy.com/view/MdlXz8`, states CC BY-NC-SA 3.0 as the Shadertoy default).

Rule for everything below: Shadertoy, IQ articles and The Book of Shaders are
read for *techniques*. No code is copied. IQ's article pages and The Book of
Shaders state no code license (the book shows "Copyright 2015 Patricio
Gonzalez Vivo"). Shadertoy defaults to CC BY-NC-SA 3.0. three.js and
Sebastian Lague's `Clouds` repository are MIT, but nothing below needs their
code: three.js is already a dependency, and Lague's repository is used only
for its approach.

---

## Ranked proposals (impact over effort)

### 1. Glitter sea: a perspective ocean with a sun or moon path

**Image.** Below the horizon, a calm open sea recedes into haze. Swells are
large and soft near the bottom edge, then compress into fine horizontal
texture toward the horizon. Straight down from the sun (or moon), a vertical
**path of glitter** breaks into thousands of sparks near the horizon and a
few broad flashes up close. It is a column of light, part of the scoot
signature. Away from the path, the water reflects the sky gradient, darker
looking down and brighter at grazing angles (Fresnel), so the horizon line
glows. The bar band stays plain sky. Under afterglow it is a coral path on
lavender water. Under nocturne it is a cold moon path, and it replaces the
SVG mirror.

**Technique.** A new shader program, `sea`, drawn in a band from the
horizon down. For each pixel, cast a ray from a fixed eye height and
intersect it with the plane y = 0 analytically (z = eye / (horizonY − y)).
That gives a world xz with correct perspective at no loop cost. Wave
normals come from a sum of 3–4 directional gradient-noise octaves stretched
across the view direction. Compute their derivatives analytically, the way
IQ does for terrain normals: the quintic fade has a closed-form derivative, so
there are no extra noise calls. Shade with Schlick Fresnel between a "deep"
role and a reflected-sky color, where the reflected direction's elevation
looks up the same sky stops as the `sky` layer (passed as ramp colors). Add
a sun specular `pow(max(dot(R, sunDir), 0), shininess)` with sunDir from
`x: "focus"`. The glitter comes from that specular term; a cell hash adds
sparkle only above a threshold. Apply distance fog toward the horizon
(idea 3's fog). three.js classes: the existing `RawShaderMaterial`,
`OrthographicCamera` and fullscreen triangle. The three.js `Water` object is
*not* usable: it needs a normal-map texture and a mirror render pass. Its
Fresnel/scatter shading model is the reference read here.

**JSON parameters.** `program: "sea"`, `colors` [deep, shallow/sky-low,
sky-high, glint], `sunX` (`"focus"` or a fraction), `sunY` (relative to
`horizon`), `swell` (amplitude), `scale` (wavelength), `angle` (wind
direction), `stretch`, `glint` (0–1 path strength), `shininess`, `haze`
(horizon fog), `top: "horizon"`, `bottom`.

**Suits.** afterglow (sun over sea replaces the sine swells or sits under
them), nocturne (moon path, a calmer alternative to the mirror), linen
(pale morning sea), hearth (an ember sea instead of dunes, as a lab scene).

**Bake cost and determinism.** About 4 octaves × 2 + 8 fixed ≈ 16 evals over
a ~30% band, roughly 1.4 + 0.22 × (8 + 8 × 0.3) ≈ 3.7 passes. That is
comfortable. Sparkle aliasing is the risk: sub-pixel glints flicker between
resolutions, so 1080p and 4K bakes differ in character. Antialias with
`fwidth` on the specular term (as `contours` already does with a
`DERIVATIVES` define), or supersample only the glint term.
`pow(high shininess)` can denormalize in SwiftShader; clamp it.

**Read.** https://github.com/mrdoob/three.js/blob/dev/examples/jsm/objects/Water.js
(Fresnel/scatter model; needs a normal texture, so it is not usable as is) ·
https://iquilezles.org/articles/fog/ (sun-tinted haze at the horizon)

---

### 2. Cloud deck: a 2.5D lit cloud layer with silver linings

**Image.** A broken stratocumulus deck or a field of high cirrus fills the
upper sky in perspective. Clouds are large overhead, then flatten and crowd
toward the horizon. Where clouds face the low sun they catch a warm rim, and
the thin edges nearest the sun glow brightest (silver lining). Their undersides
turn to the shadow role, blue-violet at blue hour. Gaps show the `sky` layer
behind them. The band under the bar is left clear (coverage fades to 0 at the
bar band), so the bar always sits on plain sky.

**Technique.** A new `clouds` program that outputs **density as alpha**.
Project each pixel above the horizon onto a cloud plane at height H
(the mirror of idea 1's plane math). Density is coverage-thresholded fbm,
`smoothstep(cov, cov + soft, fbm(q + warp))`, which is IQ's fbm with
domain rotation between octaves, as the prelude already does. Light it the
cheap way that stands in for Lague's raymarched light march: take a *second*
density sample a short step toward the sun in plane space; the difference
gives a directional derivative that brightens sun-facing slopes. Brighten
thin, sun-adjacent density with a Henyey–Greenstein-style forward-scatter lobe
on the view–sun angle (Lague's approach, analytic here instead of marched).
Beer-law darkening, `exp(-k × density)`, darkens the cores. This is 2 fbm
evaluations per pixel, not a 3D march, so it stays inside the budget and
loop-bounded. A `cirrus` variant is the same program with high stretch and
low coverage. Needs the **alpha-output enabler**: the program writes
`vec4(color × a, a)` and the layer composites over the SVG sky. `draw.ts`
already uses premultiplied alpha, so this is a program-level change.

**JSON parameters.** `program: "clouds"`, `colors` [shadow, body, lit, rim],
`coverage` (0–1), `softness`, `altitude` (plane height, which sets perspective
strength), `scale`, `stretch`, `angle` (wind), `octaves`, `sunX`/`sunY`,
`lining` (forward-scatter strength), `top: "bar"` with `feather` so the bar
band clears, `bottom: "horizon"`.

**Suits.** afterglow (lit streaks catching the poster sun), linen (morning
cumulus, risograph-flat if `lining` is 0), frostline (dusk cloud over the
peak), hearth (ember mackerel sky), and the Silk scene (a lit successor to it).

**Bake cost and determinism.** 2 fbm × 5 octaves × perOctave 2 ≈ 20 evals
over a ~55% band, plus ~6 fixed, ≈ 1.4 + 0.22 × (6 + 11) ≈ 5.1 passes.
That is tight next to a terrain layer. Clouds are soft, so a **`resolution:
0.5` option** (draw at half size and let the embed upscale it bilinearly)
would cut the draw about 4×. That second enabler is worth adding to the cost
model. Determinism is the same as `warp`. Risk: coverage near 0.5 looks
busy behind windows, so default to 0.3 and let `lab.critique()` judge the
contrast under the windows.

**Read.** https://github.com/SebLague/Clouds (MIT; raymarched clouds, approach
only) · https://iquilezles.org/articles/fbm/ (gain 0.5, octave rotation, "terrains
and clouds") · https://github.com/mrdoob/three.js/blob/dev/examples/jsm/objects/Sky.js
(current three.js Sky has a 4-step cloud slab plus a baked 512² noise texture;
it needs a texture and tone mapping, so it is the reference, not the tool)

---

### 3. Golden-hour and blue-hour light for terrain3d (three lights plus height fog)

**Image.** The same range as Ember range, lit the way a photograph at the
golden hour is lit. Sun-facing slopes go warm amber with long, soft shadows
whose penumbra turns orange-red. Shaded faces pick up cool sky fill from
above and a faint warm bounce from the valley floor. Fog pools in the valleys
and thins on the peaks (height fog), and the haze brightens toward the sun's
side of the sky (sun inscatter), so the range dissolves into the horizon's
glow instead of a flat fog color. With `hour: "blue"` the key light drops
below the ridge, rim light catches only the snow, and the fog goes violet.

**Technique.** Change only the terrain3d fragment shader, not new geometry.
IQ's outdoor lighting rig: a warm key light (about 1.0–1.5) whose shadow term
is tinted per channel (`pow(shadow, vec3(1.0, 1.2, 1.5))`), a blue sky fill
from above (about 0.2), and a horizontal bounce opposite the sun (about 0.3).
Apply IQ's fog with separate extinction and inscatter per channel, the
**analytic height-fog integral** (one division), and a sun-direction
inscatter lobe `pow(max(dot(rd, sunDir), 0), 8)` that mixes fog color toward
the `glow` role. Shadows: a short constant-bound march (16 steps) over the
same heightfield function evaluated in the shader would double its cost.
Cheaper: bake a per-vertex horizon-occlusion term in `terrain.ts` (JS
already walks the grid; march toward the sun's azimuth across the height
array) and interpolate it as a varying. That is deterministic and free in the
fragment shader. Roles drive every light color, so the palette stays in
charge. Do lighting in linear space with one final gamma, as IQ recommends.
Today the shader writes sRGB directly, so the change must keep existing
bakes' look or be gated by a param.

**JSON parameters.** On `terrain3d`: `hour` (`"golden"`, `"blue"`, `"day"`;
presets for the three below), `key`/`fill`/`bounce` (roles or mixes),
`keyStrength`, `penumbra` (warmth of the shadow edge), `shadows` (0–1),
`fogHeight` (falloff), `fogSun` (inscatter strength), `fogColor`,
`sunGlow` (role toward which fog bends near the sun). Existing `azimuth`
and `elevation` stay.

**Suits.** Ember range, frostline (a 3D successor to its SVG peak), hearth
(desert mesas, with idea 8), sumi (blue hour with strong height fog reads as
ink wash).

**Bake cost and determinism.** Fragment math only, no noise calls, so
about +0.2 passes. The per-vertex shadow march adds about detail² × 32 steps
in JS at bake time (for detail 400, about 5M samples, ~50 ms), and needs a
`terrainShadow` cost term. Deterministic: all JS math runs in one browser
build, as `terrain.ts` already notes.

**Read.** https://iquilezles.org/articles/outdoorslighting/ ·
https://iquilezles.org/articles/fog/ · https://iquilezles.org/articles/terrainmarching/
(normals by central differences, altitude/slope materials, soft shadows)

---

### 4. Pool light: clean-room caustics from Voronoi borders

**Image.** The bright, tangled net of light on a shallow pool or lake floor,
in two layers slightly offset so the lines look thick and liquid, warped
gently so no cell looks like a tile. Used small, the net glows in a lagoon
under the window gaps. Used large in a band near the bottom, it is a calm
light pattern for a summer look.

**Technique.** Replace the current body (see the license section). Use IQ's
two-pass exact distance to Voronoi cell borders, which gives even line widths
where F2 − F1 does not. Apply it to a domain-warped coordinate (one cheap
fbm), then sharpen with `pow(1 − smoothstep(0, w, d), k)`. Sum two such
layers at different scales and offsets (min or screen-blend), and optionally
offset the R, G and B samples slightly for a faint dispersion fringe. All of
this is integer-hash feature points and constant 3×3 + 5×5 loops.

**JSON parameters.** Same as today (`scale`, `warp`, `contrast`) plus
`lineWidth`, `layers` (1–2), `dispersion` (0–1). `colors` stays a ramp.

**Suits.** A summer or lagoon alternate look, linen's water band, any scene
with `water`.

**Bake cost and determinism.** 34 hash points per layer, 2 layers, plus 1 fbm
warp: about 10–12 eval-equivalents. With a 30% band it is about 2.5 passes.
Integer hash, so fully deterministic. The real deliverable is removing the
license exposure, so the effort is low and the priority high.

**Read.** https://iquilezles.org/articles/voronoilines/ ·
https://godotshaders.com/shader/water-caustic/ (the provenance of the current
code, not to be reused)

---

### 5. Fog banks: density mist that sits between SVG ridges

**Image.** A morning valley: layered ridges, and between the second and third
ridge a low river of fog, opaque at its floor, frayed and wispy at its top,
lit warm on the sun side. The far ridges rise out of it like islands. It is
the shape of sumi's mist and frostline's dusk, but with real
three-dimensional density instead of a flat gradient.

**Technique.** The same alpha-output enabler as idea 2, with a `mist`
program: horizontally stretched fbm (the existing `stretch`) whose density is
multiplied by an exponential height falloff measured from a band's floor
(`exp(-(floor − y) / thickness)`), then thresholded softly. One sun-side
light term (as in idea 2, one extra sample) gives it volume. Because it
composites as alpha, a scene interleaves it: `ridges` (far) → `shader:
mist` → `ridges` (mid) → `forest`. That is z-ordering the SVG layers already
allow ("layers after them paint on top"). Draw it at `resolution: 0.5` when
that lands. The fog is soft anyway.

**JSON parameters.** `program: "mist"`, `colors` [shade, body, lit], `floor`
(design y or a `horizon` offset), `thickness`, `wisp` (top fraying = warp),
`stretch`, `density`, `sunX`, `opacity`.

**Suits.** sumi (above all), frostline, the Ember range scene, nocturne
(cold lake fog under the aurora).

**Bake cost and determinism.** About 2 × 4 octaves × 2 + 4 ≈ 20 evals over a
narrow ~20% band, about 2.4 passes (or about 1.7 at half resolution). Same
determinism as `warp`. Note it uses one of the scene's 2 GL slots.

**Read.** https://iquilezles.org/articles/fog/ (height falloff, sun-colored
inscatter) · https://thebookofshaders.com/13/ (fbm, turbulence, warping)

---

### 6. Aurora curtains in GL: crisp folds and vertical rays

**Image.** Two or three translucent curtains hang across the upper sky and
fold back on themselves in S-bends. Each has a sharp, bright lower hem in the
`accent-2` role that fades upward into the `accent` crown over hundreds of
pixels, combed by fine vertical rays of uneven brightness. Stars show through
the thin parts. The calm comes from long, unhurried folds, not detail.

**Technique.** An `aurora` program. For each of 3 curtains (a constant bound),
a 1D fbm of x gives the hem's height `yh(x)` (2D noise sampled along a line,
so it is cheap). Fold by using a warped x (x + amplitude × noise(x)) so the
curve doubles back. Brightness above the hem is
`exp(-(yh − y) / height) × smoothstep(0, edge, y − yh…)` (the sign depends on
the y-down convention). Rays are high-frequency 1D gradient noise in the
curtain's own x, raised to a power. Color ramps from hem to crown by height
above the hem. Composite additively over the sky (alpha output, additive:
premultiplied `vec4(c, 0)` brightens). The SVG `aurora` needs blur filters
and costs filtered-layer slots; this replaces it with crisper rays at a
predictable cost.

**JSON parameters.** `program: "aurora"`, `colors` [hem, body, crown],
`curtains` (1–3), `y` (hem baseline), `fold` (S-bend amplitude), `height`
(upward falloff), `rays` (density), `rayContrast`, `from`/`to` (x span),
`opacity`.

**Suits.** nocturne (a straight upgrade), frostline (a faint green-violet over
the peak), graphite (a dark alternate).

**Bake cost and determinism.** Per curtain about 3 1D-fbm calls at 3 octaves
plus 1 ray noise call, about 12 evals per curtain, 36 for 3 curtains over a
~45% band: about 1.4 + 0.22 × (4 + 16) ≈ 5.8 passes. Default to 2 curtains
(≈ 4.3). Deterministic. Risk: additive blending clips to white at high
`opacity`. Cap it, and let the validator require that the hem stays below
the bar band.

**Read.** https://iquilezles.org/articles/fbm/ (octave rotation and detuning
to avoid aligned peaks, which here keeps rays from banding) ·
https://thebookofshaders.com/13/

---

### 7. Deep sky: nebula, star field and a shaded moon

**Image.** A night sky with real depth. A faint nebula of two colors glows in
one third, threaded by dark dust lanes. Thousands of stars follow a natural
brightness falloff (many faint, a few bright, a rare one with a soft
diffraction cross), slightly tinted warm or cool by temperature. A moon has a
lit limb, darker maria and a soft earthshine on its night side. The overall
tone is very dark and quiet, so it works behind dark windows.

**Technique.** A `nebula` program. Emission: domain-warped fbm (IQ's
`fbm(p + 4q)`, coloring by `|q|` and `r.y` as IQ suggests) shaped by a
radial falloff around `x/y`. Dust: a second warp ridge (`1 − |fbm|`, the
Book of Shaders ridged variant) multiplied in as absorption per channel, red
passing more than blue. Stars: one candidate per grid cell from the integer
hash, kept if `hash < density`, magnitude `pow(hash, k)` for a power-law
distribution, drawn as a Gaussian with an analytic footprint (exact, no
aliasing), tint from a ramp. Use 2–3 grid scales, a constant loop. Moon: in the
same program or a small `moon` program, a sphere normal from disc coordinates,
Lambert with a sun direction (the phase), maria from low-octave fbm on the
normal, and earthshine as a small ambient. It covers what the SVG `crescent`
cannot.

**JSON parameters.** `program: "nebula"`, `colors` [void, dust, emission-1,
emission-2, star], `x`/`y` (nebula center, `"focus"`), `reach`, `warp`,
`dust` (0–1), `stars` (density), `starSize`, `bright` (share of bright stars),
`moon` (null or `{x, y, r, phase, maria}`).

**Suits.** graphite (an alternate with a subject), nocturne, matte-ink (one
amber nebula as its only hue), frostline (stars plus moon only, `dust: 0`,
nebula off).

**Bake cost and determinism.** Warp: 3 fbm × 5 octaves ≈ 15 evals over the
nebula's bounding band. Stars: about 9 hash lookups per scale, no noise.
About 4–5 passes for a full sky, less with a tight band. Deterministic: stars
are integer hash only. Risk: at 4K one-pixel stars shrink to sub-pixel
specks. Size stars in design pixels (`uK` scaling, as the band already is),
not output pixels.

**Read.** https://iquilezles.org/articles/warp/ (coloring from q and r) ·
https://thebookofshaders.com/13/ (ridged noise for dust lanes)

---

### 8. Terrain shapes: dunes, mesas and snowfields for terrain3d

**Image.** Three new land forms for the 3D layer. **Dunes:** long
crescent-backed ridges, smooth windward slopes, sharp slip faces, each crest
catching a line of low sun with the lee in deep shadow (hearth in 3D).
**Mesas:** flat-topped buttes stepping down in terraces, banded strata
colors, a desert-southwest silhouette at dusk. **Snowfield:** a soft,
wind-smoothed plateau, almost featureless, blue shadows in shallow hollows,
for a minimal winter look.

**Technique.** New `shape` values in `terrain.ts`'s height function, all pure
JS and deterministic. Dunes: an asymmetric wave on a warped coordinate along
the wind (`d = fract(x' / λ)`, height = rise over d, then a steep drop), with
the crest line bent by low-frequency noise into barchans and a small fbm for
ripples. Mesas: terrace the fbm (`floor(h × k) / k`, plus a smoothstep blend
of width `ledge`) and clamp the tops flat above a `cap` height. Strata color
comes from height bands in the fragment shader (`fract(h × bands)` into the
ramp). Snowfield: low-gain fbm (IQ's H > 1 gives smoother land), with snow
on every slope below a threshold. Shading uses idea 3's light rig, so the
two compound.

**JSON parameters.** `shape` (`"mountains"` = today, `"dunes"`, `"mesas"`,
`"snowfield"`), `wind` (degrees), `wavelength`, `crest` (sharpness),
`terraces`, `ledge`, `cap`, `strata` (band count, colors from `low`/`high`/
`accent`).

**Suits.** hearth (dunes and mesas: its spires and dunes drawn in 3D),
frostline and a winter alternate (snowfield), afterglow (a dune sea under
its sun).

**Bake cost and determinism.** The same vertex budget as today, plus the
terrace and asymmetric-wave math, which is negligible next to the noise. Mesa
cliffs are steep, so the `terrainSteep` overdraw term already prices them;
recalibrate with `raster-fuzz.cjs` per shape. Risk: terraces alias into stair
noise at far distances. Fade `terraces` to plain fbm with distance.

**Read.** https://iquilezles.org/articles/fbm/ (H and gain for smoothness) ·
https://iquilezles.org/articles/terrainmarching/ (altitude and slope materials)

---

### 9. Instanced vegetation: forests and meadows on the 3D land

**Image.** A conifer forest climbs the lower slopes of the terrain3d range up
to a tree line, and thins on steep faces and in the snow. Trees in front are
distinct cones, while those near the horizon blur into fogged texture. A
**meadow** variant puts a field of short grass blades in the near foreground,
backlit by the low sun so every tip glows (translucency rim), and fades into
plain ground color a short way in.

**Technique.** three.js `InstancedMesh` (one geometry, one material, N
transforms) added to the terrain3d draw. Trees: a 6-sided cone plus a trunk
(about 14 triangles); blades: a 3-segment tapered strip (5 triangles). This
follows al-ro's instanced grass: per-instance offset, facing and scale. Unlike
that demo there is no wind or time: one still frame. Placement runs in JS:
seeded jittered-grid sampling over the visible ground (the same rows as
`terrainMesh`), keep a point if height < `treeline` and slope < `maxSlope`,
and density comes from a low-frequency noise mask so the land shows clearings.
Height comes from the mesh's own function, so trees sit on it exactly. Color
uses the `near` role darkened by distance fog, the same fog as the terrain.
Blade rim: `pow(max(dot(view, sun), 0), 4) × tip` toward the `glow` role.

**JSON parameters.** On `terrain3d`: `trees` (null or `{density, treeline,
maxSlope, height, color, clearings}`), `meadow` (null or `{density, depth
(how far it reaches), height, color, rim}`).

**Suits.** frostline (a 3D pine slope under the peak), linen (a morning
meadow foreground), sumi (sparse pines on misty 3D ridges), the Ember range
scene.

**Bake cost and determinism.** This one is risky on SwiftShader. Keep trees
at ≤ 20k instances (about 280k triangles) and blades at ≤ 60k, limited to the
near band. Both need new cost terms (`instance`, `instanceTri`) calibrated by
`raster-fuzz.cjs`. Placement is deterministic (seeded JS). MSAA on thin
blades may differ between SwiftShader builds, but the bake is pinned to one
build. Overdraw from dense near-field blades is the cost spike: cap it by
area covered, not by count alone.

**Read.** https://al-ro.github.io/projects/grass (instanced blades, per-instance
attributes; credits Eddie Lee's technique; no code license stated, technique
only)

---

### 10. Weather stills: snowfall and fine rain

**Image.** **Snowfall:** large, soft out-of-focus flakes in the foreground,
crisp small flakes in the middle distance, a fine haze of tiny flakes far
away, all frozen in one moment over frostline's dusk. Density thins toward
the top, so the bar band stays clear. **Rain:** fine slanted streaks in
three depths over sumi's ink mountains, near streaks longer and fainter,
with a soft wet haze at the horizon. Both are quiet texture, not a storm.

**Technique.** A `precip` program with alpha output, built from the integer
hash only (no fbm): 3 depth layers (a constant loop). Each layer is a grid
of cells with one particle per cell when `hash < density`. Snow is a disc
with a Gaussian edge whose blur radius grows with nearness (fake depth of
field). Rain is a capsule segment along `angle` whose length grows with
nearness, distance-to-segment antialiased. Layer scale, opacity and blur
follow depth. A `fade` multiplies density toward the bar band.

**JSON parameters.** `program: "precip"`, `kind` (`"snow"`, `"rain"`),
`colors` [flake], `density`, `size`, `angle` (rain slant), `length`, `depth`
(the near/far spread), `blur` (bokeh strength), `top` (feathered at the bar
band), `bottom`.

**Suits.** frostline (snow), sumi (rain), nocturne (a light snow variant),
any look as a seasonal variant.

**Bake cost and determinism.** 3 layers × 9 neighbor cells ≈ 27 hash plus
distance evaluations, about 6–8 eval-equivalents with no fbm. Over the
full canvas that is about 3 passes. Fully deterministic. The real risk is
taste: particles read as noise behind text. Keep density low by default and
let `lab.critique()` measure contrast under the windows.

**Read.** https://iquilezles.org/articles/voronoilines/ (cell-grid neighbor
search) · https://thebookofshaders.com/13/

---

## Enablers these ideas share (cheap, and worth landing first)

1. **Alpha-output programs** (ideas 2, 5, 6, 7, 10). A program declares
   `alpha: true` and writes premultiplied density instead of opaque color, so a
   GL layer can sit between SVG layers. It changes only `SHADER_MAIN` and the
   blend state in `draw.ts`.
2. **`resolution` on shader layers** (0.5 or 0.25 for soft fields). Draw small
   and let the bitmap embed upscale it bilinearly; the cost model divides the
   eval term by 1/r². For clouds, mist and fog this is visually lossless and
   roughly halves the budget they take.
3. **A noise prelude with analytic derivatives** (`gnoiseD` returning value
   plus gradient) for ideas 1, 2 and 3: normals and lighting with no extra
   noise calls.
4. **Shared sun placement.** Programs take `sunX: "focus"`, `sunY: {at:
   "horizon", d}`, resolved by the same path as the SVG `sun`, so light, glint
   and lining line up with the drawn sun automatically.
5. **The 2-GL-layer cap** constrains this lane most (sea + clouds + terrain
   is 3). It is worth measuring whether `LIMITS.gl` can be 3 when the budget
   allows, or whether one program can draw sky and sea in a single pass.

## Ranked list

1. Glitter sea: perspective ocean with a sun/moon glitter path (`sea` program)
2. Cloud deck: 2.5D lit clouds with silver linings (`clouds`, alpha)
3. Golden/blue-hour light rig plus height and sun fog for terrain3d
4. Pool light: clean-room Voronoi caustics (replaces the CC BY-NC-SA-derived program)
5. Fog banks: density mist between SVG ridges (`mist`, alpha)
6. GL aurora: crisp folded curtains with vertical rays
7. Deep sky: nebula, power-law star field and a shaded moon
8. Terrain shapes: dunes, mesas and snowfields for terrain3d
9. Instanced vegetation: forests to the tree line and backlit meadows
10. Weather stills: snowfall with depth of field, fine slanted rain
