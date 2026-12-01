# Places: cityscapes, streets, towns and rooms for scoot's wallpapers

Lane: places. Research only; nothing built. Grounded in `lab/src/wallpaper/`
(catalog.ts, cost.ts, gl/prims.ts, gl/draw.ts, gl/terrain.ts), the eight
`looks/*/wallpaper.scene.json`, `lab/LOOKS.md` and the design-direction
section of `dev/handoff/2026-11-29-design-push.md`.

## What the lab has today, and where places fit

- Architecture is one primitive, `building` (`pagoda | cabin | house`, a
  subject, cost `free`), plus `spires` (rock, not towers). Frostline's cabin
  already has lit windows (a 240x120 px glow gradient); nothing else does.
- Layers are SVG strings built from `rng(seed)` in JS, costed by
  `cost.ts` (elements at 1/30000 of a blur pass each, edges by scanline
  crossings, gradients at 0.14 per canvas). Two GL layers per scene at most
  (`shader`, `terrain3d`), on three.js 0.187 with `RawShaderMaterial` and
  GLSL ES 3.00, one shared renderer, no clock and no `Math.random`.
- Ground-following works through `on: land` and `line` (stand on the nth
  ridgeline of an earlier `ridges`/`lowpoly`/`dunes`), and `water` mirrors
  every earlier layer. Those two make towns, bridges and lighthouses cheap:
  they stand on existing land and get a reflection for free.
- Every subject resolves `x: "focus"` to the scene's composition third, so
  each idea below takes `x` as a `px("x", "focus")` param and stays out of the
  bar band (`top: "bar"`-style anchors already exist for `stars`).

## One shared piece first: seeded window light

Every idea except the observatory needs lit windows, so build them once as a
helper (`lights.ts`) that the primitives call, not as a layer of their own.
What the sources agree on, and what to take:

- **Per-building density and color, per-window decision.** 3dworldgen picks
  one emissive color per building (bright yellow to light blue, so the city
  reads as a mix of incandescent, fluorescent and LED) and a lit density
  between 10% and 50% hashed from it, then lights each window by hashing its
  integer grid cell against that density. Take this exactly, with the color
  drawn from 2 or 3 palette roles (`glow`, `sun`, `star`) instead of hex, so
  it re-themes with the look.
- **Runs, not noise.** Shamus Young's Pixel City found uniformly random
  windows read as noise; his fix was per-building window shapes, densities
  and *grouping* (whole floors or sections lit together). Implement as a
  two-level draw: per floor, a chance the floor is "occupied", then per
  window within it. One param, `clusters` (0 scattered .. 1 whole floors).
- **No pure black.** Pixel City's unlit windows keep a trace of light, and
  each lit window is brighter at the top and darker at the bottom (a fade,
  plus a dark sill band for furniture). In SVG that is one shared
  `linearGradient` per light color, referenced by every lit window.
- **Cheap to draw.** Emit all lit windows of one color as ONE `<path>` of
  `M x y h w v h h -w z` subpaths (one element; cost is its scanline
  crossings, which `crossings()` already models), and the dim windows as one
  more path at low opacity. 5,000 windows at 6 px tall cost about
  5000 x 2 x 6 x `COST.edge` = 0.06 passes, against 0.17 passes for 5,000
  separate `<rect>`s. No pattern fill, because a pattern cannot vary per cell.
- **In a shader** (the `city3d` idea): `floor()` of world-space face coords
  gives the window id and `fract()` the position inside the window
  (3dworldgen). Hash with an integer hash (`uvec2`, a PCG or xxhash-style
  mix, all GLSL ES 3.00), not `fract(sin(x) * 43758.5)`: the sine hash
  differs between GPU drivers and float precisions, so the integer form is
  the safer bet for a SwiftShader bake that must match on another box.

