// Where aspirational mode badges each surface's gap effects, and which gaps
// each badge names. No Vue and no DOM, so tests pin the rules.
import { GAP_BY_ID, type Surface } from "../fidelity"
import type { GreetVariant } from "../greet"
import type { SurfaceKey } from "../state"

export type BadgePosition = { left?: number; right?: number; top?: number; bottom?: number }

export const BADGE_POSITIONS: Partial<Record<Surface, BadgePosition>> = {
  wallpaper: { left: 16, bottom: 16 },
  windows: { left: 16, bottom: 52 },
  bar: { left: 16, bottom: 88 },
  launcher: { right: 16, bottom: 16 },
  popups: { right: 16, bottom: 88 },
  notifications: { right: 16, bottom: 52 },
  lock: { left: 16, bottom: 16 },
  // Top right: clear of every direction's login stack and of the power row,
  // which sits at the bottom (on the left when the editorial stack is right).
  greeter: { right: 16, top: 16 },
}

/**
 * The greeter directions that draw a panel (Greeter.vue: the card and the
 * column). The editorial and hero directions have no rounded fill but the
 * kit's capsules, which keep round ends, so continuous corners change nothing there.
 */
export const GREETER_PANEL_VARIANTS: readonly GreetVariant[] = ["card", "column"]

/** Whether `surface` draws gap `id` at all as shown (only the greeter's directions differ today). */
function draws(id: string, surface: Surface, greetDrawn: GreetVariant): boolean {
  return !(surface === "greeter" && id === "continuous-corners" && !GREETER_PANEL_VARIANTS.includes(greetDrawn))
}

/**
 * The badge for each shown surface that draws one of `gaps`, its gap ids
 * deduplicated. `greetDrawn` is the direction the greeter draws
 * (greet/direction.ts), not the one asked for.
 */
export function badgeGroups(
  gaps: readonly string[],
  shown: Readonly<Record<SurfaceKey, boolean>>,
  greetDrawn: GreetVariant = "editorial",
): { surface: Surface; ids: string[] }[] {
  // The greeter and the lock each cover the desktop: only their own gaps are badged under them.
  const cover: Surface | null = shown.greeter ? "greeter" : shown.lock ? "lock" : null
  const visible = (s: Surface): boolean => {
    if (cover) return s === cover
    switch (s) {
      case "popups":
        return shown.popup
      case "wallpaper":
      case "windows":
      case "bar":
      case "launcher":
      case "notifications":
        return shown[s]
      default:
        return false
    }
  }
  const by = new Map<Surface, string[]>()
  for (const id of gaps) {
    const g = GAP_BY_ID.get(id)
    if (!g) continue
    for (const s of g.surfaces) if (visible(s) && draws(id, s, greetDrawn)) by.set(s, [...(by.get(s) ?? []), id])
  }
  return [...by].map(([surface, ids]) => ({ surface, ids: [...new Set(ids)] }))
}
