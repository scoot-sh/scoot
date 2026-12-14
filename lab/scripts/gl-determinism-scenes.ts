// The scenes scripts/gl-determinism.cjs renders by default: small,
// hand-written test inputs, not wallpapers. Together they draw every layer
// kind the engine has (every catalog primitive, every shader program, every
// terrain3d shape, style and hour, scene3d) and every shipped style stage,
// each in as few layers as it takes to exercise it.
// tests/gl-determinism-scenes.test.ts fails when a kind, program, shape,
// terrain style, hour or shipped stage has no scene here, so a new one lands
// with its determinism check, and it pins each scene's specHash.
//
// Every color names a look role, so each scene re-themes under each look the
// script renders it with.

export const GL_DETERMINISM_SCENES: Record<string, Record<string, unknown>> = {
  // The plain CPU layers of a landscape.
  "cpu-land": {
    version: 1,
    seed: 3,
    layers: [
      { type: "sky" },
      { type: "glow", x: "focus", y: "horizon", rx: 600, ry: 300, color: "glow", opacity: 0.4 },
      { type: "sun", x: "focus", y: { at: "horizon", d: -0.1 }, r: 120 },
      { type: "stars", count: 60, top: "bar", bottom: 0.4 },
      { type: "birds", x: { at: "focus", d: -0.08 }, y: 0.36, count: 3 },
      { type: "ridges", count: 2 },
      { type: "forest", from: 0, to: 0.4, on: "land", line: -1 },
      { type: "tree", x: 0.97, on: "y", y: 1.02, height: 400 },
      { type: "dunes", base: 0.9, amp: 30 },
      { type: "water", y: 0.92 },
    ],
  },
  // The CPU layers of a sky and of a flat graphic field.
  "cpu-field": {
    version: 1,
    seed: 5,
    layers: [
      { type: "sky" },
      { type: "blob", x: 0.2, y: 0.9, rx: 600, ry: 240, color: "accent-2", opacity: 0.35, blur: 120 },
      { type: "crescent", x: "focus", y: 0.3, r: 44 },
      { type: "wisp", x: { at: "focus", d: -0.1 }, y: "horizon" },
      { type: "aurora", from: 0.3, to: 1, y: 0.45, height: 240, rays: 60 },
      { type: "halftone", x: "focus", y: 0.75, reach: 900 },
      { type: "columns", from: 0.6, to: 0.95, top: 0.3, count: 3 },
      { type: "rings", x: { at: "focus", d: 0.05 }, y: 0.55, r: 200, count: 4 },
      { type: "waves", top: 0.8, bottom: 0.96, count: 3 },
      { type: "pattern", kind: "dots" },
      { type: "texture", below: 0.6 },
    ],
  },
  // The CPU subjects and built things, one shadowed.
  "cpu-places": {
    version: 1,
    seed: 7,
    layers: [
      { type: "sky" },
      { type: "lowpoly", base: "horizon", amp: 120, step: 140 },
      { type: "peak", x: 0.75, top: 0.4, base: "horizon", width: 500 },
      { type: "spires", x: 0.88, count: 2, spread: 200, base: "horizon", height: 260 },
      { type: "skyline", x: "focus", base: "horizon" },
      { type: "shadowed" },
      { type: "bridge", x: 0.8, deck: { at: "horizon", d: -0.03 }, span: 400, towerHeight: 160 },
      { type: "cypresses", x: 0.2, count: 2, on: "land", line: 0 },
      { type: "building", kind: "observatory", x: 0.62, on: "land", line: 0, size: 1.35 },
      { type: "rooftop", edge: "left", top: 0.85, reach: 0.3 },
    ],
  },
  // A flat field, an emblem and a duotone over them.
  "filter-duotone": {
    version: 1,
    seed: 9,
    layers: [{ type: "fill", color: "accent" }, { type: "fill", color: "ground", top: 0.8 }, { type: "emblem", x: "focus", y: "focus" }, { type: "duotone", colors: ["ground", "sun"] }],
  },
  // Pixelate, with stars drawn after it (not pixelated).
  "filter-pixelate": {
    version: 1,
    seed: 11,
    layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 120 }, { type: "ridges", count: 2 }, { type: "pixelate", cell: 12, dither: 0.5 }, { type: "stars", count: 40, top: "bar", bottom: 0.3 }],
  },
  // Line art: linework over its own ground, then an outline over everything.
  "filter-lineart": {
    version: 1,
    seed: 13,
    layers: [{ type: "ridges", count: 3 }, { type: "linework", ground: "bg" }, { type: "emblem", kind: "planet", x: "focus", y: 0.4, size: 120 }, { type: "outline", ground: "none", weight: 2 }],
  },
  // The shipped style stages, in class order: quantize (paint), paper
  // (material), film (lens).
  "chain-shipped": {
    version: 1,
    seed: 15,
    grain: 0,
    layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 120 }, { type: "ridges", count: 2 }],
    style: [
      { type: "paper", light: "focus", shadow: 0.3, depth: 12 },
      { type: "film", bloom: 0.4, halation: 0.3, grain: 0 },
      { type: "quantize", ramp: ["ink", "ground", "paper"], steps: 3, dither: "blue", layers: "solid" },
    ],
  },
  // Shader fields over a band of the canvas: warp, then contours.
  "shader-warp": {
    version: 1,
    seed: 17,
    layers: [{ type: "sky" }, { type: "shader", program: "warp", bottom: 0.6 }],
  },
  "shader-contours": {
    version: 1,
    seed: 19,
    layers: [{ type: "sky" }, { type: "shader", program: "contours", top: 0.4, lines: 12 }],
  },
  // A mesh gradient under a half-size cloud deck lit by the sun.
  "shader-mesh-clouds": {
    version: 1,
    seed: 21,
    layers: [
      { type: "shader", program: "mesh" },
      { type: "shader", program: "clouds", colors: ["sky-mid", "haze", "glow", "sun"], top: "bar", feather: 120, bottom: "horizon", resolution: 0.5 },
      { type: "sun", x: "focus", y: { at: "horizon", d: -0.05 }, r: 60, halo: 0 },
    ],
  },
  // An aurora added over the sky.
  "shader-aurora": {
    version: 1,
    seed: 23,
    layers: [
      { type: "sky" },
      { type: "shader", program: "aurora", colors: ["green", "green", "blue"], blend: "add", top: "bar", feather: 120, bottom: "horizon", hem: { at: "horizon", d: -0.15 } },
    ],
  },
  // A nebula with its moon.
  "shader-nebula": {
    version: 1,
    seed: 25,
    layers: [{ type: "shader", program: "nebula", colors: ["sky-top", "ground", "magenta", "blue", "paper"], top: "bar", feather: 90, bottom: 0.6, y: 0.35, reach: 120, moon: 30 }],
  },
  // The low programs: a sea lit by the sun, a quarter-size mist bank over
  // it, and a grooves record as the subject.
  "shader-low": {
    version: 1,
    seed: 27,
    layers: [
      { type: "sun", x: "focus", y: { at: "horizon", d: -0.08 }, r: 80, halo: 0 },
      { type: "shader", program: "sea" },
      { type: "shader", program: "mist", colors: ["far", "haze", "glow"], top: { at: "horizon", d: -0.2 }, floor: { at: "horizon", d: 0.03 }, resolution: 0.25 },
      { type: "shader", program: "grooves", x: "focus", y: 0.85, r: 80 },
    ],
  },
  // A room with a window, its glass streaked by the rain program.
  room: {
    version: 1,
    seed: 29,
    layers: [
      { type: "shader", program: "rain", left: "set:window.tl", top: "set:window.tl", right: "set:window.br", bottom: "set:window.br", resolution: 0.5 },
      { type: "scene3d", set: { desk: {}, wall: {}, window: { x: 0.1, y: 1.4, w: 1, h: 0.9 } }, camera: { eye: [0, 1.4, 2.4], look: [0, 0.85, 0] }, nodes: [{ kind: "lamp", id: "lamp", at: [0.5, 0, -0.2] }, { kind: "turntable" }, { kind: "records", at: [-0.35, 0, 0] }, { kind: "tapedeck", at: [-0.3, 0, -0.3] }, { kind: "cassette", at: [0.3, 0, 0.15] }, { kind: "headphones", at: [-0.6, 0, 0.05] }, { kind: "mug", at: [0.6, 0, 0.1] }], light: { lamp: { on: "lamp" } } },
    ],
  },
  // Each terrain3d shape once, the three styles and the three hours between
  // them: a lit hour (golden, blue) compiles its own terrain shader and bakes
  // the cast shadow.
  "terrain-mountains-golden": {
    version: 1,
    seed: 31,
    layers: [{ type: "sky" }, { type: "terrain3d", shape: "mountains", style: "solid", hour: "golden", detail: 120 }],
  },
  "terrain-dunes-blue-contour": {
    version: 1,
    seed: 33,
    layers: [{ type: "sky" }, { type: "terrain3d", shape: "dunes", style: "contour", hour: "blue", detail: 120 }],
  },
  "terrain-mesas-wireframe": {
    version: 1,
    seed: 35,
    layers: [{ type: "sky" }, { type: "terrain3d", shape: "mesas", style: "wireframe", strata: 4, detail: 120 }],
  },
  // A snowfield under a quantize scoped to the solid layers: the chain reads
  // the G-buffer, so terrain3d's ID bitmap is drawn too.
  "terrain-snowfield-ids": {
    version: 1,
    seed: 37,
    grain: 0,
    layers: [{ type: "sky" }, { type: "terrain3d", shape: "snowfield", detail: 120 }],
    style: [{ type: "quantize", ramp: ["ground", "far", "paper"], steps: 3, dither: "none", layers: "solid" }],
  },
}
