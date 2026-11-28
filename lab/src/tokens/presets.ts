// The five shipped looks, read at build time straight from ../looks/*/look.toml
// and their example desktops from ../docs/examples/<look>/, so the presets
// are the shipped files themselves, never a hand copy that can drift.

import { desktopFromExamples, defaultDesktop, type DesktopConfig } from "./desktop"
import type { Look } from "./schema"
import { importLook } from "./toml"
import type { LookError } from "./validate"
import { generateFromSeeds } from "./seeds"

const lookFiles = import.meta.glob("../../../looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const wallpapers = import.meta.glob("../../../looks/*/wallpaper.{png,jpg,jpeg,webp}", { query: "?url", import: "default", eager: true }) as Record<string, string>
const examples = import.meta.glob("../../../docs/examples/*/{scoot.toml,bar.toml,foot.ini}", { query: "?raw", import: "default", eager: true }) as Record<string, string>

export interface Preset {
  name: string
  look: Look
  source: string
  desktop: DesktopConfig
  /** URL of each file a look names (wallpaper.png → bundled URL). */
  assets: Record<string, string>
}

const dirOf = (path: string) => path.split("/").slice(-2, -1)[0] ?? ""

/** A shipped look the lab could not load, and why. The lab skips it. */
export interface PresetError {
  dir: string
  errors: LookError[]
}

/** Load every shipped look; one that fails import is reported and skipped, never thrown. */
export function buildPresets(files: Record<string, string>, errorsOut: PresetError[] = []): Preset[] {
  const out: Preset[] = []
  for (const [path, text] of Object.entries(files)) {
    const dir = dirOf(path)
    const { look, errors } = importLook(text)
    if (!look || errors.length) {
      errorsOut.push({ dir, errors: errors.length ? errors : [{ path: "", message: "not a look" }] })
      continue
    }
    const assets: Record<string, string> = {}
    for (const [wp, url] of Object.entries(wallpapers)) if (dirOf(wp) === dir) assets[wp.split("/").pop()!] = url
    const ex = (file: string) => examples[`../../../docs/examples/${dir}/${file}`]
    let desktop = defaultDesktop()
    try {
      if (ex("bar.toml") || ex("scoot.toml"))
        desktop = desktopFromExamples({ scoot: ex("scoot.toml"), bar: ex("bar.toml"), foot: ex("foot.ini") })
    } catch (e) {
      errorsOut.push({ dir, errors: [{ path: `docs/examples/${dir}`, message: `example desktop skipped: ${(e as Error).message}` }] })
    }
    out.push({ name: look.name, look, source: text, desktop, assets })
  }
  // ginger-night is the desktop profile's default look: list it first.
  return out.sort((a, b) => (a.name === "ginger-night" ? -1 : b.name === "ginger-night" ? 1 : a.name.localeCompare(b.name)))
}

export const PRESET_ERRORS: PresetError[] = []
export const PRESETS: Preset[] = buildPresets(lookFiles, PRESET_ERRORS)
for (const e of PRESET_ERRORS)
  console.error(`scoot lab: ${e.dir}: ${e.errors.map((x) => `${x.path}: ${x.message}`).join("; ")}`)

export function presetByName(name: string): Preset | undefined {
  return PRESETS.find((p) => p.name === name)
}

/** What the lab starts from when no shipped look loads: a seeded look on the default desktop. */
export function fallbackPreset(): Preset {
  const { look } = generateFromSeeds({ base: "#141414", accent: "#e57f29", contrast: 60 }, "seeded")
  return { name: look.name, look, source: "", desktop: defaultDesktop(), assets: {} }
}
