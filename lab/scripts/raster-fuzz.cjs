#!/usr/bin/env node
// Calibrate the raster cost model (src/wallpaper/cost.ts) against measured
// rasters. Not run in CI: it needs a browser, takes minutes, and its numbers
// are machine-specific.
//
//   pnpm --dir lab exec vite --port 5423 &   # the dev server
//   NODE_PATH=/path/to/node_modules node lab/scripts/raster-fuzz.cjs [URL]
//
// URL defaults to http://localhost:5423/. CHROME names a Chromium binary if
// Playwright's own is not installed. N (default 300) is how many random valid
// specs to measure, SEED (default 1) seeds the generator, OUT names a JSON
// file for the raw samples (with each one's cost-term features, for fitting),
// REPLAY names earlier OUT files whose worst samples to re-check, ONLY a
// regex limiting the fixed cases run (N=0 runs no random samples).
//
// It generates random VALID specs across every primitive and param: random
// layer stacks, single-primitive stacks at extreme params (every number at
// its min or max, every option), filled up to the raster budget, with one or
// two mirroring water layers spliced in late (where they double the most).
// For each it times one raster of the scene's SVG at 1920x1080 (drawImage
// plus a one-pixel readback to force it; median of 3 seeds) and compares it
// with the validator's score. A scene with WebGL layers (shader, terrain3d, scene3d)
// also times each layer's blocking GL draw (src/wallpaper/gl/draw.ts:
// drawJobSync, after the program's one-time compile) and adds it, then
// rasterizes the SVG with the bitmaps embedded, as the page does. The
// browser runs WebGL on SwiftShader, as the bake does. The bound it checks:
//
//   ratio = (measured_ms / score) / (blobs8_ms / blobs8_score) <= RATIO_MAX
//
// blobs8 (eight full-canvas blobs at the budget) is re-measured every 25
// samples, and each sample is judged against the nearest reference, so the
// box's load (concurrent builds) cancels out. With every valid spec within
// RATIO_MAX of blobs8's ms per pass, the slowest valid spec rasterizes in at
// most RATIO_MAX x blobs8's time. The reviewer's attack specs (B-2b) are
// fixed cases: each must be refused, or valid within the bound.
//
// Recorded fit, 2026-11-28 (4 vCPU container under concurrent cargo builds,
// headless Chrome, software raster), with COST as in cost.ts and
// LIMITS.raster = 8.5. blobs8 scores 8.32 and took 494-686 ms raw over the
// runs (about 72 ms per pass).
//   N=300 SEED=4: ratio median 0.23, p90 0.50, max 0.94; slowest valid spec
//     527 ms raw = 0.95x blobs8 (22 ridges, raster 8.44).
//   REPLAY of the 45 worst samples of three earlier runs (fit in progress):
//     max 1.08 (8 textures, raster 8.2, 522 ms), then 1.00 (#275: blobs,
//     waves, patterns), 0.95 (4 blobs + 2 water, 546 ms).
//   Fixed cases: all of the reviewer's B-2b specs refused (pattern22+2 water
//     81.6, sun22+2 water 101.8, ridges22+2 water 99.3, pattern24 21.8,
//     glow22+2 water 14.7, mix22+2 water 94.6, ridges+7 shadows 18.1);
//     valid: pattern24 without fade 0.55-0.57, textures8 0.80,
//     textures3+water+texture 0.62-0.67.
// The runs below predate the removal of the caustics program (2026-12-01,
// for its license): its fixed case is gone, and their random samples could
// still draw it.
// WebGL layers, recorded 2026-11-30 (8 vCPU box shared with cargo builds,
// headless Chrome 151, WebGL on SwiftShader; blobs8 542-750 ms raw):
//   GL=only N=80 SEED=7: ratio median 0.37, p90 0.66, max 1.06 (#6, 16 skies
//     and 6 textures: an SVG sample); the highest GL samples 0.89 (2 shaders),
//     0.82 (warp), 0.74 (terrain3d + 23 buildings).
//   N=200 SEED=11 (every primitive): GL samples at most 1.17 (terrain3d,
//     aurora, 2 skies).
//   GL fixed cases: warp6 0.79-0.84, contours6 0.78-0.81, mesh6 0.86-0.99,
//     terrain400_8 0.71-0.94, terrain400_wire 0.73-0.87, mesh6_terrain
//     0.67-0.71; terrain400_low (amp 40) is refused
//     since the overdraw term (amp 40 over scale 2 measured 1968 ms at
//     detail 400 against 311 ms at the default amp and scale).
//   On this box the SVG fit's own worst cases run over the bound with or
//   without GL code: textures8 1.45-1.61 and textures3_w_t 1.10-1.42 on this
//   branch, 1.46 and 1.21 on unmodified main (bb95e990), and one N=200
//   sample of 4 lowpoly, 8 blobs and 12 cypresses at 1.94. COST's SVG
//   coefficients are unchanged here; refitting them for this box is not
//   part of the GL work.
// Review round (2026-11-30): a narrow, low camera over far, unflattened land
// (terrain_far_*) measured 1.05-1.23 against the amp/scale-only model, so
// the terrain cost gained a framing factor (plains, fov, depth, camera
// height, a numeric horizon, wireframe) and a higher raster and vertex
// price. GL=only N=10 at a load under 2.5 (blobs8 534-617 ms): warp6 0.87,
// contours6 0.77, mesh6 0.79, terrain400_8 0.71,
// terrain_far_300 0.96, terrain_far_wire_300 0.81, terrain_far_100 0.90;
// the costliest framings at detail 400 are refused. GL=only N=80 at a load
// of 5-10 (blobs8 819-943 ms): GL cases up to 1.38, one random sample 1.69:
// SwiftShader spreads over every core and the reference blur does not, so
// contention inflates GL ratios. An N=80 run at a load under 3 with
// terrainPixel 1.3: random max 0.96.
// Second review round: the framing discounts inverted under a low camera
// over steep land (terrain_low_steep measured 1.43-1.49 at 8.50), so they
// are gone: every terrain is priced at its costliest framing, and
// terrainSteep went from 0.33 to 0.45 after GL=framing found steep land
// under a narrow, deep view at 1.28 (amp 18.2, scale 4, detail 160,
// contour, facets). GL=framing N=80 SEED=4 with REPLAY of the first search,
// load 1.56-2.31, blobs8 509-544 ms: max 0.85 (first 0.90); fixed GL cases
// 0.56-0.95; the reviews' framings at detail 400 refused (12.7-21.2).
// Style and filter layers, recorded 2026-12-01 (4 vCPU box, headless
// Chromium 158, load 1.0-2.6, blobs8 502-580 ms raw), at 4954341e:
//   STYLE=only N=80 SEED=21: median 0.26, p90 0.69, max 0.90 (outline +
//     23 stars). STYLE=only N=120 SEED=41 with REPLAY of that run: median
//     0.27, p90 0.82, max 1.04 (one 12 px outline); replayed 0.84-0.96.
//   Fixed cases: duotone4 0.58, duotone3 0.66, pixelate4 0.70, pixelate96
//     0.87, pixelate4_nosmooth 0.74, pixelate4_color 0.41, outline12 0.83,
//     outline2 0.69, pixelate_blobs 0.89, wraps3 0.81, linework3_hatch12
//     0.60, linework5_hatch12_w5 0.83, linework_w05 0.27, linework_w8_h0
//     0.50, emblem24 0.17, emblem8 0.15, fill24 0.41; pixelate3,
//     outline3_12, wraps3_w2, pixelate_w, outline_terrain,
//     linework_hatch12 and linework_nognd refused. Before the linework
//     stroke term, six hatched layers at width 8 measured 1.96-2.45 (a long
//     wide polyline stroke costs far more than its coverage).
//   N=200 SEED=31 (every primitive): max 2.00 and 1.36, both SVG-only specs
//     with no style layer (24 ridges at raster 0.69, 82-92 ms; 8 thin tall
//     blobs and a mirror, 725-779 ms); both reproduce on main 0f4b0bbd
//     (1.90, 1.37). Filed as https://linear.app/yackey-labs/issue/YAC-432.
// The style chain (src/wallpaper/chain/), recorded 2026-12-01 (4 vCPU box,
// headless Chromium, WebGL on SwiftShader, idle but for this script), with
// the fixture stages:
//   styleTap 0.06: CHAIN=only N=80 SEED=3 (blobs8 547-689 ms): random
//     median 0.72, p90 0.91, max 1.10; fixed style_blur16 1.29 (509 ms at
//     5.05; a two-pass 33-tap blur measured 308 ms in another idle run), the
//     rest 0.67-0.89. nnls: styleTap 0.058, styleBase 0.
//   styleTap 0.07 (shipped): CHAIN=only N=80 SEED=5: median 0.58, p90 0.85,
//     max 1.00 (an outline plus five stages at raster 8.48); fixed
//     style_invert 0.54, style_merged4 0.60, style_blur16 0.92,
//     style_blur1x6 0.77, style_halfsoft 0.62; style_blur16x2 and
//     style_blobs4_blur16 refused. nnls: styleTap 0.059, styleBase 0.
//   quantize (shipped stage), 2026-12-01, same box under other agents'
//   browsers (load 3.5 to 6): ONLY=^style_ CHAIN=only N=80 SEED=9 (half the
//   chains hold a random quantize; blobs8 563-655 ms): median 0.63, p90
//   0.80, max 1.02 (tint, 2 inverts, halfsoft and a quantize at raster
//   2.65); fixed 8 dithered roles 0.76 (now quantize:roles8Blue), 2 roles
//   without a dither 0.66 (roles2None), a 16-step ign ramp 0.69 (ramp16Ign),
//   bands + boxblur r4 + a dithered ramp 0.77. That run's generator added a
//   quantize to half the chains by hand; the generator now draws from every
//   registered stage.
//   Review round 1 (2026-12-01): the ramp scans its steps for the two
//   around the pixel's lightness and is repriced to 3 + 5 + 0.6 per step
//   (+ 4 dithered). ONLY=^quantize: N=0: roles8Blue 0.77, roles2None
//   0.72, ramp16Ign 0.72 (raster 2.51, 126 ms).
//   film (shipped stage, the first convolution one), 2026-12-12, 4 vCPU box
//   shared with other agents' builds (load 3.6 to 4.9; blobs8 528-565 ms):
//   with its blur loop taps priced as 1 tap, ONLY=^film N=0: film:widest
//   1.37 (217 ms at raster 2.43), over the bound; at 2.5 taps a loop tap,
//   film:defaults 0.84-0.95, film:widest 1.03-1.13, film:grainOnly
//   0.69-0.94, and ONLY=^film CHAIN=only N=40 SEED=12: median 0.72, p90
//   0.99, max 1.23 (birds, rings, film, speckle at raster 2.79), every one
//   of the top four holding a film. Shipped at 3.5 (LOOP_TAP): defaults
//   0.74, widest 0.80 (230 ms at raster 4.39), grainOnly 0.70.
//   paper (shipped stage, point-wise over the G-buffer), 2026-12-12, 4 vCPU
//   box shared with three other agents' builds (load 10 to 12; blobs8
//   546-724 ms): at 12 shadow taps and an 8-tap edge, ONLY=^paper N=0:
//   paper:defaults 1.57 (427 ms at raster 3.69), over the bound; paper-check
//   showed each G-buffer fetch at about 15 ms a frame at 1080p, so the stage
//   was cut to 8 shadow taps and a 2-tap edge (15 taps priced). Then three
//   runs of ONLY='^(paper|style_invert|gbuf_sky)' N=0: paper:defaults 0.80,
//   0.95, 1.06; widest 1.02, 1.17, 1.28; scoped 0.74, 0.91, 1.28; and in
//   the same runs style_invert 1.20, 1.26, 1.38 (0.54 on the idle box
//   above), gbuf_sky 0.83, 0.86, 0.90. Against style_invert, paper's
//   defaults run at 0.67 to 0.84 of its ratio and its widest at 0.81 to
//   0.98: about 0.45 to 0.53 at the idle box's scale. The shadow's disc
//   then took a cos and sin per tap; three more runs (load 4.4 to 7.6):
//   paper:defaults 0.94, 0.97, 0.89, widest 1.14, 0.84, 0.90, scoped 1.00,
//   1.15, 1.08, against gbuf_sky 0.55, 0.72, 0.84 (0.62 idle): up to about
//   1.06 at idle scale, too near the bound. Shipped: the disc turns by a
//   rotation (no trig), and a read at an offset is priced FETCH_TAP = 2
//   taps (paper's defaults 3.35 over a sky, from 2.65). Two runs (load 5
//   to 7): paper:defaults 0.73, 0.59, widest 0.60, 0.68, scoped 0.63,
//   0.66, against gbuf_sky 0.76, 0.71 and style_invert 0.91, 1.30. To
//   re-fit on an idle box with the rest of the style terms.
//   styleBase 0.45 is kept from the measured fixed part, which nnls cannot
//   separate (every sample has exactly one): an invert at 1920x1080, canvas
//   read and write included, takes 36 ms in style-check.cjs, about 0.5 of
//   blobs8's ms per pass, against a priced 0.45 + 3 taps x 0.07 = 0.66.
// The G-buffer (COST.gbuffer), recorded 2026-12-01 (4 vCPU box shared with
// other agents' browsers, load 2.7 to 4.8; blobs8 549-692 ms raw):
//   CHAIN=ids N=60 SEED=7 at gbuffer 0.5: median 0.76, p90 1.15, max 1.28
//     (#3 rings, spires and idedge + halfsoft at raster 2.66, 243 ms) and
//     1.27 (#15, raster 2.41): cheap scenes, where the fixed part dominates.
//     Fixed: style_invert 0.57, gbuf_sky 0.62 (75 ms against 40 ms without
//     the G-buffer), gbuf_forest8 0.65, gbuf_ridges_water 0.65, gbuf_peaks12
//     0.23; gbuf_terrain and gbuf_terrain_steep refused. Shipped 0.8.
//   Review re-run at gbuffer 0.8 (CHAIN=ids N=30, load 2.5 to 4): median
//     0.63, p90 1.10, max 1.12; two samples first measured 1.33 and 1.37,
//     then 1.12 and 1.10 re-measured under the same load.
// terrain3d hours (2026-12-01, 4 vCPU container, load 1.2-2.1, headless
// Chromium on SwiftShader; blobs8 557-579 ms raw): direct draws at 1080p
// put the shadow bake at about 0.5 us a vertex (Ember range, 68,121
// vertices: 129 -> 164 ms) and at worst 1.3-1.5 us (low land under a low
// sun, every step taken: Node, same march), so COST.terrainShadow is 2e-5
// passes a vertex; the lit shading alone adds 17-20 ms on gentle land and
// 36 ms at an overdraw of 1.81 (about 0.29 passes a unit), so
// COST.terrainLight is 0.35 times the overdraw. GL=light N=40 SEED=3
// (before terrainLight): ratio median 0.34, max 0.52; fixed lit cases
// terrain_golden_270 0.44, terrain_blue_270 0.38, terrain_golden_longsun
// (detail 300) 0.39, terrain_golden_longsun_far 0.42, against day's
// terrain_steep3_212 0.44 on this box. With COST as now, GL=light N=30
// SEED=5: median 0.35, p90 0.42, max 0.49; terrain_golden_270 0.42,
// terrain_blue_270 0.43, terrain_golden_longsun_far 0.36, day's
// terrain_steep3_212 0.39 (longsun at detail 300 is now refused, so it
// is checked at 285: 0.38).
// terrain3d shapes (2026-12-01, 4 vCPU container, load 2.0-2.7, headless
// Chromium on SwiftShader; blobs8 585-663 ms raw), COST unchanged: the
// shapes' meshes build faster than mountains' (Node, median of 25 at
// detail 240-260: dunes 16 ms, mesas 25, snowfield 11, mountains 25-26),
// and mesas' cliffs are priced by the steepness term on their caps (amp /
// (0.6 scale)). GL=shapes N=40 SEED=3: median 0.29, p90 0.44, max 0.49;
// GL=shapes N=60 SEED=9: median 0.29, p90 0.41, max 0.52 (mesas, amp 33
// over scale 40 under a low, narrow camera); by shape over both runs, max
// mesas 0.52, dunes 0.49, snowfield 0.39. Fixed cases (two runs):
// terrain_dunes_sharp 0.21-0.23, terrain_dunes_low 0.34, terrain_dunes_golden
// 0.26-0.29, terrain_mesas_cliffs 0.33, terrain_mesas_low 0.21-0.31,
// terrain_mesas_flat_steep 0.31-0.32, terrain_snow_golden 0.34-0.36,
// terrain_snow_low 0.30-0.32, scene_dune_sea 0.33-0.36, scene_mesa_dusk
// 0.44-0.48, scene_snowfield 0.32-0.34, against mountains'
// terrain_steep3_212 0.39-0.40 and terrain_golden_270 0.45-0.47 in the
// same runs.
// scene3d, recorded 2026-12-01 (4 vCPU box, load 1.4-2.7, headless Chrome
// 158, WebGL on SwiftShader; blobs8 1165-1446 ms raw). GL=scene3d N=60
// SEED=3 with tri 1e-5 and aoPair 5.5e-6: median 0.59, p90 0.78, max 1.17
// (15 props packed on a 2 x 0.5 m desk: 567k AO pairs; the JS AO bake
// measured 220-400 ns a pair, densest clusters slowest), so the prices
// rose to tri 1.5e-5 and aoPair 7e-6 (the NNLS cross-check fit tri
// 1.49e-5). GL=scene3d N=80 SEED=9 with REPLAY of that run: median 0.52,
// p90 0.70, max 1.01; fixed cases scene3d_side_b 0.71, scene3d_tt8_tight
// 0.58, scene3d_fan24x12 0.63, scene3d_bigdesk 0.55, scene3d_blobs 0.85;
// scene3d_tt12, scene3d_tt24 and scene3d_crate24x24 refused (11.4-25.6).
// The run's FAIL is textures8 (1.47), the SVG fit's known worst case on a
// loaded box (1.45-1.61 on unmodified main, above). Before the bake used
// Math.sqrt for Math.hypot, a below-the-horizon reject and a 4-radius cull,
// 24 turntables baked AO in 3.2 s; after, 0.59 s.
// rain (the shader program), recorded 2026-12-01 on one box only: a 4 vCPU
// container shared with other agents' builds (load 2.4-3.7), headless
// Chrome 158, WebGL on SwiftShader (Subzero), ONLY='^(rain|warp6$)' N=0.
// With placeholder evals (area 5, perStreak 0.1), blobs8 1491 and 1252 ms:
// rain_max 1.89, rain_small48 1.69, rain_default 1.37, rain_band 0.69.
// Two shader cuts (a trig density field for 18 gnoise calls a pixel,
// culling streaks on one hash) moved them by 10-15% only (rain_max 1.64,
// default 1.22), so the price was fit to them: fixed 1, area 6, perDensity
// 9, perStreak 0.25. Then, blobs8 1858 and 1428 ms: rain_max 0.80 (raster
// 7.9, 1012 ms), rain_small48 0.73, rain_default 0.76, rain_band 0.52,
// warp6 0.26; rain_terrain refused (14.51). After widening the streak cull
// (a 0.4-size head drop's edge), blobs8 1280 and 1215 ms: rain_max 0.83,
// rain_small48 0.91, rain_default 0.96, rain_band 0.55, warp6 0.31. Not yet
// covered: a random GL=only sweep with rain drawn, and any other box.
// The grooves program (the groove sun), recorded 2026-12-01 at 02d513fb
// (4 vCPU box at a load of 2-3, headless Chrome on SwiftShader, blobs8
// 1257-1418 ms raw): GL=only N=60 SEED=21: random ratio median 0.18, p90
// 0.51, max 1.18 (#0, spires, lowpoly and an outline: no GL layer). Of the
// six samples with grooves layers the highest is 0.89 (#12: five textures
// and two discs mostly above the canvas; textures are this box's known
// worst, below), the rest at most 0.22. Fixed cases: grooves600 0.30,
// grooves600_x2 0.33, grooves300 0.34, grooves120 0.29, grooves600_blobs
// 0.79 (the blobs' cost), against warp6 0.32, contours6 0.34, mesh6 0.43
// in the same run. Only textures8 (1.49, SVG only) is over the bound, as
// recorded above; textures3_w_t read 1.05.
// skyline (2026-12-01, 4 vCPU container, blobs8 586-741 ms raw, load
// 1.0-2.0, measured with a FIXED=<regex> filter, now ONLY): ONLY=^skyline
// TYPES=skyline N=40 SEED=8: random max 0.13
// (median 0.07); skyline_max 0.11 (21 ms), skyline_b4c8 0.12,
// skyline_max_w 0.14-0.15, skyline3 0.09-0.10, skyline_harbor 0.29-0.33,
// skyline_max_w2 refused (11.86). Priced well above its time: every tower
// is charged at its tallest. N=60 SEED=3 over skyline, sky, stars, glow and
// sun: skyline samples at most 0.55.
// With the archetypes (blobs8 587-620 ms raw): ONLY=^skyline TYPES=skyline
// N=60 SEED=12: median 0.06, p90 0.15, max 0.18; skyline_rain_max 0.12,
// _desert_max 0.14, _riverside_max 0.10, _alpine_max 0.11, _rain_w 0.21,
// skyline_harbor 0.21, skyline_max 0.09.
// Shader enablers, recorded 2026-12-01 (4 vCPU container, other agents'
// browsers running beside it, load 1.5-2.9; headless Chrome, WebGL on
// SwiftShader; blobs8 578-617 ms raw), at d077d7c (before the rebase
// onto the caustics removal and the style layers):
//   GL=only N=60 SEED=21: ratio median 0.26, p90 0.50, max 0.75 (#9, 2
//     shaders, 13 glows and a mirror). GL fixed cases 0.16-0.56: warp6 0.43,
//     warp6_half 0.29, warp6_quarter 0.17, mesh1_quarter 0.16, warp6_add
//     0.48, mesh1_add_quarter 0.30, gl3_shaders (three shaders) 0.38. COST.gl
//     stays 1.4 (the NNLS cross-check fits 0.10-0.34 on this box: an upper
//     bound for the 8 vCPU box it was set on). An interleaved A/B (9 and 11
//     runs) put the add composite at +41-46 ms over a full-size bitmap
//     (0.62 of a pass) and +16 ms over a quarter-size one, so COST.add is
//     0.65; the draw at resolution 0.5 and 0.25 measured 0.34 and 0.09 of the
//     full draw (a canvas resize included), inside the r^2 term plus the
//     fixed part.
//   GL=cap CAP_RUNS=3: two against three GL layers at 1080p and 4K (past
//     LIMITS.gl): ratios 0.19-0.55, pixels the same on every run; the third
//     layer's peak resident memory over the whole browser was at most about
//     150 MiB at 4K and 40 MiB at 1080p. LIMITS.gl went from 2 to 3
//     (dev/benches/lab-gl-layers/).
// bridge (2026-12-01, 4 vCPU container, load 1.0-3.3, blobs8 564-827 ms
// raw): ONLY='^bridge|^blobs8' TYPES=bridge N=40 SEED=8, two runs: random
// max 0.23-0.28 (median 0.13); bridge_max 0.10-0.11, bridge_tight
// 0.08-0.11, bridge_arch 0.13-0.15, bridge_viaduct 0.19-0.21,
// bridge_max_w2 0.22-0.26, bridge4_w 0.16-0.17, bridge_harbor 0.28-0.42.
// TYPES=bridge,sky,stars,glow,sun,ridges N=40 SEED=3, two runs: samples with
// a bridge at most 0.54-0.63. Priced well above its time: every hanger is
// charged at the tallest tower, the whole silhouette at the full canvas.
// The sea program, recorded 2026-12-01 (4 vCPU container, other agents'
// browsers beside it, load 1.9-3.3; headless Chromium, WebGL on SwiftShader;
// blobs8 565-635 ms raw), at 3705f8d (rebased unchanged as aae97b8):
//   PROGRAM_EVALS.sea from interleaved draw timings (median of 5) against
//     warp at 1920x1080: warp 82 ms at 12 evaluations, 209 ms at 27 (about
//     7 ms an evaluation over the canvas once the ~19 ms draw overhead is
//     taken off); sea over a 0.7 band 66 ms at 1 octave to 124 ms at 6
//     (132 ms with no octave fine enough to skip), over a 0.3 band 39 to
//     65 ms: about 7.3 evaluations fixed and 2.3-2.6 per octave over its
//     band, set to 8 and 3.
//   Fixed cases (GL=only ONLY=sea): sea6 0.40-0.43, sea6_steep 0.37-0.38,
//     sea6_add 0.44-0.49, sea2_w 0.25 (warp6 beside them 0.45-0.49).
//     GL=only N=40 SEED=33 (f162084, rebased as 014c466): max 0.54, the sea samples
//     0.14 and 0.54.
// The clouds program, recorded 2026-12-12 (4 vCPU container, load 0.4-2.0,
// headless Chrome on SwiftShader (Subzero); blobs8 541-566 ms raw):
//   PROGRAM_EVALS.clouds from interleaved draw timings (median of 7 and 9,
//     three runs) against warp at 1920x1080: warp 81-82 ms at 12
//     evaluations, 201-203 ms at 27 (about 7 ms an evaluation over the
//     canvas once the ~19 ms draw overhead is taken off); clouds over a
//     0.95 band, every pixel covered, no octave fine enough to skip: 79-81
//     ms at 1 octave, 102-104 at 3, 136-138 at 6, and 82-84 at 6 over a 0.5
//     band: about 7.2 evaluations fixed and 1.8 per octave over its band,
//     set to 8 and 2. At coverage 0.001 the draw is no cheaper (126 ms: the
//     noise runs before the threshold); at 0 it returns at once.
//   Fixed cases (GL=only ONLY='^(clouds|warp6$)', two runs): clouds6
//     0.44-0.46, clouds6_s12 0.48-0.50, clouds6_add 0.55-0.58, clouds6_half
//     0.33-0.34, clouds2_w 0.29 (warp6 beside them 0.41-0.50). With N=40
//     SEED=5: median 0.41, p90 0.77, max 0.87 (an outline: no GL layer).
// The mist program, recorded 2026-12-12 (4 vCPU container shared with two
// other builds, load 4.0-4.7, headless Chrome on SwiftShader):
//   PROGRAM_EVALS.mist from interleaved draw timings (median of 7 and 9,
//     three runs) against warp at 1920x1080: warp 85-88 ms at 12
//     evaluations, 204-215 ms at 27 (about 8 ms an evaluation); a bank over
//     the whole canvas, its floor at the top (every pixel whole bank, no
//     early return): 73-78 ms at 1 octave, 91-101 at 3, 123-124 at 6, and
//     33-36 ms where every pixel is above its reach (the draw's overhead):
//     about 1.25 evaluations per octave and 3.6 fixed, set to 1.5 and 5.
//   Fixed cases (GL=only ONLY='^(mist|warp6$)'): mist6 0.49, mist6_s12
//     0.54, mist6_thick 0.52, mist6_add 0.55, mist6_half 0.42, mist2_w 0.31
//     (warp6 beside them 0.44). The random samples in the same run: median
//     0.35, p90 0.74, max 1.05 (a pattern and an outline: no GL layer).
// The aurora program, recorded 2026-12-12 (4 vCPU container, load 0.9-1.5,
// headless Chrome on SwiftShader):
//   PROGRAM_EVALS.aurora from interleaved draw timings (median of 9, three
//     runs) against warp at 1920x1080: warp 80-82 ms at 12 evaluations, 200
//     at 27 (about 7.9 ms an evaluation); three curtains over the whole
//     canvas, no pixel returning early (hem at the bottom, height 600):
//     81 ms at 1 curtain, 128-129 at 2, 174-176 at 3, 39-40 ms where every
//     pixel returns early (the draw's overhead): about 5.9 evaluations a
//     curtain and nothing fixed past the overhead, set to 7 and 1.
//   Fixed cases (GL=only ONLY='^(aurora|warp6$)' N=0): aurora3 0.58,
//     aurora3_s12 0.54, aurora1 0.63, aurora3_half 0.38, aurora2_w 0.31
//     (warp6 beside them 0.47).
// The nebula program, recorded 2026-12-12 (4 vCPU container, load about
// 2.5, headless Chrome on SwiftShader):
//   PROGRAM_EVALS.nebula from interleaved draw timings (median of 9) against
//     warp at 1920x1080: warp 81-83 ms at 12 evaluations, 200-209 at 27
//     (about 8.0 ms an evaluation); 28 ms for an empty nebula (the draw's
//     overhead); stars over the whole canvas 98-100 ms at starSize 0.8 and
//     123-124 at 1.5 (8.9 and 12 evaluations); the moon 36 ms (1); the glow
//     over the whole canvas 80 ms at 1 octave and 201 at 6 (3.5 fixed, 3.0
//     an octave). Set to stars 7.5 + 4.5 starSize, moon 1.5, glow 4 + 3.4
//     an octave, 0.5 fixed.
//   Fixed cases (GL=only ONLY='^(nebula|warp6$)' N=0): nebula_glow 0.51-0.59,
//     nebula_stars 0.50-0.53, nebula_mid 0.37-0.39, nebula_half 0.54-0.64,
//     nebula_w 0.30 (warp6 beside them 0.52-0.61).
// The caustics program, recorded 2026-12-12 (4 vCPU container, load about
// 3.5, headless Chrome on SwiftShader):
//   PROGRAM_EVALS.caustics from interleaved draw timings (median of 9, three
//     runs) against warp at 1920x1080: warp 82-83 ms at 12 evaluations,
//     203-205 at 27 (about 8.1 ms an evaluation); over the whole canvas one
//     net 202-207 ms, two 345-354 (21.6 evaluations past the 28 ms
//     overhead, 18.2 a net more), dispersion 7-11 ms more, the swell 13-14
//     ms at 1 octave and 67-71 at 6, cells 40 the same as 12. Set to 4
//     fixed, 18 a net, 1.5 an octave.
//   Fixed cases (GL=only ONLY='^(caustics|warp6$|nebula_glow)' N=0):
//     caustics_n1 0.58-0.59, caustics_n2 0.56-0.59, caustics_w 0.55-0.62,
//     caustics_half 0.53-0.56, caustics_band 0.36-0.39 (warp6 beside them
//     0.45, nebula_glow 0.46-0.48).
// rooftop (2026-12-01, 4 vCPU container, blobs8 626-753 ms raw):
// ONLY='^rooftop|^blobs8' TYPES=rooftop N=40 SEED=8 and SEED=9: random max
// 0.39 and 0.50 (median 0.20); rooftop_max 0.14-0.16, rooftop_left
// 0.13-0.21, rooftop_max_w2 0.40-0.43, rooftop4 0.23-0.24.
// What the fit changed, worst offender first: the earlier model costed only
// blurs (pattern masks, sun bands, mist gradients and glows were free); then
// aurora rays overlap (costed by their own area, not the curtain's box: 1.42
// first measured), a drop shadow costs 2.4 blurs over its input's box (7
// nested shadows measured 168 ms each), a texture's noise ignores its clip,
// and inverted halftones fill every cell (1.05). The NNLS cross-check fits
// lower coefficients than COST everywhere (base 0.09, gradient 0.06, pattern
// 0.07, mask 0.11, blur 0.15 of a pass per canvas, ...): COST is a bound, not
// a mean. The 20 highest ratios (CONFIRM) are re-measured between two fresh
// references, against load spikes (an earlier run read one sample at 174 ms,
// then 55).
// Star trails (stars.trails, 2026-12-01; 8 vCPU box, load under 2, headless
// Chromium, blobs8 574-628 ms): with strokes up to 2.5 px wide, 600 long
// arcs measured 251 ms (1.08-1.19 against the first model), while the same
// arcs under 1 px drew in 70-90 ms: Chromium draws a stroke of at most a
// device pixel as a hairline. Trails are now capped under 1 px and priced
// as a setup plus a share per px of arc length. Fixed cases trails_far
// 0.52, trails_ring 0.34, trails_x3 0.70, trails_w 0.57, trails_thin 0.70,
// observatory24 0.13; 16 single-layer probes (size 0.4-4, trails 0.1-1,
// pole off and on the canvas, a short band, 300 stars) 0.36-0.81.
// N=80 SEED=21: median 0.21, p90 0.51, max 1.10 (24 dunes, 37 ms raw).
// Rework (tiers, tints, the pole on the canvas, the larger observatory; the
// same day and box): trails_far 0.52, trails_ring 0.35, trails_x3 0.58,
// trails_w 0.59, trails_thin 0.36, observatory24 0.34, observatory_scene
// 0.28; the 16 probes 0.31-0.77; N=80 SEED=22: median 0.23, p90 0.57, max
// 1.04 (2 outline layers).