Licensing note: the three sources above are write-ups, not code we copy. A
patent exists titled "System and methods for generating procedural window
lighting effects" (US10380790B2, also EP3238179) that cites Pixel City as
prior art. I did not read its claims; flag it to the maintainer before
shipping the shader version rather than assume either way.

## The proposals, ranked by impact over effort

### 1. `skyline`: a seeded city at dusk, with lit windows (subject)

**Image.** A city across the lower third, under the look's sky, in three or
four depth bands: the far band a flat haze-colored silhouette with only a
sprinkle of warm dots, the middle band darker with real window grids, the near
band nearly black with the brightest windows and rooftop details (water
towers on stilts, antenna masts with one red beacon, AC boxes, a stepped
crown). One landmark tower stands at the focus third: taller, setback crown,
a thin spire, its windows lit in a slightly stronger run, with a rim of
`glow` on the side facing the sun, the same move `spires` makes. Hearth's
spires become a city: the scoot signature "columns of light" carried by
towers.

**Technique.** SVG, all geometry from `rng(seed)`. Tower massing follows
Shamus Young's blocky generator: extrude a rectangle to the tower's height,
then add tiers, each lower than the last and each pushing at least one side
outward, until a tier limit, so towers get setbacks without hand-authored
shapes. In elevation this is a polygon per tower (union of tier rects). Depth
bands are drawn back to front with the color stepping `far` to `mid` to
`near` (as `ridges` does), each band's window opacity and size scaled by
depth. Lit windows through the shared helper. Rooftop props are small fixed
path recipes placed by seed (one water tower = 6 subpaths).

**Params.**
`x` (focus: the landmark), `base` (px y, default `horizon`), `bands` int 1-4,
`count` int 8-120 towers per band, `height` num (tallest, px), `landmark`
bool, `landmarkHeight` num, `windows` num 0-1 (overall density),
`clusters` num 0-1, `lights` colors 1-3 (default `["glow", "sun", "star"]`),
`far`/`mid`/`near` colors, `rim` color or none, `roof` num 0-1 (rooftop prop
frequency), `beacons` color or none (default `red`), `haze` num 0-1.

**Suits.** Afterglow (towers under the poster sun, the swells becoming a
harbor), Hearth (warm city replacing the desert), Nocturne (cold city under
aurora with `water` below). Also the base of a new "city" look.

**Cost and determinism.** Cheap: about 3 x 60 tower polygons plus 6 window
paths plus props, well under 0.3 passes at 1080p, so a 4K bake is far
inside the few-second budget. Fully deterministic (JS geometry, no fonts, no
GL). Risk: thousands of tiny subpaths antialiased at 2560x1440 can shimmer
into gray; snap window rects to whole pixels at the bake size and keep a
minimum window size of 2 px.

**Sources.** http://www.shamusyoung.com/twentysidedtale/?p=2968 (building
generation), http://www.shamusyoung.com/twentysidedtale/?p=2954 (window
textures), https://3dworldgen.blogspot.com/2018/04/building-window-generation.html

### 2. `town`: a settlement on the land (coastal, snow or hill), with a lighthouse

**Image.** A cluster of small gabled houses stacked up a slope of an earlier
`ridges` or `dunes` line, each a simple pentagon with one or two warm
windows, chimneys, a church or clock tower as the cluster's peak. Three
styles: `coastal` (whitewashed walls in `paper`, terracotta roofs in
`accent`, a harbor wall and a lighthouse on the headland whose beam is a
thin soft wedge of `glow` across the sky), `snow` (Frostline's cabin
generalized: snow caps on every roof in `paper`, smoke curls, pines from
`forest` between), `hill` (Linen's white house multiplied into a village, in
ink). With `water` after it, the lit windows and the lighthouse reflect.

