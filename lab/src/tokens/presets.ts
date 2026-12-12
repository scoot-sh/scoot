// The presets. Two kinds, both read at build time from files, never a hand
// copy that can drift:
//
// - shipped: the looks in ../looks/*/look.toml, each with its wallpaper's
//   scene spec beside it (wallpaper.scene.json, loaded as the look's
//   lab.wallpaper-scene) and its example desktop from
//   ../docs/examples/<look>/ (scoot.toml, bar.toml, foot.ini, launch.toml,
//   notify.toml);
// - addon: the add-on looks in ../addons/looks/*/look.toml, with their
//   example desktops from ../addons/examples/<look>/. They live outside the
//   shipped catalog because their wallpaper is not free (evergreen wears an
//   Unsplash License photo), so a public build carries their tokens but none
//   of their wallpaper files: those load only from ./addon-wallpapers, which
//   is empty unless vite.config.ts points it at addon-wallpapers.unfree.ts
//   (a local run with SCOOT_LAB_UNFREE=1). Without the photo the lab draws
//   the look's `[wallpaper] fill`;
// - lab: design proposals in lab/src/looks/<look>/ (none today), laid out
//   the same way with the desktop files beside the look. They never ship
//   from here: a proposal ships by moving to ../looks/.

import { desktopFromExamples, defaultDesktop, type DesktopConfig } from "./desktop"
import type { Look } from "./schema"
import { importLook } from "./toml"
import type { LookError } from "./validate"
import { generateFromSeeds } from "./seeds"
import { validateSpec } from "../wallpaper/spec.ts"
import { ADDON_WALLPAPERS } from "./addon-wallpapers"

