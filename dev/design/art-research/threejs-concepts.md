# New three.js art components for the scoot lab

Research proposal, 2026-12-01. Nothing here is built. It covers 11 concepts,
ranked by impact over effort. Six of them are music and lofi still lifes, as
the user asked.

## What exists today, and the constraints that follow from it

- `shader` (`lab/src/wallpaper/gl/programs.ts`) is a curated list of GLSL ES
  3.00 programs: `warp`, `contours`, `caustics` and `mesh`. They share one
  prelude: a PCG hash seeded by `uSeed`, gradient noise, a bounded `fbm`, and
  `ramp` over 2 to 5 palette colors. The fragment layer is banded
  (`top`/`bottom`/`feather`/`opacity`). A scene never carries GLSL.
- `terrain3d` (`gl/terrain.ts` and `gl/draw.ts`) builds a seeded heightfield
  mesh on the CPU, then draws it through three.js 0.187 with a
  `RawShaderMaterial`, a `PerspectiveCamera` pitched by `pitchFor(horizon)`,
  and `fog`/`fogColor`, `azimuth`/`elevation` lighting and three styles:
  solid, wireframe and contour.
- Jobs (`gl/jobs.ts`) are plain JSON. Positions are resolved to design px and
  colors to hex. A job's bitmap sits between the SVG layers in z-order.
- Determinism rules: no clock, no `Math.random`, constant loop bounds, highp,
  and integer hashing. The shipped bake runs in SwiftShader, and
  `scripts/gl-determinism.cjs` checks it.
- Cost model (`wallpaper/cost.ts`): `gl` costs 1.4 fixed, `shaderEval` 0.22
  per noise evaluation per pixel, plus the terrain terms. A scene's budget
  is 8.5 full-canvas passes. Each new layer type needs its own cost terms,
  fitted by `scripts/raster-fuzz.cjs`.
- Palette roles (`wallpaper/palette.ts`): `sky-top`, `sky-mid`, `horizon`,
  `glow`, `sun`, `sun-low`, `haze`, `far`, `mid`, `near`, `ground`, `accent`,
  `accent-2`, `ink`, `star`, `paper`, `bg`, `fg`, and the terminal hues. A
  color is a role or a `{mix:[a,b],t}`. Positions accept anchors
  (`{at:"focus",d}`, `"horizon"`, `"bar"`), so each look's `composition`
  places the subject.
- Signature rules from `lab/LOOKS.md`: one subject in its own third, a plain
  sky band under the bar, "columns of light" where it fits, calm.
- Already owned elsewhere: flat saturated, duotone, line art and pixel art
  are being built by another session. Nothing below is one of those. The
  Moebius-style outline pass was left out on purpose, because it is too close
  to line art.

### Cross-cutting design rules for every concept

1. **A scene names a curated program or kit, never raw GLSL and never a
   model file.** The geometry is procedural, built from three.js core
   classes (`LatheGeometry`, `ExtrudeGeometry` with `Shape`,
   `CylinderGeometry`, `TorusGeometry`, `TubeGeometry` on a
   `CatmullRomCurve3`, `InstancedMesh`) and from `RoundedBoxGeometry` in
   three's addons. three.js, its addons included, is MIT. No downloaded
   models, textures, HDRIs or fonts are needed. Labels and text are drawn as
   rings and bars, never glyphs, because fonts differ between machines.
2. **One shared "still-life kit"** (`gl/stilllife/`): a seeded rng injected
   everywhere; a toon ramp shader (a 3 to 5 step `NearestFilter`
   `DataTexture` ramp, or the same in GLSL) taking palette hex; IQ's
   three-light rig (key, sky fill and bounce, below); an analytic contact
   shadow (a blurred ellipse per object, no shadow map), or a single fixed
   `mapSize` PCF shadow map where a cast shadow matters; and one camera
   helper that turns `composition` into a screen-space anchor. Concepts 3,
   5, 6 and 7 all reuse it, which is why the first of them costs the most.
3. **Lighting rig:** follow IQ's outdoor rig. The key light is `sun`/`glow`
   with no occlusion. The sky fill is `0.5 + 0.5*n.y` toward `sky-mid` or
   `haze`. The bounce comes from the opposite horizontal direction and takes
   `accent` or `ground`. Penumbrae warm through `pow(sha, vec3(1,1.2,1.5))`.
   Fog is colored, never constant. This rig keeps every object in the look's
   palette without per-object tuning.
