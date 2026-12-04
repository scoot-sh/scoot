// Every WebMCP tool the lab registers has an entry in src/tool-ui.ts, and
// every entry names a registered tool. scripts/a11y-check.cjs checks the
// controls the entries name in a real browser.
import { beforeAll, describe, expect, it } from "vitest"
import "../src/state"
import { pending, TOOL_UI } from "../src/tool-ui"

// The tools as the bridge hands them to the browser (agent.test.ts's fake modelContext).
const registered: string[] = []
beforeAll(async () => {
  const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
  g.window ??= globalThis
  g.document ??= {}
  g.document.modelContext = { registerTool: async (t: { name: string }) => void registered.push(t.name) }
  await import("../src/agent")
  // registerWebMcp hands the tools over in a microtask.
  await new Promise((r) => setTimeout(r, 0))
})

// The tools still waiting for their control or readable panel (the Bar
// tab's, next). The list only shrinks: a tool that gets its
// control comes off it in the same PR, and no tool joins it (a new tool
// lands with its control).
const PENDING = [
  "lab_bar_schema",
  "lab_validate_bar",
  "lab_generate_bar",
  "lab_compose_bar",
  "lab_export_bar",
]

describe("tool-ui manifest", () => {
  it("sees the lab's tools registered", () => {
    expect(registered.length).toBeGreaterThan(40)
    expect(new Set(registered).size).toBe(registered.length)
  })

  it("has an entry for every registered tool", () => {
    expect(registered.filter((name) => !(name in TOOL_UI))).toEqual([])
  })

  it("names no tool that is not registered", () => {
    expect(Object.keys(TOOL_UI).filter((name) => !registered.includes(name))).toEqual([])
  })

  it("gives each entry exactly one kind, and every named control a role and a name", () => {
    for (const [name, entry] of Object.entries(TOOL_UI)) {
      const kinds = (["ui", "reference", "missing", "page"] as const).filter((k) => k in entry)
      expect(kinds, name).toHaveLength(1)
      const controls = "ui" in entry ? [entry.ui, ...(entry.more ?? []).map((m) => m.ui)] : "reference" in entry && entry.panel ? [entry.panel] : []
      for (const control of controls) {
        expect(control.role, name).toMatch(/^[a-z]+$/)
        expect(control.name.trim(), name).not.toBe("")
      }
      if ("missing" in entry) expect(entry.missing.trim(), name).not.toBe("")
    }
  })

  it("keeps `page` for ui-sdk's own tools", () => {
    expect(Object.keys(TOOL_UI).filter((name) => "page" in TOOL_UI[name]!)).toEqual(["snapshot", "query", "act"])
  })

  it("lets no tool become pending that is not on the pinned list", () => {
    const pendingNow = Object.keys(TOOL_UI).filter((name) => pending(TOOL_UI[name]!))
    expect(pendingNow.filter((name) => !PENDING.includes(name)), "a new or existing tool without its control: give it one").toEqual([])
  })

  it("keeps the pinned list to tools still pending, so it only shrinks", () => {
    expect(PENDING.filter((name) => !(name in TOOL_UI) || !pending(TOOL_UI[name]!)), "now has its control: take it off PENDING").toEqual([])
  })

  it("names each of a tool's controls once", () => {
    for (const [name, entry] of Object.entries(TOOL_UI)) {
      if (!("ui" in entry)) continue
      const keys = [entry.ui, ...(entry.more ?? []).map((m) => m.ui)].map((c) => `${c.role} ${c.name}`)
      expect(new Set(keys).size, name).toBe(keys.length)
    }
  })

  it("leaves partial only to what slot B cannot edit yet", () => {
    const partial = Object.entries(TOOL_UI).flatMap(([name, entry]) => ("partial" in entry && entry.partial ? [name] : []))
    expect(partial).toEqual(["lab_export_look", "lab_import_look", "lab_set_tokens"])
  })

  it("counts a reference without its panel as pending", () => {
    expect(pending({ reference: "x" })).toBe(true)
    expect(pending({ reference: "x", panel: { role: "region", name: "x" } })).toBe(false)
    expect(pending({ missing: "x" })).toBe(true)
    expect(pending({ ui: { role: "button", name: "x" } })).toBe(false)
  })
})
