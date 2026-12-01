// A user's own color for the initials tile: "one app, one color" become
// "one user, one color", but on a curated hue set. app_color's twelve steps
// include a yellow and an olive (OKLCH 75 and 105) that read as mustard or
// mud on both default looks once searched for contrast; a face-sized tile
// shows that more than a letter tile does. So a user's hue is the login
// name's app_color hash (appHash) over these ten hues, none in the
// yellow-olive band, and its lightness is searched per look so the
// initials read at 4.5:1: a light tile with the look's dark ink on a dark
// look, a deeper tile with its light ink on a light look.

import { appHash } from "../../tokens/app-color"
import { contrastRatio, oklchToHex } from "../../tokens/color"

/** OKLCH hues: coral, amber, green, teal, cyan, azure, blue, indigo, violet, rose. */
export const AVATAR_HUES = [28, 55, 150, 178, 205, 232, 258, 282, 310, 345] as const
export const AVATAR_CHROMA = 0.12

export interface AvatarColor {
  fill: string
  ink: string
  hue: number
}

/** The login name's tile and ink on a look (`dark`, its `background` and `foreground`). */
export function avatarColor(user: string, dark: boolean, bg: string, fg: string): AvatarColor {
  const key = user.trim().toLowerCase()
  const hue = AVATAR_HUES[appHash(key || "?") % AVATAR_HUES.length]!
  // Dark looks: a light tile, the dark background as ink. Light looks: a
  // deep tile, the paper background as ink.
  const ink = bg
  const target = dark ? 0.76 : 0.5
  let fallback: AvatarColor | null = null
  for (let step = 0; step <= 40; step++) {
    const k = Math.ceil(step / 2) * (step % 2 === 1 ? -1 : 1) * (dark ? -1 : 1)
    const l = target + k / 100
    if (l < 0.3 || l > 0.92) continue
    const fill = oklchToHex({ l, c: AVATAR_CHROMA, h: hue })
    fallback ??= { fill, ink, hue }
    if (contrastRatio(ink, fill) >= 4.5) return { fill, ink, hue }
  }
  // A look whose background cannot reach 4.5:1 on any tile: its foreground then.
  return fallback ? { ...fallback, ink: contrastRatio(fg, fallback.fill) > contrastRatio(bg, fallback.fill) ? fg : bg } : { fill: fg, ink: bg, hue }
}
