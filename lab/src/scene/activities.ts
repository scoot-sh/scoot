// Work that apps have going on, as scootbar's `activities` module draws it
// (src/scootbar/activities.blood, painter.blood paint_rings): a ring for each
// notification whose latest update carries a value. Such a card is on the
// stack only while no bar shows its ring.
import { state } from "../state"
import { ALL_MODULES } from "./bar/modules"

export interface Activity {
  app: string
  /** In percent. */
  value: number
  summary: string
}

/** The build of the notification samples (NotifyStack.vue BUILD). */
export const BUILD_ACTIVITY: Activity = { app: "foot", value: 63, summary: "cargo build --release" }
const SAMPLES: Activity[] = [BUILD_ACTIVITY, { app: "firefox", value: 24, summary: "Downloading blood-1.8.tar.zst" }, { app: "nautilus", value: 88, summary: "Copying 212 photos" }]

/** So many have a ring; the rest are a number after them (activities.blood MOST). */
export const MOST_RINGS = 4

/** Whether a bar with these modules is there to show rings. */
export function barShowsActivities(bar: { left: readonly string[]; center: readonly string[]; right: readonly string[] }): boolean {
  const b = state.barLayout === "all" ? ALL_MODULES : bar
  return state.surfaces.bar && [...b.left, ...b.center, ...b.right].includes("activities")
}

/** What goes on: the samples while their switch is on, else the build of the notification samples while that goes on. */
export function activities(): Activity[] {
  if (state.surfaces.activities) return SAMPLES
  return state.surfaces.notifications && state.notifyCount === 3 ? [BUILD_ACTIVITY] : []
}

/** A ring's measures, px, for text of `em` in a bar `height` tall (activities.blood Row.of). */
export function ringRow(em: number, height: number): { side: number; gap: number; stroke: number; letter: number; number: number } {
  const side = Math.max(1, Math.min(Math.round(em * 1.5), height))
  return { side, gap: Math.max(1, Math.round(em * 0.45)), stroke: Math.max(1, Math.round(side * 0.12)), letter: em * 0.64, number: em * 0.85 }
}

/** The letter in a ring and on a card's tile (scootkit/text.blood initial): the name's first letter or digit, a dot without one. */
export function initial(name: string): string {
  return /[\p{L}\p{N}]/u.exec(name)?.[0].toUpperCase() ?? "•"
}