const URL_ = process.argv[2] ?? "http://localhost:5423/"
const N = Number(process.env.N ?? 300)
const SEED = Number(process.env.SEED ?? 1)
const RATIO_MAX = Number(process.env.RATIO_MAX ?? 1.25)
// GL=only: random specs that each hold one to LIMITS.gl GL layers (spliced into
// a random stack), for calibrating the GL terms.
const GL_ONLY = process.env.GL === "only"
// GL=framing: a joint random search over a terrain's framing (camera
// height, depth, fov, horizon, plains, style, scale) at 8 ridged octaves,
// each at a random detail and an amp drawn uniformly up to the largest the
// budget accepts there.
const GL_FRAMING = process.env.GL === "framing"
// STYLE=only: random specs that each hold one or two of the flat, line-art
// and filter layers (fill, emblem, linework, duotone, pixelate, outline),
// for calibrating their terms.
const STYLE_ONLY = process.env.STYLE === "only"
const STYLE_TYPES = ["fill", "emblem", "linework", "duotone", "pixelate", "outline"]
// CHAIN=only: random specs that each carry a style chain (src/wallpaper/chain/)
// over a random stack, for calibrating COST.styleBase and COST.styleTap. The
// chains draw from every registered stage (lab.describeCatalog().styleChain:
// the shipped stages and the fixture stages, tests/chain/fixture-stages.ts),
// except one that reads the G-buffer, with params from each stage's ranges.
// The fixture stages are registered in the page in every mode (the fixed
// chain cases below use them); no shipped scene can name them. A stage's own
// `fuzz` chains (StageDef.fuzz) join the fixed cases as `<type>:<name>`.
const CHAIN_ONLY = process.env.CHAIN === "only" || process.env.CHAIN === "ids"
// CHAIN=ids: the same, each chain also reading the G-buffer (a stage scoped
// to layers, or the idedge fixture), for calibrating COST.gbuffer.
const CHAIN_IDS = process.env.CHAIN === "ids"
// GL=light: the same search under golden and blue hours (the shadow bake's
// march and the lit shader), with the sun anywhere.
const GL_LIGHT = process.env.GL === "light"
// GL=shapes: the same search over dunes, mesas and snowfield, each shape
// param at an extreme or anywhere, under any hour.
const GL_SHAPES = process.env.GL === "shapes"
// GL=scene3d: random valid scene3d graphs (a set, a camera framing the
// desk, up to 24 props at random params, any light), each alone or under a
// few SVG layers, for calibrating the scene3d terms (COST.scene3dPixel,
// scene3dShadow, tri, aoPair).
const GL_SCENE3D = process.env.GL === "scene3d"
// TYPES=skyline,sky (or bridge,sky): random stacks draw only these primitives
// (water is spliced in as always), for calibrating one primitive's terms.
const TYPES = (process.env.TYPES ?? "").split(",").filter(Boolean)
// GL=cap: scenes with two and three GL layers, past LIMITS.gl (each layer
// validated alone, so the cap does not refuse them), at 1080p and 4K: the
// raster ratio, the browser's peak resident memory while drawing and
// rasterizing them, and whether two renders give the same pixels. It
// measures whether the cap can rise; it changes nothing. CAP_RUNS (default
// 3) is how many times each case is measured.
const GL_CAP = process.env.GL === "cap"

