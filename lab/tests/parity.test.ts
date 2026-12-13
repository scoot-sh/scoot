// The drift guard: the lab's verdict on a look must be the real
// `scoot-look validate` verdict. Runs only when SCOOT_LOOK_BIN names the
// binary (`cargo build -p scoot-look`); SCOOT_LOOK_REQUIRE=1 turns a missing
// binary into a failure, which is how CI runs it (`pnpm parity`).
//
// It also re-runs `scoot-look from-pixels` over the `--from-image` pixel maps
// (tests/fixtures/from-image/): the checked-in generation must be what the
// binary prints now, and what the lab's port computes from the same pixels.
//
// Fixtures: the shipped looks as files and as the lab exports them, looks
// from the seed generator, and edge cases. Every fixture must get the same
// accept/refuse verdict from both, for the user and shipped origins; the
// edge cases also pin which verdict that is, so a rule both sides drop
// together still fails here.

import { spawnSync } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { parse } from "smol-toml"
import { afterAll, describe, expect, it } from "vitest"
import { PRESET_ERRORS, PRESETS } from "../src/tokens/presets"
import { generateFromSeeds } from "../src/tokens/seeds"
import { checkLookText, exportLook, importLook } from "../src/tokens/toml"
import type { Origin } from "../src/tokens/validate"
import { MUST_ACCEPT_USER, MUST_REFUSE, SHIPPED_ONLY_REFUSE } from "./fixtures"
import { CASES } from "./from-image-cases"
import { generate, parsePpm } from "../src/tokens/from-image"
import { compositorLook, resolveLook } from "../src/tokens/resolve"
import { floors, wallpaperPairs } from "../src/tokens/wallpaper-contrast"
import type { Look } from "../src/tokens/schema"

const BIN = process.env.SCOOT_LOOK_BIN
const REQUIRE = process.env.SCOOT_LOOK_REQUIRE === "1"
const LOOKS = fileURLToPath(new URL("../../looks", import.meta.url))
const LAB_LOOKS = fileURLToPath(new URL("../src/looks", import.meta.url))
const ADDON_LOOKS = fileURLToPath(new URL("../../addons/looks", import.meta.url))
const looksIn = (root: string) => (existsSync(root) ? readdirSync(root).filter((d) => existsSync(join(root, d, "look.toml"))) : [])
const ORIGINS: Origin[] = ["user", "shipped"]

type Verdict = "accept" | "refuse"
const labVerdict = (text: string, origin: Origin): Verdict => (checkLookText(text, origin).length ? "refuse" : "accept")

let root = ""
let n = 0
function scootVerdict(text: string, origin: Origin): { verdict: Verdict; out: string } {
  if (!root) root = mkdtempSync(join(tmpdir(), "lab-parity-"))
  let name = "x"
  try {
    const raw = parse(text) as { name?: unknown }
    if (typeof raw.name === "string") name = raw.name
  } catch {
    /* scoot-look refuses it too */
  }
  const dir = join(root, String(n++), "look")
  mkdirSync(dir, { recursive: true })
  writeFileSync(join(dir, "look.toml"), text)
  return runBin([dir, "--origin", origin, "--name", name])
}

function runBin(args: string[]): { verdict: Verdict; out: string } {
  const r = spawnSync(BIN!, ["validate", ...args], { encoding: "utf8", timeout: 10_000 })
  if (r.error) throw r.error
  return { verdict: r.status === 0 ? "accept" : "refuse", out: `${r.stdout}${r.stderr}`.trim() }
}

function agree(label: string, text: string, origin: Origin): Verdict {
  const scoot = scootVerdict(text, origin)
  const lab = labVerdict(text, origin)
  const why = lab === "refuse" ? JSON.stringify(checkLookText(text, origin)) : "(lab accepts)"
  expect(lab, `${label} [${origin}]: scoot-look says ${scoot.verdict}: ${scoot.out}\nlab: ${why}`).toBe(scoot.verdict)
  return scoot.verdict
}

