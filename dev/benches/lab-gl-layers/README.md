# Lab GL layers: the third layer, resolution and the add blend (2026-12-01)

Should a wallpaper scene hold three WebGL layers (`LIMITS.gl` in
`lab/src/wallpaper/spec.ts`) instead of two? The nature programs
(`https://linear.app/yackey-labs/document/nature-and-atmosphere-research-for-the-scene-lab-threejs-and-glsl-783c80aab527` on the research branch) want
a sea, a cloud deck and a terrain in one scene. The answer here: yes, under
the same raster budget. `LIMITS.gl` is now 3.

## Method

Headless Chromium (Playwright's), WebGL on SwiftShader, on a 4 vCPU
container with other agents' browsers running beside it (load 1.5 to 2.9).
`lab/scripts/raster-fuzz.cjs` against the lab dev server, at commit
`d077d7c` (before the branch was rebased onto the caustics removal and the
style layers; a shorter run after the rebase is at the end of the raw
output):

- `GL=cap CAP_RUNS=3`: five scenes with two or three GL layers, each layer
  validated alone so the cap does not refuse them, at 1920x1080 and
  3840x2160. Each run times the GL draws plus the SVG raster (as the fuzz
  always does), judges it against the blobs8 reference measured right
  before and after, samples the resident memory of every browser process
  every 10 ms, and hashes the rasterized pixels.
- `GL=only N=60 SEED=21`: random specs with one to three GL layers, plus
  the fixed cases, including new ones for `resolution`, `blend: "add"` and
  three GL layers within the budget.

Raw output: [raw.txt](raw.txt).

## Results

Time. Every three-layer case ran at 0.19 to 0.55 of blobs8's time per
budget pass (the bound is 1.25). The first run of each case is the slowest
(compiles and first allocations); runs 2 and 3 are 0.19 to 0.37. The raster
budget, not the layer count, is what bounds the time: the 4K runs scale with
the pixels and stay at the same ratios.

Memory (peak resident, whole browser, warm runs 2 and 3):

| Scene | GL layers | 1080p peak, MiB | 4K peak, MiB | 4K rise during the run, MiB |
| --- | --- | --- | --- | --- |
| shaders2 | 2 | 879-888 | 1340-1348 | 131-136 |
| shaders3 | 3 | 974-984 | 1497-1499 | 150-152 |
| shaders3_half (all at 0.5) | 3 | 1009-1046 | 1211-1215 | 88-93 |
| mix2 (shader, terrain) | 2 | 1143-1149 | 1607-1608 | 149-152 |
| mix3 (shader, terrain, half shader) | 3 | 1267-1269 | 1663-1668 | 373-380 |

The browser's baseline drifts upward through the run (the cases run in
order), so the absolute peaks overstate later cases. A third layer added at
most about 150 MiB of peak at 4K (shaders2 to shaders3) and about 40 MiB at
1080p. mix3's larger rise is the shared GL canvas reallocating between a
full-size and a half-size bitmap; its peak sits 60 MiB over mix2's. A 4K
RGBA bitmap is 31.6 MiB; there is one GL context whatever the layer count.

Determinism. Every case gave the same pixels on all three runs.

## Decision

Raise `LIMITS.gl` to 3 and leave `LIMITS.raster` at 8.5. Time stays within
the budget's bound, memory grows by about one more decoded bitmap and its
encoding, and nothing becomes nondeterministic. Three full-resolution
shader layers do not fit the budget anyway: in practice the third layer is
small or drawn at `resolution` 0.5 or 0.25.

## Costs set from the same runs

- `COST.add` 0.65 passes: an interleaved A/B (9 and 11 runs) put the
  plus-lighter composite at 41 to 46 ms over a full-size bitmap (0.62 of
  a pass at about 71 ms per pass) and 16 ms over a quarter-size one.
- `resolution` scales the evaluation term by r squared. The draw measured
  0.34 (0.5) and 0.09 (0.25) of the full draw, a canvas resize included,
  under the model's r squared plus the fixed part.
- `COST.gl` stays 1.4. The NNLS cross-check fits 0.10 to 0.34 on this box;
  1.4 was set on an 8 vCPU box where SwiftShader was relatively slower, and
  it stays an upper bound.

## gnoiseD next to gnoise

`scripts/gl-determinism.cjs` times 24 calls a pixel at 1920x1080 on
SwiftShader. It measured gnoiseD at 1.10 to 1.15 times gnoise over five runs
on this box. The independent review measured 0.98 times. Treat it as about
one evaluation (it uses the same four hashes) and not as a fixed ratio.
