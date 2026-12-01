# Render styles as composable post-process "style" layers

Lane: non-photorealistic post-processing that runs over the composite of any
scene (SVG layers, `shader`, `terrain3d`), declared as a JSON style chain.
Research only; nothing here was built or measured. Every cost below is an
estimate to calibrate with `lab/scripts/raster-fuzz.cjs`.

## How the scene pipeline works today, and where styles fit

What I read: `lab/src/wallpaper/{spec,cost,catalog,grain}.ts`,
`lab/src/wallpaper/gl/{draw,programs,jobs,bitmaps,terrain}.ts`,
`lab/src/scene/raster.ts`, `lab/scripts/wallpapers.cjs` (grain call sites),
`lab/LOOKS.md` and the design-direction section of
`dev/handoff/2026-11-29-design-push.md`. All eight `looks/*/wallpaper.scene.json`
files were surveyed for the layer types they use.

- A scene is SVG markup. GL layers (`shader`, `terrain3d`) draw bitmaps with
  one shared three.js `WebGLRenderer` using `RawShaderMaterial` GLSL ES 3.00
  programs from a curated list (`PROGRAMS`), and the bitmaps go into the SVG in
  z-order. The page rasterizes the SVG to a 2D canvas with `drawImage`, then
  `addGrainPixels` adds triangular LCG grain, then the canvas encodes to
  WebP. `wallpapers.cjs` runs the same loop in headless Chromium (SwiftShader).
- Determinism rules already in force: no clock, no `Math.random`, a PCG
  integer hash seeded per layer, loops with constant bounds, highp. Raw GLSL
  is never accepted.
- A raster cost budget of 8.5 full-canvas blur passes (about 75 ms each at
  1080p in software), with `LIMITS.gl = 2`.

**Where styles go: a new stage between rasterize and grain.** The 2D canvas
from the SVG raster is read once with `getImageData`, uploaded as a
`DataTexture` (exact bytes; uploading the canvas directly with `texImage2D`
risks color management and premultiplication), and run through the style
chain on the same shared renderer. Each step is a `RawShaderMaterial`
full-screen triangle (the `FULLSCREEN_VERTEX` already exists) that ping-pongs
between two RGBA8 `WebGLRenderTarget`s. The result is read back with
`readPixels`, grained if the spec still asks for it, and encoded. It costs
nothing at runtime: scootbg still loads a WebP.

Write our own small pass runner. Do not pull in pmndrs/postprocessing. It is
Zlib-licensed (MIT-compatible), but its defaults lean on HalfFloat targets
and a live render loop. Borrow its one good structural rule (from its
Custom-Effects wiki): **point-wise stages can merge into a single shader;
an effect that samples neighboring texels ("convolution") needs a pass of
its own, one per pass.** The runner concatenates consecutive point-wise
stages into one program and gives each convolution stage a pass.

### Foundation A: the style G-buffer (an ID and depth map from any scene)

