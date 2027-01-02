// The bar-design spec, generator and agent tools. The golden bar.toml files
// under fixtures/bar-generator/ are what fixed seeds generate;
// UPDATE_GOLDEN=1 rewrites them. Each is also checked by the real binary
// when one is built: SCOOTBAR=/path/to/scootbar runs
// `scootbar daemon --check --config FILE` on every golden.

import { spawnSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, writeFileSync, mkdirSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { parse, stringify } from "smol-toml"
import { beforeAll, describe, expect, it, onTestFinished } from "vitest"
import { native } from "./native"
import { BAR_MOODS, critiqueBar, generateBar, rng } from "../src/bar/generate"
import { BAR_MODULES, BAR_TOML_PATH, barCost, barJsonSchema, barToml, validateBar, type BarDesign } from "../src/bar/spec"
import { DEFAULT_BAR_SOURCE } from "../src/tokens/default-bar"
import { desktopFromExamples } from "../src/tokens/desktop"
import { state } from "../src/state"
import { barSettings, lookNix } from "../src/tokens/nix"
import { barLook, resolveLook } from "../src/tokens/resolve"
import { PRESETS } from "../src/tokens/presets"
import { withBarAppColors } from "./scene-look"
import { moduleView, type Sample } from "../src/scene/bar/modules"

const GOLDEN = fileURLToPath(new URL("./fixtures/bar-generator/", import.meta.url))
/** The goldens: seed, mood, look. */
const GOLDENS = [
  [1, "calm", "afterglow"],
  [2, "dense", "afterglow"],
  [3, "floating", "afterglow"],
  [4, "flush", "linen"],
  [5, "floating", "linen"],
  [7, undefined, "afterglow"],
] as const
const goldenName = ([seed, mood, look]: (typeof GOLDENS)[number]) => `seed-${seed}-${mood ?? "any"}-${look}.toml`

const base: BarDesign = {
  version: 1,
  left: ["workspaces", "minimap", "window-title"],
  center: [],
  right: ["network", "volume", "battery", "bluetooth", "media", "brightness", "tray", "notifications", "clock", "power"],
  shape: "span",
  chrome: "none",
  margin: "gap",
  radius: 14,
  padding: 10,
  spacing: 2,
  opacity: 0.86,
  workspaces: "pill",
  titleDot: true,
}

describe("bar design spec", () => {
  it("accepts the default bar's structure, and its bar.toml reads back as that design", () => {
    const v = validateBar(base)
    expect(v.errors).toEqual([])
    const d = desktopFromExamples({ bar: barToml(base) }).bar
    expect([d.left, d.center, d.right]).toEqual([base.left, base.center, base.right])
    expect([d.shape, d.chrome, d.radius, d.padding, d.spacing, d.opacity, d.ws.pillShape, d.marginGap, d.titleDot]).toEqual(["span", "none", 14, 10, 2, 0.86, "pill", true, true])
    // The default's module tables ride along (icons, the notifications bell).
    const t = parse(barToml(base)) as Record<string, Record<string, unknown>>
    const def = parse(DEFAULT_BAR_SOURCE) as Record<string, Record<string, unknown>>
    expect(t.network!["icon-path"]).toBe(def.network!["icon-path"])
    expect(t.bell).toEqual({ notifications: {} })
    expect(t["window-title"]).toEqual({ "max-width": 360, "app-dot": true })
  })

  it("refuses bad input with a reason per field", () => {
    expect(validateBar(null).errors[0]).toMatch(/object/)
    expect(validateBar([]).ok).toBe(false)
    const v = validateBar({ ...base, left: ["workspaces", "workspaces", "launcher"], radius: 15, opacity: Number.NaN, shape: "round", extra: 1 })
    expect(v.ok).toBe(false)
    expect(v.errors).toEqual(
      expect.arrayContaining([
        "extra: not a bar design field",
        "left: workspaces is already placed",
        expect.stringMatching(/^left: "launcher" is not a module/),
        "shape: one of span, islands, island",
        "radius: a whole number from 0 to 14",
        "opacity: a number from 0.5 to 1",
      ]),
    )
    expect(validateBar({ ...base, left: [], right: [] }).errors).toEqual(["left, center, right: the bar shows nothing"])
    expect(validateBar({ ...base, shape: "islands", margin: "flush" }).errors[0]).toMatch(/needs margin "gap"/)
    expect(validateBar({ ...base, radius: 1.5 }).ok).toBe(false)
    expect(validateBar({ ...base, version: 2 }).ok).toBe(false)
    expect(validateBar({ ...base, workspaces: "underline", chrome: "chips" }).warnings[0]).toMatch(/underline/)
  })

  it("names every field in the schema, and only modules the default bar places", () => {
    const s = barJsonSchema() as { required: string[]; properties: Record<string, unknown> }
    expect(Object.keys(s.properties).sort()).toEqual([...s.required].sort())
    expect(Object.keys(s.properties).sort()).toEqual(Object.keys(base).sort())
    const def = parse(DEFAULT_BAR_SOURCE) as Record<string, string[]>
    expect([...def.left!, ...def.center!, ...def.right!].sort()).toEqual([...BAR_MODULES].sort())
  })

  it("costs a design from the measured table, and says when it borrows", () => {
    expect(barCost({ shape: "span", chrome: "none" })).toMatchObject({ fullUs: 174.3, tickUs: 1.3, basis: "measured" })
    expect(barCost({ shape: "island", chrome: "chips" }).basis).toBe("islands/chips")
    expect(barCost({ shape: "islands", chrome: "separators" }).basis).toBe("islands/none")
  })
})

describe("bar generator", () => {
  it("is deterministic and refuses bad options", () => {
    expect(generateBar({ seed: 42 })).toEqual(generateBar({ seed: 42 }))
    expect(rng(1)()).toBe(rng(1)())
    expect(generateBar({ seed: -1 }).ok).toBe(false)
    expect(generateBar({ seed: 1.5 }).ok).toBe(false)
    expect(generateBar({ seed: 2 ** 32 }).ok).toBe(false)
    expect(generateBar({ seed: 1, mood: "loud" }).ok).toBe(false)
    expect(generateBar({ seed: 1, look: "nope" }).ok).toBe(false)
    expect(generateBar({ seed: 1, bogus: 1 }).ok).toBe(false)
    expect(generateBar(null).ok).toBe(false)
    expect(generateBar("1").ok).toBe(false)
  })

  it("keeps each mood's rules across many seeds", () => {
    for (let seed = 0; seed < 200; seed++)
      for (const mood of BAR_MOODS) {
        const g = generateBar({ seed, mood })
        if (!g.ok) throw new Error(g.error)
        const d = g.design
        expect(validateBar(d).errors).toEqual([])
        if (d.shape !== "span") expect(d.margin).toBe("gap")
        if (d.workspaces === "underline") expect(d.chrome).not.toBe("chips")
        if (d.chrome === "chips" && d.radius === 0) expect(d.workspaces).toBe("square")
        const all = [...d.left, ...d.center, ...d.right]
        if (mood === "dense") expect(all.sort()).toEqual([...BAR_MODULES].sort())
        if (mood === "calm") {
          expect(all).not.toContain("minimap")
          expect(d.right.indexOf("media")).toBeLessThan(d.right.indexOf("network"))
        }
        if (mood === "flush") expect([d.margin, d.shape, d.radius]).toEqual(["flush", "span", 0])
        if (mood === "floating") expect(d.shape).not.toBe("span")
        if (d.shape === "island") expect(g.critique.widths.total).toBeLessThan(0.55 * g.critique.widths.available)
      }
  })

  it("scores chips down on a palette where the hover step vanishes", () => {
    const chips = { ...base, chrome: "chips" as const }
    expect(critiqueBar(chips, { background: "#101010", foreground: "#f0f0f0" }).parts.chips).toBe(1)
    expect(critiqueBar(chips, { background: "#808080", foreground: "#8a8a8a" }).parts.chips).toBe(0)
    expect(critiqueBar({ ...base, shape: "island" }, { background: "#101010", foreground: "#f0f0f0" }).parts.fit).toBeLessThan(1)
  })

  it("writes the golden bar.toml for fixed seeds", () => {
    mkdirSync(GOLDEN, { recursive: true })
    for (const g of GOLDENS) {
      const [seed, mood, look] = g
      const r = generateBar({ seed, ...(mood ? { mood } : {}), look })
      if (!r.ok) throw new Error(r.error)
      const file = `${GOLDEN}${goldenName(g)}`
      if (process.env.UPDATE_GOLDEN) writeFileSync(file, r.toml)
      expect(r.toml, goldenName(g)).toBe(readFileSync(file, "utf8"))
    }
  })

  it.skipIf(!process.env.SCOOTBAR)("every golden passes scootbar daemon --check", () => {
    for (const g of GOLDENS) {
      const file = `${GOLDEN}${goldenName(g)}`
      expect(existsSync(file)).toBe(true)
      const r = spawnSync(process.env.SCOOTBAR!, ["daemon", "--check", "--config", file], { encoding: "utf8", timeout: 30_000 })
      expect(r.status, `${goldenName(g)}: ${r.stdout}${r.stderr}`).toBe(0)
    }
  })
})

const read = (rel: string) => readFileSync(fileURLToPath(new URL(rel, import.meta.url)), "utf8")
const goldenDesktop = (name: string) => desktopFromExamples({ bar: readFileSync(`${GOLDEN}${name}`, "utf8") })

describe("bar.toml path, look.nix and the title dot", () => {
  it("names the file scootbar reads", () => {
    expect(native("scootbar/config_parse.blood")).toContain('if base != "" { return .Some("${base}/scoot/bar.toml") }')
    expect(native("scootbar/config_parse.blood")).toContain('.Some("${home}/.config/scoot/bar.toml")')
    expect(BAR_TOML_PATH).toBe("~/.config/scoot/bar.toml ($XDG_CONFIG_HOME/scoot/bar.toml)")
    for (const f of ["../src/agent.ts", "../src/bar/apply.ts", "../src/bar/spec.ts", "../README.md"]) expect(read(f), f).not.toMatch(/config\/scootbar/)
  })

  it("keeps the default's [bar] keys and overrides only the design's", () => {
    const def = (parse(DEFAULT_BAR_SOURCE) as Record<string, Record<string, unknown>>).bar!
    const gap = (parse(barToml(base)) as Record<string, Record<string, unknown>>).bar!
    for (const k of Object.keys(def)) expect(gap, k).toHaveProperty(k)
    const flush = (parse(barToml({ ...base, margin: "flush", radius: 0 })) as Record<string, Record<string, unknown>>).bar!
    expect(flush.margin).toBeUndefined()
    expect(flush.radius).toBe(0)
  })

  it("never throws on hostile module entries", () => {
    const cyclic: unknown[] = []
    cyclic.push(cyclic)
    for (const m of [10n, cyclic, Symbol("x"), { toJSON: () => { throw new Error("no") } }, "x".repeat(10_000)])
      expect(validateBar({ ...base, left: [m] }).ok).toBe(false)
  })

  it("draws no title dot with app-dot = false, and look.nix says so", () => {
    const look = PRESETS.find((p) => p.name === "afterglow")!.look
    const r = resolveLook(look)
    const sample: Sample = { title: "t", app: "foot", clock: "9:06", look: "afterglow", volume: 49, showAll: false, unread: 0, dnd: false, agent: null, activities: [] }
    const off = desktopFromExamples({ bar: barToml({ ...base, titleDot: false }) })
    const on = desktopFromExamples({ bar: barToml(base) })
    expect(moduleView("window-title", barLook(look, r, off), sample, false)?.dot).toBeUndefined()
    expect(moduleView("window-title", barLook(look, r, on), sample, false)?.dot).toMatch(/^#/)
    expect((barSettings(off)["window-title"] as Record<string, unknown>)["app-dot"]).toBe(false)
    expect(lookNix(look, off)).toMatch(/\bapp-dot = (lib\.mkDefault )?false;/)
  })

  it("lets the user's [minimap] app-colors win over the look's, as scootbar does", () => {
    const look = PRESETS.find((p) => p.name === "afterglow")!.look
    const r = resolveLook(look)
    const withMinimap = (value?: boolean) => {
      const t = parse(barToml(base)) as Record<string, unknown>
      if (value !== undefined) t.minimap = { ...(t.minimap as object), "app-colors": value }
      return desktopFromExamples({ bar: stringify(t) })
    }
    // afterglow keeps app colors out of its bar; a user's bar.toml can bring them back.
    expect(barLook(look, r, withMinimap()).minimapAppColors).toBe(false)
    expect(barLook(look, r, withMinimap(true)).minimapAppColors).toBe(true)
    // A look that leaves the app colors on (scootbar's default): a user's bar.toml can turn them off.
    const colorful = withBarAppColors(look)
    expect(barLook(colorful, resolveLook(colorful), withMinimap(false)).minimapAppColors).toBe(false)
    expect(barLook(colorful, resolveLook(colorful), withMinimap()).minimapAppColors).toBe(true)
  })

  it("carries every module table of a generated bar into look.nix's settings", () => {
    for (const name of ["seed-1-calm-afterglow.toml", "seed-3-floating-afterglow.toml", "seed-4-flush-linen.toml"]) {
      const s = barSettings(goldenDesktop(name)) as Record<string, Record<string, unknown>>
      expect(s.bell, name).toEqual({ notifications: {} })
      expect(s.media!["max-width"], name).toBe(240)
      expect(s.bluetooth!["connected-only"], name).toBe(true)
      expect(s.bluetooth!["show-text"], name).toBe(false)
    }
  })

  it("writes no cleared value back from the bar.toml's tables", () => {
    const afterglow = PRESETS.find((p) => p.name === "afterglow")!
    expect((barSettings(afterglow.desktop).workspaces as Record<string, unknown>)["pill-shape"]).toBe("pill")
    const d = structuredClone(afterglow.desktop)
    d.bar.ws = {}
    d.bar.titleDot = undefined
    d.bar.bluetoothConnectedOnly = false
    d.bar.icons = {}
    const s = barSettings(d) as Record<string, Record<string, unknown>>
    for (const k of ["pill-shape", "pill-inset", "item-gap", "margin", "disc", "display"]) expect(s.workspaces?.[k], k).toBeUndefined()
    expect(s["window-title"]).not.toHaveProperty("app-dot")
    expect(s.bluetooth ?? {}).not.toHaveProperty("connected-only")
    expect(JSON.stringify(s)).not.toMatch(/"icon/)
    // The tables themselves stay: a bell table defines its module.
    const g = goldenDesktop("seed-1-calm-afterglow.toml")
    g.bar.icons = {}
    expect((barSettings(g) as Record<string, unknown>).bell).toEqual({ notifications: {} })
  })

  it.skipIf(!process.env.SCOOTBAR)("look.nix's bar settings, written as TOML, pass scootbar daemon --check", () => {
    const dir = mkdtempSync(join(tmpdir(), "bar-nix-"))
    onTestFinished(() => rmSync(dir, { recursive: true, force: true }))
    for (const name of ["seed-1-calm-afterglow.toml", "seed-3-floating-afterglow.toml", "seed-4-flush-linen.toml"]) {
      const file = join(dir, name)
      writeFileSync(file, stringify(barSettings(goldenDesktop(name))))
      const r = spawnSync(process.env.SCOOTBAR!, ["daemon", "--check", "--config", file], { encoding: "utf8", timeout: 30_000 })
      expect(r.status, `${name}: ${r.stdout}${r.stderr}`).toBe(0)
    }
  })
})

describe("bar agent tools", () => {
  let lab: typeof import("../src/agent").lab
  const tools = new Map<string, { execute: (i: Record<string, unknown>) => unknown }>()
  beforeAll(async () => {
    const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
    g.window ??= globalThis
    g.document ??= {}
    const prev = g.document.modelContext as { registerTool?: (t: { name: string; execute: (i: Record<string, unknown>) => unknown }) => Promise<void> } | undefined
    g.document.modelContext = {
      registerTool: async (t: { name: string; execute: (i: Record<string, unknown>) => unknown }) => {
        tools.set(t.name, t)
        await prev?.registerTool?.(t)
      },
    }
    lab = (await import("../src/agent")).lab
  })

  it("generates onto the stage, exports what it drew, and refuses an edited bar", () => {
    const r = lab.generateBar({ seed: 3, mood: "floating" }) as { ok: boolean; design: BarDesign; toml: string }
    expect(r.ok).toBe(true)
    expect(state.barLayout).toBe("example")
    expect(state.desktop.bar.shape).toBe(r.design.shape)
    expect(state.desktop.bar.left).toEqual(r.design.left)
    const e = lab.exportBar() as { ok: boolean; toml: string }
    expect(e).toMatchObject({ ok: true, toml: r.toml })
    state.desktop.bar.padding = 3
    expect(lab.exportBar().ok).toBe(false)
    expect(lab.composeBar(base).ok).toBe(true)
    expect(lab.exportBar()).toMatchObject({ ok: true, design: base })
  })

  it("composing into slot b leaves slot a's bar and the shared layout alone", () => {
    expect(lab.compare("linen").ok).toBe(true)
    state.barLayout = "default"
    const a = JSON.stringify(state.desktop.bar)
    const r = lab.composeBar({ ...base, shape: "islands" }, "b") as { ok: boolean; warnings: string[] }
    expect(r.ok).toBe(true)
    expect(r.warnings.some((w) => w.includes("setBarLayout"))).toBe(true)
    expect(state.barLayout).toBe("default")
    expect(JSON.stringify(state.desktop.bar)).toBe(a)
    expect(state.compare!.desktop.bar.shape).toBe("islands")
    expect(lab.exportBar("b")).toMatchObject({ ok: true })
    lab.compare(null)
    expect(lab.composeBar(base, "b").ok).toBe(false)
  })

  it("returns { ok: false, error } on bad input, through the tools too", () => {
    expect(lab.composeBar({ ...base, chrome: "glass" })).toMatchObject({ ok: false })
    expect(lab.composeBar(base, "c" as "a").ok).toBe(false)
    expect(lab.generateBar({ seed: "x" }).ok).toBe(false)
    expect(lab.exportBar("z" as "a").ok).toBe(false)
    expect((lab.validateBar(undefined) as { ok: boolean }).ok).toBe(false)
    for (const name of ["lab_bar_schema", "lab_validate_bar", "lab_generate_bar", "lab_compose_bar", "lab_export_bar"]) expect(tools.has(name), name).toBe(true)
    expect(tools.get("lab_generate_bar")!.execute({ seed: 9, mood: "dense", slot: "a" })).toMatchObject({ ok: true, mood: "dense" })
    expect(tools.get("lab_compose_bar")!.execute({ spec: 5 })).toMatchObject({ ok: false })
    expect(lab.barSchema()).toMatchObject({ title: "scootbar bar design" })
  })
})
