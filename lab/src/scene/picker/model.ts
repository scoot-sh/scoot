// The look picker (`scootlaunch --looks`, Super+Shift+P): the twin of
// crates/scootlaunch/src/looks/model.rs. What it lists, how the keyboard
// moves through it, and what an agent reads back.
//
// The model:
// - **looks**: the catalog in scoot's search order (the shipped looks are
//   one directory, scanned by name: alphabetical), filtered by the query
//   (a case-blind subsequence of the name or the title);
// - **wallpapers**: every shipped look's wallpaper, the focused look's own
//   first. A look has one wallpaper today, so choosing another is a
//   per-look override (index 0 is "the look's own");
// - **focus**: the focused look (an index into the filtered list) and the
//   focused wallpaper (an index into `wallpapersFor(look)`);
// - **original**: the look and wallpaper the picker opened on. Esc goes back
//   to it; Enter keeps what is focused.

import { assetUrl } from "../../state"
import { PRESETS, type Preset } from "../../tokens/presets"
import { resolveLook, type ResolvedLook } from "../../tokens/resolve"

export interface PickerLook {
  name: string
  title: string
  description: string
  polarity: "dark" | "light"
  r: ResolvedLook
  /** The look's own wallpaper image URL (null: a flat fill). */
  wallpaper: string | null
  /** The flat color behind (and instead of) the image. */
  fill: string
}

export interface WallpaperChoice {
  /** The look whose wallpaper this is. */
  from: string
  title: string
  url: string | null
  fill: string
}

function toPickerLook(p: Preset): PickerLook {
  const r = resolveLook(p.look)
  return {
    name: p.name,
    title: r.title || p.name,
    description: r.description,
    polarity: r.polarity,
    r,
    wallpaper: assetUrl(r.wallpaper.image, p.name),
    fill: r.wallpaper.fill ?? r.palette.background,
  }
}

let cache: PickerLook[] | null = null
/** Every look the picker lists, in catalog order. */
export function allLooks(): PickerLook[] {
  return (cache ??= PRESETS.filter((p) => p.origin === "shipped")
    .map(toPickerLook)
    .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0)))
}

/** A subsequence match on the name or title, case-insensitive: "agl" finds afterglow. */
export function matches(look: Pick<PickerLook, "name" | "title">, query: string): boolean {
  const q = query.trim().toLowerCase()
  if (!q) return true
  const sub = (s: string) => {
    let i = 0
    for (const ch of s.toLowerCase()) if (ch === q[i]) i++
    return i === q.length
  }
  return sub(look.name) || sub(look.title)
}

export function filtered(query: string): PickerLook[] {
  return allLooks().filter((l) => matches(l, query))
}

/** The wallpapers to wear `look` with: its own first, then the others' in catalog order. */
export function wallpapersFor(look: PickerLook): WallpaperChoice[] {
  const own: WallpaperChoice = { from: look.name, title: "Own wallpaper", url: look.wallpaper, fill: look.fill }
  const rest = allLooks()
    .filter((l) => l.name !== look.name)
    .map((l): WallpaperChoice => ({ from: l.name, title: l.title, url: l.wallpaper, fill: l.fill }))
  return [own, ...rest]
}

/** Clamp a focus index into a list `n` long (0 for an empty list). */
export function clampIndex(i: number, n: number): number {
  if (n <= 0) return 0
  return Math.max(0, Math.min(n - 1, Math.trunc(i)))
}

