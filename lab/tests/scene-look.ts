// A catalog look that wears a scene of its own, for the tests of the lab's
// scene tools (generate, reseed, export, presetScene). The shipped looks
// wear photos now, but the tools still serve any look that carries a
// lab.wallpaper-scene beside its file, so the tests build one: afterglow's
// (or linen's) tokens and desktop, wearing a small hand-written scene, with
// that scene's render standing in as its committed wallpaper file. Each test
// file that imports this gets its own copy of the presets, so the look never
// leaks into another file's catalog.
import { PRESETS, presetByName, type Preset } from "../src/tokens/presets"
import { validateSpec, type SceneSpec } from "../src/wallpaper/spec"

/** The scene look's name: no shipped, add-on or library name. */
export const SCENE_LOOK = "dusk"
/** A second scene look, light, for tests that need two. */
export const SECOND_SCENE_LOOK = "dawn"

/**
 * The scene looks' scenes. Dusk: pins, a night variant over layer ids, every
 * output shape, a sun and rings as subjects, no terrain. Dawn: a house and
 * cypresses on a range under a sun, no pins, no variant, no terrain.
 */
const SCENES: Record<string, unknown> = {
  [SCENE_LOOK]: {
    version: 1,
    name: "Dusk",
    seed: 5,
    grain: 0.1,
    horizon: 0.7,
    composition: "right",
    outputs: { aspects: ["16:9", "16:10", "21:9", "9:16"] },
    pin: { "sky-top": "#cbb4fd", horizon: "#fd8c5f" },
    variants: [{ name: "night", when: { time: "night" }, patch: { time: "night", layers: { sun: { bands: 0, r: 150 }, rings: { opacity: 0.14 } } } }],
    layers: [
      { type: "sky" },
      { type: "blob", x: 0.15, y: 0.12, rx: 700, ry: 240, color: "sky-top", opacity: 0.5, blur: 200 },
      { id: "rings", type: "rings", x: "focus", y: 0.47, r: 220, count: 5 },
      { id: "sun", type: "sun", x: "focus", y: 0.47, r: 180, bands: 5 },
      { id: "swells", type: "waves", top: 0.7, bottom: 0.95, count: 3 },
    ],
  },
  [SECOND_SCENE_LOOK]: {
    version: 1,
    name: "Dawn",
    seed: 23,
    horizon: 0.66,
    layers: [
      { type: "sky" },
      { type: "sun", x: "focus", y: { at: "horizon", d: -0.15 }, r: 150, halo: 0 },
      { type: "birds", x: { at: "focus", d: -0.1 }, y: 0.26, count: 4 },
      { type: "ridges", count: 3, top: { at: "horizon", d: -0.03 } },
      { type: "building", kind: "house", x: { at: "focus", d: -0.035 }, on: "land", line: 1 },
      { type: "cypresses", x: { at: "focus", d: -0.075 }, count: 3, on: "land", line: 1 },
    ],
  },
}

const FIXTURES = {
  [SCENE_LOOK]: { base: "afterglow", title: "Dusk" },
  [SECOND_SCENE_LOOK]: { base: "linen", title: "Dawn" },
} as const

/** A scene look's scene, as validateSpec returns it. */
export function sceneLookSpec(name: keyof typeof FIXTURES = SCENE_LOOK): SceneSpec {
  const v = validateSpec(SCENES[name])
  if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
  return v.spec
}

/** Add a scene look to this file's presets (once) and return it. */
export function addSceneLook(name: keyof typeof FIXTURES = SCENE_LOOK): Preset {
  const had = presetByName(name)
  if (had) return had
  const fixture = FIXTURES[name]
  const base = presetByName(fixture.base)!
  const look = structuredClone(base.look)
  look.name = name
  look.title = fixture.title
  look.description = "A catalog look that wears a scene (a test fixture)."
  look.wallpaper = { ...look.wallpaper, image: "wallpaper.webp" }
  delete look.wallpaper.aspects
  look.lab = { ...(look.lab ?? {}), "wallpaper-scene": sceneLookSpec(name) }
  const p: Preset = { name, origin: "shipped", look, source: "", desktop: structuredClone(base.desktop), assets: { "wallpaper.webp": `/looks/${name}/wallpaper.webp` } }
  PRESETS.push(p)
  return p
}

/**
 * A copy of a look with its bar's app-color keys removed, so the bar keeps
 * scootbar's default (a dot on the title, app colors in the minimap).
 * afterglow and linen both turn those off, and the tests of the default
 * still need a look that leaves it alone.
 */
export function withBarAppColors<L extends { apps?: Record<string, unknown> }>(look: L): L {
  const copy = structuredClone(look)
  const bar = copy.apps?.scootbar as Record<string, unknown> | undefined
  if (bar) {
    delete bar["window-title.app-dot"]
    delete bar["minimap.app-colors"]
  }
  return copy
}

/**
 * Add a catalog look named `name`, wearing `scene` over `base`'s tokens, and
 * return it. The lab ships no scene library, so a test that needs a
 * particular scene (a WebGL one, terrain, a style) reaches it as a look's
 * own scene.
 */
export function addTestSceneLook(name: string, scene: unknown, base = "afterglow"): Preset {
  const had = presetByName(name)
  if (had) return had
  const v = validateSpec(scene)
  if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
  const from = presetByName(base)!
  const look = structuredClone(from.look)
  look.name = name
  look.title = name
  look.description = "A catalog look that wears a test scene."
  look.wallpaper = { ...look.wallpaper, image: "wallpaper.webp" }
  delete look.wallpaper.aspects
  look.lab = { ...(look.lab ?? {}), "wallpaper-scene": v.spec }
  // An add-on, so the tests that walk the shipped looks never meet it.
  const p: Preset = { name, origin: "addon", look, source: "", desktop: structuredClone(from.desktop), assets: { "wallpaper.webp": `/looks/${name}/wallpaper.webp` } }
  PRESETS.push(p)
  return p
}