4. **The bar band:** every layer takes the existing `top`/`feather` band, or
   a camera framing that leaves the top 6 to 8 percent as sky or wall, and
   never puts a subject under `"bar"`.
5. **Determinism checklist:** MSAA on or off fixed per job; any
   `MeshSurfaceSampler` gets a seeded rng (verify that the 0.187 API exposes
   one, or reimplement the triangle-area sampling, which is about 30 lines);
   raymarch loops of constant length; dither from the PCG hash of
   `(gl_FragCoord, seed)`, never a blue-noise texture with an unclear
   license; no `requestAnimationFrame` timing; every "time" a fixed phase
   derived from the seed (the way `caustics` already does
   `ph = pcg(uSeed) & 1023`).

---

## Ranked list

| # | Name | Kind | Serves | Effort | Bake cost |
|---|---|---|---|---|---|
| 1 | Groove sun | `shader` program | every look's sun | low | low |
| 2 | Atmosphere: height fog, inscatter, shafts | `terrain3d` option plus a `shafts` program | landscape looks | low to medium | low to medium |
| 3 | Needle drop (turntable still life) | new `stilllife` layer | music, lofi | medium (builds the kit) | medium |
| 4 | Glass sea | `shader` program (raymarched plane) | afterglow, sumi, linen | low to medium | low |
| 5 | Spectrum skyline | new `skyline3d` layer | music, city | medium | low to medium |
| 6 | Rain window, night desk | `stilllife` scene plus a `rainglass` pass | lofi | medium to high | medium to high |
| 7 | Flat-lay: synth, cassette, headphones | `stilllife` (top-down) | music, lofi | medium (kit reuse) | low to medium |
| 8 | Listening corner: guitar, lamp, window light | `stilllife` plus shafts | music, lofi | medium to high | medium |
| 9 | Basalt columns | new `columns3d` layer | the columns signature | medium | low to medium |
| 10 | Cloud bank | new `clouds` layer (volumetric) | sky subjects | high | high |
| 11 | Gouache pass (painterly Kuwahara) | post-pass on GL layers | a painterly style | medium | medium |

---

## 1. Groove sun (`shader` program `grooves`)

**The image:** the look's sun or moon disc is a vinyl record seen face-on, or
tilted into a slight ellipse, sinking into the horizon. Fine concentric
grooves catch a soft anisotropic highlight: two bright "bow-tie" wedges
radiating from the center, the way a record shines under a lamp. The label is
a smaller disc in `accent` with a pin hole. The disc ramps from `sun` at the
top to `sun-low` at the bottom, as the existing banded suns do. Under
Afterglow it is a coral and amber record setting into the swells. Under
Nocturne it is a pale moon pressed in vinyl. It is music-inspired and still
reads first as "a sun", so it fits the existing signature.

**Technique:** a 2D analytic shader. `r = length(p - c)` gives the groove
phase `fract(r * grooves + hash-jitter)`. The groove tangent is the radial
direction rotated 90 degrees. A Ward anisotropic specular term
(`exp(-2((H·T/αx)² + (H·B/αy)²)/(1+H·N))`) with a fixed virtual light
direction makes the wedge highlights. Bands and a seeded run-out groove
spacing complete it. Anti-aliased by `fwidth` (the `DERIVATIVES` define the
`contours` program already uses). Optionally, a band of "track gaps" comes
from seeded radii.

**three.js / shader:** a new body in `programs.ts`. It needs no new
three.js classes: it uses the fullscreen triangle and `RawShaderMaterial`
already in place.

**JSON:**
```json
{ "type": "shader", "program": "grooves",
  "x": {"at":"focus"}, "y": "horizon", "r": 210, "tilt": 0.15,
  "colors": ["sun", "sun-low", "ink"], "label": "accent", "labelR": 0.34,
  "grooves": 140, "tracks": 5, "sheen": 0.6, "sheenAngle": 35,
  "clip": "horizon" }
```
(Adding `x`, `y`, `r` and `tilt` means `ShaderJob` grows a disc
placement, which the shader layer has never had.)

