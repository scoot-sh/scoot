// A catalog look that wears a scene of its own, for the tests of the lab's
// scene tools (generate, reseed, export, presetScene). The shipped looks
// wear photos now, but the tools still serve any look that carries a
// lab.wallpaper-scene beside its file, so the tests build one: afterglow's
// tokens and desktop, wearing the scene afterglow was drawn from before its
// photo (fixtures/scenes/afterglow-generated.scene.json), with that scene's
// render standing in as its committed wallpaper file. Each test file that
// imports this gets its own copy of the presets, so the look never leaks
// into another file's catalog.
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { PRESETS, presetByName, type Preset } from "../src/tokens/presets"
import { validateSpec } from "../src/wallpaper/spec"

/** The scene look's name: no shipped, add-on or library name. */
export const SCENE_LOOK = "dusk"
/** A second scene look, light, for tests that need two: linen's tokens and its old scene. */
export const SECOND_SCENE_LOOK = "dawn"

const FIXTURES = {
  [SCENE_LOOK]: { base: "afterglow", title: "Dusk", scene: "afterglow-generated" },
  [SECOND_SCENE_LOOK]: { base: "linen", title: "Dawn", scene: "linen-generated" },
} as const

/** A fixture scene, as validateSpec returns it. */
export function sceneLookSpec(name: keyof typeof FIXTURES = SCENE_LOOK) {
  return validateSpec(readFileSync(resolve(__dirname, `fixtures/scenes/${FIXTURES[name].scene}.scene.json`), "utf8")).spec!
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
 * Add a catalog look named after one of the engine's test scenes
 * (fixtures/scenes/library/<scene>.scene.json), wearing it over `base`'s
 * tokens, and return it. The lab ships no library scene, so a test that
 * needs a particular scene (a WebGL one, terrain, a style) reaches it as a
 * look's own scene.
 */
export function addFixtureSceneLook(scene: string, base = "afterglow"): Preset {
  const had = presetByName(scene)
  if (had) return had
  const from = presetByName(base)!
  const look = structuredClone(from.look)
  look.name = scene
  look.title = scene
  look.description = "A catalog look that wears one of the engine's test scenes."
  look.wallpaper = { ...look.wallpaper, image: "wallpaper.webp" }
  delete look.wallpaper.aspects
  look.lab = { ...(look.lab ?? {}), "wallpaper-scene": validateSpec(readFileSync(resolve(__dirname, `fixtures/scenes/library/${scene}.scene.json`), "utf8")).spec! }
  // An add-on, so the tests that walk the shipped looks never meet it.
  const p: Preset = { name: scene, origin: "addon", look, source: "", desktop: structuredClone(from.desktop), assets: { "wallpaper.webp": `/looks/${scene}/wallpaper.webp` } }
  PRESETS.push(p)
  return p
}
