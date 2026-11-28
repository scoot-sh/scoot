// The five shipped looks, read at build time straight from ../looks/*/look.toml
// and their example desktops from ../docs/examples/<look>/, so the presets
// are the shipped files themselves, never a hand copy that can drift.

import { desktopFromExamples, defaultDesktop, type DesktopConfig } from "./desktop"
import type { Look } from "./schema"
import { importLook } from "./toml"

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

function build(): Preset[] {
  const out: Preset[] = []
  for (const [path, text] of Object.entries(lookFiles)) {
    const dir = dirOf(path)
    const { look, errors } = importLook(text)
    if (!look) throw new Error(`${dir}/look.toml: ${errors.map((e) => `${e.path}: ${e.message}`).join("; ")}`)
    const assets: Record<string, string> = {}
    for (const [wp, url] of Object.entries(wallpapers)) if (dirOf(wp) === dir) assets[wp.split("/").pop()!] = url
    const ex = (file: string) => examples[`../../../docs/examples/${dir}/${file}`]
    const desktop = ex("bar.toml") || ex("scoot.toml")
      ? desktopFromExamples({ scoot: ex("scoot.toml"), bar: ex("bar.toml"), foot: ex("foot.ini") })
      : defaultDesktop()
    out.push({ name: look.name, look, source: text, desktop, assets })
  }
  // ginger-night is the desktop profile's default look: list it first.
  return out.sort((a, b) => (a.name === "ginger-night" ? -1 : b.name === "ginger-night" ? 1 : a.name.localeCompare(b.name)))
}

export const PRESETS: Preset[] = build()

export function presetByName(name: string): Preset | undefined {
  return PRESETS.find((p) => p.name === name)
}
