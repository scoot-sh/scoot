// scoot's motion curves as CSS easing functions. The spring is the exact
// 65-entry table from src/scoot/motion.blood (underdamped,
// ζ 0.6, ~9.5% overshoot); ease-out is `1 − (1−p)³`; "bounce" blends them
// like easing.rs:131-145. Emitted as CSS `linear()` so a transition follows
// the same curve the compositor and shell apps use.

export const SPRING_TABLE = [
  0, 0.005722, 0.021877, 0.046999, 0.079705, 0.118695, 0.16276, 0.210781, 0.261736, 0.314691, 0.368808, 0.423338,
  0.477619, 0.531074, 0.583206, 0.633594, 0.681888, 0.727804, 0.771121, 0.811673, 0.849347, 0.884074, 0.915828,
  0.944619, 0.970489, 0.993507, 1.013767, 1.03138, 1.046476, 1.059194, 1.069685, 1.078105, 1.084615, 1.089376,
  1.092551, 1.094299, 1.094775, 1.094131, 1.092513, 1.090057, 1.086895, 1.083148, 1.078931, 1.074349, 1.069498,
  1.064465, 1.059329, 1.05416, 1.04902, 1.043964, 1.039037, 1.034279, 1.029722, 1.025393, 1.021312, 1.017495,
  1.01395, 1.010686, 1.007703, 1.005001, 1.002576, 1.00042, 0.998524, 0.996878, 1.0,
] as const

export const easeOut = (p: number) => 1 - (1 - p) ** 3

/** The baked spring, lerped between table entries, endpoints pinned. */
export function spring(p: number): number {
  if (p <= 0) return 0
  if (p >= 1) return 1
  const f = p * (SPRING_TABLE.length - 1)
  const i = Math.floor(f)
  const a = SPRING_TABLE[i]!
  const b = SPRING_TABLE[i + 1] ?? 1
  return a + (b - a) * (f - i)
}

/** Shell-app curve: `easeOut + bounce·(spring − easeOut)`. */
export function bounced(p: number, bounce: number): number {
  const e = easeOut(p)
  return e + Math.max(0, Math.min(1, bounce)) * (spring(p) - e)
}

function linearFn(f: (p: number) => number, samples = 40): string {
  const pts: string[] = []
  for (let i = 0; i <= samples; i++) pts.push(f(i / samples).toFixed(4))
  return `linear(${pts.join(", ")})`
}

export type Curve = "none" | "ease-out" | "spring" | "linear"

/** A CSS easing for a scoot curve (bounce applies to `spring`). */
export function cssEasing(curve: Curve, bounce = 1): string {
  switch (curve) {
    case "linear":
      return "linear"
    case "spring":
      return linearFn((p) => bounced(p, bounce), 64)
    default:
      return linearFn(easeOut, 24)
  }
}

/** The CSS transition of the windows, from scoot's `[animation]`; "none" when nothing may move. */
export function slideCss(a: { enabled: boolean; durationMs: number; easing: string }, still: boolean): string {
  if (still || !a.enabled || a.durationMs === 0) return "none"
  const ease = cssEasing(a.easing === "spring" ? "spring" : a.easing === "linear" ? "linear" : "ease-out")
  return ["left", "top", "width", "height"].map((p) => `${p} ${a.durationMs}ms ${ease}`).join(", ")
}
