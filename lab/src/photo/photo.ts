// A photo dropped in for the wallpaper, in place of the look's own: what
// `scootbg set PHOTO` does natively. Local only: a file the browser reads,
// or an image URL it loads; nothing is uploaded, and the picture is only
// ever drawn as a CSS background (never parsed as anything but an image).
// The test set (../../photos.json) is credited there and in the README.

import manifest from "../../photos.json"
import { sniffImage, MAX_IMAGE_BYTES } from "../look-from-image"
import { state } from "../state"

export interface PhotoEntry {
  id: string
  what: string
  page: string
  photographer: string
  profile: string
  image: string
  sha256: string
}

/** The test set: busy, bright, dark, saturated, foggy, portrait. */
export const PHOTO_SET: readonly PhotoEntry[] = manifest.photos

let objectUrl: string | null = null

function show(url: string | null, name: string | null): void {
  if (objectUrl && objectUrl !== url) {
    URL.revokeObjectURL(objectUrl)
    objectUrl = null
  }
  state.photo = url && name ? { url, name } : null
}

/** Back to the look's own wallpaper. */
export function clearPhoto(): void {
  show(null, null)
}

/** An image URL the lab will load: http(s), or a data: image. Anything else (javascript:, file:) is refused. */
export function photoUrlError(url: string): string | null {
  let u: URL
  try {
    u = new URL(url)
  } catch {
    return "not a URL"
  }
  if (u.protocol === "https:" || u.protocol === "http:") return null
  if (u.protocol === "data:" && /^data:image\/(png|jpeg|gif|webp);/i.test(url)) return null
  return `${u.protocol} URLs are not loaded: give an http(s) link or pick a file`
}

/** Shows a photo from a link, or one of the test set by id. Returns why not, or null. */
export function photoFromUrl(urlOrId: string): string | null {
  const entry = PHOTO_SET.find((p) => p.id === urlOrId)
  const url = entry?.image ?? urlOrId
  const error = photoUrlError(url)
  if (error) return error
  show(url, entry ? `${entry.id} (${entry.photographer})` : url)
  return null
}

/** Shows a photo from a file: PNG, JPEG, GIF or WebP, at most MAX_IMAGE_BYTES. Returns why not, or null. */
export async function photoFromFile(file: Blob, name = "photo"): Promise<string | null> {
  if (file.size > MAX_IMAGE_BYTES) return `${name} is over ${MAX_IMAGE_BYTES >> 20} MiB`
  const head = new Uint8Array(await file.slice(0, 16).arrayBuffer())
  if (!sniffImage(head)) return `${name} is not a PNG, JPEG, GIF or WebP image`
  const url = URL.createObjectURL(file)
  show(url, name)
  objectUrl = url
  return null
}