const shippedLooks = import.meta.glob("../../../looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
// Aspect files too, but not a portrait one: every lab output is
// landscape, so none would ever show (tests/aspects.test.ts checks the
// bundle holds exactly the files some lab output picks).
const shippedWallpapers = import.meta.glob(["../../../looks/*/wallpaper.{png,jpg,jpeg,webp}", "../../../looks/*/wallpaper.[1-9]*x[1-9]*.{png,jpg,jpeg,webp}", "!../../../looks/*/wallpaper.9x16.*"], { query: "?url", import: "default", eager: true }) as Record<string, string>
const shippedScenes = import.meta.glob("../../../looks/*/wallpaper.scene.json", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const examples = import.meta.glob("../../../docs/examples/*/{scoot.toml,bar.toml,foot.ini,launch.toml,notify.toml}", { query: "?raw", import: "default", eager: true }) as Record<string, string>

const addonLooks = import.meta.glob("../../../addons/looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const addonDesktops = import.meta.glob("../../../addons/examples/*/{scoot.toml,bar.toml,foot.ini,launch.toml,notify.toml}", { query: "?raw", import: "default", eager: true }) as Record<string, string>

const labLooks = import.meta.glob("../looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const labWallpapers = import.meta.glob("../looks/*/wallpaper.{png,jpg,jpeg,webp}", { query: "?url", import: "default", eager: true }) as Record<string, string>
const labScenes = import.meta.glob("../looks/*/wallpaper.scene.json", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const labDesktops = import.meta.glob("../looks/*/{scoot.toml,bar.toml,foot.ini,launch.toml,notify.toml}", { query: "?raw", import: "default", eager: true }) as Record<string, string>

export type PresetOrigin = "shipped" | "addon" | "lab"

export interface Preset {
  name: string
  origin: PresetOrigin
  look: Look
  source: string
  desktop: DesktopConfig
  /** URL of each file a look names (wallpaper.png → bundled URL). */
  assets: Record<string, string>
}

const dirOf = (path: string) => path.split("/").slice(-2, -1)[0] ?? ""

/** A look the lab could not load, and why. The lab skips it. */
export interface PresetError {
  dir: string
  errors: LookError[]
}

/**
 * Load one kind of preset. A look that fails import is reported in
 * `errorsOut` and skipped, and a desktop file that fails to parse falls back
 * to the default desktop with a report: never a throw at module load.
 */
function load(
  origin: PresetOrigin,
  looks: Record<string, string>,
  wallpapers: Record<string, string>,
  desktopFile: (dir: string, file: string) => string | undefined,
  errorsOut: PresetError[],
  sceneFile: (dir: string) => string | undefined = () => undefined,
): Preset[] {
  const out: Preset[] = []
  for (const [path, text] of Object.entries(looks)) {
    const dir = dirOf(path)
    const { look, errors } = importLook(text)
    if (!look || errors.length) {
      errorsOut.push({ dir, errors: errors.length ? errors : [{ path: "", message: "not a look" }] })
      continue
    }
    // A scene spec beside the look becomes its lab.wallpaper-scene (unless
    // the look.toml already carries one). A bad spec is reported and skipped.
    const sceneText = sceneFile(dir)
    if (sceneText !== undefined && !look.lab?.["wallpaper-scene"]) {
      const r = validateSpec(sceneText)
      if (r.spec) look.lab = { ...(look.lab ?? {}), "wallpaper-scene": r.spec }
      else errorsOut.push({ dir, errors: r.errors.map((m) => ({ path: `${dir}/wallpaper.scene.json`, message: m })) })
    }
    const assets: Record<string, string> = {}
    for (const [wp, url] of Object.entries(wallpapers)) if (dirOf(wp) === dir) assets[wp.split("/").pop()!] = url
    const ex = (file: string) => desktopFile(dir, file)
    const files = { scoot: ex("scoot.toml"), bar: ex("bar.toml"), foot: ex("foot.ini"), launch: ex("launch.toml"), notify: ex("notify.toml") }
    let desktop = defaultDesktop()
    try {
      if (Object.values(files).some(Boolean)) desktop = desktopFromExamples(files)
    } catch (e) {
      errorsOut.push({ dir, errors: [{ path: `${dir} desktop`, message: `desktop files skipped: ${(e as Error).message}` }] })
    }
    out.push({ name: look.name, origin, look, source: text, desktop, assets })
  }
  return out
}

/** Load shipped look files with no wallpapers or desktops (tests use this). */
export function buildPresets(files: Record<string, string>, errorsOut: PresetError[] = [], origin: PresetOrigin = "shipped"): Preset[] {
  return load(origin, files, {}, () => undefined, errorsOut)
}

/**
 * Order and merge the kinds: shipped, then add-on, then lab. An add-on look
 * that takes a shipped look's name, or a lab look that takes either's, is
 * reported and skipped.
 */
export function mergePresets(shipped: Preset[], lab: Preset[], errorsOut: PresetError[] = [], addon: Preset[] = []): Preset[] {
  const names = new Set(shipped.map((p) => p.name))
  const addons = addon.filter((p) => {
    if (!names.has(p.name)) return true
    errorsOut.push({ dir: p.name, errors: [{ path: "name", message: `add-on look ${p.name} shadows a shipped look; skipped` }] })
    return false
  })
  for (const p of addons) names.add(p.name)
  const kept = lab.filter((p) => {
    if (!names.has(p.name)) return true
    errorsOut.push({ dir: p.name, errors: [{ path: "name", message: `lab look ${p.name} shadows a shipped look or an add-on look; skipped` }] })
    return false
  })
  // Shipped looks first, flagships in FLAGSHIPS order (afterglow, the default
  // look, leads), then the rest by name; lab proposals after them.
  const rank = (p: Preset) => {
    const i = FLAGSHIPS.indexOf(p.name)
    return i < 0 ? FLAGSHIPS.length : i
  }
  const order = (a: Preset, b: Preset) => rank(a) - rank(b) || a.name.localeCompare(b.name)
  shipped.sort(order)
  addons.sort(order)
  kept.sort(order)
  return [...shipped, ...addons, ...kept]
}

/** The flagship looks, in the order the picker lists them. The first is scoot's default look. */
export const FLAGSHIPS = ["afterglow", "hearth", "linen", "nocturne", "sumi", "frostline"]

export const PRESET_ERRORS: PresetError[] = []
export const PRESETS: Preset[] = mergePresets(
  load("shipped", shippedLooks, shippedWallpapers, (dir, file) => examples[`../../../docs/examples/${dir}/${file}`], PRESET_ERRORS, (dir) => shippedScenes[`../../../looks/${dir}/wallpaper.scene.json`]),
  load("lab", labLooks, labWallpapers, (dir, file) => labDesktops[`../looks/${dir}/${file}`], PRESET_ERRORS, (dir) => labScenes[`../looks/${dir}/wallpaper.scene.json`]),
  PRESET_ERRORS,
  load("addon", addonLooks, ADDON_WALLPAPERS, (dir, file) => addonDesktops[`../../../addons/examples/${dir}/${file}`], PRESET_ERRORS),
)
for (const e of PRESET_ERRORS)
  console.error(`scoot lab: ${e.dir}: ${e.errors.map((x) => `${x.path}: ${x.message}`).join("; ")}`)

export function presetByName(name: string): Preset | undefined {
  return PRESETS.find((p) => p.name === name)
}

/** What the lab starts from when no preset loads: a seeded look on the default desktop. */
export function fallbackPreset(): Preset {
  const { look } = generateFromSeeds({ base: "#141414", accent: "#e57f29", contrast: 60 }, "seeded")
  return { name: look.name, origin: "lab", look, source: "", desktop: defaultDesktop(), assets: {} }
}