**Technique.** SVG. Houses are placed along the land line returned by
`landLine()` (the same mechanism `forest` and `cypresses` use), packed with
seeded widths and stepped back up the slope by a `depth` param so rows
overlap like a hill town. Windows through the shared helper (house scale:
1-4 windows each). The lighthouse is a tapered tower with bands, a lantern
room and a beam drawn as a `linearGradient` wedge from the lantern, fading
out over its length, at the look's `glow` with low opacity. No rotation
or animation: one frozen sweep, angle seeded or set.

**Params.** `style` enum coastal|snow|hill, `x` (focus: the tallest
building), `from`/`to` px x, `on`/`line` (ON), `count` int 3-60, `size` num,
`depth` int 1-4 rows, `walls`, `roofs`, `windowsColor` colors, `lit` num 0-1,
`snow` color or none, `smoke` bool, `lighthouse` bool, `beamAngle` num
-60..60, `beam` color or none.

**Suits.** Frostline (snow village under the peak), Linen (hill village,
light), Sumi (a fishing village in ink with one lantern-lit window),
Nocturne (coastal with lighthouse over the lake mirror).

**Cost and determinism.** Free to cheap: tens of polygons, one gradient
beam (`COST.gradient` times its box, about 0.01). Deterministic. Risk: the
beam must fade before the bar band (clip at `bar`).

**Sources.** https://3dworldgen.blogspot.com/2018/04/building-window-generation.html
(per-building density); the `building` and `forest` primitives in
`lab/src/wallpaper/catalog.ts` for placement.

### 3. `bridge`: a long span across the water at dusk (subject)

**Image.** A suspension or arch bridge crossing the lower third from one
edge, its towers in the focus third, main cables as two clean catenaries,
hangers as a fine comb, the deck a dark band with a dotted line of warm
deck lamps that rises and falls with the deck's camber. Placed before
`water`, its towers and lamp line reflect as broken streaks. Calm, one
strong graphic line: the same weight as Afterglow's sun, but a place.

**Technique.** SVG. Catenary `y = a cosh(x / a)` sampled into a polyline
(or cubic approximations) per cable span; hangers as one `<path>` of vertical
subpaths; lamps as one path of small circles with a shared radial gradient
glow (or one blurred copy for the halo, costed with `blurBox` over the deck's
box). Arch variant: a single elliptical arch with spandrel posts.

**Params.** `kind` enum suspension|arch|viaduct, `x` (focus: main tower),
`deck` px y, `span` num px, `towerHeight` num, `sag` num 0-1, `hangers` int
0-200, `color` (silhouette, default `near`), `lamps` color or none, `lampStep`
num px, `glow` num 0-1.

**Suits.** Afterglow (right third, swells become a bay), Nocturne (center
over the lake), Graphite (a ruled-line variant with no lamps, ink on indigo).

**Cost and determinism.** Free to cheap (a handful of paths; a blurred lamp
halo is the only real cost, bounded to the deck band). Deterministic.

**Sources.** The `water` and `rings` primitives in
`lab/src/wallpaper/catalog.ts`; lamp halo approach follows the bloom note in
the Codrops mini-city tutorial (search result only; the page refused the
fetch with 403, so treat as unread).

### 4. `rooftop`: a foreground of roofs and water towers looking out

**Image.** The viewer stands on a roof. The lowest 15-25% of the canvas is
a near silhouette of parapets, a wooden water tower on a steel stand (the
New York shape: barrel, conical cap, ladder), vent stacks, a string of small
warm bulbs sagging between two poles, perhaps a potted tree. Beyond it, the
`skyline` from idea 1, or simply the look's sky and sun. It frames the scene
from one edge, the job Sumi's gnarled pine does, and gives depth with one
layer.

**Technique.** SVG prop kit: each prop is a recipe of a few paths, placed
left-to-right by seed along a roofline polyline. String lights are a
catenary with dots on it (shares the bridge helper). The water tower is the
signature prop; make it a separate `kind` usable alone as a subject.

**Params.** `edge` enum left|right|both, `top` px y (roofline), `props`
array or int density, `watertower` bool, `towerX` px x, `bulbs` color or
none, `color` (silhouette, `ground`), `rim` color or none.

