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

// The tools still waiting for their control or readable panel, as of the
// manifest's first version. The list only shrinks: a tool that gets its
// control comes off it in the same PR, and no tool joins it (a new tool
// lands with its control).
const PENDING = [
  "lab_snapshot",
  "lab_describe_tokens",
  "lab_generate_look",
  "lab_describe_catalog",
  "lab_wallpaper_schema",
  "lab_validate_wallpaper",
  "lab_compose_wallpaper",
  "lab_preset_scene",
  "lab_wallpaper_id_map",
  "lab_preview",
  "lab_critique",
  "lab_describe_greeter",
  "lab_set_lock",
  "lab_set_notify_hover",
  "lab_set_notify_fan",
  "lab_set_notifications",
  "lab_set_auth_kit",
  "lab_auth_kit_report",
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
      const control = "ui" in entry ? entry.ui : "reference" in entry ? entry.panel : undefined
      if (control) {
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

  it("counts a reference without its panel as pending", () => {
    expect(pending({ reference: "x" })).toBe(true)
    expect(pending({ reference: "x", panel: { role: "region", name: "x" } })).toBe(false)
    expect(pending({ missing: "x" })).toBe(true)
    expect(pending({ ui: { role: "button", name: "x" } })).toBe(false)
  })
})