const rep = (n, f) => Array.from({ length: n }, (_, i) => f(i))
// scene3d rooms the fixed cases share: a desk under a window, a near
// camera (Side B's), and a wide one that frames a long desk.
const S3D_ROOM = {
  camera: { kind: "perspective", fov: 32, eye: [0.6, 1.3, 1.6], look: [-0.3, 1, -0.7] },
  set: { desk: { x: -0.3, z: -0.5, w: 3, d: 1 }, wall: { z: -1 }, floor: {}, window: { x: -0.45, y: 1.18, w: 1.05, h: 0.72, mullions: [2, 0] } },
}
const S3D_WIDE = {
  camera: { kind: "perspective", fov: 40, eye: [0, 2.2, 3.4], look: [0, 0.7, -0.3] },
  set: { desk: { w: 4, d: 1.6, z: -0.3 }, wall: { z: -1.4 }, floor: {}, window: { w: 2.4, h: 1.1, y: 1.6, mullions: [3, 1] } },
}
const W = { type: "water", y: 0.3, mirror: 1, ripple: 2 }
const blob = (x) => ({ type: "blob", x, y: 0.5, rx: 2400, ry: 2400, blur: 300 })
const REFERENCE = { version: 1, layers: rep(8, (i) => blob(i / 8)) }

