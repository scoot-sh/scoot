import type { GapId } from "./gap-ids"

export type CpuCost = "free" | "cheap" | "moderate" | "expensive"

/** The surfaces a gap can show on. */
export const GAP_SURFACES = ["wallpaper", "windows", "bar", "popups", "launcher", "notifications", "osd", "lock", "greeter"] as const

export type Surface = (typeof GAP_SURFACES)[number]

/** One gap: src/fidelity/gaps/<id>.ts. */
export interface GapEffect {
  id: GapId
  title: string
  /** What scoot would need, and why it is not native today. */
  description: string
  cost: CpuCost
  /** How scoot could get it cheaply (from research-b), when there is a way. */
  cheaperPath?: string
  /** Which lab token(s) switch it on. */
  tokens: string[]
  /** Surfaces it shows on. */
  surfaces: Surface[]
  /** Whether the lab draws it (false: the token model expresses it only). */
  rendered: boolean
}

/** One place the lab draws a native effect a little differently: src/fidelity/approximations/<id>.ts. */
export interface LabApproximation {
  id: string
  /** What differs, and why it does not change what the picture shows. */
  what: string
}