/** A small deterministic PRNG, so the seeded fixtures are the same every run. */
function mulberry32(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const hex = (r: () => number) => "#" + Array.from({ length: 3 }, () => Math.floor(r() * 256).toString(16).padStart(2, "0")).join("")

const enabled = !!BIN && existsSync(BIN)

describe("parity with scoot-look validate", () => {
  if (!enabled) {
    it.skipIf(!REQUIRE)("needs SCOOT_LOOK_BIN (cargo build -p scoot-look)", () => {
      expect.fail(`SCOOT_LOOK_REQUIRE=1 but SCOOT_LOOK_BIN (${BIN ?? "unset"}) is not a file`)
    })
    return
  }
  afterAll(() => root && rmSync(root, { recursive: true, force: true }))

  it("covers every shipped, add-on and lab look, and loads them all", () => {
    expect(PRESETS.filter((p) => p.origin === "shipped").map((p) => p.name).sort()).toEqual(looksIn(LOOKS).sort())
    expect(PRESETS.filter((p) => p.origin === "addon").map((p) => p.name).sort()).toEqual(looksIn(ADDON_LOOKS).sort())
    expect(PRESETS.filter((p) => p.origin === "lab").map((p) => p.name).sort()).toEqual(looksIn(LAB_LOOKS).sort())
    expect(PRESET_ERRORS).toEqual([])
  })

  // Lab looks are proposals to ship, and add-on looks are held to the same
  // bar as the shipped ones, so all are validated as the shipped origin.
  it("agrees on every preset directory, as a file and as the lab exports it", () => {
    const rootOf = { shipped: LOOKS, addon: ADDON_LOOKS, lab: LAB_LOOKS } as const
    for (const p of PRESETS) {
      const dir = join(rootOf[p.origin], p.name)
      const real = runBin([dir, "--origin", "shipped"])
      expect(real.verdict, `${p.origin} ${p.name}: ${real.out}`).toBe("accept")
      const text = readFileSync(join(dir, "look.toml"), "utf8")
      for (const origin of ORIGINS) {
        expect(agree(`${p.origin} ${p.name}`, text, origin)).toBe("accept")
        expect(agree(`export of ${p.name}`, exportLook(p.look), origin)).toBe("accept")
      }
    }
  })

  it("agrees on seed-generated looks", () => {
    const r = mulberry32(0x5c007)
    const seeds = [
      { base: "#0e0e0e", accent: "#e57f29", contrast: 60 },
      { base: "#fffcf0", accent: "#205ea6", contrast: 30 },
      { base: "#2b3648", accent: "#ffa45c", contrast: 100 },
      ...Array.from({ length: 40 }, () => ({ base: hex(r), accent: hex(r), contrast: 30 + Math.floor(r() * 71) })),
    ]
    let refused = 0
    for (const s of seeds) {
      const text = exportLook(generateFromSeeds(s, "seeded").look)
      for (const origin of ORIGINS) if (agree(`seeds ${JSON.stringify(s)}`, text, origin) === "refuse") refused++
    }
    // The seeds are meant to pass: a refusal is fine only if both sides agree.
    expect(refused).toBeLessThan(seeds.length)
  })

  it.each(Object.entries(MUST_REFUSE))("refuses: %s", (label, text) => {
    for (const origin of ORIGINS) expect(agree(label, text, origin)).toBe("refuse")
  })

  it.each(Object.entries(MUST_ACCEPT_USER))("accepts for the user origin: %s", (label, text) => {
    expect(agree(label, text, "user")).toBe("accept")
    const shipped = agree(label, text, "shipped")
    expect(shipped).toBe(SHIPPED_ONLY_REFUSE.includes(label) || label === "extends another look" ? "refuse" : "accept")
  })

  it.each(CASES.map((c) => [c.name, c] as const))("from-pixels %s: the fixture is what the binary prints, and the port agrees", (_, c) => {
    const dir = fileURLToPath(new URL("./fixtures/from-image/", import.meta.url))
    const args = ["from-pixels", join(dir, c.pixels), ...(c.polarity ? [`--${c.polarity}`] : [])]
    const r = spawnSync(BIN!, args, { encoding: "utf8", timeout: 10_000 })
    if (r.error) throw r.error
    expect(r.status, r.stderr).toBe(0)
    const fresh = JSON.parse(r.stdout) as Record<string, unknown>
    const fixture = JSON.parse(readFileSync(join(dir, `${c.name}.json`), "utf8")) as Record<string, unknown>
    expect(fresh, `${c.name}.json is stale: rerun scripts/from-image-fixtures.mjs`).toEqual(fixture)
    const port = JSON.parse(JSON.stringify(generate(parsePpm(new Uint8Array(readFileSync(join(dir, c.pixels)))), c.polarity))) as Record<string, unknown>
    const { warnings: _w, ...want } = fresh
    expect(port.palette).toEqual(want.palette)
    expect(port.terminal).toEqual(want.terminal)
    expect(port.polarity).toEqual(want.polarity)
    expect(port.accent_source).toEqual(want.accent_source)
  })

  it("agrees on what the lab exports of each accepted edge case", () => {
    for (const [label, text] of Object.entries(MUST_ACCEPT_USER)) {
      const { look } = importLookOrThrow(text, label)
      for (const origin of ORIGINS) agree(`export of ${label}`, exportLook(look), origin)
    }
  })
})

function importLookOrThrow(text: string, label: string) {
  const r = importLook(text)
  if (!r.look) throw new Error(`${label}: ${JSON.stringify(r.errors)}`)
  return r as { look: NonNullable<typeof r.look> }
}

// The translucent surfaces' pairs over any wallpaper and the opacity floors
// (crates/scoot-look/src/contrast/wallpaper.rs), number for number: the
// lab's port (src/tokens/wallpaper-contrast.ts) against `scoot-look contrast`.
describe("parity with scoot-look contrast (wallpaper pairs and floors)", () => {
  if (!enabled) {
    // The suite above fails a missing binary under SCOOT_LOOK_REQUIRE=1.
    it.skip("needs SCOOT_LOOK_BIN", () => {})
    return
  }
  type Variant = [string, (l: Look) => void]
  const variants: Variant[] = [
    ["as shipped", () => {}],
    ["bar 0.3", (l) => void (l.opacity.bar = 0.3)],
    ["bar 0.55", (l) => void (l.opacity.bar = 0.55)],
    ["bar 0.8, gradient bar", (l) => {
      l.opacity.bar = 0.8
      l.apps.scootbar = { ...(l.apps.scootbar ?? {}), "bar.fill": "gradient" }
    }],
    ["bar override 0.4", (l) => void (l.apps.scootbar = { ...(l.apps.scootbar ?? {}), "bar.opacity": 0.4 })],
    ["popups 0.7, gradient fill", (l) => {
      l.opacity.popups = 0.7
      l.effects.fill = "gradient"
    }],
    ["terminal 0.6", (l) => void (l.opacity.terminal = 0.6)],
    ["bar 0.05", (l) => void (l.opacity.bar = 0.05)],
  ]
  const contrastOf = (text: string, name: string, origin: Origin) => {
    if (!root) root = mkdtempSync(join(tmpdir(), "lab-parity-"))
    const dir = join(root, String(n++), "look")
    mkdirSync(dir, { recursive: true })
    writeFileSync(join(dir, "look.toml"), text)
    const r = spawnSync(BIN!, ["contrast", dir, "--origin", origin, "--name", name], { encoding: "utf8", timeout: 10_000 })
    if (r.error) throw r.error
    expect(r.status, r.stderr).toBe(0)
    return JSON.parse(r.stdout) as {
      pairs: { name: string; foreground: string; background: string; ratio: number; threshold: number; refuses: boolean; fix: string | null }[]
      floors: { bar: number | null; popups: number | null; terminal: number | null }
    }
  }
  const shipped = PRESETS.filter((p) => p.origin === "shipped")
  for (const p of shipped)
    for (const [label, edit] of variants)
      for (const origin of ["shipped", "installed"] as Origin[])
        it(`${p.name} ${label} [${origin}]`, () => {
          const look = importLook(exportLook(p.look)).look!
          edit(look)
          const text = exportLook(look)
          const again = importLook(text).look!
          const r = resolveLook(again)
          const scoot = contrastOf(text, again.name, origin)
          const want = scoot.pairs.filter((x) => x.name.endsWith(" over any wallpaper"))
          const got = wallpaperPairs(again, r, origin)
          expect(got.map((x) => x.name)).toEqual(want.map((x) => x.name))
          got.forEach((x, i) => {
            const w = want[i]!
            expect(x.ratio, x.name).toBeCloseTo(w.ratio, 9)
            expect(x.bg, x.name).toBe(w.background)
            expect(x.fg, x.name).toBe(w.foreground)
            expect(x.refuses, x.name).toBe(w.refuses)
            expect(x.fix, x.name).toBe(w.fix)
          })
          expect(floors(again, r)).toEqual(scoot.floors)
        })
})

// A look's `[wallpaper.variant.*]` are its scene's variants baked
// (wallpaper.<name>.webp beside wallpaper.webp): the look.toml must name
// exactly the scene JSON's variants that scootbg can select (a season is
// lab-only), with the same conditions, and each file must be baked.
describe("parity of a look's wallpaper variants with its scene", () => {
  const scened = looksIn(LOOKS).filter((name) => existsSync(join(LOOKS, name, "wallpaper.scene.json")))
  // afterglow and linen wear photos: today no shipped look has a scene to check.
  if (!scened.length) it.skip("no shipped look wears a scene", () => {})
  for (const name of scened) {
    const dir = join(LOOKS, name)
    it(`${name}: look.toml's variants are its scene's`, () => {
      const look = importLook(readFileSync(join(dir, "look.toml"), "utf8")).look!
      const scene = JSON.parse(readFileSync(join(dir, "wallpaper.scene.json"), "utf8")) as { variants?: { name: string; when: { time?: string; scheme?: string; season?: string } }[] }
      const native = (scene.variants ?? []).filter((v) => v.when.season === undefined)
      const want = Object.fromEntries(native.map((v) => [v.name, { image: `wallpaper.${v.name}.webp`, ...(v.when.time ? { time: v.when.time } : {}), ...(v.when.scheme ? { scheme: v.when.scheme } : {}) }]))
      expect(look.wallpaper?.variant ?? {}).toEqual(want)
      for (const v of native) {
        expect(existsSync(join(dir, `wallpaper.${v.name}.webp`)), `${name}: wallpaper.${v.name}.webp`).toBe(true)
        expect(existsSync(join(dir, `wallpaper.${v.name}.bake.json`)), `${name}: wallpaper.${v.name}.bake.json`).toBe(true)
      }
    })
  }
})

// A look's `[wallpaper] aspects` are its scene's outputs.aspects baked: the
// look.toml must list exactly the scene's aspects in its order (none when
// the scene lists none, or 16:9 alone), and each other aspect must be baked
// beside the image and beside each variant scootbg can show, with its
// manifest.
describe("parity of a look's wallpaper aspects with its scene", () => {
  const scened = looksIn(LOOKS).filter((name) => existsSync(join(LOOKS, name, "wallpaper.scene.json")))
  // afterglow and linen wear photos: today no shipped look has a scene to check.
  if (!scened.length) it.skip("no shipped look wears a scene", () => {})
  for (const name of scened) {
    const dir = join(LOOKS, name)
    it(`${name}: look.toml's aspects are its scene's, each baked`, () => {
      const look = importLook(readFileSync(join(dir, "look.toml"), "utf8")).look!
      const scene = JSON.parse(readFileSync(join(dir, "wallpaper.scene.json"), "utf8")) as { outputs?: { aspects: string[] }; variants?: { name: string; when: { season?: string } }[] }
      const listed = scene.outputs?.aspects ?? []
      expect(look.wallpaper?.aspects?.split(",").map((a) => a.trim()) ?? [], `${name}: look.toml's aspects`).toEqual(listed.length > 1 ? listed : [])
      const stems = ["wallpaper", ...(scene.variants ?? []).filter((v) => v.when.season === undefined).map((v) => `wallpaper.${v.name}`)]
      for (const aspect of listed.slice(1))
        for (const stem of stems)
          for (const ext of ["webp", "bake.json"]) {
            const file = `${stem}.${aspect.replace(":", "x")}.${ext}`
            expect(existsSync(join(dir, file)), `${name}: ${file}`).toBe(true)
          }
    })
  }
})

describe("parity of the compositor's ring colors with scoot-look build", () => {
  if (!enabled) {
    it.skip("needs SCOOT_LOOK_BIN", () => {})
    return
  }
  // Lab == native for the window chrome: the focused ring (shape.ring-chroma)
  // and the inactive edge (shape.ring-edge, #rrggbbaa) the lab draws are the
  // bytes render_scoot writes for every shipped look, widths included.
  it.each(PRESETS.filter((p) => p.origin === "shipped").map((p) => [p.name] as const))("%s", (name) => {
    const out = mkdtempSync(join(tmpdir(), "lab-ring-"))
    try {
      const r = spawnSync(BIN!, ["build", join(LOOKS, name), "--out", out, "--origin", "shipped", "--name", name, "--wallpaper-abs", "/x.webp"], { encoding: "utf8", timeout: 20_000 })
      expect(r.status, `${r.stdout}${r.stderr}`).toBe(0)
      const a = (parse(readFileSync(join(out, "scoot.toml"), "utf8")) as { appearance: Record<string, unknown> }).appearance
      const p = PRESETS.find((x) => x.name === name)!
      const c = compositorLook(p.look, resolveLook(p.look))
      expect({ active: c.activeColor, inactive: c.inactiveColor, width: c.ringWidth, inactiveWidth: c.ringInactiveWidth }).toEqual({
        active: a.focus_ring_active_color,
        inactive: a.focus_ring_inactive_color,
        width: a.focus_ring_width,
        inactiveWidth: a.focus_ring_inactive_width,
      })
    } finally {
      rmSync(out, { recursive: true, force: true })
    }
  })
})