// The reviewer's specs (B-2b), and the earlier worst cases, as fixed cases.
const FIXED = {
  pattern22_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })), W, W] },
  pattern22_nofade_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "none" })), W, W] },
  pattern22_step120_w2: { version: 1, layers: [...rep(22, () => ({ type: "pattern", kind: "dots", step: 120, size: 1, opacity: 0.3, fade: "center" })), W, W] },
  pattern24: { version: 1, layers: rep(24, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })) },
  pattern24_nofade: { version: 1, layers: rep(24, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "none" })) },
  sun22_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "sun", x: i / 22, y: 0.5, r: 600, halo: 6, bands: 14, halftone: "accent" })), W, W] },
  sun22_nohalf_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "sun", x: i / 22, y: 0.5, r: 600, halo: 6, bands: 14 })), W, W] },
  sun24: { version: 1, layers: rep(24, (i) => ({ type: "sun", x: i / 24, y: 0.5, r: 600, halo: 6, bands: 14, halftone: "accent" })) },
  ridges22_w2: { version: 1, layers: [...rep(22, () => ({ type: "ridges", count: 8, amp: 500, mist: 1, roughness: 1, top: 0.1, bottom: 1 })), W, W] },
  glow22_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "glow", x: i / 22, y: 0.5, rx: 2400, ry: 2400, opacity: 0.3 })), W, W] },
  mix22_w2: {
    version: 1,
    layers: [
      ...rep(7, (i) => ({ type: "pattern", kind: "hatch", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })),
      ...rep(8, (i) => ({ type: "sun", x: i / 8, y: 0.5, r: 600, halo: 6, bands: 14, halftone: "accent" })),
      ...rep(7, () => ({ type: "ridges", count: 8, amp: 500, mist: 1, roughness: 1, top: 0.1, bottom: 1 })),
      W,
      W,
    ],
  },
  textures8: { version: 1, layers: rep(8, () => ({ type: "texture", scale: 0.9, stretch: 10, opacity: 0.5 })) },
  textures3_w_t: { version: 1, layers: [...rep(3, () => ({ type: "texture", scale: 0.9, opacity: 0.5 })), W, { type: "texture", scale: 0.9, opacity: 0.5 }] },
  ridges_shadow7: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, mist: 1, top: 0.1, bottom: 1 }, ...rep(7, () => ({ type: "shadowed", blur: 60, dy: 80, opacity: 1 }))] },
  halftone6_blobs7: { version: 1, layers: [{ type: "halftone", step: 6, dot: 40, reach: 2600 }, ...rep(7, (i) => blob(i / 7))] },
  columns8: { version: 1, layers: rep(8, () => ({ type: "columns", from: -0.5, to: 1.5, top: -0.5, bottom: 1.5, count: 40, blur: 60, opacity: 0.4 })) },
  aurora8: { version: 1, layers: rep(8, () => ({ type: "aurora", from: -0.5, to: 1.5, y: "horizon", wave: 300, height: 900, rays: 260 })) },
  halftone8_w2: { version: 1, layers: [{ type: "halftone", step: 8, dot: 40, reach: 2600 }, W, W] },
  rings22_w2: { version: 1, layers: [...rep(22, () => ({ type: "rings", r: 1600, step: 2, count: 40, width: 20, opacity: 1 })), W, W] },
  mix_tex_shadow_w2: { version: 1, layers: [{ type: "texture", opacity: 0.5 }, { type: "shadowed", blur: 60 }, W, { type: "texture", below: 0.5 }, W] },
  blobs9: { version: 1, layers: rep(9, (i) => blob(i / 9)) },
  blobs12_w2: { version: 1, layers: [...rep(12, (i) => blob(i / 12)), W, W] },
  // WebGL layers at their most expensive params, alone, paired, and under the rest of the budget.
  warp6: { version: 1, layers: [{ type: "shader", program: "warp", octaves: 6 }] },
  contours6: { version: 1, layers: [{ type: "shader", program: "contours", octaves: 6, lines: 80, lineWidth: 6 }] },
  mesh6: { version: 1, layers: [{ type: "shader", program: "mesh", octaves: 6, colors: ["bg", "accent", "glow", "paper", "sky-top"] }] },
  terrain400_8: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, facets: true }] },
  terrain400_wire: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, style: "wireframe", grid: 0.2, lineWidth: 4 }] },
  terrain400_low: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, height: 0.1, fov: 100, horizon: 0.05, depth: 200, amp: 40 }] },
  // The review's framings (a narrow, low camera over far, unflattened land):
  // the overdraw that terrainFraming prices.
  terrain_far_narrow: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_h4: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 4, fov: 20, horizon: 0.2, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_facets: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 30, horizon: 0.3, depth: 200, plains: 0, valley: 0, facets: true }] },
  terrain_far_contour: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0, style: "contour", grid: 0.2 }] },
  terrain_far_oct1: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 1, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_300: { version: 1, layers: [{ type: "terrain3d", detail: 300, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_wire_300: { version: 1, layers: [{ type: "terrain3d", detail: 300, octaves: 4, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0, style: "wireframe", grid: 0.2, lineWidth: 4 }] },
  terrain_far_100: { version: 1, layers: [{ type: "terrain3d", detail: 100, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  // The re-review's low camera over steep land (the framing discounts inverted there).
  terrain_low_steep: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 25, fov: 20, horizon: 1.5, plains: 1, scale: 2, amp: 7.3 }] },
  terrain_low_steep_f100: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 25, fov: 100, horizon: 1.5, plains: 0, scale: 2, amp: 7.3 }] },
  terrain_low_steep_d50: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 50, fov: 20, horizon: 1.5, plains: 0, scale: 2, amp: 3.3 }] },
  terrain_low_steep_150: { version: 1, layers: [{ type: "terrain3d", detail: 150, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 25, fov: 20, horizon: 1.5, plains: 1, scale: 2, amp: 7.3 }] },
  // The third review's: moderate steepness at the highest detail the budget
  // allows with a low camera (priced 8.50; measured 1.00-1.18 over 7 runs at
  // load 2.3-3.4, the horizon 0.3 variant 1.02-1.05).
  terrain_steep3_212: { version: 1, layers: [{ type: "terrain3d", octaves: 8, ridged: 1, valley: 0, scale: 8, amp: 20, detail: 212, height: 0.1, fov: 20, depth: 200, horizon: 0.5, plains: 0 }] },
  terrain_steep3_212_hz03: { version: 1, layers: [{ type: "terrain3d", octaves: 8, ridged: 1, valley: 0, scale: 8, amp: 20, detail: 212, height: 0.1, fov: 20, depth: 200, horizon: 0.3, plains: 0 }] },
  terrain_low_hz03_220: { version: 1, layers: [{ type: "terrain3d", detail: 220, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 200, fov: 20, horizon: 0.3, plains: 0, scale: 2, amp: 2 }] },
  // Golden and blue hours: the shadow bake at the highest detail the budget
  // allows, its longest marches (low land under a low sun, every step
  // taken) and the lit shader at its fullest (every light term and fog).
  terrain_golden_270: { version: 1, layers: [{ type: "terrain3d", detail: 270, octaves: 8, ridged: 1, hour: "golden" }] },
  terrain_blue_270: { version: 1, layers: [{ type: "terrain3d", detail: 270, octaves: 8, ridged: 1, hour: "blue", facets: true }] },
  terrain_golden_longsun: { version: 1, layers: [{ type: "terrain3d", detail: 285, octaves: 4, ridged: 0, amp: 0.5, azimuth: 90, elevation: 5, hour: "golden" }] },
  terrain_golden_longsun_far: { version: 1, layers: [{ type: "terrain3d", detail: 280, octaves: 4, ridged: 0, amp: 0.5, azimuth: 0, elevation: 45, depth: 200, plains: 0, hour: "golden" }] },
  terrain_golden_steep: { version: 1, layers: [{ type: "terrain3d", octaves: 8, ridged: 1, valley: 0, scale: 8, amp: 20, detail: 190, height: 0.1, fov: 20, depth: 200, horizon: 0.5, plains: 0, hour: "golden", elevation: 2 }] },
  terrain_golden_wire: { version: 1, layers: [{ type: "terrain3d", detail: 250, octaves: 8, ridged: 1, style: "wireframe", grid: 0.2, lineWidth: 4, hour: "golden", fogHeight: 1, fogSun: 1 }] },
  // terrain3d shapes at the highest detail the budget allows: dunes'
  // sharpest, shortest crests (steepness by wavelength), mesas' sheer
  // cliffs and capped plateaus under a low camera, a snowfield under a
  // long sun; and the three library shape scenes' terrains.
  terrain_dunes_sharp: { version: 1, layers: [{ type: "terrain3d", shape: "dunes", octaves: 8, wavelength: 2, crest: 1, amp: 3, detail: 285 }] },
  terrain_dunes_low: { version: 1, layers: [{ type: "terrain3d", shape: "dunes", octaves: 8, wavelength: 4, crest: 1, amp: 4, height: 0.1, fov: 20, depth: 200, horizon: 0.5, plains: 0, valley: 0, detail: 330 }] },
  terrain_dunes_golden: { version: 1, layers: [{ type: "terrain3d", shape: "dunes", octaves: 8, wavelength: 6, amp: 3, hour: "golden", elevation: 3, azimuth: 90, detail: 280 }] },
  terrain_mesas_cliffs: { version: 1, layers: [{ type: "terrain3d", shape: "mesas", octaves: 8, ridged: 1, terraces: 12, ledge: 0.05, cap: 0.1, strata: 24, hour: "golden", detail: 240 }] },
  terrain_mesas_low: { version: 1, layers: [{ type: "terrain3d", shape: "mesas", octaves: 8, ridged: 1, valley: 0, scale: 8, amp: 12, height: 0.1, fov: 20, depth: 200, horizon: 0.5, plains: 0, terraces: 12, ledge: 0.05, cap: 0.2, detail: 210 }] },
  terrain_mesas_flat_steep: { version: 1, layers: [{ type: "terrain3d", shape: "mesas", octaves: 8, ridged: 1, valley: 0, scale: 2, amp: 2, height: 0.1, depth: 25, fov: 20, horizon: 1.5, plains: 1, terraces: 12, ledge: 0.05, cap: 0.1, strata: 24, detail: 260 }] },
  terrain_snow_golden: { version: 1, layers: [{ type: "terrain3d", shape: "snowfield", octaves: 8, amp: 4, hour: "golden", elevation: 3, detail: 280 }] },
  terrain_snow_low: { version: 1, layers: [{ type: "terrain3d", shape: "snowfield", octaves: 8, amp: 8, scale: 8, height: 0.1, fov: 20, depth: 200, horizon: 0.5, plains: 0, valley: 0, hour: "blue", detail: 255 }] },
  scene_dune_sea: JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "../src/scenes/dune-sea.scene.json"), "utf8")),
  scene_mesa_dusk: JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "../src/scenes/mesa-dusk.scene.json"), "utf8")),
  scene_snowfield: JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "../src/scenes/snowfield.scene.json"), "utf8")),
  // rain: over the whole canvas at its densest and largest with every streak
  // (its per-pixel work does not depend on density or size: every pixel
  // tests its 3x3 cells in both layers), at its defaults, in a band, and the
  // library's Night desk (rain clipped to the window, under a scene3d layer).
  rain_max: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "rain", density: 1, size: 2.5, streaks: 48 }] },
  rain_small48: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "rain", density: 1, size: 0.4, streaks: 48 }] },
  rain_default: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "rain" }] },
  rain_band: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "rain", top: 0.2, bottom: 0.6, left: 0.5, right: 0.95, streaks: 48 }] },
  rain_terrain: { version: 1, layers: [{ type: "terrain3d", detail: 300, octaves: 5 }, { type: "shader", program: "rain", density: 1, streaks: 48 }] },
  // The groove sun at its largest and finest (scissored to the disc's box), two of them, and one under blobs.
  grooves600: { version: 1, keepClear: { bar: false }, layers: [{ type: "shader", program: "grooves", r: 600, tilt: 0, grooves: 160, tracks: 6, labelR: 0.5, sheen: 1 }] },
  grooves600_x2: { version: 1, keepClear: { bar: false }, layers: [{ type: "shader", program: "grooves", r: 600, tilt: 0, grooves: 160, tracks: 6, sheen: 1 }, { type: "shader", program: "grooves", x: 0.3, r: 600, tilt: 0, grooves: 8, tracks: 0, sheen: 0 }] },
  grooves300: { version: 1, keepClear: { bar: false }, layers: [{ type: "shader", program: "grooves", r: 300, tilt: 0.1, grooves: 60, tracks: 4 }] },
  grooves120: { version: 1, keepClear: { bar: false }, layers: [{ type: "shader", program: "grooves", r: 120, tilt: 0.6, grooves: 160, tracks: 6 }] },
  grooves600_blobs: { version: 1, keepClear: { bar: false }, layers: [{ type: "shader", program: "grooves", r: 600, tilt: 0, grooves: 160, tracks: 6 }, blob(0.2), blob(0.5), blob(0.8), blob(0.4), blob(0.6)] },
  mesh6_terrain: { version: 1, layers: [{ type: "shader", program: "mesh", octaves: 1 }, { type: "terrain3d", detail: 300, octaves: 5 }] },
  shader2_w2: { version: 1, layers: [{ type: "shader", program: "mesh", octaves: 1 }, { type: "shader", program: "mesh", octaves: 1, opacity: 0.5 }, W, W] },
  // Filter layers (duotone, pixelate, outline: each wraps everything below
  // it) at their costliest params, alone, stacked to the limit, over the
  // rest of the budget and under mirrors; and the flat and line-art layers.
  duotone4: { version: 1, layers: [{ type: "sky" }, { type: "duotone", colors: ["ground", "mid", "glow", "sun"], amount: 0.5 }] },
  duotone3: { version: 1, layers: [{ type: "sky" }, ...rep(3, () => ({ type: "duotone", colors: ["ground", "mid", "glow", "sun"], amount: 0.5 }))] },
  pixelate4: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 1, dither: 1, colors: ["ground", "near", "mid", "far", "haze", "horizon", "glow", "sun"] }] },
  pixelate96: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 96, smooth: 1, dither: 1 }] },
  pixelate4_nosmooth: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 0, dither: 1 }] },
  pixelate4_color: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 1, mode: "color" }] },
  pixelate3: { version: 1, layers: [{ type: "sky" }, ...rep(3, (i) => ({ type: "pixelate", cell: [4, 23, 96][i], smooth: 1, dither: 1 }))] },
  outline12: { version: 1, layers: [{ type: "sky" }, { type: "ridges", count: 8 }, { type: "outline", weight: 12, threshold: 0.01 }] },
  outline2: { version: 1, layers: [{ type: "sky" }, { type: "ridges", count: 8 }, { type: "outline", weight: 2, ground: "none" }] },
  outline3_12: { version: 1, layers: [{ type: "sky" }, ...rep(3, () => ({ type: "outline", weight: 12, threshold: 0.01 }))] },
  wraps3_w2: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 1, dither: 1 }, W, { type: "outline", weight: 12 }, { type: "duotone", amount: 0.5 }, W] },
  pixelate_blobs: { version: 1, layers: [blob(0.2), blob(0.8), { type: "pixelate", cell: 4, smooth: 1, dither: 1 }, blob(0.4)] },
  wraps3: { version: 1, layers: [{ type: "sky" }, { type: "duotone", amount: 0.5 }, { type: "pixelate", cell: 4, smooth: 0, dither: 1 }, { type: "outline", weight: 2 }] },
  pixelate_w: { version: 1, layers: [{ type: "sky" }, { type: "ridges", count: 8 }, { type: "pixelate", cell: 4, smooth: 1, dither: 1 }, W] },
  linework3_hatch12: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(3, () => ({ type: "linework", ground: "bg", hatch: 12, spacing: 3, width: 8 }))] },
  linework5_hatch12_w5: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(5, () => ({ type: "linework", ground: "none", hatch: 12, spacing: 3, width: 5 }))] },
  outline_terrain: { version: 1, layers: [{ type: "sky" }, { type: "terrain3d", detail: 220, octaves: 5 }, { type: "outline", weight: 12, threshold: 0.01 }] },
  emblem24: { version: 1, layers: rep(24, (i) => ({ type: "emblem", kind: ["planet", "sun", "peak", "arch", "wave", "tree", "sprout"][i % 7], x: (i % 6) / 6, y: 0.5, size: 600, shadow: "black", dx: 120, dy: 120 })) },
  fill24: { version: 1, layers: rep(24, () => ({ type: "fill", opacity: 0.5 })) },
  linework_hatch12: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "bg", hatch: 12, spacing: 3, width: 8 }))] },
  linework_w05: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "bg", hatch: 12, spacing: 3, width: 0.5 }))] },
  linework_w8_h0: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "bg", hatch: 0, width: 8 }))] },
  linework_nognd: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "none", hatch: 12, spacing: 3, width: 8 }))] },
  emblem8: { version: 1, layers: rep(8, (i) => ({ type: "emblem", kind: ["planet", "sun", "peak", "arch", "wave", "tree", "sprout", "planet"][i], x: i / 8, y: 0.5, size: 600, shadow: "black", dx: 120, dy: 120 })) },
  terrain_blobs: { version: 1, layers: [{ type: "terrain3d", detail: 120, octaves: 3, ridged: 0 }, blob(0.2), blob(0.7), blob(0.5), W] },
  // Style chains (fixture stages) over a plain sky: the fixed part, merged
  // point-wise stages, convolution taps at their largest, a half-scale pass,
  // and a chain at the budget over blobs.
  style_invert: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "invert" }] },
  style_merged4: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "tint" }, { type: "invert", mix: 0.5 }, { type: "posterize" }, { type: "speckle" }] },
  style_blur16: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "boxblur", radius: 16 }] },
  style_blur16x2: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "boxblur", radius: 16 }, { type: "boxblur", radius: 16 }] },
  style_blur1x6: { version: 1, grain: 0, layers: [{ type: "sky" }], style: rep(6, () => ({ type: "boxblur", radius: 1 })) },
  style_halfsoft: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "halfsoft" }] },
  style_blobs4_blur16: { version: 1, grain: 0, layers: rep(4, (i) => blob(i / 4)), style: [{ type: "boxblur", radius: 16 }, { type: "speckle" }] },
  // The G-buffer (COST.gbuffer): a scope over a bare sky, dense solid layers drawn twice, a terrain's ID draw.
  gbuf_sky: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "invert", layers: "solid" }] },
  gbuf_forest8: { version: 1, grain: 0, layers: [{ type: "sky" }, ...rep(8, (i) => ({ type: "forest", on: "y", y: 0.5 + i * 0.06, min: 6, max: 40, density: 3 }))], style: [{ type: "idedge" }] },
  gbuf_ridges_water: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "sun", halo: 4, bands: 8 }, { type: "ridges", count: 8, mist: 1 }, { type: "water", mirror: 1 }, { type: "ridges", count: 8, top: 0.8 }], style: [{ type: "idedge" }] },
  gbuf_peaks12: { version: 1, grain: 0, layers: [{ type: "sky" }, ...rep(12, (i) => ({ type: "peak", x: i / 12, width: 2400 }))], style: [{ type: "invert", exceptLayers: "solid" }] },
  gbuf_terrain: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "terrain3d" }], style: [{ type: "idedge" }] },
  gbuf_terrain_steep: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "terrain3d", detail: 300, amp: 20, scale: 10 }], style: [{ type: "idprobe" }] },
  // scene3d: the library's Side B, and the registry at its heaviest (most
  // triangles, the densest AO clusters a valid spec allows), alone and
  // under the rest of the budget.
  scene3d_side_b: { version: 1, layers: [{ type: "sky" }, { type: "sun" }, { type: "scene3d", ...S3D_ROOM, nodes: [{ kind: "turntable", params: { labelArt: "strip" } }, { kind: "records", at: [-0.3, 0, 0.05], yaw: -110, params: { mode: "lean", count: 1 } }, { kind: "records", at: [-0.7, 0, -0.1], params: { mode: "stack", count: 4 } }], light: { bands: 4 } }] },
  scene3d_tt8_tight: { version: 1, layers: [{ type: "scene3d", ...S3D_WIDE, nodes: rep(8, (i) => ({ kind: "turntable", id: `t${i}`, at: [-0.9 + (i % 4) * 0.5, 0, -0.5 + Math.floor(i / 4) * 0.38] })) }] },
  scene3d_tt12: { version: 1, layers: [{ type: "scene3d", ...S3D_WIDE, nodes: rep(12, (i) => ({ kind: "turntable", id: `t${i}`, at: [-1.3 + (i % 6) * 0.52, 0, -0.5 + Math.floor(i / 6) * 0.38] })) }] },
  scene3d_tt24: { version: 1, layers: [{ type: "scene3d", ...S3D_WIDE, nodes: rep(24, (i) => ({ kind: "turntable", id: `t${i}`, at: [-1.4 + (i % 8) * 0.35, 0, -0.8 + Math.floor(i / 8) * 0.3] })) }] },
  scene3d_fan24x12: { version: 1, layers: [{ type: "scene3d", ...S3D_WIDE, nodes: rep(12, (i) => ({ kind: "records", id: `r${i}`, params: { mode: "fan", count: 24, spread: 1 }, at: [-1.3 + (i % 6) * 0.5, 0, -0.5 + Math.floor(i / 6) * 0.45] })) }] },
  scene3d_crate24x24: { version: 1, layers: [{ type: "scene3d", ...S3D_WIDE, nodes: rep(24, (i) => ({ kind: "records", id: `r${i}`, params: { mode: "crate", count: 24 }, at: [-1.4 + (i % 8) * 0.38, 0, -0.8 + Math.floor(i / 8) * 0.4] })) }] },
  scene3d_bigdesk: { version: 1, layers: [{ type: "scene3d", ...S3D_WIDE, set: { ...S3D_WIDE.set, desk: { w: 5, d: 2, z: -0.4, y: 0.75 } }, nodes: rep(6, (i) => ({ kind: "turntable", id: `t${i}`, at: [-1.3 + i * 0.5, 0, -0.3] })), light: { bands: 6, key: { softness: 1 } } }] },
  scene3d_blobs: { version: 1, layers: [{ type: "scene3d", ...S3D_ROOM, nodes: [{ kind: "turntable" }, { kind: "records", at: [-0.5, 0, 0], params: { mode: "crate", count: 24 } }] }, blob(0.2), blob(0.7), blob(0.5)] },
  // Star trails at their longest and widest, the pole off the canvas (long,
  // nearly straight arcs over the whole sky), on it (rings), and stacked to
  // the budget; then the same under a mirror.
  trails_far: { version: 1, layers: [{ type: "stars", count: 600, trails: 1, size: 4, top: 0, bottom: 1, calm: false, pole: [-0.5, -0.5] }] },
  trails_ring: { version: 1, layers: [{ type: "stars", count: 600, trails: 1, size: 4, top: 0, bottom: 1, calm: false, pole: [0.5, 0.5] }] },
  trails_x3: { version: 1, layers: rep(3, (i) => ({ type: "stars", count: 600, trails: 1, size: 4, top: 0, bottom: 1, calm: false, pole: [i / 2, -0.2] })) },
  trails_w: { version: 1, layers: [{ type: "stars", count: 600, trails: 1, size: 4, top: 0, bottom: 1, calm: false, pole: [0.5, -0.3] }, W] },
  trails_thin: { version: 1, layers: rep(3, () => ({ type: "stars", count: 600, trails: 0.3, size: 0.4, top: 0, bottom: 1, calm: false })) },
  // Observatories at the largest size, as many as the layer cap allows.
  observatory24: { version: 1, layers: rep(24, (i) => ({ type: "building", kind: "observatory", x: i / 24, on: "y", y: 0.9, size: 4, slit: 1 })) },
  // The library scene itself.
  observatory_scene: JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "../src/scenes/observatory.scene.json"), "utf8")),
  // skyline (places/skyline.ts): the most windows, the most towers, the
  // tallest land, alone, mirrored, stacked to the budget, and the harbor scene.
  skyline_max: { version: 1, layers: [{ type: "skyline", bands: 4, count: 120, height: 900, landmarkHeight: 1000, windows: 1, clusters: 0, roof: 1, mist: 1 }] },
  skyline_b4c8: { version: 1, layers: [{ type: "skyline", bands: 4, count: 8, height: 900, landmarkHeight: 1000, windows: 1, clusters: 0, roof: 1, mist: 1 }] },
  skyline_max_w: { version: 1, layers: [{ type: "skyline", bands: 4, count: 120, height: 900, landmarkHeight: 1000, windows: 1, clusters: 0, roof: 1, mist: 1 }, W] },
  skyline_max_w2: { version: 1, layers: [{ type: "skyline", bands: 4, count: 120, height: 900, landmarkHeight: 1000, windows: 1, clusters: 0, roof: 1, mist: 1 }, W, W] },
  skyline3: { version: 1, layers: rep(3, (i) => ({ type: "skyline", bands: 4, count: 120, height: 900, landmarkHeight: 1000, windows: 1, clusters: 0, roof: 1, mist: 1, base: 0.6 + i * 0.2 })) },
  ...Object.fromEntries(["rain", "desert", "riverside", "alpine"].map((a) => [`skyline_${a}_max`, { version: 1, layers: [{ type: "skyline", archetype: a, bands: 4, count: 120, height: 900, landmarkHeight: 1000, windows: 1, clusters: 0, roof: 1, mist: 1 }] }])),
  skyline_rain_w: { version: 1, layers: [{ type: "skyline", archetype: "rain", windows: 1, clusters: 0, roof: 1 }, W] },
  skyline_harbor: {
    version: 1,
    horizon: 0.7,
    layers: [
      { type: "sky" },
      { type: "stars", count: 90, top: "bar", bottom: 0.3 },
      { type: "glow", x: "focus", y: "horizon", rx: 1000, ry: 380, opacity: 0.4 },
      { type: "sun", x: { at: "focus", d: 0.07 }, y: { at: "horizon", d: -0.11 }, r: 130, halo: 2.2 },
      { type: "skyline", bands: 3, count: 34, height: 340, landmarkHeight: 500 },
      { type: "water", y: "horizon", mirror: 0.5, ripple: 7 },
    ],
  },
  // A shader drawn below the output size (the eval term times resolution
  // squared; the bitmap's fixed part stays), and the add blend's group.
  warp6_half: { version: 1, layers: [{ type: "shader", program: "warp", octaves: 6, resolution: 0.5 }] },
  warp6_quarter: { version: 1, layers: [{ type: "shader", program: "warp", octaves: 6, resolution: 0.25 }] },
  mesh1_quarter: { version: 1, layers: [{ type: "shader", program: "mesh", octaves: 1, resolution: 0.25 }] },
  warp6_add: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "warp", octaves: 6, blend: "add" }] },
  mesh1_add_quarter: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "mesh", octaves: 1, blend: "add", resolution: 0.25 }] },
  // Three GL layers at the budget: two shaders drawn small and a terrain.
  gl3_budget: {
    version: 1,
    layers: [
      { type: "shader", program: "warp", octaves: 6, resolution: 0.25, bottom: "horizon" },
      { type: "terrain3d", detail: 120, octaves: 5 },
      { type: "shader", program: "mesh", octaves: 2, resolution: 0.25, blend: "add", top: "bar", bottom: 0.5, opacity: 0.5 },
    ],
  },
  gl3_shaders: {
    version: 1,
    layers: [
      { type: "shader", program: "warp", octaves: 6, resolution: 0.5 },
      { type: "shader", program: "contours", octaves: 6, resolution: 0.25 },
      { type: "shader", program: "mesh", octaves: 3, resolution: 0.5, blend: "add" },
    ],
  },
  shader2_half_w2: { version: 1, layers: [{ type: "shader", program: "warp", octaves: 6, resolution: 0.5 }, { type: "shader", program: "contours", octaves: 6, resolution: 0.5, blend: "add" }, W, W] },
  // bridge (places/bridge.ts): the densest comb and lamp line, each kind,
  // mirrored twice, stacked, and a harbor scene.
  bridge_max: { version: 1, layers: [{ type: "bridge", span: 1200, towerHeight: 900, hangers: 200, lampStep: 6, glow: 1 }] },
  bridge_tight: { version: 1, layers: [{ type: "bridge", span: 40, towerHeight: 900, hangers: 200, lampStep: 6, glow: 1 }] },
  bridge_arch: { version: 1, layers: [{ type: "bridge", kind: "arch", span: 1800, towerHeight: 900, hangers: 200, lampStep: 6, glow: 1, x: 0.5 }] },
  bridge_viaduct: { version: 1, layers: [{ type: "bridge", kind: "viaduct", span: 40, deck: 0.3, lampStep: 6, glow: 1 }] },
  bridge_max_w2: { version: 1, layers: [{ type: "bridge", span: 1200, towerHeight: 900, hangers: 200, lampStep: 6, glow: 1 }, W, W] },
  // A viaduct takes no towerHeight or hangers (refused: it draws neither).
  bridge4_w: { version: 1, layers: [...rep(4, (i) => ({ type: "bridge", kind: ["suspension", "arch", "viaduct", "suspension"][i], deck: 0.3 + i * 0.15, span: 900, ...(i === 2 ? {} : { towerHeight: 900, hangers: 200 }), lampStep: 6, glow: 1 })), W] },
  // rooftop (places/rooftop.ts): the densest props, the halo at full, each edge, mirrored twice, stacked.
  rooftop_max: { version: 1, layers: [{ type: "rooftop", edge: "both", top: 0.55, reach: 1, props: 1, glow: 1, rim: "glow" }] },
  rooftop_left: { version: 1, layers: [{ type: "rooftop", edge: "left", top: 0.55, reach: 1, props: 1, glow: 1, rim: "glow" }] },
  rooftop_max_w2: { version: 1, layers: [{ type: "rooftop", edge: "both", top: 0.55, reach: 1, props: 1, glow: 1, rim: "glow" }, W, W] },
  rooftop4: { version: 1, layers: rep(4, (i) => ({ type: "rooftop", edge: ["left", "right", "both", "auto"][i], top: 0.55 + i * 0.1, reach: 1, props: 1, glow: 1, rim: "glow" })) },
  bridge_harbor: {
    version: 1,
    horizon: 0.7,
    layers: [
      { type: "sky" },
      { type: "stars", count: 90, top: "bar", bottom: 0.3 },
      { type: "glow", x: "focus", y: "horizon", rx: 1000, ry: 380, opacity: 0.4 },
      { type: "sun", x: { at: "focus", d: 0.07 }, y: { at: "horizon", d: -0.11 }, r: 130, halo: 2.2 },
      { type: "bridge", span: 820, towerHeight: 320, hangers: 70 },
      { type: "water", y: "horizon", mirror: 0.5, ripple: 7 },
    ],
  },
  // The sea at its most expensive: the highest horizon (the widest band),
  // six octaves none of which is fine enough to skip (scale 0.2), the
  // tightest lobe; then the widest, steepest waves, the add blend, and under
  // a mirror.
  sea6: { version: 1, horizon: 0.3, layers: [{ type: "sun", r: 60, y: { at: "horizon", d: -0.05 } }, { type: "shader", program: "sea", octaves: 6, scale: 0.2, shininess: 3000 }] },
  sea6_steep: { version: 1, horizon: 0.3, layers: [{ type: "sun", r: 60, y: { at: "horizon", d: -0.05 } }, { type: "shader", program: "sea", octaves: 6, scale: 12, swell: 3, stretch: 0.25, angle: 45 }] },
  sea6_add: { version: 1, horizon: 0.3, layers: [{ type: "sky" }, { type: "shader", program: "sea", octaves: 6, scale: 0.2, blend: "add" }] },
  sea2_w: { version: 1, horizon: 0.3, layers: [{ type: "shader", program: "sea", octaves: 2, scale: 0.2 }, W] },
  // Clouds at their most expensive: the lowest horizon (the widest band),
  // from the canvas's top (keepClear off), six octaves none of which is fine
  // enough to skip (scale 0.2), every pixel covered (no early return); then
  // the widest warp and cells, the add blend, half size, and under a mirror.
  clouds6: { version: 1, horizon: 0.95, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "sun", r: 60, y: { at: "horizon", d: -0.05 } }, { type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], octaves: 6, scale: 0.2, coverage: 1, top: 0, bottom: 1 }] },
  clouds6_s12: { version: 1, horizon: 0.95, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], octaves: 6, scale: 12, warp: 2, stretch: 0.25, angle: 45, coverage: 1, top: 0, bottom: 1 }] },
  clouds6_add: { version: 1, horizon: 0.95, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], octaves: 6, scale: 0.2, coverage: 1, top: 0, bottom: 1, blend: "add" }] },
  clouds6_half: { version: 1, horizon: 0.95, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], octaves: 6, scale: 0.2, coverage: 1, top: 0, bottom: 1, resolution: 0.5 }] },
  clouds2_w: { version: 1, horizon: 0.5, keepClear: { bar: false }, layers: [{ type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], octaves: 2, scale: 0.2, coverage: 1, top: 0, bottom: 0.5 }, W] },
  // Mist at its most expensive: over the whole canvas (keepClear off), its
  // floor at the top so every pixel is whole bank (no early return above
  // its reach), six octaves none fine enough to skip (scale 0.2); then the
  // widest warp and cells, the thickest and most ragged bank, the add blend,
  // half size, and under a mirror.
  mist6: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "sun", r: 60, y: { at: "horizon", d: -0.05 } }, { type: "shader", program: "mist", colors: ["far", "haze", "glow"], octaves: 6, scale: 0.2, floor: 0, top: 0, bottom: 1 }] },
  mist6_s12: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "mist", colors: ["far", "haze", "glow"], octaves: 6, scale: 12, warp: 2, stretch: 0.25, angle: 45, floor: 0, top: 0, bottom: 1 }] },
  mist6_thick: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "mist", colors: ["far", "haze", "glow"], octaves: 6, scale: 3, fog: 12, wisp: 2, rise: 400, floor: 1, top: 0, bottom: 1 }] },
  mist6_add: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "mist", colors: ["far", "haze", "glow"], octaves: 6, scale: 0.2, floor: 0, top: 0, bottom: 1, blend: "add" }] },
  mist6_half: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "mist", colors: ["far", "haze", "glow"], octaves: 6, scale: 0.2, floor: 0, top: 0, bottom: 1, resolution: 0.5 }] },
  mist2_w: { version: 1, horizon: 0.5, keepClear: { bar: false }, layers: [{ type: "shader", program: "mist", colors: ["far", "haze", "glow"], octaves: 2, scale: 0.2, floor: 0, top: 0, bottom: 0.5 }, W] },
  // Aurora at its most expensive: three curtains over the whole canvas
  // (keepClear off), the hem at the bottom and the tallest glow so no pixel
  // returns early, every fold and ray; then the widest folds, one curtain,
  // half size, and under a mirror. Always blend add.
  aurora3: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "stars" }, { type: "shader", program: "aurora", colors: ["green", "cyan", "magenta"], blend: "add", curtains: 3, hem: 1, height: 600, fold: 1, rays: 1, top: 0, bottom: 1 }] },
  aurora3_s12: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "aurora", colors: ["green", "cyan", "magenta"], blend: "add", curtains: 3, hem: 1, height: 600, fold: 1, rays: 1, scale: 12, top: 0, bottom: 1 }] },
  aurora1: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "aurora", colors: ["green", "cyan", "magenta"], blend: "add", curtains: 1, hem: 1, height: 600, fold: 1, rays: 1, top: 0, bottom: 1 }] },
  aurora3_half: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "aurora", colors: ["green", "cyan", "magenta"], blend: "add", curtains: 3, hem: 1, height: 600, fold: 1, rays: 1, top: 0, bottom: 1, resolution: 0.5 }] },
  aurora2_w: { version: 1, horizon: 0.5, keepClear: { bar: false }, layers: [{ type: "shader", program: "aurora", colors: ["green", "cyan", "magenta"], blend: "add", curtains: 2, hem: 0.5, height: 600, fold: 1, rays: 1, top: 0, bottom: 0.5 }, W] },
  nebula_glow: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "nebula", colors: ["black", "ground", "magenta", "blue", "white"], octaves: 6, reach: 900, warp: 2, stars: 0, moon: 160, moonY: 0.6, top: 0, bottom: 1 }] },
  nebula_stars: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "nebula", colors: ["black", "ground", "magenta", "blue", "white"], reach: 0, stars: 1, starSize: 1.5, bright: 0.5, moon: 160, moonY: 0.6, top: 0, bottom: 1 }] },
  nebula_mid: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "nebula", colors: ["black", "ground", "magenta", "blue", "white"], octaves: 4, reach: 220, warp: 1, stretch: 2.5, stars: 0.6, moon: 30, moonY: 0.3, top: 0, bottom: 1 }] },
  nebula_half: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "nebula", colors: ["black", "ground", "magenta", "blue", "white"], octaves: 6, reach: 900, warp: 2, stars: 1, starSize: 1.5, moon: 160, moonY: 0.6, top: 0, bottom: 1, resolution: 0.5 }] },
  nebula_w: { version: 1, horizon: 0.5, keepClear: { bar: false }, layers: [{ type: "shader", program: "nebula", colors: ["black", "ground", "magenta", "blue", "white"], octaves: 2, reach: 200, stars: 0.5, top: 0, bottom: 0.5 }, W] },
  // Caustics at their most expensive: one net over the whole canvas with
  // dispersion, two over half of it, one under a 4-octave swell, two under
  // a 6-octave swell at half resolution with the most cells, and Pool
  // light's band.
  caustics_n1: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "caustics", colors: ["black", "cyan", "white"], nets: 1, warp: 0, dispersion: 1, top: 0, bottom: 1 }] },
  caustics_n2: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "caustics", colors: ["black", "cyan", "white"], nets: 2, warp: 0, dispersion: 1, top: 0.5, bottom: 1 }] },
  caustics_w: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "caustics", colors: ["black", "cyan", "white"], nets: 1, warp: 2, octaves: 4, dispersion: 1, top: 0, bottom: 1 }] },
  caustics_half: { version: 1, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "caustics", colors: ["black", "cyan", "white"], nets: 2, warp: 2, octaves: 6, cells: 40, dispersion: 1, top: 0, bottom: 1, resolution: 0.5 }] },
  caustics_band: { version: 1, horizon: 0.5, keepClear: { bar: false }, layers: [{ type: "sky" }, { type: "shader", program: "caustics", colors: ["black", "cyan", "white"], nets: 2, warp: 0.9, octaves: 3, stretch: 3, dispersion: 0.5, top: 0.51, feather: 200, bottom: 1.25, resolution: 0.5 }] },
}

