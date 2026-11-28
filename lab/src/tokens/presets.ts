// The presets. Two kinds, both read at build time from files, never a hand
// copy that can drift:
//
// - shipped: the five looks in ../looks/*/look.toml with their example
//   desktops from ../docs/examples/<look>/;
// - lab: design proposals in lab/src/looks/<look>/, each a look.toml plus
//   the desktop config around it (scoot.toml, bar.toml, foot.ini,
//   launch.toml, notify.toml) and a procedural wallpaper
//   (scripts/wallpapers.cjs). They never ship from here.

import { desktopFromExamples, defaultDesktop, type DesktopConfig } from "./desktop"
import type { Look } from "./schema"
import { importLook } from "./toml"

const shippedLooks = import.meta.glob("../../../looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const shippedWallpapers = import.meta.glob("../../../looks/*/wallpaper.{png,jpg,jpeg,webp}", { query: "?url", import: "default", eager: true }) as Record<string, string>
const examples = import.meta.glob("../../../docs/examples/*/{scoot.toml,bar.toml,foot.ini}", { query: "?raw", import: "default", eager: true }) as Record<string, string>

const labLooks = import.meta.glob("../looks/*/look.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>
const labWallpapers = import.meta.glob("../looks/*/wallpaper.{png,jpg,jpeg,webp}", { query: "?url", import: "default", eager: true }) as Record<string, string>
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

function load(
  origin: PresetOrigin,
  looks: Record<string, string>,
  wallpapers: Record<string, string>,
  desktopFile: (dir: string, file: string) => string | undefined,
): Preset[] {
  const out: Preset[] = []
  for (const [path, text] of Object.entries(looks)) {
    const dir = dirOf(path)
    const { look, errors } = importLook(text)
    if (!look) throw new Error(`${dir}/look.toml: ${errors.map((e) => `${e.path}: ${e.message}`).join("; ")}`)
    const assets: Record<string, string> = {}
    for (const [wp, url] of Object.entries(wallpapers)) if (dirOf(wp) === dir) assets[wp.split("/").pop()!] = url
    const ex = (file: string) => desktopFile(dir, file)
    const files = { scoot: ex("scoot.toml"), bar: ex("bar.toml"), foot: ex("foot.ini"), launch: ex("launch.toml"), notify: ex("notify.toml") }
    const desktop = Object.values(files).some(Boolean) ? desktopFromExamples(files) : defaultDesktop()
    out.push({ name: look.name, origin, look, source: text, desktop, assets })
  }
  return out
}

function build(): Preset[] {
  const shipped = load("shipped", shippedLooks, shippedWallpapers, (dir, file) => examples[`../../../docs/examples/${dir}/${file}`])
  const lab = load("lab", labLooks, labWallpapers, (dir, file) => labDesktops[`../looks/${dir}/${file}`])
  const names = new Set(shipped.map((p) => p.name))
  for (const p of lab) if (names.has(p.name)) throw new Error(`lab look ${p.name} shadows a shipped look`)
  // ginger-night is the desktop profile's default look: list it first.
  // Shipped looks, then lab flagships, then the other lab concepts.
  shipped.sort((a, b) => (a.name === "ginger-night" ? -1 : b.name === "ginger-night" ? 1 : a.name.localeCompare(b.name)))
  const rank = (p: Preset) => {
    const i = FLAGSHIPS.indexOf(p.name)
    return i < 0 ? FLAGSHIPS.length : i
  }
  lab.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name))
  return [...shipped, ...lab]
}

/** The lab's flagship looks, in the order the picker lists them. */
export const FLAGSHIPS = ["hearth", "linen", "afterglow"]

export const PRESETS: Preset[] = build()

export function presetByName(name: string): Preset | undefined {
  return PRESETS.find((p) => p.name === name)
}
