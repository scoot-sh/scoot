// The ID map as the Reference tab and the Scene tab show it: one call to
// lab.wallpaperIdMap (lab_wallpaper_id_map), its result shaped for a
// picture and a table. A failure is a sentence for the status line.
import { lab } from "../../agent"
import type { Slot } from "../../edit"
import { pct } from "./format"

export interface IdRow {
  r: number
  layer: number
  type: string
  subs: number
  depth: [number, number]
  share: number
}

export interface IdMapShown {
  /** What was mapped, for the alt text: "Slot A's scene" or "The Scene tab's JSON". */
  what: string
  view: "color" | "raw"
  url: string
  size: string
  ids: IdRow[]
  uncovered: number
  channels: string
}

export interface IdMapAsk {
  slot: Slot
  view: "color" | "raw"
  /** Pixels wide; null is the tool's default. */
  width: number | null
  /** A scene spec to map instead of the slot's own. */
  spec?: unknown
  what: string
}

export async function drawIdMap(ask: IdMapAsk): Promise<{ ok: true; shown: IdMapShown } | { ok: false; error: string }> {
  const r = await lab.wallpaperIdMap({ slot: ask.slot, view: ask.view, ...(ask.width === null ? {} : { width: ask.width }), ...(ask.spec === undefined ? {} : { spec: ask.spec }) })
  if (!r.ok) return { ok: false, error: `${r.error}${"errors" in r && r.errors?.length ? `: ${r.errors.join("; ")}` : ""}` }
  return { ok: true, shown: { what: ask.what, view: r.view === "raw" ? "raw" : "color", url: r.dataUrl, size: `${r.width}×${r.height}`, ids: r.ids as IdRow[], uncovered: r.uncovered, channels: r.channels } }
}

export const idMapAlt = (s: IdMapShown) =>
  `${s.what}, ID map, ${s.view === "raw" ? "the raw G-buffer bytes" : "a hue per layer, lighter nearer"}: ${s.ids.map((i) => `${i.type} ${pct(i.share)}`).join(", ")}`

export const idCount = (s: IdMapShown) => `${s.ids.length} layer ID${s.ids.length === 1 ? "" : "s"}`
