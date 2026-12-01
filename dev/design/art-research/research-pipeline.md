# Pipeline upgrades for the lab's wallpaper scenes

Lane: the scene pipeline, meaning the capabilities that make every later artwork cheaper, safer or better. It does not propose individual artworks.
Research only. Nothing was built or run.

## What the pipeline is today (read from the tree at 9b373cc8)

- **Spec** (`lab/src/wallpaper/spec.ts`) is version 1 JSON: `seed`, `grain`, `horizon`, `composition` (left, center or right third), `pin` (role to hex), and up to 24 `layers` of catalog primitives (`catalog.ts`, about 30 types).
  - Colors are palette roles or `{mix:[role,role],t}`.
  - Positions are fractions or the anchors `focus`, `horizon` and `bar`.
  - The validator never throws. It refuses prototype keys, fills defaults and enforces caps: 40k elements, 7 MB of markup, 12 filtered layers, 2 water layers and **3 GL layers** (2 before #1034).
  - It also enforces a **raster budget of 8.5 full-canvas blur passes** (`cost.ts`, calibrated by `scripts/raster-fuzz.cjs`, worst case measured at about 1.18x the budget).
- **The GL layers** are `shader` (four curated GLSL programs, no raw GLSL) and `terrain3d`, a JS heightfield in `gl/terrain.ts` drawn by a raw-GLSL `RawShaderMaterial` in `gl/draw.ts`.
  - Each GL layer is a separate full-output bitmap. It is encoded as WebP (q 0.95) and embedded in the SVG as a data URL in z-order (`gl/jobs.ts`, `GlSource`).
  - One `WebGLRenderer` and one canvas serve all jobs: `preserveDrawingBuffer`, MSAA, no tone mapping, colors as sRGB hex.
- **Bake** (`scripts/bake.cjs`, `wallpapers.cjs`) runs Playwright Chromium with `--use-angle=swiftshader --enable-unsafe-swiftshader --disable-accelerated-2d-canvas`.
  - It renders the SVG, draws it on a 2D canvas, adds the LCG grain in the page and writes `toDataURL("image/webp", 0.9)`.
  - It ships at 2560x1440 (`--sizes` adds 1080p and 4K).
  - The file is named by an FNV-1a hash of the normalized spec (`specHash`).
- **Determinism check**: `scripts/gl-determinism.cjs` hashes each GL job's raw RGBA, its encoded bitmap and the final WebP, twice in one browser and once in a fresh browser. It is **not in CI**. The bake's own comment says SwiftShader's JIT can produce different bytes on a CPU with other features.
- **Agent tools** (`lab/src/agent.ts`, WebMCP `lab_*`):
  - `lab_describe_catalog`, `lab_wallpaper_schema`, `lab_validate_wallpaper`, `lab_compose_wallpaper` (a 2 s raster ceiling), `lab_preset_scene` and `lab_list_scenes`.
  - `lab_critique` reports contrast as drawn, bar-band luminance stdev (`calm`), and per-subject visibility under the default layouts.
  - `lab_wallpaper_file` returns the base64 WebP in chunks.
- **Composition** (`render.ts`): the design space is 1920 wide, with height set by the output's aspect. `focus` is the middle of the chosen third, at least 120 px below the bar. Subjects report their landed center and half-width, which the critique samples against window rects (`scene/visibility.ts`).

Things in the code that the proposals below build on or fix:
- Every GL layer costs a full output bitmap: a 33 MB RGBA readback at 4K, a WebP encode and a base64 data URL inlined into the SVG. Hence the 2-layer cap. **A 3D scene cannot be built from many GL layers.** It needs one GL layer that holds many things.
- `terrainMesh()` is pure JS, so its geometry could be hashed in Node CI with no browser. Today only browser-side bytes are hashed.
- Raw-RGBA determinism is checked, but the shipped bytes also depend on Chromium's bundled libwebp, and the WebP hash is what names nothing. The spec hash names the file, so a toolchain drift silently changes the file contents under the same name.
- `prims.ts:443` `pine(..., r = Math.random)` is a latent determinism hazard. Its one caller passes a seeded `r`, but nothing stops a new caller from omitting it.

---

## Ranked list (impact over effort)

| # | Capability | Effort | Impact | Serves |
|---|---|---|---|---|
| 1 | Golden-hash determinism harness and pinned bake toolchain | S–M | Foundation: makes everything below safe to ship | all |
| 2 | Agent critique loop: preview, image metrics, seed and param sweeps | M | Agents iterate toward calm and contrast instead of one-shotting | all |
| 3 | `scene3d`: one declarative 3D scene graph layer | L | The biggest multiplier: props, cameras, lights and role materials in one bitmap | all |
| 4 | Parametric prop registry with seeded scatter | M (after 3) | A reusable vocabulary of subjects and set dressing | all |
| 5 | Composition and camera solver (thirds, keep-clear bar band, window-safe zones) | S–M | Subjects land where scoot's layouts leave them visible | all |
| 6 | Bounded bake time and memory (direct compositing, budgets, timeouts) | S–M | Lifts the 2-GL-layer ceiling and keeps 4K bakes inside a few seconds | all |
| 7 | Baked lighting: vertex AO, heightfield shadows, jittered soft shadows, palette IBL | M | Depth and form without runtime cost | 3D looks |
| 8 | Atmospheric depth and depth of field | M | Calmer backgrounds behind windows, real aerial perspective | 3D looks |
| 9 | Variant sets from one scene (dark and light, time of day, season) | M + native | One scene ships many wallpapers | all |
| 10 | Per-output aspect and resolution matrix | M + native | Ultrawide, 16:10 and portrait stop being crops | all |
| 11 | CC0 asset intake with license tracking | M | Optional geometry source, provenance enforced | selected looks |

---

## 1. Golden-hash determinism harness and pinned bake toolchain

**What it unlocks.** Every later capability adds more GPU work: more shaders, more passes, more JS geometry. That is more places for a toolchain drift to change shipped pixels silently. This item turns "deterministic" from a claim into a CI gate. It also separates "my change altered the picture" from "the browser altered the picture."

**Technique.** Hash at three checkpoints, each with its own tolerance:
1. **Geometry, exact, in Node CI with no browser.** `terrainMesh()` and any future prop generator are pure JS. Hash `positions` and `indices` (and future AO and shadow attributes) as raw `Float32Array` bytes.
   - V8's `Math.*` comes from fdlibm, which makes this stable in practice. It is cheap enough to run on every PR, in the existing lab test job.
   - It catches a broken seed path, such as the `pine` default `Math.random`, before any rasterizer is involved.
2. **Raster, raw RGBA, exact within one pinned toolchain.** `gl-determinism.cjs` already computes this. Record it in a manifest beside each baked file, for example `looks/<name>/wallpaper.bake.json`. The manifest holds:
   - the spec hash and the per-GL-job RGBA hashes;
   - the WebP SHA-256 and the output size;
   - a **toolchain fingerprint**: the Chromium version, the ANGLE and SwiftShader renderer string from `WEBGL_debug_renderer_info`, the three.js version, the `gl/` source hash vite already computes, the libwebp version implied by the Chromium version, and the CPU feature flags;
   - the bake wall time and peak memory.
3. **Perceptual, across toolchains.** When the fingerprint differs, fall back to a tolerance comparison against the committed WebP instead of failing on bytes. three.js's own e2e suite does this: a per-pixel threshold of 0.1 and at most 0.1% differing pixels. It also excludes examples where "sub-pixel coverage of thin high-contrast geometry edges differs across rasterizers", which applies directly to wireframe `terrain3d`.
   - Suggested gates: max ΔE2000 ≤ 2, the share of pixels with ΔE > 1 ≤ 0.1%, and the bar-band mean and stdev within 0.5.

**Pinning.** Bake in a Nix-pinned Chromium (the flake already pins nixpkgs) rather than whatever Playwright downloads. Make CI's bake job assert the fingerprint, the way the microlink write-up asserts `software` and `llvmpipe` so that drift fails the build. Also guard against the silent 2D fallback that write-up describes, where a missing WebGL context returns a "successful" flat image: assert the renderer string before any GL job.

**Smaller fixes in the same PR.**
- Remove the `Math.random` default from `pine`.
- Add a lint test that greps `src/wallpaper/` for `Math.random`, `Date`, `performance.now` and `crypto.getRandomValues` outside the timing guards.
- Make `sceneHash` canonicalize key order. Today it relies on the validator building a fixed key order, which is true now but fragile.

**JSON parameters.** None in the spec. Add a manifest file and a `scripts/bake.cjs --verify` mode.

**Looks.** All eight, plus the library scenes.

**Bake cost and determinism risks.** Geometry hashing costs milliseconds. The browser tier adds one more bake per changed scene in CI, about 1–3 s per scene at 1080p.
- Risk: SwiftShader's JIT varies with CPU features, as `bake.cjs` already notes, so CI runners and dev boxes can disagree on exact bytes. That is why tier 3 exists, and why the fingerprint must include CPU flags.
- Risk: a three.js bump changes the bytes of every GL scene. The manifest makes that a visible, reviewable re-bake instead of a surprise.

**Effort.** S–M. Most of the machinery exists in `gl-determinism.cjs`.

**URLs read.**
- https://github.com/mrdoob/three.js/blob/dev/test/e2e/puppeteer.js (0.1 threshold, 0.1% max differing pixels, deterministic injection that stubs `Math.random` and `performance.now`, an exception list for rasterizer edge differences)
- https://microlink.io/blog/webgl-without-a-gpu (the silent flat fallback, asserting the renderer in CI, SwiftShader against llvmpipe)

---

## 2. Agent critique loop: preview, image metrics, seed and param sweeps

**What it unlocks.** Today an agent composes once, reads `lab_critique` (contrast, bar stdev, subject visibility) and must fetch a base64 WebP in chunks to see anything. A real loop is render → score → adjust, run as a search rather than one shot. It lets agents find the calm, readable variant of a scene among many seeds instead of shipping the first one that validates.

**Technique.** Three new tools, all bounded:
- **`lab_preview`** returns a small PNG, 480 px wide, of the *whole desktop*, meaning the wallpaper under the default layouts with bar and windows, plus the wallpaper alone. "The default is the product" says to judge the full desktop, and a 480 px image is enough for a model to look at.
- **Image metrics, added to `lab_critique`.** Each is computed from the final RGBA in the page and is cheap: one pass, or a downsampled pass.
  - *Calm under windows*: high-frequency energy (Laplacian variance, or a 3x3 Sobel mean) inside the rects of the one-window and two-column layouts, since translucent windows sit over this region.
  - *Focal weight*: the share of a simple saliency map (center-surround luminance and chroma contrast at two scales) that falls in the `composition` third. A low score means the subject does not read.
  - *Thumbnail read*: the luminance contrast between the subject's silhouette (from `subjects[]`) and its surroundings at 1/8 scale. This is the LOOKS.md complaint about Sumi ("Moonrise grabs more attention at thumbnail size"), turned into a number.
  - *Banding risk*: the longest run of identical 8-bit values in smooth gradients before grain is added.
  - *Palette fidelity*: the ΔE between dominant clusters (k-means, k = 5, seeded) and the look's roles, so the wallpaper still belongs to its look.
- **`lab_sweep`** renders the spec at up to N = 8 seeds, or N values of one named parameter, at 480 px. It returns each variant's metrics and validator cost, and never applies one. The agent picks one and composes it at full size.
  - It is bounded by the raster budget times N and by a wall-clock cap. It reuses the page, the renderer and GL program warmups.

**JSON parameters.** The tool inputs are `{spec, seeds?: int[], param?: {layer, key, values[]}, width?: 320..640}`. Metrics return as numbers, plus `issues[]` sentences in the existing style.

**Looks.** All. This matters most for Sumi and Nocturne, which LOOKS.md judges weak at thumbnail size.

**Bake cost and determinism risks.** Each 480 px render costs about (480/1920)² ≈ 6% of a 1080p render, so 8 variants cost less than one full bake. The metrics are deterministic because they are integer math on the RGBA plus a seeded k-means.
- Risk: the saliency heuristic is crude. Treat its scores as advisory, the way `bar.calm` is advisory today.
- Risk: agents overfitting to the metrics. Keep the human-facing preview the primary artifact, as the design-direction note asks: screenshots go to the user.

**Effort.** M.

**URLs read.** None external. This builds on `lab/src/design.ts` (`critique`) and `scene/visibility.ts`.

---

## 3. `scene3d`: a declarative 3D scene graph layer

**What it unlocks.** Today 3D means one terrain or one shader, at most two per scene, each a full bitmap. A scene graph lets an agent write "a lighthouse on a headland at dusk, a camera low over the water, warm key light from the sun's azimuth, fog by distance" as JSON. All of it renders in **one GL bitmap** with one camera.
- This is the multiplier the other items attach to: props (4), the camera solver (5), baked light (7) and depth effects (8).
- It also folds `terrain3d` in as one node type, so the two can share a camera and the props can stand on the ground.

**Technique.**
- **A new GL layer type, `scene3d`.** Its job (`jobs.ts`) holds resolved colors (hex), resolved anchors (design px) and a node list. `draw.ts` builds a `Scene` from it.
- **Camera.** Use `PerspectiveCamera`, placed by `{height, pitchFrom: "horizon", yaw, fov}`, reusing `pitchFor()` so the 3D horizon lines up with the SVG `horizon`. The camera solver in item 5 can set `yaw` and `distance` instead.
- **Nodes.** `{type: "ground" | "prop" | "scatter" | "water" | "sky-dome", id, at: {x, z} or {screen: anchor}, rotate, scale, material}`.
  - `ground` is today's heightfield.
  - `prop` comes from the registry in item 4.
  - `scatter` is an `InstancedMesh` of one prop over a seeded Poisson-disk set, sampled on the ground's height function.
- **Materials by role.** Use a small in-house set on `RawShaderMaterial`, matching how `draw.ts` already works, with no three.js lighting chunks:
  - `flat` (unlit role color), `lit` (Lambert on a hemisphere ambient, one directional light and a rim term), `toon` (2–4 stepped bands, a natural fit for the poster style of afterglow and hearth) and `emissive` (windows and lamps).
  - Each takes `{base, shade?, rim?, emit?}` as roles or mixes.
  - Fog is shared with terrain.
  - Keeping raw GLSL avoids color-management and tone-mapping surprises, keeps the cost model honest and keeps one shader prelude.
- **GLTFExporter** (three addon) serves as a debugging and golden aid, not a shipping path. `parseAsync(scene, {binary: true})` dumps the built geometry for inspection, and hashing the GLB gives a geometry checkpoint (item 1).
  - Custom `RawShaderMaterial`s will not round-trip. glTF has a fixed PBR model with listed KHR extensions only. Use it for geometry, not looks.
- **Cost model.** Extend `cost.ts` with:
  - `COST.gl` (fixed);
  - pixels times a material factor (an upper bound of the full canvas, as terrain is priced today);
  - triangles × `COST.tri`;
  - instances × `COST.instance`;
  - shadow and AO terms from item 7.
  - Calibrate it with an extension of `raster-fuzz.cjs` over random valid scene graphs, the same method as today.

**JSON parameters (sketch).**

```json
{ "type": "scene3d",
  "camera": { "height": 1.6, "pitch": "horizon", "fov": 38, "frame": { "subject": "lighthouse", "in": "focus" } },
  "light": { "azimuth": 25, "elevation": 9, "color": "glow", "ambient": ["sky-mid", "ground"], "rim": "white" },
  "fog": { "color": "horizon", "density": 0.5, "height": 0.3 },
  "nodes": [
    { "type": "ground", "id": "land", "amp": 8, "scale": 14, "ridged": 0.6, "material": { "kind": "toon", "base": "far", "shade": "ground" } },
    { "type": "prop", "id": "lighthouse", "prop": "lighthouse", "on": "land", "screen": "focus", "subject": true,
      "params": { "height": 1.0, "bands": 3 }, "material": { "kind": "toon", "base": "paper", "shade": "near", "emit": "glow" } },
    { "type": "scatter", "prop": "rock", "on": "land", "count": 40, "radius": [0.2, 0.6], "avoid": "lighthouse" }
  ] }
```

The validator reuses `ParamDef` and `checkParam` per node and per prop, so the JSON Schema and `describeCatalog` stay generated from one source.

**Looks.** Sumi (pagoda, pine and ridges in real depth), hearth (spires), frostline (peaks, cabin), nocturne, afterglow (a headland under the poster sun), and the library's ember range and gridline.

**Bake cost and determinism risks.** One bitmap however many props, so it costs about the same as `terrain3d` today plus triangles. Use a per-scene budget of about 400k triangles and 2k instances at 4K, and keep MSAA at the context default.
- Risk: instancing order and depth ties produce z-fighting that differs across rasterizers. Avoid coplanar faces, and offset decals with `polygonOffset`.
- Risk: thin geometry such as masts, wires and wireframes is exactly the class three.js's e2e suite excludes for cross-rasterizer differences. Item 1's perceptual tier absorbs it.
- Risk: keep the "no raw GLSL from specs" rule. Materials are a curated enum.

**Effort.** L. It needs the job type, the scene builder, validator nodes, the cost-model calibration and lab rendering. The lab already lazy-loads three.

**URLs read.**
- https://threejs.org/docs/pages/GLTFExporter.html (the options `binary`, `trs`, `onlyVisible` and `maxTextureSize`, `parseAsync`, and the supported KHR extensions)
- https://threejs.org/docs/pages/PMREMGenerator.html (for item 7's role-colored IBL)

---

## 4. Parametric prop registry with seeded scatter

**What it unlocks.** A shared vocabulary of procedural subjects and set dressing that every scene and every agent can reuse and remix by parameter.
- Subjects: lighthouse, cabin, pagoda-like tower, observatory dome, wind turbine, sailboat, stone arch, standing stones, bridge.
- Dressing: rocks, pines and broadleaf trees from a seeded L-system, grass tufts, fence runs.
- Today each such subject is a hand-written SVG primitive in `prims.ts`. A 3D registry makes one more prop a self-contained file with its own params, cost and tests.

**Technique.** Each prop is a pure module:

```ts
interface Prop {
  type: string
  help: string
  params: Record<string, ParamDef>
  build(p, rng): { positions: Float32Array; normals?: Float32Array; parts: Uint8Array; indices: Uint32Array }
  tris(p): number
  footprint(p): { r: number; h: number }
  subject?: boolean
  license: "MIT (scoot)" | { asset: string }
}
```

- `parts` tags each vertex as body, trim, glass or emit, so a material maps roles onto parts, the way `building` takes `body`, `detail` and `trim` today.
- Geometry comes from lathe, extrude and box primitives built by hand into typed arrays, the same style as `terrainMesh`, so it is hashable in Node (item 1).
- Use `BufferGeometry` with `toNonIndexed` only where faceted shading needs it.
- Scatter: a seeded Poisson-disk placement (Bridson's algorithm on `rng(seed + layerIndex)`) on the ground's height function, with `avoid` radii around subjects and a slope cap.
  - Draw it with `InstancedMesh`. Instance color comes from a seeded jitter between two roles, which gives depth variety without new colors.
- The registry is generated into `describeCatalog()` and the JSON Schema exactly as `CATALOG` is today. Each prop has a unit test for its triangle bound and its geometry hash.

**JSON parameters.** Per prop, typed and ranged (`height`, `bands`, `windows`, `lean`, `branches`), plus the shared `on`, `at` or `screen`, `rotate`, `scale` and `material`. Per scatter: `count`, `radius` range, `slope`, `avoid`, `jitter` and `colors: [role, role]`.

**Looks.** All. Subjects map to LOOKS.md's "one subject in its own third" rule: sun, spires, peak, pagoda, house.

**Bake cost and determinism risks.** Building geometry is JS milliseconds. Raster cost is set by triangles and coverage, as in item 3.
- Risk: L-system trees can blow up triangle counts. Use a hard `tris(p)` bound in the validator, as `elements()` is today.
- Risk: everything is seeded by `rng` from `svg.ts` (mulberry32), never `Math.random`. Enforce it with item 1's lint.
- Licensing: all props are original procedural code under MIT. Nothing is ported from GPL sources.

**Effort.** M once item 3 exists. The first eight props are about a day each with tests.

**URLs read.** None beyond item 3's. The pattern mirrors `lab/src/wallpaper/catalog.ts`.

---

## 5. Composition and camera solver: thirds, keep-clear bar band, window-safe zones

**What it unlocks.** A subject that lands where scoot's default layouts leave it visible, and a bar band that stays calm by construction rather than by a stdev check afterwards.
- Today `composition` picks a third, and `focus` is a 2D anchor the SVG layers use directly. A 3D subject has to get there by camera placement, which is hard to hand-tune and easy for an agent to get wrong.

**Technique.**
- **Frame a subject by solving the camera.** Given a subject node's world bounds and a target screen point (`focus`, or a thirds intersection), solve the camera `yaw` analytically: `yaw = atan2(dx, dz) - atan(ndcX · tan(hfov/2))`, where `halfHfov()` already exists in `terrain.ts`. Then solve `distance` so the subject's projected height hits a target share of the output (`size: 0.18..0.45`).
  - The pitch stays pinned to the horizon (`pitchFor`), so the SVG sky and the 3D ground agree.
- **Keep-clear regions as validator rules.** Project every non-sky node's bounding box. It is an **error** for any to cross the bar band (`barBottom` plus a margin) above an opacity threshold.
  - It is a **warning** when a subject's projected box falls mostly inside the window rects of the one-window layout. `visibility.ts` already has those rects, so this is the same check `lab_critique` runs, moved to validate time.
- **More anchors.** Add `thirds.tl`, `thirds.tr`, `thirds.bl` and `thirds.br`, `golden.l` and `golden.r`, and `open`, the center of the widest region no default layout covers. They resolve through the same `{at, d}` machinery, so the SVG layers gain them too.
- **Counterweight helper.** `{mirror: "subject"}` on a node places it at the mirror of the subject across the canvas center, scaled down. This encodes LOOKS.md's rule that subjects carry counterweights, such as Sumi's pine.

**JSON parameters.** `camera.frame: {subject: id, in: anchor, size: 0.18..0.45}`; new anchor names; `keepClear: {bar: true, margin: 0..0.1}`; `{mirror: "subject", scale}`.

**Looks.** All. The value is largest when one scene must work under `composition: left` and `right` alike, because the solver re-aims the camera rather than the agent re-placing the props.

**Bake cost and determinism risks.** Negligible: closed-form math in JS. A degenerate case is a subject behind the camera or a target outside the FOV. Clamp it and report an error sentence instead of producing a NaN camera.

**Effort.** S–M.

**URLs read.** None external. It builds on `render.ts` `composition()`/`focusSpan()`, `gl/terrain.ts` `pitchFor`/`halfHfov` and `scene/visibility.ts`.

---

## 6. Bounded bake time and memory

**What it unlocks.** Headroom for items 3, 7, 8 and 9 on a memory-constrained box. Also a principled raise of the 2-GL-layer cap, which exists because each GL layer is a full bitmap.

**Technique.**
- **Composite GL bitmaps directly instead of round-tripping through data URLs.** Today each job is read back (`readPixels`, 33 MB at 4K), WebP-encoded at q 0.95, base64-inlined (+33%) into SVG markup, and then decoded again when the SVG rasterizes.
  - For the bake, render the SVG in z-order segments, meaning the layers between GL layers, each as its own SVG image. Draw them and the GL canvases (via `drawImage(glCanvas)` or `createImageBitmap`) onto the one 2D canvas in order. This removes a lossy re-encode and the large strings.
  - Keep the data-URL path for the lab's live view if it is simpler there.
  - Exact-byte change: shipped WebPs change once. Item 1's manifest records it.
- **Peak memory as a budget.** Read `performance.memory` and CDP `Memory.getDOMCounters`, plus the GPU process RSS from `/proc`, around each bake. Record them in the manifest.
  - Refuse a spec whose *estimated* buffers pass a cap, which is predictable: the output pixels × 4 bytes × (MSAA samples + readback + 2D canvas + intermediate targets).
- **One page, one renderer, sequential jobs.** This already holds. Extend it to the variant matrix (item 9) and the aspect matrix (item 10): the same page bakes all variants, with programs warmed once.
- **Hard per-job wall clock with a page kill.** `render.ts` times only markup building, and `scene/raster.ts` times the raster in the lab. The bake script should kill and report a page that passes `budget × 1.5`, so a pathological spec cannot hang CI.
- **Render target discipline for multipass effects** (items 7 and 8). Pool `WebGLRenderTarget`s by size, prefer half resolution for blur and AO with a depth-aware upsample, and dispose them in `dropRenderer()`.
  - Prefer 8-bit targets where banding is masked by grain. The pmndrs postprocessing docs note its default `UnsignedByteType` sRGB buffers clamp and band in dark scenes, with `HalfFloatType` as the fix. Use half-float only where a dark gradient needs it, because it doubles memory.
- **Optional: llvmpipe for interactive lab previews only.** The microlink write-up measured Mesa llvmpipe (`--use-angle=gl`) at about 4x SwiftShader on heavy pages. It is not suitable for shipping bakes unless the pinned toolchain adopts it wholesale, since it is a different rasterizer and would change every hash. It is a possible fast path for `lab_sweep` previews.

**JSON parameters.** None new in specs. Bake flags: `--max-ms`, `--max-mb`.

**Looks.** All. It matters most for 4K bakes and GL-heavy scenes.

**Bake cost and determinism risks.** It reduces cost. The segment-composite path must reproduce today's alpha compositing exactly: premultiplied alpha on both sides, and the same sRGB handling. Verify it against the current output perceptually once, then re-baseline.

**Effort.** S–M.

**URLs read.**
- https://pmndrs.github.io/postprocessing/public/docs/ (UnsignedByteType sRGB frame buffers band in dark scenes, `frameBufferType: HalfFloatType`)
- https://microlink.io/blog/webgl-without-a-gpu (SwiftShader against llvmpipe timings and flags)

---

## 7. Baked lighting: vertex AO, heightfield shadows, jittered soft shadows, palette IBL

**What it unlocks.** Form and depth (crevices, contact shadows, a sun that throws a valley into shade) that read as premium even in flat and toon palettes, at zero runtime cost because it is all baked into the WebP. Today the terrain is lit by one directional term plus fog.

**Technique.** The options, cheapest and most deterministic first:
1. **CPU vertex AO on the heightfield (pure JS, hashable).** Use horizon-based AO: for each vertex, march K = 8 seeded azimuths over the height function and take the mean max-horizon angle. That is O(vertices × K × steps). At `detail` 260 (68k vertices), K = 8 and 16 steps it is about 9M height samples, under a second in V8.
   - Store it as a vertex attribute and multiply it into the toon or lit shade.
2. **Heightfield sun shadows (pure JS).** March from each vertex toward the light direction (from `azimuth` and `elevation`) over the same height function, and store a soft 0..1 value with a penumbra from the marched clearance angle. This gives long valley shadows at a low sun. That suits afterglow and ember range, which are low-sun scenes.
3. **Props: jittered shadow-map accumulation.** This is the drei `AccumulativeShadows` and `RandomizedLight` idea re-done in vanilla three with a fixed seeded sequence.
   - Render N = 8–16 shadow maps from directional lights jittered around the sun direction (a seeded disk). Accumulate them into one ground-catcher texture and average.
   - The result is soft contact shadows plus pseudo-AO. It is deterministic because the jitter sequence and N are fixed, with no temporal accumulation tied to frame timing.
4. **Palette-driven IBL.** Build a sky dome from the scene's *sky stops*, which are already role colors. Run `PMREMGenerator.fromScene(skyScene, sigma, near, far, {size: 256})` once per job.
   - Lit materials then sample ambient from the actual sky gradient: warm from the horizon, cool from the zenith. The light belongs to the palette and re-themes with the look.
   - The cube render target is at least 256 px. Dispose both the generator and the target after the job.
   - Avoid photographic HDRIs here. Their color would fight the role palette (see item 11).
- **Avoid screen-space AO for bakes.** N8AO (CC0, WebGL2) is excellent at runtime but relies on noise, denoising and temporal accumulation until the camera is still. That can be made deterministic, but it is more moving parts than vertex AO. Keep it as a fallback for prop-dense scenes only, at a fixed sample count and with accumulation off.
- **Not three-gpu-pathtracer.** It is MIT and beautiful, but its README now says it requires WebGPU and is not yet stable. That is wrong for a SwiftShader WebGL2 bake.

**JSON parameters.** `light.ao: 0..1`, `light.aoRadius`, `light.shadows: "none" | "terrain" | "soft"`, `light.softness: 0..1` (jitter radius), `light.samples: 4..16`, `light.ibl: true` (sky-derived ambient), `light.shadowColor: role`. Use a role, not black: shadows tinted toward `ground` or `accent-2` keep the palette calm.

**Looks.** Frostline, sumi, hearth, nocturne (moonlit long shadows), ember range and afterglow.

**Bake cost and determinism risks.**
- Options 1 and 2 cost 0.2–1 s of JS at high detail. Their cost is exactly predictable from detail and sample counts, so it fits the validator's cost model, and their output is geometry-hashable.
- Option 3 costs N shadow passes. Price it per pass by shadow-map size (cap 2048²).
- Option 4 is a one-time PMREM build per job, small at 256 px.
- Risk: shadow-map acne and peter-panning differ in the last bits between rasterizers. Tune the bias conservatively and rely on item 1's perceptual tier.

**Effort.** M. Options 1 and 2 first (S), then 4, then 3.

**URLs read.**
- https://threejs.org/docs/pages/PMREMGenerator.html (`fromScene` signature, sigma, near and far, `options.size` at least 256, dispose semantics)
- https://drei.docs.pmnd.rs/staging/accumulative-shadows (frames, temporal against instantaneous, RandomizedLight jitter)
- https://github.com/N8python/n8ao (CC0, WebGL2, temporal accumulation, sample counts)
- https://github.com/gkjohnson/three-gpu-pathtracer (now WebGPU-only, flagged unstable)

---

## 8. Atmospheric depth and depth of field

**What it unlocks.** Real aerial perspective, where distance desaturates and shifts toward the horizon role, and a soft focus falloff. Both serve calm directly:
- Far detail blurs and flattens, so the regions behind translucent windows and the bar band get quieter.
- The subject gets crisp separation and reads at thumbnail size, which is item 2's metric.

**Technique.**
- **Height fog plus aerial perspective in the shared shader prelude.** Fog density falls off with height: `exp(-k·(y - y0))` integrated along the view ray, closed form. Blend in color by distance between the `horizon` role (near the ground) and `sky-mid` (higher).
  - This is an extension of today's `uFog`/`uFogD`. It adds no passes and costs a few ALU operations per pixel.
- **Depth of field as a deterministic gather.**
  1. Render color plus linear depth, using MRT or a depth texture, at full or half resolution.
  2. Compute the circle of confusion from `focusDistance`, `focusRange` and `aperture`.
  3. Run a fixed **separable** blur weighted by CoC, with a fixed tap pattern and no noise, in two passes. Use near/far splitting only if the subject needs foreground blur.
  - pmndrs/postprocessing has `DepthOfFieldEffect`, `BokehEffect` and `TiltShiftEffect`. Pulling in the library brings an EffectComposer and its 8-bit sRGB buffers, so an in-house two-pass gather in the existing raw-shader style is lighter and easier to cost and hash.
  - **Tilt-shift** is the cheap special case: CoC from screen y instead of depth. It suits gridline and toy-like scenes.
- **Bar-band softening for free.** Given depth, the band under the bar can be capped at a minimum CoC, which keeps item 5's keep-clear soft rather than empty.

**JSON parameters.** `fog: {color, density, height, falloff, tint: role}`, `dof: {mode: "none" | "depth" | "tiltshift", focus: subject id | 0..1, range, aperture: 0..1, maxBlur: px}`. `maxBlur` is capped so the cost model can bound it.

**Looks.** Sumi (ink-wash depth), frostline, nocturne, silk and ember range. Gridline suits tilt-shift.

**Bake cost and determinism risks.**
- Fog adds nothing measurable.
- DoF adds two full-screen passes plus the depth target. That is about 2 × `COST.blur`-class work at full resolution, so price it by `maxBlur` × pixels and prefer half resolution with an upsample.
- Risk: a variable-radius gather can produce halos at depth edges. Use a depth-aware weight.
- Fixed kernels and no noise keep it deterministic within a toolchain.

**Effort.** M.

**URLs read.**
- https://pmndrs.github.io/postprocessing/public/docs/ (the DepthOfField, Bokeh and TiltShift effects; buffer precision)

---

## 9. Variant sets from one scene: dark and light, time of day, season

**What it unlocks.** One authored scene becomes a coherent family: dawn, day, dusk, night, snow and the light-mode twin. Light and dark variants become a first-class product feature rather than a second hand-made scene. Seasons and times multiply the library at near-zero authoring cost, since agents write overrides, not scenes.

**Technique.**
- Add stable `id`s to layers and nodes. They are needed to target overrides, and they are useful anyway for agent edits and diffs.
- Add a top-level `variants` array. Each entry has a `name`, a `when` and a `patch`. A patch is a constrained JSON-merge over layer and node params by id, plus optional role remaps such as `{"sky-top": "accent-2"}` and `light.azimuth/elevation`.
- The validator validates **every variant's merged spec** and budgets the *sum* of their bake costs.
- Time-of-day presets are a small built-in function of sun elevation: sun position, fog density and the sky stop mix toward `star` and `ink` at night. The agent can then write `{"time": "dusk"}` instead of twenty overrides.
- Season presets: the snow line (`terrain.snow` and `snowLine`), a foliage role swap, bare-branch prop params.
- The bake emits `wallpaper.<variant>.webp`, recorded in item 1's manifest.
- **Native side (lab == native).** scootbg must select among variants, by light or dark mode at minimum, and optionally on a schedule. That half must land in the same PR. The lab shows the variant matrix side by side.

**JSON parameters.** `variants: [{name, when: {mode?: "dark" | "light", time?: "dawn" | "day" | "dusk" | "night", season?: …}, patch: {layers: {<id>: {...}}, roles?: {...}, time?: ...}}]`, with a maximum of 8.

**Looks.** Every look gets light and dark. Afterglow and ember range gain times of day, and frostline gains seasons.

**Bake cost and determinism risks.** Cost is linear in the number of variants: 8 variants at 2560x1440 is about 8× a bake, so the total must be budgeted. Item 6's single page and warm programs help.
- Risk: a patch that silently breaks a calm or contrast check. Run `lab_critique` on every variant, which is why item 2 comes first.

**Effort.** M for the lab and bake. The native selection is separate and must land with it.

**URLs read.** None external.

---

## 10. Per-output aspect and resolution matrix

**What it unlocks.** Wallpapers composed for 21:9, 32:9, 16:10 and portrait outputs instead of cover-cropped from 16:9. The design space already adapts its height to aspect (`render.ts`), and anchors are relative, so most of the composition transfers. 3D framing and the focus third need re-solving per aspect.

**Technique.**
- Bake a small aspect set per scene: 16:9, 16:10, 21:9 and 9:16, with 32:9 optional. Each is solved separately.
  - `composition()` per geometry already exists. Item 5's camera solver re-aims per aspect.
  - Terrain uses vertical FOV, so ultrawide shows more world rather than stretching. Keep that, with `camera.fit: "vertical" | "horizontal"` for portrait.
- The validator and critique run the subject-visibility checks per aspect, since layouts on a 21:9 output leave different regions open.
- Resolution: keep one shipped size per aspect at about 1.33× of common panels. For 16:9, 2560 already scales cleanly to 1080p and is a third of 4K's size. scootbg scales to the output.
- Multi-output span, optional and later: render one wide frame across outputs' combined geometry and split it per output, so a scene continues across monitors. This needs output-layout input to the bake.
- **Native side.** scootbg picks the nearest-aspect file per output. It lands with the lab change.

**JSON parameters.** `outputs: {aspects: ["16:9", "21:9", ...], fit: "vertical" | "horizontal"}`, plus optional per-aspect overrides through the item 9 patch mechanism (`when: {aspect: "21:9"}`).

**Looks.** All.

**Bake cost and determinism risks.** Linear in the number of aspects. Shares item 9's budget and single-page reuse. Nothing new for determinism.

**Effort.** M plus the native change.

**URLs read.** None external.

---

## 11. CC0 asset intake with license tracking

**What it unlocks.** An optional source of shapes procedural code cannot easily give: a specific rock silhouette, a boat hull, a low-poly kit piece. Any such asset is recolored by role so it stays scoot's own. Provenance is enforced by CI so nothing non-CC0 or non-MIT slips in.

**Technique.**
- **Sources** (all CC0 with no attribution required, but credit them in a manifest anyway):
  - **Kenney** kits: low-poly, already palette-friendly. Do not use the Kenney logo.
  - **Poly Haven** models: use the public API, which has its own API Terms. Its ToS prohibits scraping without permission, and non-CC0 site content (renders, logos) is excluded.
  - **ambientCG**: CC0 1.0, covering both files and previews.
- **Intake script** (`lab/scripts/asset-intake.mjs`): fetch by id, verify the license from the source's metadata, then:
  - strip textures and materials, since role materials replace them;
  - optionally keep a baked AO channel as a vertex attribute;
  - decimate to a triangle cap and quantize with glTF-Transform and meshoptimizer (both MIT);
  - write a small `.glb` into `lab/assets/` and append to `lab/assets/manifest.json`: `{id, source, url, author, license: "CC0-1.0", sha256, retrieved, tris, transforms}`.
- **CI check:** every asset a scene or prop references is in the manifest, its hash matches, and its license is on an allow-list (`CC0-1.0`, `MIT`).
- Assets enter scenes only through the prop registry (item 4), as `license: {asset: id}`, so the validator and cost model treat them like any prop.
- **Constraint on fit:** photogrammetry assets lose their texture under role recoloring. Kenney-style low-poly and silhouette shapes fit the poster and toon looks best. Do not use Poly Haven HDRIs for lighting; use item 7's palette IBL so light follows the look.

**JSON parameters.** None new. An asset prop exposes `{prop: "asset:kenney-rock-03", scale, rotate, material}`.

**Looks.** Selected ones: nocturne (boats, piers), frostline (rocks) and afterglow (a headland or boat silhouette).

**Bake cost and determinism risks.** Same as props: the triangle cap is in the manifest. glb parsing is deterministic. Repo size grows, so cap each asset at about 200 KB and the total at a few MB.
- Risk: license drift upstream. That is why the manifest pins the sha256 and retrieval date.
- Risk: the scoot-identity question. Assets should be set dressing; subjects should stay procedural and original.

**Effort.** M.

**URLs read.**
- https://polyhaven.com/license (CC0, no attribution, API under separate terms, no scraping without permission)
- https://docs.ambientcg.com/license/ (CC0 1.0 for files and previews)
- https://kenney.nl/support (CC0, attribution not required, logo not to be used)

---

## Suggested order of work

1. Item 1. Without golden hashes, every later item risks silently changing shipped pixels.
2. Items 2 and 6 in parallel: the agent loop and the bake budget.
3. Item 3, then items 4 and 5. Item 5 is small and makes item 3 usable by agents.
4. Items 7 and 8 inside `scene3d`.
5. Items 9 and 10, each paired with its scootbg half (lab == native).
6. Item 11 only when a concrete scene needs a shape procedural code cannot make.
