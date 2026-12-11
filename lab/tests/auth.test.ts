import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import * as auth from "../src/tokens/auth"
import { clockPx, columnX, compact, datePx, shakeOffset } from "../src/tokens/auth"

const rust = readFileSync(fileURLToPath(new URL("../../crates/scootui/src/surface/auth.rs", import.meta.url)), "utf8")
const num = (s: string) => Number(s.replace(/_/g, ""))

describe("the auth tokens (twin of crates/scootui/src/surface/auth.rs)", () => {
  it("keeps every scalar of auth.rs, and auth.rs every scalar of the twin", () => {
    const scalars = new Map<string, number>()
    for (const m of rust.matchAll(/pub const (\w+): (?:u\d+|f32) = ([\d_.]+);/g)) scalars.set(m[1]!, num(m[2]!))
    expect(scalars.size).toBeGreaterThan(50)
    const twin = auth as unknown as Record<string, unknown>
    for (const [name, value] of scalars) expect(twin[name], name).toBe(value)
    for (const [name, value] of Object.entries(twin))
      if (typeof value === "number") expect(scalars.get(name), `${name} is in the twin but not auth.rs`).toBe(value)
  })

  it("keeps the ring, the shake and the scrims", () => {
    const struct = (name: string) => {
      const body = new RegExp(`pub const ${name}: \\w+ = \\w+ \\{([^}]*)\\}`).exec(rust)?.[1]
      if (!body) throw new Error(`no ${name} in auth.rs`)
      const camel = (k: string) => k.replace(/_(\w)/g, (_, c: string) => c.toUpperCase())
      return Object.fromEntries([...body.matchAll(/(\w+): ([\d_]+)/g)].map((m) => [camel(m[1]!), num(m[2]!)]))
    }
    expect(auth.RING).toEqual(struct("RING"))
    expect(auth.SHAKE).toEqual(struct("SHAKE"))
    expect(auth.SCRIM_DARK).toEqual(struct("SCRIM_DARK"))
    expect(auth.SCRIM_LIGHT).toEqual(struct("SCRIM_LIGHT"))
    const stops = /pub const GLOW_STOPS: \[\(u16, u16\); \d+\] = \[([^\]]*)\];/.exec(rust)?.[1]
    if (!stops) throw new Error("no GLOW_STOPS in auth.rs")
    expect(auth.GLOW_STOPS).toEqual([...stops.matchAll(/\((\d+), (\d+)\)/g)].map((m) => [num(m[1]!), num(m[2]!)]))
  })

  it("derives the sizes as auth.rs's tests pin them", () => {
    const clock: [number, number][] = [[1080, 160], [800, 120], [1440, 200], [2160, 200], [900, 136], [768, 112], [719, 88], [600, 72], [480, 72], [0, 72]]
    for (const [h, px] of clock) expect(clockPx(h), `output ${h}`).toBe(px)
    expect(clockPx(Number.MAX_SAFE_INTEGER)).toBe(auth.CLOCK_MAX)
    expect([datePx(160), datePx(120), datePx(200), datePx(0)]).toEqual([22, 17, 28, 0])
    expect([columnX(1920), columnX(1280), columnX(3440), columnX(0)]).toEqual([152, 104, auth.COLUMN_X_MAX, 0])
    expect([compact(800), compact(1080), compact(0)]).toEqual([true, false, true])
  })

  it("shakes as auth.rs's shake_offset does", () => {
    expect(shakeOffset(0)).toBe(0)
    expect(shakeOffset(auth.SHAKE.ms)).toBe(0)
    expect(shakeOffset(Number.NaN)).toBe(0)
    for (const [ms, want] of [[30, 7.66], [90, -4.49], [150, 2.64], [210, -1.55]] as const) expect(shakeOffset(ms)).toBeCloseTo(want, 2)
    for (let ms = 1; ms < auth.SHAKE.ms; ms++) expect(Math.abs(shakeOffset(ms))).toBeLessThan(auth.SHAKE.amplitude)
  })
})