// GL=cap: two GL layers against three (validated one layer at a time).
const CAP = {
  shaders2: [{ type: "sky" }, { type: "shader", program: "warp", octaves: 5, bottom: "horizon", feather: 160 }, { type: "ridges" }, { type: "shader", program: "mesh", octaves: 2, top: "horizon", opacity: 0.6 }],
  shaders3: [
    { type: "sky" },
    { type: "shader", program: "warp", octaves: 5, bottom: "horizon", feather: 160 },
    { type: "ridges" },
    { type: "shader", program: "mesh", octaves: 2, top: "horizon", opacity: 0.6 },
    { type: "shader", program: "warp", octaves: 4, top: "bar", bottom: 0.4, blend: "add", opacity: 0.5 },
  ],
  shaders3_half: [
    { type: "sky" },
    { type: "shader", program: "warp", octaves: 5, bottom: "horizon", feather: 160, resolution: 0.5 },
    { type: "ridges" },
    { type: "shader", program: "mesh", octaves: 2, top: "horizon", opacity: 0.6, resolution: 0.5 },
    { type: "shader", program: "warp", octaves: 4, top: "bar", bottom: 0.4, blend: "add", opacity: 0.5, resolution: 0.5 },
  ],
  mix2: [{ type: "sky" }, { type: "shader", program: "warp", octaves: 5, bottom: "horizon", feather: 160 }, { type: "terrain3d", detail: 220 }],
  mix3: [
    { type: "sky" },
    { type: "shader", program: "warp", octaves: 5, bottom: "horizon", feather: 160 },
    { type: "terrain3d", detail: 220 },
    { type: "shader", program: "warp", octaves: 4, top: 0.55, bottom: 0.8, feather: 80, opacity: 0.7, resolution: 0.5 },
  ],
}

