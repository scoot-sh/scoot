// The agent bridge's argument checks.
import { beforeAll, describe, expect, it } from "vitest"
import { state } from "../src/state"

// agent.ts publishes itself on `window` and registers WebMCP tools on
// `document`; the node test environment has neither.
let lab: typeof import("../src/agent").lab
beforeAll(async () => {
  const g = globalThis as { window?: unknown; document?: unknown }
  g.window ??= globalThis
  g.document ??= {}
  lab = (await import("../src/agent")).lab
})

describe("agent bridge", () => {
  it("setBarLayout refuses anything but example or all", () => {
    expect(lab.setBarLayout("all")).toEqual({ ok: true })
    expect(state.barLayout).toBe("all")
    expect(lab.setBarLayout("sideways" as "all").ok).toBe(false)
    expect(state.barLayout).toBe("all")
  })

  it("importLook returns errors for malformed files, never throws", () => {
    const r = lab.importLook('schema = 1\nname = "x"\ncredits = "me"\n')
    expect(r.ok).toBe(false)
    expect(r.errors.length).toBeGreaterThan(0)
  })

  it("setBadges, setOutput and toggleSurface refuse bad arguments", () => {
    expect(lab.setBadges("false" as unknown as boolean).ok).toBe(false)
    expect(lab.setBadges(false)).toEqual({ ok: true })
    expect(state.badges).toBe(false)
    lab.setBadges(true)
    expect(lab.setOutput("toString" as "1920x1080").ok).toBe(false)
    expect(lab.setOutput("__proto__" as "1920x1080").ok).toBe(false)
    expect(state.output).toBe("1920x1080")
    expect(lab.toggleSurface("agent", "yes" as unknown as boolean).ok).toBe(false)
    expect(lab.toggleSurface("constructor" as "agent").ok).toBe(false)
  })
})