**Suits.** Hearth (warm bulbs on a dark roof against the ember sun),
Afterglow, Linen (in ink, daytime, no bulbs).

**Cost and determinism.** Free. Deterministic.

**Sources.** http://www.shamusyoung.com/twentysidedtale/?p=2968 (roof caps
and the commenters' antenna/beacon suggestions, which also feed idea 1).

### 5. `street`: a quiet street at night, scoot's own

**Image.** A narrow street seen side-on or down its length at a slight
angle: low two-story frontages, shutters, a lantern hanging from a bracket
throwing a soft round pool of light on the pavement, overhead tram wires
crossing the sky as a few fine sagging lines on poles (the only lines in the
upper half, and they stay below the bar band), and one glowing vending
machine at the focus third. scoot's take on the vending machine: a tall
rounded rectangle lit from inside, its rows of "products" a grid of small
capsules in the twelve app colors (the `scoot_look::app_color` hues), the
same one-app-one-color idea the desktop uses, so the wallpaper quietly
quotes the UI. No text, no signage, no brands: blank noren curtains and
signboards instead of lettering (also sidesteps font determinism).

**Technique.** SVG. Frontages are extruded rects with seeded window and door
recipes (shared windows helper, low density). Lantern pools are a radial
gradient on the ground plane, squashed to an ellipse. Wires: catenaries
between poles. The vending machine's glow: one radial gradient plus a
shadowed layer under it (`shadowed` exists).

**Params.** `view` enum side|down, `x` (focus: the machine or a lantern),
`ground` px y, `lanterns` int 0-6, `lantern` color, `wires` int 0-4, `wire`
color, `machine` bool, `machineColors` colors 3-12 (defaults to the app hues
resolved through the look), `fronts` color, `lit` num 0-1.

**Suits.** Hearth (warm lanterns), Nocturne (cool street, aurora above the
wires), Afterglow at dusk. Strongest as its own look.

**Cost and determinism.** Cheap (a few gradients at a few hundred px each).
Deterministic. Risk: the app-color capsules need resolving in JS from the
twin `src/tokens/app-color.ts` so they match native; that is a palette
lookup, not a new dependency.

**Sources.** https://3dworldgen.blogspot.com/2018/04/building-window-generation.html
(window density), `lab/LOOKS.md` (one app, one color).

### 6. `observatory`: a dome on the ridge under star trails (subject)

**Image.** A small white dome with the slit open on the highest ridge, a
door light, and above it the night sky as concentric star-trail arcs
centered on a pole point off the top corner, faint and thin, fading toward
the horizon. The arcs give the sky motion and structure without noise, the
way Afterglow's rings do around its sun.

**Technique.** SVG. The dome is a recipe (half-disc, a darker slit wedge,
a drum). Star trails: per star, an arc of seeded radius and angular length
around the pole (`A` path command), stroked thin with per-star opacity, all
in one or two `<path>`s by brightness, so 600 trails cost two elements. This
is a `trails` option on `stars` (a `pole` and `arc` length) plus the
`observatory` kind on `building`.