**Suits:** Afterglow (it replaces or joins the poster sun), Hearth, Matte Ink
(the amber record), Nocturne (as the moon), Graphite (a record with no
subject).
**Cost:** low, about 3 to 4 evaluations per pixel, and only inside the
disc's box. **Risks:** groove aliasing at 1080p, so `fwidth`-based AA
and a minimum groove pitch of about 2 output px are mandatory, with a
fuzz test across output sizes.
**References (read):**
- Ward anisotropic specular in GLSL: https://en.wikibooks.org/wiki/GLSL_Programming/Unity/Brushed_Metal
- MeshPhysicalMaterial `anisotropy`/`anisotropyRotation` (an alternative for the 3D record in #3): https://raw.githubusercontent.com/mrdoob/three.js/dev/src/materials/MeshPhysicalMaterial.js

## 2. Atmosphere: height fog, sun inscatter and shafts

**The image:** the existing `terrain3d` ranges (Ember range) and the SVG
ridgelines get real air. Valleys fill with low mist while peaks stand clear.
Haze glows warm toward the sun and cool away from it. Faint crepuscular rays
fan from the sun through the gaps between spires or peaks. It gives Hearth's
spires and Sumi's pagoda the "columns of light" signature literally.

**Technique:**
(a) In the terrain fragment shader, add IQ's analytic height fog. The
density `a·e^(-b·y)` is integrated along the ray in closed form, with no
loop. Extinction and inscattering are split, and the fog color mixes
`haze` toward `glow` by `pow(max(dot(rd, sunDir), 0), k)`.
(b) A `shafts` shader program: screen-space radial accumulation toward the
sun position over an occlusion mask. The mask is the alpha of the layers
already drawn below it, passed as a texture, or the terrain's own depth.
That is N = 48 constant taps with seeded per-pixel jitter, rendered at half
resolution and bilinear upscaled.

**three.js:** the `terrain3d` `RawShaderMaterial` gets more uniforms. Shafts
take one `WebGLRenderTarget` at half size plus a fullscreen pass. (The
current three.js god-rays example uses the third-party `three-good-godrays`
package; check its license before reading its code, and write scoot's own.)

**JSON:** on `terrain3d`: `"heightFog": {"density":0.6,"falloff":0.35,"color":"haze","sunColor":"glow","sunPower":8}`.
As a layer: `{ "type":"shader","program":"shafts","from":"sun","strength":0.35,"decay":0.93,"color":"glow","top":"bar","feather":80 }`.
**Suits:** Hearth, Sumi, Frostline, Nocturne, the Ember range scene.
**Cost:** fog is negligible, a few ALU per pixel. Shafts are low to medium:
48 taps at a quarter of the pixels is about 12 full-res taps.
**Risks:** the shafts must read the bitmap of layers that are SVG. They need
either a separate rasterized mask pass or must restrict the occluder to GL
layers. Pick the latter for v1. Keep the strength low: a shaft crossing the
bar band breaks the "calm bar" rule.
**References (read):**
- https://iquilezles.org/articles/fog/
- https://iquilezles.org/articles/outdoorslighting/
- https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/webgl_postprocessing_godrays.html

## 3. Needle drop: a turntable still life (`stilllife`, subject `turntable`)

**The image:** a three-quarter, slightly high view across a wooden desktop
at dusk. A low-poly turntable sits in the subject's third: rounded plinth,
platter, a record with groove sheen, the tonearm resting on the record, a
small speed knob. A record sleeve leans behind it as a flat colored square
with a big `accent` circle, scoot's own simple cover graphic. Beside it are
a short stack of records and a small trailing plant. Behind the desk is a
plain wall, then a window band whose glass is the look's sky gradient with
the sun low. A warm light pool from the window crosses the desk, and the
turntable casts a soft long shadow. Toon shading in 3 to 4 bands keeps it
illustrated, not photoreal. It is calm: no clutter, wide negative space on
the window side.

**Technique:** low-poly flat or toon shading with the IQ three-light rig.
The record is a `LatheGeometry` disc whose fragment shader reuses #1's
groove math in UV space for the anisotropic sheen. The rest is analytic
contact shadows plus one directional key shadow map (`PCFShadowMap`, fixed
2048) for the long window-light shadow. The window light pool is a
projected quad mask (key-light direction times the window rectangle),
computed analytically, so it needs no extra pass. A 0.03 film grain comes
from the scene's existing `grain`.

**three.js:** `RoundedBoxGeometry` (plinth, sleeve), `CylinderGeometry`
(platter, knob), `LatheGeometry` (record profile with a raised label and
lip), `TubeGeometry` on a `CatmullRomCurve3` (tonearm), `ExtrudeGeometry`
(plant leaves from a `Shape`), `MeshToonMaterial` with a `NearestFilter`
gradientMap, or a `RawShaderMaterial` toon ramp to keep "every pixel's math
ours" as in `draw.ts`; `DirectionalLight`, `PerspectiveCamera`.
`WebGLRenderer.shadowMap` is fixed-size.

**JSON:**
```json
{ "type": "stilllife", "kit": "turntable",
  "at": {"at":"focus"}, "floor": 0.72, "view": {"yaw": -28, "pitch": 24, "fov": 30},
  "window": {"top": 0.12, "bottom": 0.55, "sky": ["sky-top","horizon"], "sun": "sun"},
  "wall": {"mix":["bg","glow"],"t":0.15}, "desk": {"mix":["ground","accent"],"t":0.25},
  "body": "paper", "record": "ink", "label": "accent", "sleeve": "accent-2",
  "props": ["stack", "plant"], "light": {"azimuth": 120, "elevation": 14, "color": "glow"},
  "bands": 4, "shadow": 0.55 }
```
`props` comes from a closed enum. The seed jitters the prop placement,
tonearm angle, leaf count and record-stack heights.

**Suits:** Hearth (clay label, warm wall), Afterglow (the coral sky through
the window), Linen (a paper wall, ink-blue record player, coral label: a
risograph-like interior), Matte Ink (a black deck with an amber label).
**Cost:** medium. It is only a few thousand triangles; the cost is the
shadow map plus one toon pass at 4K. SwiftShader should finish in well under
2 s. **Risks:** shadow acne and bias are deterministic but ugly, so tune
once with the bias fixed. Use no `MeshStandardMaterial` environment lighting,
because PMREM generation is expensive and needs no assets only if generated.
This concept carries the kit's build cost, so the first one in is the
expensive one.
**References (read):**
- RoundedBoxGeometry (addons, MIT via the three.js repo): https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/jsm/geometries/RoundedBoxGeometry.js
- Baked-lighting room scenes, the look this imitates without a bake step: https://tchayen.github.io/posts/baked-lighting-in-r3f
- Lofi palette and light notes (indigo-leaning shadows, light added last): https://tips.clip-studio.com/en-us/articles/6375

## 4. Glass sea (`shader` program `sea`)

**The image:** a calm open sea under the look's sky: long low swells,
glassy, darkening toward the viewer. A glitter path of tiny specular sparks
runs from the horizon down toward the bottom edge, straight under the sun,
so the sea points at the subject's third. The light is soft at the horizon
(`horizon`/`glow`) and deepens to `ground` near the viewer. It is the quiet
cousin of Afterglow's swells, rendered in light rather than drawn.

**Technique:** a per-pixel ray against the plane `y=0` (closed form, no
march). The normal comes from the derivative of 3 to 4 octaves of the
directional wave sum, plus fbm at a seeded fixed phase. A Fresnel term
(Schlick) blends the reflected sky ramp, computed analytically from the same
stops as the sky layer, toward a deep `ground` body color. The sun specular
is a Blinn term with a high exponent, plus a seeded sparkle threshold for
the glitter. Distance fog toward `haze` is IQ's colored fog. It is like the
three.js `Water` object but needs no normal-map texture and has no `time`
uniform. (`Water` animates through `time` and needs `waternormals.jpg`,
neither of which suits a bake.)

**three.js:** fullscreen `RawShaderMaterial`, the same path as the other
programs, with a camera uniform shared with `terrain3d`'s `pitchFor`.

**JSON:** `{ "type":"shader","program":"sea","horizon":"horizon","sun":{"at":"focus"},"colors":["horizon","glow","ground"],"swell":0.5,"chop":0.3,"glitter":0.6,"top":"horizon" }`
**Suits:** Afterglow, Sumi (dusk ink sea under the hanko sun), Linen (a
pale paper sea), Frostline (a fjord).
**Cost:** low, about 6 to 8 evaluations per pixel below the horizon only.
**Risks:** glitter is a thresholded hash, so it is deterministic, but at
1080p it can twinkle into noise. Clamp the spark size to at least 1.5 output
px.
**References (read):**
- https://threejs.org/examples/webgl_shaders_ocean.html (the `Water` and `Sky` parameters: sunDirection, distortionScale, turbidity, rayleigh, mie)
- https://iquilezles.org/articles/fog/

## 5. Spectrum skyline (`skyline3d`)

**The image:** a dusk city skyline whose building heights trace a seeded
audio spectrum: a soft equalizer curve, tallest around the subject's third
and falling off to both sides, like a frozen chord. Buildings are slim
low-poly boxes with flat-shaded faces. A few hundred windows are lit in
`glow`/`accent`; most are dark. The towers recede into `haze` in three depth
rows. The sun or a groove sun (#1) sits behind the tallest cluster, and the
sky band above is plain. It reads first as a city at dusk and second, on a
closer look, as music: the columns again.

**Technique:** an `InstancedMesh` of unit boxes (one draw call per depth row)
with seeded height = spectrum(x) × jitter, plus instanced window quads, or
per-fragment windows from a cell hash on the facade UV (cheaper; no window
geometry). Flat shading uses face normals and a key light from the sun
side. Rows fade by depth with IQ colored fog.

**three.js:** `InstancedMesh`, `BoxGeometry`, `InstancedBufferAttribute`
(per-building seed and height), `RawShaderMaterial` for the facade window
hash, `PerspectiveCamera` at a low angle.

**JSON:** `{ "type":"skyline3d","base":"horizon","peakAt":{"at":"focus"},"bands":48,"rows":3,"height":0.32,"spread":0.3,"windows":0.18,"body":"near","lit":"glow","haze":"haze","rim":"sun" }`
**Suits:** Nocturne (a lake mirror under it via the existing `water`),
Afterglow, Graphite (indigo towers, the window light as the bloom), Hearth.
**Cost:** low to medium; the geometry is trivial and the cost is fill rate.
**Risks:** few. Window hashing is integer PCG, and window aliasing at
distance is handled by fading windows out with depth.
**References (read):**
- InstancedMesh and per-instance scatter: https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/webgl_instancing_scatter.html (note that it uses `Math.random` throughout; scoot must inject its seeded rng)
- https://iquilezles.org/articles/outdoorslighting/

## 6. Rain window, night desk (`stilllife` kit `window` plus a `rainglass` pass)

**The image:** we sit at a desk facing a big window at night. Outside, in
the subject's third, is a soft out-of-focus city: dark tower silhouettes,
warm and cool window lights spread into round bokeh discs, a lit sign in
`accent`. The glass is covered in rain: scattered still drops, each a tiny
inverted lens of the city behind it, plus a few vertical trails. Inside, the
foreground is silhouetted and quiet: the desk edge, a desk lamp throwing a
warm cone and pool, a mug, a small plant, the corner of a closed laptop or a
cassette deck. The lamp's warm `glow` against the cool `blue`/`sky-mid`
outside is the whole palette story.

**Technique:**
(1) The outside is a shader pass: a gradient sky, seeded tower silhouettes
(1D noise steps), and bokeh discs from a cell hash, drawn soft by distance
from the cell point (no real blur needed, because the discs are already
defocused). It goes to a render target.
(2) The glass pass: frozen drops from a hashed grid in a few layers. Each
drop is a circle SDF whose normal offsets the UV into the city target
(refraction). A small fixed-tap blur on the background (or a mip level)
reads as fogged glass, and the drops show it sharp. The "time" is a fixed
seed phase. This follows the grid-of-drops-and-UV-offset approach in the
references, written fresh. Do not copy the NordicBeaver or Codrops sources;
their licenses were not checked.
(3) The interior is the still-life kit with one `PointLight` or spot (the
lamp) plus a cool window fill, and a toon ramp.

**three.js:** `WebGLRenderTarget` (outside, half size), fullscreen
`RawShaderMaterial` (glass), still-life meshes in front with
`depthTest`/`renderOrder` (or two jobs composited), `SpotLight` for the
lamp cone (with a cheap analytic cone haze from #2 instead of a shadow-map
volumetric).

**JSON:**
```json
{ "type": "stilllife", "kit": "window",
  "window": {"x0": 0.08, "x1": 0.92, "top": 0.1, "bottom": 0.62},
  "outside": {"sky": ["sky-top","blue"], "towers": "near", "lights": ["glow","accent","cyan"], "density": 0.5, "focus": {"at":"focus"}},
  "rain": {"drops": 0.45, "trails": 0.2, "fog": 0.35},
  "props": ["lamp","mug","plant","cassette"], "lamp": {"color": "glow", "at": {"at":"focus","d":0.25}},
  "desk": "ground", "wall": {"mix":["bg","black"],"t":0.3} }
```
**Suits:** Nocturne (an indigo city with periwinkle signs), Hearth
(ember-lit room), Graphite, Frostline (snow instead of rain is a cheap
variant: drops become flakes).
**Cost:** medium to high. The glass needs 3 to 4 drop layers × 9-cell
neighborhoods, but only within the window rectangle, plus the city pass at
half resolution. **Risks:** the drops are the visual hook and also the
busiest element. Cap their density so terminals over it stay readable (it
sits behind windows), and run `lab.critique()` contrast on it. Rain must
not reach the bar band, so the window top stays below `"bar"`.
**References (read):**
- Rain on glass, grid-of-drops and UV-offset approach: https://dev.to/nordicbeaver/making-rain-animation-with-webgl-shaders-in-threejs-4ic5
- Cellular and Voronoi cell hashing for bokeh and drops: https://thebookofshaders.com/12/
- Lofi composition notes (window as a light source and frame, warm light against cool night): https://tips.clip-studio.com/en-us/articles/6375

## 7. Flat-lay: synth, cassette, headphones (`stilllife` kit `flatlay`)

**The image:** top-down (orthographic) onto a colored surface, `bg` mixed
toward `accent-2`, under a soft top-left key light. In the subject's third:
a small analog synth with a row of keys and a grid of knobs, a cassette with
two reels and a label stripe, closed-back headphones whose band curves
around them, and a coiled patch cable as a single smooth spline joining
them. Everything casts a short soft shadow to the lower right. The other two
thirds stay as empty surface with fine grain, which is exactly where windows
go. It is crisp and graphic, a designer's flat-lay rather than a room.

**Technique:** orthographic toon or flat shading (IQ rig with a high sun),
analytic contact shadows (a blurred offset silhouette, the cheapest
convincing shadow in top-down view), and seeded layout by rejection
packing of object bounding circles inside the subject's third.

**three.js:** `OrthographicCamera`; `RoundedBoxGeometry` (synth body, keys,
cassette); `InstancedMesh` (white and black keys, knobs); `ExtrudeGeometry`
from a `Shape` with `holes` (the cassette window, reels);
`TorusGeometry(arc < 2π)` (headphone band); `TubeGeometry` on a seeded
`CatmullRomCurve3` (cable).

**JSON:** `{ "type":"stilllife","kit":"flatlay","at":{"at":"focus"},"items":["synth","cassette","headphones","cable"],"surface":{"mix":["bg","accent-2"],"t":0.2},"body":"paper","keys":["paper","ink"],"knobs":"accent","label":"accent-2","cable":"accent","shadow":{"angle":135,"length":18,"softness":10} }`
**Suits:** Linen (paper surface, ink and coral objects; very light-look
friendly), Graphite, Matte Ink (black objects with amber knobs), Afterglow.
**Cost:** low to medium (an ortho camera, few triangles, no shadow map).
**Risks:** low. Top-down hides perspective, so judge it at thumbnail size,
because it is small objects on a big field.
**References (read):**
- InstancedMesh patterns: https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/webgl_instancing_scatter.html
- RoundedBoxGeometry: https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/jsm/geometries/RoundedBoxGeometry.js
- https://iquilezles.org/articles/outdoorslighting/

## 8. Listening corner: guitar, lamp and window light (`stilllife` kit `corner`)

**The image:** the corner of a room, low eye level. An acoustic guitar leans
against the wall on a small stand in the subject's third. A floor lamp
beside it throws a warm pool up the wall. Afternoon light comes in from an
off-frame window as a slanted parallelogram of light on the wall and floor,
with faint dust-lit shafts through the air (#2's shaft math in 3D). There is
one big plant leaf in the foreground corner, out of focus and dark. It is
quiet, warm and still: "a room where music just stopped".

**Technique:** guitar body from `ExtrudeGeometry` of a `Shape` made of two
circles blended by a smooth-min outline (IQ smin, computed on the 2D profile
points), bevel on; neck and headstock from boxes; sound hole and strings as
thin boxes. Toon shading. The window light is an analytic projected
rectangle (no shadow map) plus a short raymarch through a slab volume for
the shafts: 24 constant steps, PCG dither, half resolution. A depth-of-field
fake for the foreground leaf: render it to its own job and blur that bitmap
only, cheaply.

**three.js:** `ExtrudeGeometry`, `Shape`, `BoxGeometry`, `LatheGeometry`
(lamp shade), `SpotLight` (lamp), `RawShaderMaterial` for the volume slab.

**JSON:** `{ "type":"stilllife","kit":"corner","instrument":"guitar","at":{"at":"focus"},"wall":"bg","floor":"ground","body":"accent","wood":{"mix":["accent","ground"],"t":0.4},"lamp":"glow","window":{"azimuth":-35,"elevation":28,"color":"sun","shafts":0.3},"leaf":"near" }`
(`instrument` can be `guitar` or `keys`. `keys` is an upright piano's
silhouette with an open fallboard, built from boxes, as the second
instrument.)
**Suits:** Hearth, Sumi (paper wall, gold light), Linen, Afterglow.
**Cost:** medium (the shafts at half resolution dominate). **Risks:** the
smooth-min guitar outline must be built in JS with fixed sample counts;
`ExtrudeGeometry` triangulation is deterministic for the same input points.
**References (read):**
- Volumetric light by raymarching (cone shapes, Henyey-Greenstein, dither, step-count trade-offs): https://blog.maximeheckel.com/posts/shaping-light-volumetric-lighting-with-post-processing-and-raymarching/
- https://iquilezles.org/articles/outdoorslighting/

## 9. Basalt columns (`columns3d`)

**The image:** a coastal shelf of hexagonal basalt columns, a natural
staircase rising toward the subject's third, the tallest column tops catching
the low sun on their top faces while their sides fall into `near`/`ground`.
Behind is the sea (#4) or the haze. It is the strip's "columns" signature as
geology: orderly, calm, unmistakably scoot.

**Technique:** a Voronoi or hex lattice from a seeded jittered grid gives the
cells; each cell is an instanced hexagonal prism (`CylinderGeometry` with 6
radial segments) with seeded height from a smooth field rising toward the
focus. Top faces are lit by the key light, sides by the IQ fill and bounce.
Edges get a thin dark seam from the gap between prisms (no outline pass).

**three.js:** `InstancedMesh(CylinderGeometry(r, r, 1, 6))`, per-instance
height and tint via `InstancedBufferAttribute`, `PerspectiveCamera`
pitched by `pitchFor`.
**JSON:** `{ "type":"columns3d","rise":{"at":"focus"},"cells":900,"jitter":0.15,"height":0.3,"steps":0.6,"top":"sun-low","side":"near","seam":"ink","fog":"haze" }`
**Suits:** Graphite (indigo-lit tops), Nocturne, Matte Ink, Frostline
(frost on the tops: the `paper` role).
**Cost:** low to medium. **Risks:** a perfectly regular lattice reads as
CG; jitter is essential, but jitter breaks hexagons, so use Voronoi cells
extruded from 2D polygons (`ExtrudeGeometry` per cell) if the look calls
for it (more triangles, same determinism).
**References (read):**
- https://thebookofshaders.com/12/
- https://iquilezles.org/articles/outdoorslighting/

## 10. Cloud bank (`clouds`)

**The image:** a towering cumulus bank behind the subject, lit by a low
sun: bright `sun`/`glow` rims and silver linings on the sun side,
`sky-mid`/`haze` shadowed bellies, and soft wisps toward the edges. The rest
of the sky stays plain. It is the most painterly sky the lab could make,
for afterglow's and frostline's dusk.

**Technique:** volumetric raymarching. Density is a shaped volume (a few
spheres or a slab) minus 3D fbm; Beer's law transmittance;
Henyey-Greenstein phase for forward scattering; IQ's directional-derivative
lighting (one extra sample toward the sun) instead of a full light march;
a constant step count (48 to 64) with PCG per-pixel dither; rendered at half
or third resolution into a `WebGLRenderTarget` and upscaled. The 3D noise
is evaluated arithmetically (the existing PCG gradient noise extended to
3D), never a noise texture.

**three.js:** `WebGLRenderTarget`, fullscreen `RawShaderMaterial` (march),
a second fullscreen pass for the upscale.
**JSON:** `{ "type":"clouds","base":0.55,"tops":0.18,"at":{"at":"focus","d":0.1},"coverage":0.45,"puff":0.6,"lit":"glow","shade":"sky-mid","rim":"sun","steps":56,"scale":0.5 }`
**Suits:** Afterglow, Frostline, Linen (light clouds on paper sky), Hearth.
**Cost:** high: 56 steps × about 4 noise evaluations at a quarter of the
pixels. It needs its own cost terms, and SwiftShader 4K may exceed "a few
seconds" without the low-resolution trick. **Risks:** banding without dither,
and dither noise at low resolution; tune once and test with
`gl-determinism.cjs`. Of all the concepts it has the largest gap to a native
scootbg renderer later.
**References (read):**
- https://blog.maximeheckel.com/posts/real-time-cloudscapes-with-volumetric-raymarching/
- https://iquilezles.org/articles/fog/

## 11. Gouache pass (painterly Kuwahara)

**The image:** any GL layer (terrain, sea, still life) rendered as if
painted in gouache: flat, edge-preserving strokes, mild color quantization,
paper texture showing through. A painterly style distinct from the flat,
duotone, line and pixel styles in progress elsewhere. Ember range would
read as a poster painting, and the turntable as an editorial illustration.

**Technique:** a generalized (Papari) Kuwahara filter with 8 sectors and
polynomial weights (cheaper than Gaussian), optionally anisotropic via a
Sobel structure tensor pass, then luminance quantization and a paper grain
from the existing `texture` layer.

**three.js:** two `WebGLRenderTarget`s (the layer's render, the tensor) and
fullscreen passes; equivalent to the post-processing `Pass` classes in the
reference, but run inside `draw.ts`'s single-renderer pipeline.
**JSON:** a style option on any GL layer:
`"paint": {"radius": 6, "sectors": 8, "anisotropic": true, "levels": 6, "paper": 0.2}`
**Suits:** Sumi (ink-and-wash), Linen, Hearth, any still life.
**Cost:** medium. Kernel radius drives it, so cap it at about 8 output px at
1080p and scale with output size, or run at half resolution. **Risks:**
radius must scale with output size so the 4K and 1080p bakes look the same;
the structure tensor's eigenvectors are unstable on flat regions, so guard
with an epsilon.
**References (read):**
- https://blog.maximeheckel.com/posts/on-crafting-painterly-shaders/

---

## Suggested build order

1. Groove sun (#1) and the fog upgrade (#2a): small additions inside the
   existing `shader`/`terrain3d` code and cost model, with immediate payoff
   for the shipped looks.
2. The still-life kit, via the turntable (#3). After it, the flat-lay (#7)
   and the corner (#8) are mostly content, and the rain window (#6) adds
   only the glass pass.
3. The glass sea (#4) and the spectrum skyline (#5): standalone, medium.
4. Clouds (#10) and the gouache pass (#11) last: highest cost and the most
   tuning.

## Sources read

Fetched and read for this proposal:
- https://iquilezles.org/articles/fog/
- https://iquilezles.org/articles/outdoorslighting/
- https://iquilezles.org/articles/warp/ (already the basis of `warp`; listed for completeness)
- https://iquilezles.org/articles/palettes/ (cosine palettes: an option for deriving extra in-look tints)
- https://blog.maximeheckel.com/posts/on-crafting-painterly-shaders/
- https://blog.maximeheckel.com/posts/real-time-cloudscapes-with-volumetric-raymarching/
- https://blog.maximeheckel.com/posts/shaping-light-volumetric-lighting-with-post-processing-and-raymarching/
- https://blog.maximeheckel.com/posts/moebius-style-post-processing/ (read and rejected as too close to the line-art work)
- https://thebookofshaders.com/12/
- https://threejs.org/examples/webgl_shaders_ocean.html (the page body was thin; the parameter list comes partly from the fetch model's knowledge of `Water`/`Sky`)
- https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/webgl_postprocessing_godrays.html
- https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/webgl_instancing_scatter.html
- https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/jsm/geometries/RoundedBoxGeometry.js
- https://raw.githubusercontent.com/mrdoob/three.js/dev/src/materials/MeshPhysicalMaterial.js
- https://tchayen.github.io/posts/baked-lighting-in-r3f
- https://threejs-journey.com/lessons/baking-and-exporting-the-scene, /coffee-smoke-shader, /galaxy-generator (free previews only; the rest is paywalled)
- https://dev.to/nordicbeaver/making-rain-animation-with-webgl-shaders-in-threejs-4ic5
- https://en.wikibooks.org/wiki/GLSL_Programming/Unity/Brushed_Metal
- https://tips.clip-studio.com/en-us/articles/6375

Not reachable: Codrops (tympanus.net) returned 403 for every page tried,
including the rain-effects article and a 2025 procedural-kitchen article.
three.js docs pages render client-side, so their API details were checked
against source on GitHub instead.

Licensing notes: three.js and its addons (including `RoundedBoxGeometry`)
are MIT. No concept needs an external asset. The licenses of the
`three-good-godrays` package, the NordicBeaver rain shader repository and
Codrops demo code were not checked, so treat them as references for ideas
only and write the code fresh.
