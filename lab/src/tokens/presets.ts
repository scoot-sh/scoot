// The presets. Two kinds, both read at build time from files, never a hand
// copy that can drift:
//
// - shipped: the five looks in ../looks/*/look.toml with their example
//   desktops from ../docs/examples/<look>/;
// - lab: design proposals in lab/src/looks/<look>/, each a look.toml plus
//   the desktop config around it (scoot.toml, bar.toml, foot.ini,
//   launch.toml, notify.toml) and a procedural wallpaper
//   rendered from its scene spec (wallpaper.scene.json, which the lab also
//   loads as the look's lab.wallpaper-scene). They never ship from here.

import { desktopFromExamples, defaultDesktop, type DesktopConfig } from "./desktop"
import type { Look } from "./schema"
import { importLook } from "./toml"
import type { LookError } from "./validate"
import { generateFromSeeds } from "./seeds"
import { validateSpec } from "../wallpaper/spec.ts"

const shippedLooks = import.meta.glob("../../../looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const shippedWallpapers = import.meta.glob("../../../looks/*/wallpaper.{png,jpg,jpeg,webp}", { query: "?url", import: "default", eager: true }) as Record<string, string>
const examples = import.meta.glob("../../../docs/examples/*/{scoot.toml,bar.toml,foot.ini}", { query: "?raw", import: "default", eager: true }) as Record<string, string>

const labLooks = import.meta.glob("../looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const labWallpapers = import.meta.glob("../looks/*/wallpaper.{png,jpg,jpeg,webp}", { query: "?url", import: "default", eager: true }) as Record<string, string>
const labScenes = import.meta.glob("../looks/*/wallpaper.scene.json", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const labDesktops = import.meta.glob("../looks/*/{scoot.toml,bar.toml,foot.ini,launch.toml,notify.toml}", { query: "?raw", import: "default", eager: true }) as Record<string, string>

export type PresetOrigin = "shipped" | "lab"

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

/** Order and merge both kinds; a lab look that takes a shipped look's name is reported and skipped. */
export function mergePresets(shipped: Preset[], lab: Preset[], errorsOut: PresetError[] = []): Preset[] {
  const names = new Set(shipped.map((p) => p.name))
  const kept = lab.filter((p) => {
    if (!names.has(p.name)) return true
    errorsOut.push({ dir: p.name, errors: [{ path: "name", message: `lab look ${p.name} shadows a shipped look; skipped` }] })
    return false
  })
  // ginger-night is the desktop profile's default look: list it first.
  // Shipped looks, then lab flagships, then the other lab concepts.
  shipped.sort((a, b) => (a.name === "ginger-night" ? -1 : b.name === "ginger-night" ? 1 : a.name.localeCompare(b.name)))
  const rank = (p: Preset) => {
    const i = FLAGSHIPS.indexOf(p.name)
    return i < 0 ? FLAGSHIPS.length : i
  }
  kept.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name))
  return [...shipped, ...kept]
}

/** The lab's flagship looks, in the order the picker lists them. */
export const FLAGSHIPS = ["hearth", "linen", "nocturne", "afterglow", "sumi", "frostline"]

export const PRESET_ERRORS: PresetError[] = []
export const PRESETS: Preset[] = mergePresets(
  load("shipped", shippedLooks, shippedWallpapers, (dir, file) => examples[`../../../docs/examples/${dir}/${file}`], PRESET_ERRORS),
  load("lab", labLooks, labWallpapers, (dir, file) => labDesktops[`../looks/${dir}/${file}`], PRESET_ERRORS, (dir) => labScenes[`../looks/${dir}/wallpaper.scene.json`]),
  PRESET_ERRORS,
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