/** Resident memory of a process's descendants (not itself), in MiB (Linux /proc). */
function treeRss(root) {
  const fs = require("fs")
  const kids = new Map()
  for (const d of fs.readdirSync("/proc")) {
    if (!/^\d+$/.test(d)) continue
    try {
      const stat = fs.readFileSync(`/proc/${d}/stat`, "utf8")
      const ppid = Number(stat.slice(stat.lastIndexOf(")") + 2).split(" ")[1])
      if (!kids.has(ppid)) kids.set(ppid, [])
      kids.get(ppid).push(Number(d))
    } catch {
      /* gone */
    }
  }
  let kb = 0
  const walk = (pid) => {
    try {
      const m = /VmRSS:\s+(\d+)/.exec(fs.readFileSync(`/proc/${pid}/status`, "utf8"))
      if (m && pid !== root) kb += Number(m[1])
    } catch {
      /* gone */
    }
    for (const k of kids.get(pid) ?? []) walk(k)
  }
  walk(root)
  return kb / 1024
}

// --- in the page --------------------------------------------------------------------

async function pageSetup() {
  const [S, K, R, P, G, J, PR] = await Promise.all([
    import("/src/wallpaper/spec.ts"),
    import("/src/wallpaper/catalog.ts"),
    import("/src/wallpaper/render.ts"),
    import("/src/wallpaper/palette.ts"),
    import("/src/wallpaper/gl/draw.ts"),
    import("/src/wallpaper/gl/jobs.ts"),
    import("/src/wallpaper/gl/scene3d/props/index.ts"),
  ])
  const [Y, F, Reg] = await Promise.all([import("/src/wallpaper/chain/run.ts"), import("/tests/chain/fixture-stages.ts"), import("/src/wallpaper/chain/registry.ts")])
  F.registerFixtureStages()
  // COST from spec.ts itself: a separate import of cost.ts can be a second
  // module instance under the dev server (after an edit), which the
  // validator would not read.
  const C = { COST: S.COST }
  const pal = P.derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
  const geo = R.defaultGeometry(1920, 1080)
  const canvas = document.createElement("canvas")
  canvas.width = 1920
  canvas.height = 1080
  const ctx = canvas.getContext("2d", { willReadFrequently: false })
  // One raster of a validated spec at `seed`: its GL layers' draws (timed,
  // each after its program compiled once), then decode, then time drawImage
  // plus a one-pixel readback (which forces the draw), then its style chain
  // (timed as the page times it, a pass's first compile left out).
  const once = async (spec, seed, size, hash) => {
    const full = { ...spec, seed }
    const w = size?.w ?? 1920
    const h = size?.h ?? 1080
    let r = R.renderSpec(full, pal, geo, size)
    let glMs = 0
    if (r.gl.jobs.length) {
      const bitmaps = new Map()
      for (const job of r.gl.jobs) {
        // A G-buffer's terrain ID bitmap (a chain that reads the G-buffer) draws apart, losslessly.
        const d = await G.drawJob(job)
        glMs += d.ms
        bitmaps.set(J.jobKey(job), d.url)
      }
      r = R.renderSpec(full, pal, geo, size, undefined, (job) => bitmaps.get(J.jobKey(job)) ?? null)
    }
    const img = new Image()
    img.src = R.svgDataUrl(r.svg)
    await img.decode()
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w
      canvas.height = h
    }
    ctx.clearRect(0, 0, w, h)
    const t = performance.now()
    ctx.drawImage(img, 0, 0)
    ctx.getImageData(0, 0, 1, 1)
    const svgMs = performance.now() - t
    // The G-buffer's ID image decodes off the clock (as the page decodes it); its draw is timed in styleCanvas.
    const ms = glMs + svgMs + (r.style ? Y.styleCanvas(canvas, r.style, await Y.idImage(r.style)).ms : 0)
    if (!hash) return ms
    const px = new Uint32Array(ctx.getImageData(0, 0, w, h).data.buffer)
    let a = 0x811c9dc5
    for (let i = 0; i < px.length; i++) a = Math.imul(a ^ px[i], 0x01000193) >>> 0
    return { ms, hash: a.toString(16) }
  }
  // The cost-term features: the score with one COST coefficient at 1, the rest 0.
  // The style terms come from the validator (rasterCost prices layers only).
  const keys = Object.keys(C.COST)
  const STYLE_KEYS = ["styleBase", "styleTap", "gbuffer"]
  const features = (spec) => {
    const saved = { ...C.COST }
    const out = {}
    try {
      for (const k of keys) {
        for (const j of keys) C.COST[j] = j === k ? 1 : 0
        out[k] = STYLE_KEYS.includes(k) ? (spec.style ? S.validateSpec(spec).raster : 0) : S.rasterCost(spec.layers)
      }
    } finally {
      Object.assign(C.COST, saved)
    }
    return out
  }
  window.__fuzz = {
    S,
    K,
    // Every registered stage's own fixed cases, each chain over a plain sky.
    stageCases: () => {
      const out = {}
      for (const d of Reg.allStages())
        for (const [name, style] of Object.entries(d.fuzz ?? {})) out[`${d.type}:${name}`] = { version: 1, grain: 0, layers: [{ type: "sky" }], style }
      return out
    },
    cost: { ...C.COST },
    roles: [...P.ROLES],
    props: Object.fromEntries(PR.PROPS.map((p) => [p.kind, p.params])),
    validate: (spec) => {
      const v = S.validateSpec(spec)
      return { ok: !!v.spec, raster: v.raster, errors: v.errors.slice(0, 3), spec: v.spec }
    },
    // GL=cap: layers normalized one at a time (the GL cap does not apply),
    // scored with the validator's own sum; one raster at `size`, hashed.
    capScene: (layers) => {
      const out = []
      for (const l of layers) {
        const v = S.validateSpec({ version: 1, seed: 1, layers: [l] })
        if (!v.spec) return { error: v.errors.join("; ") }
        out.push(v.spec.layers[0])
      }
      return { spec: { version: 1, seed: 1, grain: 0, horizon: 0.72, pin: {}, layers: out }, raster: Math.round(S.rasterCost(out) * 100) / 100 }
    },
    capOnce: (spec, size) => once(spec, spec.seed, size, true),
    measure: async (spec, runs = 3) => {
      const v = S.validateSpec(spec)
      const full = v.spec ?? spec
      const ms = []
      for (let k = 0; k < runs; k++) ms.push(await once(full, (spec.seed ?? 1) + 11 + k))
      ms.sort((a, b) => a - b)
      return { ok: !!v.spec, raster: v.raster, ms: ms[Math.floor(ms.length / 2)], all: ms.map(Math.round), features: features(full) }
    },
  }
}