Most NPR styles need structure, not only color: Sobel outlines over depth
and normals (Heckel's Moebius post), paper shadows between layers, and
per-plate riso offsets. A wallpaper has no depth buffer. It does have
something better: discrete layers. So render the spec a second time in **ID
mode** into one more RGBA8 target:

- R = layer index + 1 (0 = sky or nothing),
- G = pseudo-depth (the layer's z-order mapped to 0 far .. 1 near; ridge
  bands use their own far/mid/near band; `terrain3d` writes its true
  linearized view depth, because in ID mode it draws with a depth material),
- B = sub-index inside a layer (ridge band, tree, building), for per-element
  edges,
- A = coverage.

ID mode means: `e.color()` resolves every role to the layer's ID color;
gradients collapse to solid; blur, turbulence, shadow filters and group
opacity are switched off; `shape-rendering="crispEdges"`. Only **solid**
primitives write IDs (sky, ridges, peak, spires, dunes, forest, tree,
cypresses, building, sun, crescent, lowpoly, waves, terrain3d). Atmosphere
primitives skip ID mode (blob, glow, aurora, pattern, texture, halftone,
rings, stars, birds, columns). Otherwise a 0.1-opacity pattern would claim
the whole canvas. Cost: one more SVG raster with no filters, about 0.3 to
0.5 passes. Draw it only when a stage asks for it.

The G-buffer also gives every stage a **`layers` scope** (apply only where
R is in a set) without splitting the SVG. For example, halftone only the
sky, or outline only the ridges and keep the sun clean.

### Foundation B: `quantize` (palette snap plus dither)

This is the shared point-wise building block for toon bands, bokashi, stained
glass and "dithering beyond pixel art". It snaps each pixel to the nearest of
an ordered list of palette roles, or to N tone steps along a role ramp, in
OKLab (the lab already has `mixOklab`), with an ordered dither between the two
nearest:

- `dither: "none" | "bayer4" | "bayer8" | "ign" | "blue"`.
  - Bayer is a constant matrix.
  - `ign` is interleaved gradient noise, a one-line formula with no asset.
  - `blue` is a 64×64 void-and-cluster threshold map that a lab script
    generates deterministically (own MIT code, committed as data).
- Error diffusion (Floyd-Steinberg, Atkinson) is sequential and does not fit
  a fragment shader (Surma, Heckel). Leave it out.
- Dither in linear light (Surma), so mid-grey reads as mid-grey.
- At a 1 px `cell` this is the best fix for gradient banding, and can replace
  `grain` as the anti-banding dither on graphite and nocturne. At a 2 to 4 px
  `cell` with 3 to 4 roles it is a calm "ditherpunk" print. That is distinct
  from the other session's pixel art: it keeps full resolution and only
  limits tone.
- JSON: `{"type":"quantize","roles":["ground","near","horizon","paper"],"dither":"blue","cell":2,"spread":0.5,"space":"oklab"}`
  or `{"type":"quantize","ramp":["ink","paper"],"steps":5}`.

### Parameters every stage shares

- `mix` (0..1): blend with its input.
- `layers` (layer indices or types) or `exceptLayers`: scope by G-buffer.
- `region`: `{top, bottom, feather}` in the same `Pos` anchors as layers
  (`"bar"`, `"horizon"`, `"focus"`, or a number).
- `quiet` (0..1, default 0.6): how much a high-frequency stage (screens,
  hatching, grain, dither, leading) is turned down inside the bar band. The
  bar band stays calm by default, the way `stars.calm` does today.
- Every color is a palette role, never hex, so a styled scene still
  re-themes with any look.
- Every length is in design px and scales to output px by `uK`, as the shader
  layer does. A 2560 and a 3840 bake are then the same picture, not a
  finer screen.
- Seed per stage: the spec seed + 7919 × (stage index + 1), into the PCG
  `uSeed`.

---

## Ranked proposals (impact over effort)

### 1. Film finish: tonal grain, bloom and halation

**Image.** The scene looks like it was photographed on film: highlights in
the sun and horizon glow bloom softly. A thin warm-red halation rims the
brightest edges (the sun's disc, a lit ridge line), the way light scatters
back through film. The grain is heaviest in the midtones and nearly gone in
deep shadow and highlight, unlike today's uniform triangular grain. A
vignette of a few percent holds the eye toward `focus`.

**Technique.** UnrealBloomPass's structure, cut down: a luminance high pass
with a smooth knee, then a 4-level downsample pyramid of separable Gaussians
(three.js uses kernels of 6, 10, 14, 18 and 22, with bilinear-merged taps),
then a weighted sum with per-level factors. Halation is the same pyramid's two
widest levels, masked by a highlight-edge term (the high pass minus its blur),
tinted toward a role (`horizon` or `red`) and added. Grain is a PCG hash per
output pixel (integer coordinates, so it is exact), shaped by
`4·l·(1−l)`, plus a clumping octave at 2 px. Everything stays RGBA8:
three's HalfFloat targets are not needed for a wallpaper tone range, and
RGBA8 removes a SwiftShader capability question.

**JSON.**
`{"type":"film","bloom":0.35,"threshold":0.72,"radius":0.6,"halation":0.25,"halationColor":"horizon","grain":0.05,"grainSize":1.2,"vignette":0.08}`.
When a spec has a `film` stage, its top-level `grain` must be 0: the
validator refuses both, because two grains double the noise.

**Suits.** afterglow (poster sun), hearth (ember sun), nocturne (moon and
aurora), the Ember range and Gridline scenes. It improves every dark look
for little cost.

**Cost and determinism.** About 10 passes, but mostly at half resolution or
smaller; estimate 0.8 to 1.2 budget passes. Point-wise grain merges into the
last pass. Risk is low. Keep bilinear filtering (deterministic in
SwiftShader) and integer-coordinate grain.

**Read.** https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/jsm/postprocessing/UnrealBloomPass.js ·
https://github.com/pmndrs/postprocessing

### 2. Paper-cut: layered paper depth

**Image.** Each landform reads as a sheet of cut card stacked in a shallow
box. Every layer casts a soft, short shadow onto the layers behind it,
offset away from the light (from `focus`, so the sun lights the scene). A
1 px highlight catches the cut edge on the light side. Each sheet has its
own faint fiber texture and a slightly different paper tone, so two
sheets of the same color still separate. Afterglow's swells and linen's
hills become a paper diorama without a new geometry primitive.

**Technique.** One convolution pass over the G-buffer:

- Shadow: for each pixel, count how many of N taps along the light
  direction (offset 6 to 24 design px, plus a small disc for softness)
  land on an ID with greater pseudo-depth. The fraction darkens the pixel
  toward `ground` or `ink` in multiply.
- Edge highlight: the ID gradient (Sobel on R) dotted with the light
  vector.
- Fiber: a per-layer seeded fbm. Seeding by the R channel gives each sheet
  its own grain.

This replaces per-layer `shadowed` / feDropShadow work (2.4 passes each in
the cost model) with a single pass for the whole scene.

**JSON.**
`{"type":"paper","light":"focus","shadow":0.35,"depth":14,"softness":6,"edge":0.4,"fiber":0.06,"shadowColor":"ink","layers":["ridges","dunes","waves"]}`.

**Suits.** linen (risograph hills on paper: the strongest fit), afterglow
(paper swells under a paper sun), hearth, frostline. In light looks, keep
`shadow` near 0.25.

**Cost and determinism.** The G-buffer (about 0.4) plus one pass of about 16
taps and one fbm per pixel; estimate 0.8 to 1.0 in total. ID antialiasing
blends two IDs at edges: decode R by rounding and treat a mixed edge
pixel as the nearer ID. That is deterministic, but it needs a test with
very thin layers.

**Read.** https://blog.maximeheckel.com/posts/moebius-style-post-processing/
(the depth buffer as the structure signal, Sobel on it)

### 3. Riso: plates, misregistration and ink grain

**Image.** The picture is printed in two or three spot inks on toothy paper
(`paper`, then for example `blue` and `accent`). Each plate is shifted a
fraction of a millimetre from the others by a seeded offset and a tiny
rotation, so a thin sliver of unprinted paper or a darker overprint line
shows along the edges of shapes. Ink coverage is mottled where the drum
starved, and the overprints mix subtractively: blue over coral reads as a
deep plum, not an RGB average.

**Technique.** One separation pass and one print pass.

1. **Separation.** For each pixel, solve for ink coverages: project it onto
   the ink colors in a subtractive (multiply) model by a small fixed
   iteration, or by luminance per plate when there are 2 inks. Write
   coverage to the RGB channels of one target: up to 3 plates per target.
2. **Print.** Sample each plate at `uv + offset_i` with a rotation about the
   center. Threshold its coverage against seeded "drum noise" (fbm with a
   paper-tooth octave) for the grain. Composite the inks over `paper` with
   multiply, or with Kubelka-Munk mixing from spectral.js's GLSL (MIT),
   which gives the convincing overprint.

Optionally each plate gets its own screen (`screen: "none" | "dots" |
"grain"`), which is how this subsumes a halftone for riso. Duotone, from the
other session, is this stage with 2 inks, offset 0 and grain 0. Riso is the
superset, and adds the misregistration and the paper.

**JSON.**
`{"type":"riso","inks":["blue","accent"],"paper":"paper","offset":2.5,"rotate":0.15,"grain":0.5,"screen":"grain","mixing":"km"}`.

**Suits.** linen (already described as a risograph in LOOKS.md: it would
become a real one), afterglow, hearth, graphite as a mono plate.

**Cost and determinism.** Two passes, a few taps each, plus fbm per plate;
estimate 0.6 to 0.9. Risk: K-M math in highp is deterministic in
SwiftShader. The offset must be in design px so it scales with output size.

**Read.** https://github.com/rvanwijnen/spectral.js (MIT, GLSL included).
The Codrops riso articles could not be read (HTTP 403):
https://tympanus.net/codrops/2024/06/27/digital-meets-physical-risograph-printing-with-webgl/

### 4. Ink outline with toon bands

**Image.** The scene reduces to three or four flat tone bands per surface,
with a confident ink line around every shape and at depth breaks inside
`terrain3d`. The line is slightly hand-drawn: it wavers at a low frequency
and varies in weight, thicker at large depth jumps and thinner at small
ones. It reads like a clean-line comic or Moebius plate, drawn over the
scene's own composition.

**Technique.**

- **Bands:** `quantize` with a ramp per layer (the layer's own color stepped
  toward `ink` and toward `glow`) and `dither: "none"`, which gives cel
  steps.
- **Outline:** Sobel on the G-buffer.
  - Use R (ID change) and G (depth change) weighted about 25:1 in favor of
    depth, as Heckel found depth carries the outline.
  - For terrain, also use normals: `terrain3d` writes view normals into a
    second ID-mode target when the style asks for them.
  - Each tap offset is displaced by a hash times `sin/cos(uv·freq)` for the
    wobble.
  - Line weight is `smoothstep` on the gradient magnitude.

The other session's "line art" draws outlines as vector primitives. This one
derives them from any scene, including 3D, and the two should not both
outline the same layers (the validator warns when scopes overlap).

**JSON.**
`{"type":"outline","color":"ink","width":2,"depthWeight":25,"wobble":0.5,"wobbleFreq":0.004,"layers":"solid"}`
after `{"type":"quantize","ramp":"per-layer","steps":3}`.

**Suits.** sumi (an ink look), frostline, the Ember range scene (terrain plus
outline turns into a Moebius landscape), matte-ink.

**Cost and determinism.** One pass with 9 taps of the G-buffer, plus
`quantize` merged point-wise; estimate 0.4 to 0.6, the cheapest structural
style. Risk: the normals target adds a terrain redraw (its `terrainPixel`
cost, 2). Keep normals opt-in.

**Read.** https://blog.maximeheckel.com/posts/moebius-style-post-processing/ ·
https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/files.json
(`webgl_postprocessing_sobel`, `_outline`)

### 5. Quantize and blue-noise dither (Foundation B as a standalone style)

**Image.** A two- to four-role print in fine blue-noise stipple: a soft
gradient sky turns into an even, grain-like scatter of `paper` and
`sky-top` dots that is calm at arm's length and crisp up close. At 1 px it
is invisible, except that banding is gone. See Foundation B for the full
technique.

**JSON.** As in Foundation B.

**Suits.** graphite (indigo bloom over a dot grid, rebuilt as a dithered
bloom), matte-ink (mono amber), nocturne (anti-banding at `cell: 1`).

**Cost and determinism.** One point-wise pass with one texture tap: about
0.2. The cheapest stage of all. The only asset is the generated blue-noise
table (our own, MIT). It must be the last stage.

**Read.** https://surma.dev/things/ditherpunk/ ·
https://blog.maximeheckel.com/posts/the-art-of-dithering-and-retro-shading-web/

### 6. Halftone and Ben-Day screen

**Image.** A whole-image AM screen. In `mode: "am"`, each ink role sits on
its own rotated dot grid (15°, 45° or 75°), and the dots grow and merge into
the shadows. In `mode: "benday"`, flat midtone regions become fixed-size,
evenly spaced pop-art dots of a single tint, while the darks and lights stay
solid. It differs from the existing `halftone` layer, which is a dot field
growing from a point, and from the sun's print dots: this screens whatever
is below, scoped by `layers` or `region`. Halftoning only the sky behind a
solid sun makes a poster.

**Technique.**

- three.js `HalftoneShader` (the RGB halftone example) has the right model:
  a rotated grid per channel, dot shapes, a scatter jitter on cell corners,
  and blend modes. It spends about 108 texture reads a pixel (4 corners × 3
  channels × 9 reads).
- Cheaper and smoother: first downsample a coverage copy to cell resolution
  (one small pass), then sample it once per corner (4 taps per plate).
- Grids are in design px through `uK`.
- Ben-Day: quantize the tone to {solid, dot tint, paper}, then a fixed-radius
  disc grid in the middle class only.

**JSON.**
`{"type":"screen","mode":"am","inks":["ink","accent"],"cell":9,"angles":[15,75],"shape":"dot","scatter":0.1,"layers":[0,1]}`,
or `{"mode":"benday","tint":"accent","cell":12,"dot":0.35}`.

**Suits.** matte-ink (amber halftone sun, extended to a screened field),
afterglow (screened sky behind the banded sun), hearth.

**Cost and determinism.** Two passes; estimate 0.3 to 0.5. Moiré is the risk:
two screens at different angles over each other moiré. The validator
allows one screening stage per chain (see the stacking rules).

**Read.** https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/jsm/shaders/HalftoneShader.js

### 7. Bokashi: ukiyo-e flat gradients

**Image.** Each landform is a flat woodblock color, but along its top edge
a short, even gradient (bokashi, wiped onto the block by hand) shades
into a deeper tone, so ridges read crisp and luminous at once. The sky
gets the classic band: a deep `sky-top` stripe fading quickly to paper
near the top. A faint wood-grain texture runs horizontally through the
flats, and a thin `ink` keyline separates the blocks.

**Technique.** Per pixel, the distance to the top edge of its own layer comes
from a bounded upward march in the G-buffer: 24 taps at a stride that grows
geometrically, refined by bisection, giving about 0 to 160 design px. The
color is `mix(layerColor, deepen(layerColor), 1 − smoothstep(0, band, d))`.
The flat color itself comes from `quantize` (one role per layer). Wood grain
is anisotropic fbm (the `warp` program's stretched matrix idea). The keyline
is the outline stage at width 1 with no wobble.

**JSON.**
`{"type":"bokashi","band":90,"strength":0.55,"toward":"ink","skyBand":{"color":"sky-top","height":0.18},"woodgrain":0.05,"layers":"solid"}`.

**Suits.** sumi, hearth (sandstone spires), nocturne (indigo night prints),
frostline (Hiroshige snow).

**Cost and determinism.** One pass of about 30 taps, plus quantize and
outline; estimate 0.6 to 0.8. Risk: the march's bound must be constant (it
is), and thin layers may need a minimum-height guard.

**Read.** https://blog.maximeheckel.com/posts/moebius-style-post-processing/
(structure from a screen-space buffer).

### 8. Tilt-shift diorama

**Image.** The scene becomes a miniature. A sharp focal band runs through
`focus`, and everything above and below it blurs progressively, with a
little extra saturation and contrast like a toy photograph. Over a
`terrain3d` range or Gridline, the valley looks like a model railway
layout. The blur under the bar band calms that band for free.

**Technique.** three.js's Horizontal and Vertical TiltShift shaders: a
separable 9-tap Gaussian whose step scales with `|y − focus|`. Better for a
wallpaper: let the blur radius follow `|depth − focusDepth|` from the
G-buffer, so it acts as a fake depth of field that respects silhouettes and
does not smear a sharp ridge into the sky. Run it twice (H then V), or as a
3-level downsample blend when the radius is large. Isometric diorama
geometry (an orthographic `terrain3d` camera with a cut base slab) belongs
to the 3D lane. This stage is the photographic half and composes with it.

**JSON.**
`{"type":"tiltshift","focus":"focus","band":0.12,"maxBlur":10,"byDepth":true,"saturate":0.15,"contrast":0.08}`.

**Suits.** The Ember range and Gridline scenes, frostline (buildings),
afterglow with low strength.

**Cost and determinism.** Two to four passes with 9 taps; estimate 0.5 to 0.8.
Low risk. It must run before any screen, grain or dither, or it blurs them
away.

**Read.** https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/jsm/shaders/VerticalTiltShiftShader.js

### 9. Ink hatching and engraving

**Image.** Tone is drawn rather than filled: light areas are bare `paper`,
then parallel hatch lines appear, crossing at a second angle in the
midtones and a third in shadow. In `mode: "engrave"`, the line *width*
swells with darkness, like a banknote or a wood engraving, instead of adding
layers of lines. Lines waver slightly and follow the same wobble as the
outline stage, so the two read as one hand.

**Technique.** Heckel's Moebius hatching: luminance tiers, each enabling a
`mod(rotate(p), pitch)` stripe set. Engraving instead sets one stripe set's
width from `1 − l`, optionally bending the lines along terrain contours or a
per-layer direction taken from the ID (each sheet's hatch angle is seeded by
R). It is point-wise, with no neighbor taps except the optional wobble. A
caution from LOOKS.md: contour lines "read as noise at desktop size". Keep
the pitch at 6 design px or more, and use `quiet` in the bar band.

**JSON.**
`{"type":"hatch","mode":"tiers","ink":"ink","paper":"paper","pitch":7,"angles":[45,135,0],"thresholds":[0.7,0.45,0.25],"wobble":0.4,"layers":"solid"}`.

**Suits.** matte-ink, sumi, linen (ink-blue engraving), graphite.

**Cost and determinism.** One point-wise pass; estimate 0.2 to 0.3. Cheap; the
risk is aesthetic (busy), not technical.

**Read.** https://blog.maximeheckel.com/posts/moebius-style-post-processing/

### 10. Watercolor and gouache

**Image.** Painted, not printed. Flat areas lose their detail into soft,
edge-preserving strokes (gouache), or bleed: pigment pools darker at the
edge of each wash, granulates in the hollows of rough paper, and feathers
irregularly into the neighboring wash where two layers meet (watercolor).
Colors mix like paint. Very calm at desktop size, and sumi's mist and
linen's hills become genuinely painted.

**Technique.**

- **Gouache:** a generalized Kuwahara (8 sectors, Kang's polynomial weights
  instead of a Gaussian), which Heckel found good enough without the
  anisotropic version's extra structure-tensor pass. Run it at half
  resolution and upsample, which divides its tap cost by 4.
- **Watercolor additions:**
  - Edge darkening: pigment pooling from the distance to an ID edge, using a
    small G-buffer Sobel and its blur.
  - Wet bleed: near ID edges only, the sample UV is domain-warped by fbm.
  - Granulation: paper-height noise times pigment density.
  - Paper texture: multiplied in.
  - K-M mixing from spectral.js where washes overlap.
- Heckel's final grading (16-level quantize, a saturation boost, contrast
  toward ink and paper) is optional.

**JSON.**
`{"type":"paint","medium":"watercolor","radius":6,"sectors":8,"bleed":0.4,"pooling":0.35,"granulation":0.25,"paper":0.08,"layers":"all"}`,
or `"medium":"gouache"` (Kuwahara only, plus paper).

**Suits.** sumi (the best fit), linen, frostline (gouache snow), nocturne
(wet indigo).

**Cost and determinism.** The most expensive style. The Kuwahara at radius 6
with 8 sectors is about 150 taps a pixel at half resolution, so about 40
full-resolution taps; with bleed and pooling, estimate 1.5 to 2.5 budget
passes, and maybe 3 to 5 s at 4K in SwiftShader (to measure). Cap `radius`
at 8. Risk: it must run first (structure stages after it, screens much later)
or it destroys every other style.

**Read.** https://blog.maximeheckel.com/posts/on-crafting-painterly-shaders/ ·
https://github.com/rvanwijnen/spectral.js

### 11. Stained glass (optional; ranked last, on calm)

**Image.** A large-cell window. Voronoi panes of tinted glass, each one
color sampled from the scene at its center and snapped to a palette role,
with a soft inner gradient and mottled glass texture. `ink` leading runs
along the cell borders *and* along the scene's own silhouettes, so the
ridge line and the sun stay legible as lead-came shapes. On a dark look,
light appears to come through the panes, glowing more near `focus`.

**Technique.** Iñigo Quilez's exact Voronoi border distance: a 3×3 search
for the nearest seed, then a 5×5 bisector search, 34 cells a pixel and
constant-time, giving uniform-width leading. Seeds come from the PCG hash.
The leading is `min(voronoiBorder, idEdgeDistance)`. The pane color is a
texture tap at the cell center, put through `quantize`. Glass mottle is a
low-octave fbm. `film` bloom can follow it for the glow (the one screen that
allows bloom after it).

**JSON.**
`{"type":"glass","cell":110,"jitter":0.8,"lead":"ink","leadWidth":3,"followEdges":true,"mottle":0.1,"glow":0.2,"roles":["sky-top","horizon","glow","near"]}`.

**Suits.** nocturne, hearth, perhaps a night afterglow. Keep `cell` large
(90 design px or more) and `quiet` high in the bar band, or it fights the
windows.

**Cost and determinism.** One pass, 34 cell hashes plus 1 to 2 taps; estimate
0.5. Deterministic (integer hash). The risk is calm, not technique.

**Read.** https://iquilezles.org/articles/voronoilines/

(Stained glass is offered as a tenth style, making 10 styles plus the
`quantize` foundation; drop it first if the list must be shorter.)

---

## The JSON style chain and how stages stack

A new optional top-level key, `"style"` (an absent key keeps every existing
spec's hash and file name, as `composition` does):

```json
{
  "version": 1,
  "seed": 5,
  "grain": 0,
  "layers": [ "..." ],
  "style": [
    { "type": "quantize", "ramp": "per-layer", "steps": 3, "dither": "none", "layers": "solid" },
    { "type": "bokashi", "band": 80, "strength": 0.5, "toward": "ink" },
    { "type": "outline", "color": "ink", "width": 1.5, "wobble": 0.3 },
    { "type": "paper", "light": "focus", "shadow": 0.3, "depth": 12 },
    { "type": "film", "bloom": 0.25, "halation": 0.15, "grain": 0.04, "quiet": 0.7 }
  ]
}
```

That chain gives a woodblock landscape cut in paper and photographed. The
stages run in array order, but the validator enforces a **canonical
partial order** by class and returns an error naming the right order
(it never reorders silently):

| Class | Stages | Why it sits here |
|---|---|---|
| 1. Paint | `paint` | Edge-preserving smoothing destroys any line, screen or grain made before it. |
| 2. Tone | `quantize` (bands), `bokashi` | These need clean flats; lines drawn before them would get quantized. |
| 3. Line | `outline`, `hatch` | Drawn on the final tones, from the G-buffer. |
| 4. Material | `paper`, `glass` | Physical structure over the drawing: shadows fall across lines too. |
| 5. Lens | `tiltshift`, then `film.bloom` and `film.halation` | Optics act on the made object. |
| 6. Print or screen | `riso`, `screen`, `quantize` (dither) | Exactly one per chain: two screens moiré, and riso already contains a screen. |
| 7. Grain | `film.grain` | Last, always. Refused together with top-level `grain` > 0, or with a dither stage (double noise). |

The exceptions are explicit: `film` bloom may follow `glass` (light through
panes), and `film` splits itself, its lens parts at class 5 and its grain at
class 7.

**Other rules the validator checks:**

- **The G-buffer is computed once from the scene**, never from a styled
  image. Displacing stages (riso offsets, paint bleed) move color without
  moving the G-buffer. Every stage that reads structure is therefore in
  classes 1 to 5, before the displacement of class 6. The one exception,
  paint's bleed, is restricted to ID edges by design.
- **Pass budget:** `LIMITS.styles = 6` stages, `LIMITS.stylePasses = 12`
  shader passes after merging. Point-wise stages (`quantize`, `hatch`, `film`
  grain, `riso` print) merge into the pass before them, following the
  pmndrs EffectPass rule (one convolution per pass).
- **Cost model:** `COST.styleTap`, one texture tap over the whole canvas
  (estimate 0.01 to 0.02 passes per tap at 1080p in SwiftShader, about 15 ms
  per 100 taps at 4K; to calibrate), and `COST.gbuffer`, the ID-mode raster.
  Each style declares `taps(params)`, `passes(params)` and
  `scale` (1, ½ or ¼ resolution), and the sum counts toward the existing 8.5
  budget. Raise it for styled specs only if the fuzz shows a style budget is
  needed separately.
- **Memory at 4K:** an RGBA8 target is 33 MB. A chain needs 2 ping-pong
  targets, the G-buffer, and a half-resolution pyramid for bloom or paint:
  about 120 MB. Since the bake box is memory-constrained, the runner can
  process in horizontal strips with an overlap equal to the chain's largest
  tap radius. `addGrainPixels` already grains in strips; this is the same
  idea.

**How it composes with the other session's styles:**

- **Flat saturated:** a tone-class input. It is `quantize` with saturated
  roles, so it feeds `outline`, `bokashi` and `paper` directly.
- **Duotone:** `riso` with 2 inks, `offset: 0` and `grain: 0`. Implement
  duotone as that preset, so there is one separation code path. It sits in
  class 6.
- **Line art:** vector line primitives. Our `outline` derives lines from the
  G-buffer. They should not outline the same layers; scope them with
  `layers`. Line art's strokes are atmosphere-class in ID mode (no ID), so
  `paper` shadows fall over them.
- **Pixel art:** a UV-snapping stage (pmndrs calls it `mainUv`, which is
  incompatible with a convolution in the same pass). Put it at class 6 as
  the print step: `quantize(dither)` may follow it at cell scale. `paint`,
  `tiltshift` and `outline` may not follow it.

## Lab == native, and the docs

- A styled wallpaper exists only as a baked raster, like GL layers.
  The lab's live SVG mode cannot show it. The lab shows the raster from
  `scene/raster.ts` (cache-keyed, so add the chain to the key), and
  `lab/src/fidelity.ts` gains a `LAB_APPROXIMATIONS` entry: "style chain:
  the live SVG preview omits post-process styles; the raster and the baked
  WebP include them".
- Native is unaffected: scootbg loads the WebP. A future in-process scene
  renderer in scootbg (`gap:procedural-wallpaper`) would need these
  shaders in a CPU form. That is a reason to keep every style a short,
  bounded fragment program that ports to a CPU loop.
- Every style follows the shader layer's curation rule: named programs
  with typed, ranged parameters, never raw GLSL from a spec.

## Sources actually read

- Maxime Heckel, Moebius-style post-processing: https://blog.maximeheckel.com/posts/moebius-style-post-processing/
- Maxime Heckel, On crafting painterly shaders: https://blog.maximeheckel.com/posts/on-crafting-painterly-shaders/
- Maxime Heckel, The art of dithering and retro shading for the web: https://blog.maximeheckel.com/posts/the-art-of-dithering-and-retro-shading-web/
- Surma, Ditherpunk: https://surma.dev/things/ditherpunk/
- pmndrs/postprocessing (Zlib) and its Custom-Effects wiki: https://github.com/pmndrs/postprocessing · https://github.com/pmndrs/postprocessing/wiki/Custom-Effects
- three.js sources: `HalftoneShader.js`, `VerticalTiltShiftShader.js`, `UnrealBloomPass.js`, and `examples/files.json` (the postprocessing example list), under https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/
- Iñigo Quilez, Voronoi edges: https://iquilezles.org/articles/voronoilines/
- spectral.js (MIT, Kubelka-Munk with GLSL): https://github.com/rvanwijnen/spectral.js

Tried and not read: the Codrops riso articles and Shadertoy returned HTTP
403. No Acerola write-up on these topics was found by search, so nothing
here relies on Acerola.
