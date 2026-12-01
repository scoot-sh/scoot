// Where a look's own wallpaper puts its subject (the sun, the crescent, the
// peak), as the `position` scootbg's bloom opens from. scootbg only sees
// pixels, so a look carries this in look.toml (`[wallpaper] position`); the
// lab computes it from the scene and the export writes it. Pure: no DOM, no
// page state.

import type { Look } from "../tokens/schema"
import { resolveLook } from "../tokens/resolve"
import { derivePalette } from "../wallpaper/palette.ts"
import { defaultGeometry, renderSpec } from "../wallpaper/render.ts"
import { validateSpec } from "../wallpaper/spec.ts"

/** Kinds that open from a point: the ones a `position` means something to. */
export const OPENS_FROM_A_POINT = new Set(["bloom", "grow"])

/**
 * The look's scene subject as `X,Y` fractions of the output (two decimals),
 * rendered on the default desktop the shipped wallpapers are baked for;
 * null without a scene or a subject.
 */
export function subjectPosition(look: Look): string | null {
  const v = validateSpec(look.lab?.["wallpaper-scene"])
  if (!v.spec) return null
  const r = resolveLook(look)
  const palette = derivePalette({
    background: r.palette.background,
    foreground: r.palette.foreground,
    accent: r.palette.accent,
    polarity: r.polarity,
    terminal: r.terminal ?? undefined,
  })
  const rendered = renderSpec(v.spec, palette, defaultGeometry(1920, 1080))
  const s = rendered.subjects[0]
  if (!s) return null
  const round = (x: number) => Math.round(Math.min(1, Math.max(0, x)) * 100) / 100
  return `${round(s.x / rendered.comp.W)},${round(s.y / rendered.comp.H)}`
}

/**
 * The look as the export writes it: a bloom or grow without a `position`
 * gets its scene's subject, so scootbg opens it from there.
 */
export function withSubjectPosition(look: Look): Look {
  const wp = look.wallpaper
  if (!wp || wp.position !== undefined || !OPENS_FROM_A_POINT.has(wp.transition ?? "")) return look
  const position = subjectPosition(look)
  return position ? { ...look, wallpaper: { ...wp, position } } : look
}