// Random valid specs, generated in the page from the live catalog.
async function pageGenerate([n, seed, glOnly, framing, styleOnly, styleTypes, light, shapes, scene3d, only, chainOnly, chainIds]) {
  const { S, K, roles } = window.__fuzz
  let a = seed >>> 0
  const rnd = () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const pick = (xs) => xs[Math.floor(rnd() * xs.length)]
  // A param value: mostly an extreme (where costs peak), sometimes anywhere.
  const value = (def, extreme) => {
    const e = extreme ?? rnd() < 0.7
    switch (def.kind) {
      case "number":
      case "int": {
        if (def.steps) return pick(def.steps)
        let v = e ? (rnd() < 0.5 ? def.min : def.max) : def.min + rnd() * (def.max - def.min)
        if (def.kind === "int") v = Math.round(v)
        return v
      }
      case "enum":
        return pick(def.options)
      case "bool":
        return rnd() < 0.5
      case "color":
        return def.optional && rnd() < 0.3 ? "none" : pick(roles)
      case "point":
        return [value({ kind: "pos" }, e), value({ kind: "pos" }, e)]
      case "pos": {
        const r = rnd()
        if (r < 0.2) return pick(["focus", "horizon", "bar"])
        if (r < 0.3) return { at: pick(["focus", "horizon", "bar"]), d: Math.round((rnd() * 2 - 1) * 100) / 100 }
        if (e) return pick([-0.5, 0, 0.3, 0.5, 0.7, 1, 1.5])
        return Math.round((rnd() * 2 - 0.5) * 100) / 100
      }
      case "stops": {
        const k = def.min + Math.floor(rnd() * (def.max - def.min + 1))
        return rep(k, () => rnd())
          .sort((x, y) => x - y)
          .map((o) => [Math.round(o * 100) / 100, pick(roles)])
      }
      case "colors":
        return rep(def.min + Math.floor(rnd() * (def.max - def.min + 1)), () => pick(roles))
    }
  }
  function rep(n, f) {
    return Array.from({ length: n }, (_, i) => f(i))
  }
  const layer = (type, extreme) => {
    const prim = K.PRIMITIVE_BY_TYPE.get(type)
    const out = { type }
    // An object param (scene3d's camera, set, light, nodes) keeps its default here: GL=scene3d generates those.
    for (const [k, def] of Object.entries(prim.params)) if (def.kind !== "object" && rnd() < 0.9) out[k] = value(def, extreme)
    // A param gated on another (a shader program's own) only where it holds.
    for (const [k, def] of Object.entries(prim.params)) if (def.only && !(typeof out[def.only.param] === "string" ? def.only.is.includes(out[def.only.param]) : def.only.is.includes(prim.params[def.only.param].default))) delete out[k]
    return out
  }
  const types = K.CATALOG.map((p) => p.type).filter((t) => t !== "water" && (!only.length || only.includes(t)))
  const glTypes = K.CATALOG.filter((p) => p.gl).map((p) => p.type)
  const water = () => ({ type: "water", y: pick([0, 0.3, "horizon", 0.9]), mirror: rnd() < 0.85 ? 1 : 0, ripple: pick([2, 2, 9, 40]) })
  const valid = (layers) => S.validateSpec({ version: 1, seed: 1, layers }).spec !== null
  const out = []
  if (framing || light || shapes) {
    const valid1 = (l) => S.validateSpec({ version: 1, seed: 1, layers: [l] }).spec !== null
    while (out.length < n) {
      const l = {
        type: "terrain3d",
        octaves: 8,
        ridged: 1,
        valley: rnd() < 0.5 ? 0 : rnd(),
        height: pick([0.1, 0.1, 0.5, 2, 6, 20]),
        depth: pick([10, 25, 50, 100, 200]),
        fov: pick([20, 20, 40, 70, 100]),
        horizon: pick([-0.5, 0.05, 0.3, 0.5, 0.72, 0.95, 1.5, "horizon"]),
        plains: pick([0, 0, 0.5, 1]),
        style: pick(["solid", "solid", "wireframe", "contour"]),
        facets: rnd() < 0.3,
        grid: pick([0.2, 1.4, 10]),
        lineWidth: pick([1.2, 4]),
        scale: pick([2, 2, 4, 8, 14, 40]),
        detail: pick([100, 160, 220, 280, 340]),
        amp: 0,
      }
      if (light) {
        l.hour = pick(["golden", "blue"])
        l.azimuth = pick([-180, -90, -40, 0, 25, 90, 180])
        l.elevation = pick([0, 2, 5, 12, 30, 60, 90])
        if (rnd() < 0.5) l.fogHeight = pick([0, 1])
        if (rnd() < 0.3) l.keyLine = pick([0, 0.95])
      }
      if (shapes) {
        l.shape = pick(["dunes", "mesas", "snowfield"])
        const prim = K.PRIMITIVE_BY_TYPE.get("terrain3d")
        const own = { dunes: ["wind", "wavelength", "crest"], mesas: ["terraces", "ledge", "cap", "strata"], snowfield: ["wind"] }[l.shape]
        for (const k of own) if (rnd() < 0.8) l[k] = value(prim.params[k])
        const hour = pick(["day", "golden", "blue"])
        if (hour !== "day") {
          l.hour = hour
          l.azimuth = pick([-180, -90, -40, 0, 25, 90, 180])
          l.elevation = pick([0, 2, 5, 12, 30, 60, 90])
        }
      }
      while (!valid1(l) && l.detail > 40) l.detail -= 20
      if (!valid1(l)) continue
      // An amp drawn uniformly up to the largest the budget accepts at this detail.
      let lo = 0
      let hi = 40
      for (let k = 0; k < 16; k++) {
        const mid = (lo + hi) / 2
        if (valid1({ ...l, amp: mid })) lo = mid
        else hi = mid
      }
      l.amp = Math.floor(rnd() * lo * 100) / 100
      out.push({ version: 1, seed: 1 + Math.floor(rnd() * 1000), layers: [l] })
    }
    return out
  }
  if (chainOnly) {
    // A random stack trimmed to leave room, then a random chain of 1 to 6
    // registered stages sorted into class order (grain 0), its params
    // mostly at their extremes. A chain the validator refuses loses the
    // stage its first error names (a second print or noise stage, one out
    // of order by its params), else its last, until it validates.
    const pool = S.describeCatalog().styleChain.stages.filter((s) => !s.gbuffer)
    if (!pool.length) return out
    const limit = S.describeCatalog().styleChain.limits.styles
    let guard2 = 0
    while (out.length < n && guard2++ < n * 50) {
      let layers = rep(1 + Math.floor(rnd() * 8), () => layer(pick(types)))
      let tries = 0
      while (layers.length && !valid(layers) && tries++ < 40) layers.splice(Math.floor(rnd() * layers.length), 1)
      if (!layers.length) continue
      const picked = rep(1 + Math.floor(rnd() * limit), () => pick(pool))
      // Stable: equal classes keep their random order.
      picked.sort((x, y) => x.class.n - y.class.n)
      const style = picked.map((st) => {
        const entry = { type: st.type }
        for (const [p, def] of Object.entries(st.params)) entry[p] = value(def)
        if (rnd() < 0.3) entry.mix = Math.round(rnd() * 100) / 100
        if (rnd() < 0.2) entry.region = { top: pick([0, "bar", 0.3]), bottom: pick([0.6, 1, "horizon"]), feather: pick([0, 40]) }
        return entry
      })
      if (chainIds) {
        // Read the G-buffer: scope one stage, or add an outline from it at its class (3: after tone, before lens).
        if (style.length && rnd() < 0.5) {
          const k = Math.floor(rnd() * style.length)
          style[k] = { ...style[k], ...(rnd() < 0.5 ? { layers: "solid" } : { exceptLayers: "solid" }) }
        } else {
          const at = picked.findIndex((st) => st.class.n > 3)
          style.splice(at < 0 ? style.length : at, 0, { type: "idedge", width: Math.round(rnd() * 8 * 10) / 10 + 0.5 })
        }
      }
      let spec = { version: 1, seed: 1 + Math.floor(rnd() * 1000), grain: 0, layers, style }
      for (let v = S.validateSpec(spec); !v.spec && spec.style.length; v = S.validateSpec(spec)) {
        const at = v.errors.map((e) => /^style\[(\d+)\]/.exec(e)).find(Boolean)
        const drop = at ? Number(at[1]) : spec.style.length - 1
        spec = { ...spec, style: spec.style.filter((_, i) => i !== drop) }
      }
      while (spec.layers.length > 1 && !S.validateSpec(spec).spec) spec = { ...spec, layers: spec.layers.slice(1) }
      if (!spec.style.length || !S.validateSpec(spec).spec) continue
      if (chainIds && !spec.style.some((st) => st.layers || st.exceptLayers || st.type === "idedge")) continue
      out.push(spec)
    }
    return out
  }
  if (scene3d) {
    const P = window.__fuzz.props
    let guard3 = 0
    const propParams = (kind) => {
      const out = {}
      for (const [k, d] of Object.entries(P[kind])) if (rnd() < 0.8) out[k] = value(d, rnd() < 0.7)
      return out
    }
    while (out.length < n && guard3++ < n * 50) {
      const deskW = pick([1.2, 2, 3, 4, 5])
      const deskD = pick([0.5, 0.8, 1.2, 2])
      const wallZ = -deskD - pick([0, 0.1, 0.5])
      const set = { desk: { w: deskW, d: deskD, z: -deskD / 2, y: pick([0.6, 0.75, 0.9]), grain: rnd() }, wall: rnd() < 0.85 ? { z: wallZ } : null, floor: rnd() < 0.5 ? {} : null }
      if (set.wall && rnd() < 0.8) set.window = { x: (rnd() - 0.5) * deskW * 0.6, y: 1.1 + rnd() * 0.6, w: 0.5 + rnd() * 2, h: 0.4 + rnd() * 0.9, mullions: [Math.floor(rnd() * 7), Math.floor(rnd() * 7)], depth: 0.02 + rnd() * 0.38 }
      const far = 1.4 + rnd() * 2.6
      const camera =
        rnd() < 0.8
          ? { kind: "perspective", fov: pick([20, 32, 45, 60, 90]), eye: [(rnd() - 0.5) * 2, set.desk.y + 0.3 + rnd() * 1.4, far], look: [(rnd() - 0.5) * 0.6, set.desk.y + rnd() * 0.3, -deskD / 2] }
          : { kind: "ortho", azimuth: (rnd() - 0.5) * 120, elevation: pick([20, 35, 60, 90]), zoom: pick([0.3, 0.6, 1, 2]), look: [0, set.desk.y, -deskD / 2] }
      const count = pick([1, 2, 3, 6, 12, 24])
      const nodes = rep(count, (i) => {
        const kind = pick(Object.keys(P))
        return { kind, id: `n${i}`, at: [(rnd() - 0.5) * deskW * 0.9, 0, -rnd() * deskD], yaw: (rnd() - 0.5) * 360, scale: pick([0.7, 1, 1.3]), vary: rnd(), material: pick(["lit", "lit", "toon", "flat", "emissive"]), params: propParams(kind) }
      })
      const light = { key: { softness: rnd(), strength: 0.5 + rnd() }, bands: pick([0, 0, 3, 4, 6]), warmth: rnd(), ao: rnd(), fill: rnd() * 2 }
      if (rnd() < 0.3) light.lamp = { at: [(rnd() - 0.5) * 2, set.desk.y + 0.4, -0.2], reach: 0.3 + rnd() * 2 }
      let s3 = { type: "scene3d", camera, set, nodes, light }
      // Drop nodes until it validates (the bar band, the caps), from a random place.
      const under = rnd() < 0.5 ? [] : rep(1 + Math.floor(rnd() * 4), () => layer(pick(types.filter((t) => !glTypes.includes(t))), false))
      const ok = (l) => valid([...under, l])
      let tries = 0
      while (!ok(s3) && s3.nodes.length && tries++ < 40) s3 = { ...s3, nodes: s3.nodes.filter((_, i) => i !== Math.floor(rnd() * s3.nodes.length)) }
      if (!ok(s3)) continue
      out.push({ version: 1, seed: 1 + Math.floor(rnd() * 1000), layers: [...under, s3] })
    }
    return out
  }
  let guard = 0
  while (out.length < n && guard++ < n * 50) {
    const kind = rnd()
    let layers
    if (kind < 0.45) {
      // A random stack.
      layers = rep(1 + Math.floor(rnd() * 24), () => layer(pick(types)))
    } else {
      // One primitive at extreme params, stacked.
      const t = pick(types)
      const one = layer(t, true)
      layers = rep(1 + Math.floor(rnd() * 24), () => (rnd() < 0.7 ? { ...one } : layer(t, true)))
    }
    // GL=only: one to LIMITS.gl GL layers at extreme params, anywhere in the stack.
    if (glOnly) {
      layers = layers.filter((l) => !glTypes.includes(l.type)).slice(0, Math.floor(rnd() * 8))
      for (let g = 1 + Math.floor(rnd() * S.LIMITS.gl); g > 0; g--) layers.splice(Math.floor(rnd() * (layers.length + 1)), 0, layer(pick(glTypes), rnd() < 0.7))
    }
    // STYLE=only: one or two style layers anywhere in the stack (a linework after a land layer).
    if (styleOnly) {
      layers = layers.filter((l) => !styleTypes.includes(l.type)).slice(0, Math.floor(rnd() * 10))
      for (let g = rnd() < 0.5 ? 1 : 2; g > 0; g--) {
        const t = pick(styleTypes)
        if (t === "linework") layers.splice(0, 0, layer("ridges", rnd() < 0.7))
        layers.splice(t === "linework" ? 1 + Math.floor(rnd() * layers.length) : Math.floor(rnd() * (layers.length + 1)), 0, layer(t, rnd() < 0.7))
      }
    }
    // Splice in mirrors late, where they double the most.
    const mirrors = rnd() < 0.5 ? (rnd() < 0.5 ? 1 : 2) : 0
    for (let m = 0; m < mirrors; m++) layers.splice(Math.max(0, layers.length - Math.floor(rnd() * 3)), 0, water())
    // Trim to valid: drop layers that are not water first, from a random place.
    let tries = 0
    while (layers.length && !valid(layers) && tries++ < 60) {
      const i = Math.floor(rnd() * layers.length)
      if (layers[i].type === "water" && rnd() < 0.7) continue
      layers.splice(i, 1)
    }
    if (!layers.length || !valid(layers)) continue
    // Fill toward the budget with copies, so most samples sit near the limit.
    for (let k = 0; k < 30; k++) {
      const extra = { ...layers[Math.floor(rnd() * layers.length)] }
      if (extra.type === "water") continue
      const at = Math.floor(rnd() * (layers.length + 1))
      const next = [...layers.slice(0, at), extra, ...layers.slice(at)]
      if (valid(next)) layers = next
    }
    out.push({ version: 1, seed: 1 + Math.floor(rnd() * 1000), layers })
  }
  return out
}

