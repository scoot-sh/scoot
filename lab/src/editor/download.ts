// Saving files from the editor: a slot's look bundle (the zip look.nix
// expects), and its wallpaper as the WebP the look names or a PNG. The File
// and Generate tabs share these, so both export a slot the same way.

import type { Slot } from "../edit"
import { lab } from "../agent"
import { bundleEntries, EXPORT_WALLPAPER_WIDTH, exportBundle, wallpaperBytes } from "../design"
import { storeZip } from "../tokens/zip"

/** Hand bytes to the browser as a download. */
export function saveFile(data: BlobPart, name: string, type = "application/octet-stream") {
  const a = document.createElement("a")
  a.href = URL.createObjectURL(new Blob([data], { type }))
  a.download = name
  a.click()
  URL.revokeObjectURL(a.href)
}

/**
 * The slot's bundle as `<name>.zip`: look.toml, look.nix, the scene JSON and
 * the wallpaper's bytes, in `scoot-looks/<name>/`. Returns "" or a note:
 * why the wallpaper was left out, or why nothing was saved.
 */
export async function downloadBundle(slot: Slot): Promise<string> {
  const b = exportBundle(slot)
  if (!b.ok) return b.error
  let note = ""
  let image: Uint8Array | null = null
  if (b.wallpaper) {
    // The image's own bytes (an upload stays the file it was), or the scene's WebP.
    const w = await wallpaperBytes(slot)
    if (w.ok) image = w.data
    else note = `wallpaper not included: ${w.error}`
  }
  saveFile(storeZip(bundleEntries(b, image)) as Uint8Array<ArrayBuffer>, `${b.name}.zip`, "application/zip")
  return note
}

/** The widths the editor exports a wallpaper at: the file a look names (1920), and the same scene for larger outputs. */
export const EXPORT_WIDTHS = [EXPORT_WALLPAPER_WIDTH, 2560, 3840] as const
export type ExportWidth = (typeof EXPORT_WIDTHS)[number]

/**
 * The slot's wallpaper: the WebP its look names (the bundle's file), or the
 * same scene as a PNG, or either at a larger width (lab.wallpaperFile,
 * what lab_wallpaper_file returns). Returns "" or why nothing was saved.
 */
export async function downloadWallpaper(slot: Slot, type: "webp" | "png", width: ExportWidth = EXPORT_WALLPAPER_WIDTH): Promise<string> {
  if (type === "webp" && width === EXPORT_WALLPAPER_WIDTH) {
    const w = await wallpaperBytes(slot)
    if (!w.ok) return w.error
    saveFile(w.data as Uint8Array<ArrayBuffer>, w.name, "image/webp")
    return ""
  }
  const f = await lab.wallpaperFile({ slot, type, width })
  if (!f.ok) return f.error
  if (!("dataUrl" in f)) return "no image"
  const bytes = Uint8Array.from(atob(f.dataUrl.split(",")[1] ?? ""), (c) => c.charCodeAt(0))
  const stem = (f.name ?? "wallpaper.webp").replace(/\.[a-z]+$/i, "")
  saveFile(bytes, `${stem}${width === EXPORT_WALLPAPER_WIDTH ? "" : `-${width}`}.${type}`, `image/${type}`)
  return ""
}