**Params.** `building.kind: "observatory"`, `slit` num 0-1 (open amount),
`slitColor` color; `stars.trails` num 0-1 (arc length; 0 is today's dots),
`stars.pole` px pair.

**Suits.** Nocturne, Frostline (an observatory above the snow line).

**Cost and determinism.** Cheap: arcs cost by crossings, and 600 short arcs
of 1 px width are small. Deterministic. Risk: arcs crossing the bar band;
honor `top: "bar"` like `stars`.

**Sources.** The `stars` and `rings` primitives in `catalog.ts` (no outside
source needed; the technique is circle arcs).

### 7. `city3d`: a GL city in perspective, thousands of windows (subject or field)

**Image.** What only a 3D layer can do: a city seen from a low hill or a
high window, streets receding to a vanishing point, avenues of towers
shrinking into fog, windows lit across thousands of facades with the 3D
foreshortening a flat skyline cannot fake. One landmark tower at the focus.
At dusk the facades take `lit` on one side and fall into `fogColor` with
distance, exactly like `terrain3d`.

**Technique.** three.js, same renderer and job pipeline as `terrain3d`
(`gl/jobs.ts`, `gl/draw.ts`). Geometry: one unit `BoxGeometry` in an
`InstancedMesh` with one instance per tier (each tower 1-4 tiers from the
idea-1 generator), so a 4,000-tier city is one draw call. Per-instance data
via `setMatrixAt` (position and scale) and an `InstancedBufferAttribute`
carrying the building's seed, light color index and density. Lot layout:
a seeded grid of blocks with streets, towers taller toward a center the
`valleyAt`-style `x` param places. Windows in the fragment shader, using a
`RawShaderMaterial` like the existing ones: world-space face coords to window
cell, integer hash against the instance's density, a top-bright fade inside
the window, dark ones keeping a trace of light. Fog and the one directional
light copied from the terrain shader. Optional, for near facades only:
interior mapping (a branchless ray-box exit per window, `abs(invD) - p *
invD`, minimum component picks the wall), shading floor, ceiling and back
wall procedurally from the window's hash instead of a cubemap, so windows
near the camera show depth. three.js's own `SkyscraperGenerator` does
interiors this way (about 20% of rooms lit) but its city examples
(`webgpu_generator_city`) need WebGPU and TSL; the lab bakes on WebGL2 in
SwiftShader, so borrow the ideas, not that code.

**Params.** `x` (focus: landmark), `horizon` pos, `fov`, `height` (camera),
`depth`, `blocks` int, `street` num, `towerMax` num, `falloff` num 0-1
(height toward the center), `windows`, `clusters`, `lights` colors 1-3,
`facade` and `lit` and `fogColor` colors, `fog` num, `azimuth`/`elevation`,
`interiors` bool, `beacons` color or none, `detail` int (window grid size).

**Suits.** Nocturne (a cold city in fog, aurora above), Afterglow, and a
flagship "city" look built around it.

**Cost and determinism.** Moderate to expensive. Vertex cost is trivial
(24 verts per box); the cost is fill: each covered pixel runs the window
hash, and towers overlap, so overdraw is the risk, just as steep terrain was
(`terrainOverdraw`). Draw front to back with depth test on so occluded
fragments are rejected early, and charge a cost per pixel times an overdraw
estimate from `blocks` and `towerMax`, fitted by `raster-fuzz.cjs` like
terrain. Interior mapping roughly doubles per-pixel shading on the facades it
covers; keep it to a near-distance cutoff. Determinism: integer hashes only,
no `sin` hash; instance data built in JS from `rng(seed)`; fixed MSAA
(already the renderer's rule). Uses one of the two GL slots.

**Sources.** https://threejs.org/docs/pages/InstancedMesh.html,
https://app.unpkg.com/three@0.186.1/files/examples/jsm/generators/city/SkyscraperGenerator.js,
http://kristiandixon.com//2025/02/27/InteriorMapping.html

### 8. `trainwindow`: the landscape through a moving window (framing)

**Image.** The whole scene is seen through a train window: a deep rounded
frame in `bg` around the right two thirds (or left, per composition), a
thin mullion, a faint reflection of the carriage's warm interior light in
the glass (a soft gradient in one corner), and outside, whatever layers came
before it: hills, a town, a river. The near band outside carries motion:
telegraph poles and the line of their wires repeated in perspective, and a
gentle horizontal streak on the nearest ground only, so the far land stays
sharp and still. A calm "in passage" mood rather than speed.

**Technique.** SVG. The frame is a big path with a rounded-rect hole
(`fill-rule="evenodd"`), drawn last, with an inner shadow (`shadowed`).
Motion: a horizontally stretched blur (`stdDeviation="N 0"`) on the near
band only, which costs as `blurBox` over that band, not the canvas. Poles and
wires from the bridge's catenary helper, spaced in perspective.

**Params.** `side` enum left|right|center, `inset` num px, `radius` num,
`frame` color, `mullion` bool, `reflection` color or none, `poles` int,
`streak` num 0-40 px, `streakBand` px pair.

**Suits.** Any landscape look as an alternate (Linen, Sumi, Frostline):
it turns an existing scene into a new one with one layer.

**Cost and determinism.** Cheap to moderate (the streak blur over a band).
Deterministic. Risks: the frame competes with real windows around it on the
desktop, which is a real design risk, so it suits a lock screen or an empty
workspace more than the default; keep the frame's top below the bar band.

**Sources.** `cost.ts` (`blurBox`), `catalog.ts` (`shadowed`); no outside
source read for this one beyond the catenary math shared with idea 3.

### 9. `diorama`: an isometric room cut away (studio, library nook, greenhouse)

**Image.** A single isometric room floating in the focus third, cut away
on two sides like a dollhouse: a studio (desk, monitor glow in the accent,
a lamp pool, a plant, a window showing the look's sky), a library nook
(shelves of seeded book spines in palette roles, an armchair, a reading
lamp), or a greenhouse (glass panes as a lattice, seeded plants in
`green`/`accent-2`). Soft, calm, toy-like, and very different from every
landscape the lab makes today.

**Technique.** Two routes; recommend the first.
(a) SVG isometric: project a small parts kit (boxes, cylinders, planes) with
a fixed 2:1 isometric matrix, painter's order by depth, three face shades per
box from one light direction. Books, plants and panes come from seeded loops.
Crisp, cheap, styles like Linen's print.
(b) three.js with an `OrthographicCamera` and a flat or toon `RawShaderMaterial`,
boxes in an `InstancedMesh`. Gives real occlusion and soft lamp falloff but
spends a GL slot for something SVG draws well.

**Params.** `room` enum studio|library|greenhouse, `x`/`y` (focus), `size`
num, `walls`/`floor`/`trim` colors, `lamp` color, `window` bool (shows sky
roles), `clutter` num 0-1, `books` colors, `light` enum left|right.

**Suits.** Linen (light, paper), Hearth (warm lamp), Graphite (a desk in
cool neutrals).

**Cost and determinism.** Free to cheap in SVG (a few hundred polygons).
Deterministic. Effort is the highest here: each room is a designed kit, and
it is where "never a copy" needs the most care, since isometric rooms are a
crowded genre; keep the parts abstract and palette-driven.

**Sources.** https://www.threejs-journey.com/lessons/haunted-house (building
a small structure from grouped primitives), https://discourse.threejs.org/t/isometric-interior-help-shaders-materials-lighting/63656
(search result only, not read).

## Ranked list

1. `skyline` - seeded dusk city, landmark tower, window runs, rooftop props (SVG, cheap).
2. `town` - coastal/snow/hill settlement on the land, optional lighthouse beam (SVG, free).
3. `bridge` - suspension/arch span with lamp line, mirrored by `water` (SVG, free).
4. `rooftop` - foreground roofs, water tower, string bulbs as a framing layer (SVG, free).
5. `street` - quiet night street, tram wires, lanterns, an app-color vending machine (SVG, cheap).
6. `observatory` - dome on the ridge plus star-trail arcs on `stars` (SVG, cheap).
7. `city3d` - InstancedMesh city with shader windows and optional interior mapping (GL, moderate to expensive).
8. `trainwindow` - frame plus near-band streak around any landscape (SVG, cheap; design risk on the desktop).
9. `diorama` - isometric cutaway studio, library nook or greenhouse (SVG kit; highest effort).

Build the shared lit-window helper with idea 1; ideas 2, 4, 5 and 7 reuse it.