// --- driver ---------------------------------------------------------------------

async function main() {
  const { chromium } = require("playwright")
  // The browser the SVG fit was recorded in (default flags). On a box with
  // no GPU its WebGL is SwiftShader, as the bake's: the renderer is printed.
  const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ["--no-sandbox"] })
  const page = await browser.newPage({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 })
  await page.goto(URL_)
  await page.waitForFunction(() => !!window.lab)
  await page.evaluate(pageSetup)
  const measure = (spec) => page.evaluate((s) => window.__fuzz.measure(s), spec)
  const refs = []
  const reference = async (at) => {
    const r = await measure(REFERENCE)
    refs.push({ at, ms: r.ms, raster: r.raster })
    return r
  }
  const perPass = (i) => {
    // The reference measured nearest in sample order.
    let best = refs[0]
    for (const r of refs) if (Math.abs(r.at - i) < Math.abs(best.at - i)) best = r
    return best.ms / best.raster
  }
  await reference(0)
  console.log("cost", JSON.stringify(await page.evaluate(() => window.__fuzz.cost)))
  console.log("reference blobs8", JSON.stringify(refs[0]))
  console.log(
    "webgl",
    await page.evaluate(() => {
      const gl = document.createElement("canvas").getContext("webgl2")
      const d = gl && gl.getExtension("WEBGL_debug_renderer_info")
      return gl ? gl.getParameter(d ? d.UNMASKED_RENDERER_WEBGL : gl.RENDERER) : "none"
    }),
  )

  if (GL_CAP) {
    await capRun(page, browser, measure)
    await browser.close()
    return
  }

  console.log("\nfixed cases:")
  const fixed = []
  // REPLAY=a.json,b.json (earlier OUT files): their 15 highest-ratio samples
  // become fixed cases too, re-scored by the current model.
  // ONLY=regex: run only the fixed cases whose name matches.
  const only = process.env.ONLY ? new RegExp(process.env.ONLY) : null
  const stageCases = await page.evaluate(() => window.__fuzz.stageCases())
  const cases = Object.fromEntries(Object.entries({ ...FIXED, ...stageCases }).filter(([k]) => !only || only.test(k)))
  for (const f of (process.env.REPLAY ?? "").split(",").filter(Boolean)) {
    const old = JSON.parse(require("fs").readFileSync(f, "utf8")).samples
    for (const s of [...old].sort((a, b) => b.ratio - a.ratio).slice(0, 15)) cases[`${require("path").basename(f, ".json")}#${s.i}`] = s.spec
  }
  for (const [name, spec] of Object.entries(cases)) {
    const v = await page.evaluate((s) => window.__fuzz.validate(s), spec)
    if (!v.ok) {
      console.log(`  ${name.padEnd(22)} refused  raster ${v.raster}`)
      fixed.push({ name, refused: true, raster: v.raster })
      continue
    }
    // Judged between two fresh references, back to back.
    const a = await measure(REFERENCE)
    const r = await measure(spec)
    const b = await measure(REFERENCE)
    const ratio = r.ms / r.raster / ((a.ms + b.ms) / 2 / a.raster)
    fixed.push({ name, refused: false, raster: r.raster, ms: r.ms, ratio })
    console.log(`  ${name.padEnd(22)} valid    raster ${r.raster}  raw ${Math.round(r.ms)} ms  ratio ${ratio.toFixed(2)}`)
  }

  if (N === 0) {
    const over = fixed.filter((f) => !f.refused && f.ratio > RATIO_MAX)
    console.log(over.length ? `\nFAIL: ${over.length} fixed cases over the bound` : "\nok: every fixed case within the bound or refused")
    await browser.close()
    process.exit(over.length ? 1 : 0)
  }
  const specs = await page.evaluate(pageGenerate, [N, SEED, GL_ONLY, GL_FRAMING, STYLE_ONLY, STYLE_TYPES, GL_LIGHT, GL_SHAPES, GL_SCENE3D, TYPES, CHAIN_ONLY, CHAIN_IDS])
  console.log(`\n${specs.length} random valid specs`)
  const samples = []
  for (let i = 0; i < specs.length; i++) {
    if (i > 0 && i % 25 === 0) await reference(i)
    const r = await measure(specs[i])
    samples.push({ i, spec: specs[i], raster: r.raster, ms: r.ms, all: r.all, features: r.features })
    if (i % 25 === 24) process.stdout.write(`  ${i + 1}/${specs.length}\n`)
  }
  await reference(specs.length)
  for (const s of samples) s.ratio = s.ms / s.raster / perPass(s.i)
  // A load spike from a concurrent build can land on one sample: re-measure
  // the CONFIRM highest ratios between two fresh references, back to back,
  // and judge those by that pair (the first ratio is kept as `first`).
  const CONFIRM = Number(process.env.CONFIRM ?? 20)
  for (const s of [...samples].sort((a, b) => b.ratio - a.ratio).slice(0, CONFIRM)) {
    const a = await measure(REFERENCE)
    const r = await measure(s.spec)
    const b = await measure(REFERENCE)
    s.first = s.ratio
    s.ms = r.ms
    s.ratio = r.ms / r.raster / ((a.ms + b.ms) / 2 / a.raster)
  }

  const refMs = refs.map((r) => Math.round(r.ms))
  console.log(`\nreference blobs8 raw ms over the run: ${refMs.join(", ")}`)
  const sorted = [...samples].sort((a, b) => b.ratio - a.ratio)
  const summary = (xs) => xs.map((s) => s.ratio)
  const q = (xs, p) => xs[Math.min(xs.length - 1, Math.floor(p * xs.length))]
  const rs = summary(sorted).reverse()
  console.log(`ratio (ms per pass / blobs8's): median ${q(rs, 0.5).toFixed(2)}, p90 ${q(rs, 0.9).toFixed(2)}, max ${rs[rs.length - 1].toFixed(2)} (bound ${RATIO_MAX})`)
  const slowest = [...samples].sort((a, b) => b.ms / perPass(b.i) - a.ms / perPass(a.i))[0]
  console.log(`slowest valid sample: ${Math.round(slowest.ms)} ms raw = ${(slowest.ms / perPass(slowest.i) / refs[0].raster).toFixed(2)}x blobs8 (raster ${slowest.raster})`)
  console.log("worst offenders (highest ratio):")
  for (const s of sorted.slice(0, 10)) {
    const types = {}
    for (const l of s.spec.layers) types[l.type] = (types[l.type] ?? 0) + 1
    for (const st of s.spec.style ?? []) types[`style:${st.type}`] = (types[`style:${st.type}`] ?? 0) + 1
    console.log(`  #${s.i} ratio ${s.ratio.toFixed(2)}${s.first !== undefined ? ` (first ${s.first.toFixed(2)})` : ""} raw ${Math.round(s.ms)} ms raster ${s.raster} ${JSON.stringify(types)}`)
  }
  // The per-term share of the model's score among the samples, and a
  // nonnegative least-squares fit of ms on the features, as a cross-check
  // of COST (in passes: divided by blobs8's ms per pass).
  const keys = Object.keys(samples[0].features)
  const X = samples.map((s) => keys.map((k) => s.features[k]))
  const y = samples.map((s) => s.ms / perPass(s.i))
  const fit = nnls(X, y, 300)
  console.log("nnls fit of measured passes on the features (cross-check):")
  console.log("  " + keys.map((k, j) => `${k} ${fit[j].toPrecision(3)}`).join(", "))
  const over = fixed.filter((f) => !f.refused && f.ratio > RATIO_MAX)
  const bad = samples.filter((s) => s.ratio > RATIO_MAX)
  if (process.env.OUT) require("fs").writeFileSync(process.env.OUT, JSON.stringify({ refs, fixed, samples }, null, 1))
  console.log(bad.length || over.length ? `\nFAIL: ${bad.length} samples and ${over.length} fixed cases over the bound` : "\nok: every sample within the bound")
  await browser.close()
  process.exit(bad.length || over.length ? 1 : 0)
}

/** GL=cap: each CAP scene at 1080p and 4K, between two references. */
async function capRun(page, browser, measure) {
  // The browser is this process's child: every process under this one but itself.
  void browser
  const root = process.pid
  const runs = Number(process.env.CAP_RUNS ?? 3)
  console.log(`\nGL=cap: ${runs} runs a case; memory is the browser's whole process tree (resident, MiB), sampled every 10 ms`)
  for (const [name, layers] of Object.entries(CAP)) {
    const scene = await page.evaluate((l) => window.__fuzz.capScene(l), layers)
    if (scene.error) throw new Error(`${name}: ${scene.error}`)
    const gl = layers.filter((l) => l.type === "shader" || l.type === "terrain3d").length
    for (const size of [
      { w: 1920, h: 1080 },
      { w: 3840, h: 2160 },
    ]) {
      const ratios = []
      const ms = []
      const peaks = []
      const hashes = new Set()
      for (let k = 0; k < runs; k++) {
        const a = await measure(REFERENCE)
        // A fresh browser state would cost a relaunch; settle and sample instead.
        await page.evaluate(() => new Promise((r) => setTimeout(r, 200)))
        const before = treeRss(root)
        let peak = before
        const timer = setInterval(() => (peak = Math.max(peak, treeRss(root))), 10)
        const r = await page.evaluate(([s, z]) => window.__fuzz.capOnce(s, z), [scene.spec, size])
        clearInterval(timer)
        peak = Math.max(peak, treeRss(root))
        const b = await measure(REFERENCE)
        // The 4K raster is judged per pass of the 1080p reference times the pixel ratio.
        const px = (size.w * size.h) / (1920 * 1080)
        ratios.push(r.ms / scene.raster / px / ((a.ms + b.ms) / 2 / a.raster))
        ms.push(Math.round(r.ms))
        peaks.push({ before: Math.round(before), peak: Math.round(peak) })
        hashes.add(r.hash)
      }
      console.log(
        `  ${name.padEnd(14)} ${gl} GL  ${size.w}x${size.h}  raster ${scene.raster}  raw ${ms.join("/")} ms  ratio ${ratios.map((x) => x.toFixed(2)).join("/")}  rss ${peaks.map((p) => `${p.before}->${p.peak}`).join(" ")} MiB  pixels ${hashes.size === 1 ? "same" : `DIFFERENT (${hashes.size})`}`,
      )
    }
  }
}

/** Nonnegative least squares by cyclic coordinate descent (small problems only). */
function nnls(X, y, iters) {
  const m = X[0].length
  const c = new Array(m).fill(0)
  const r = y.map((v) => -v) // residual X c - y
  const h = Array.from({ length: m }, (_, j) => X.reduce((a, row) => a + row[j] * row[j], 0))
  for (let it = 0; it < iters; it++)
    for (let j = 0; j < m; j++) {
      if (!h[j]) continue
      let g = 0
      for (let i = 0; i < X.length; i++) g += X[i][j] * r[i]
      const next = Math.max(0, c[j] - g / h[j])
      const d = next - c[j]
      if (!d) continue
      for (let i = 0; i < X.length; i++) r[i] += X[i][j] * d
      c[j] = next
    }
  return c
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
