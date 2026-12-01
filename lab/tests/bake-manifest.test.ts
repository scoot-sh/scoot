// The bake manifest's rules (scripts/manifest.cjs) and the bake's own checks
// (scripts/bake.cjs) that need no browser: which toolchain difference sends
// a re-bake to the perceptual gates, which makes the shipped file stale, the
// CPU flags that count, the WebGL2-on-SwiftShader guard, and that every
// shipped look's manifest is there and still describes the scene, palette and
// what the generator draws from them (the source fingerprint, computed here
// without a browser: any change to the generator that moves a shipped
// picture fails this until the wallpaper is re-baked).
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs"
import { createRequire } from "node:module"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { parse } from "smol-toml"
import { describe, expect, it } from "vitest"
import { jobKey } from "../src/wallpaper/gl/jobs"
import { sceneHash } from "../src/wallpaper/grain"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { validateSpec } from "../src/wallpaper/spec"

type Json = Record<string, unknown>
const require = createRequire(import.meta.url)
// Plain CommonJS scripts (Node runs them as they are): typed here as far as the tests use them.
const manifest = require("../scripts/manifest.cjs") as {
  MANIFEST_VERSION: number
  buildManifest: (o: Json) => Json & { webp: Json }
  environmentDiff: (recorded: Json | null, current: Json | null) => string[]
  sourceDiff: (m: Json, now: Json) => string[]
  bytesDiff: (m: Json, webp: Json, gl: Json[]) => string[]
  writeManifest: (file: string, m: Json) => boolean
  readManifest: (file: string) => Json | null
}
const bake = require("../scripts/bake.cjs") as {
  ARGS: string[]
  SHIP: [number, number]
  cpuFlags: (cpuinfo?: string) => { relevant: string[]; all: string } | null
  assertSwiftShader: <T>(gl: T) => T
  paletteOf: (derive: typeof derivePalette, look: unknown) => ReturnType<typeof derivePalette>
  sourceOf: (ctx: Json, spec: unknown, palette: unknown, size: { w: number; h: number }) => Promise<Json>
}
const LOOKS = resolve(__dirname, "../../looks")

const toolchain = {
  chromium: "158.0.8127.88",
  webgl: "WebGL 2.0 (OpenGL ES 3.0 Chromium)",
  renderer: "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)",
  vendor: "Google Inc. (Google)",
  maxSamples: 4,
  args: [...bake.ARGS],
  cpu: { relevant: ["avx", "avx2", "sse2"], all: "0123456789abcdef" },
}
const source = { svg: "1111111111111111", raster: "2222222222222222", gl: null as string | null, three: null as string | null }
const record = (o: Record<string, unknown> = {}) =>
  manifest.buildManifest({ scene: "looks/x/wallpaper.scene.json", specHash: "aaaaaaaa", look: "x", palette: "bbbbbbbb", size: [2560, 1440], source, webp: { sha256: "c".repeat(64), bytes: 10 }, glLayers: [], toolchain, bakeMs: 900, ...o })
const now = (o: Record<string, unknown> = {}) => ({ specHash: "aaaaaaaa", palette: "bbbbbbbb", size: [2560, 1440], source, ...o })

describe("the bake manifest", () => {
  it("sends only environment differences to the perceptual gates", () => {
    expect(manifest.environmentDiff(toolchain, toolchain)).toEqual([])
    // The unlisted CPU flags are not the environment.
    expect(manifest.environmentDiff(toolchain, { ...toolchain, cpu: { ...toolchain.cpu, all: "other" } })).toEqual([])
    expect(manifest.environmentDiff(toolchain, { ...toolchain, chromium: "159.0.0.1" })).toEqual(["chromium differs"])
    expect(manifest.environmentDiff(toolchain, { ...toolchain, cpu: { relevant: ["sse2"], all: "x" } })).toEqual(["cpu.relevant differs"])
    expect(manifest.environmentDiff(toolchain, { ...toolchain, cpu: null })).toEqual(["cpu.relevant differs"])
    expect(manifest.environmentDiff(null, toolchain)).toEqual(["none recorded"])
  })
  it("calls the shipped file stale when the scene, palette, size or anything our code makes of them moved, adopted or not", () => {
    expect(manifest.sourceDiff(record(), now())).toEqual([])
    expect(manifest.sourceDiff(record(), now({ specHash: "dddddddd" }))[0]).toMatch(/the scene changed/)
    expect(manifest.sourceDiff(record(), now({ palette: "eeeeeeee" }))[0]).toMatch(/palette changed/)
    expect(manifest.sourceDiff(record(), now({ size: [1920, 1080] }))[0]).toMatch(/size changed/)
    expect(manifest.sourceDiff(record(), now({ source: { ...source, svg: "3333333333333333" } }))[0]).toMatch(/draws this scene differently/)
    expect(manifest.sourceDiff(record(), now({ source: { ...source, raster: "3333333333333333" } }))[0]).toMatch(/rasterize or grain code changed/)
    const gl = { ...source, gl: "4444444444444444", three: "0.187.0" }
    expect(manifest.sourceDiff(record({ source: gl }), now({ source: { ...gl, gl: "5555555555555555", three: "0.188.0" } }))).toEqual([
      "the GL renderer bundle changed (4444444444444444 → 5555555555555555; three.js 0.187.0 → 0.188.0)",
    ])
    // A manifest no toolchain reproduces still goes stale on a source change.
    expect(manifest.sourceDiff(record({ source: gl, toolchain: null }), now({ source: { ...gl, gl: "5555555555555555" } }))).toHaveLength(1)
    // One written before the source was recorded is stale.
    expect(manifest.sourceDiff({ ...record(), source: undefined }, now()).length).toBeGreaterThan(0)
    expect(manifest.sourceDiff({ ...record(), version: 2 }, now())[0]).toMatch(/manifest version 2/)
  })
  it("compares a re-bake's bytes: the WebP and each GL layer's RGBA in order", () => {
    const gl = [{ kind: "shader", key: "k", rgba: "1".repeat(16) }]
    const m = record({ glLayers: gl })
    expect(manifest.bytesDiff(m, { sha256: "c".repeat(64), bytes: 10 }, gl)).toEqual([])
    expect(manifest.bytesDiff(m, { sha256: "d".repeat(64), bytes: 10 }, gl)[0]).toMatch(/^WebP dddd/)
    expect(manifest.bytesDiff(m, { sha256: "c".repeat(64), bytes: 10 }, [{ kind: "shader", key: "k", rgba: "2".repeat(16) }])[0]).toMatch(/GL layers' RGBA/)
    expect(manifest.bytesDiff(m, { sha256: "c".repeat(64), bytes: 10 }, [])[0]).toMatch(/RGBA none, the manifest has shader/)
  })
  it("leaves a manifest alone when only the wall time changed, and writes any other change", () => {
    const dir = mkdtempSync(join(tmpdir(), "bake-manifest-"))
    try {
      const file = join(dir, "m.bake.json")
      expect(manifest.writeManifest(file, record())).toBe(true)
      const before = statSync(file).mtimeMs
      expect(manifest.writeManifest(file, record({ bakeMs: 1234 }))).toBe(false)
      expect(JSON.parse(readFileSync(file, "utf8")).bakeMs).toBe(900)
      expect(statSync(file).mtimeMs).toBe(before)
      expect(manifest.writeManifest(file, record({ specHash: "99999999" }))).toBe(true)
      expect(manifest.readManifest(join(dir, "missing.json"))).toBe(null)
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })
})

describe("the bake's checks", () => {
  it("list the CPU flags that pick pixel code paths, sorted, and hash all of them", () => {
    const x86 = bake.cpuFlags("processor\t: 0\nflags\t\t: fpu sse2 avx2 hypervisor sse avx512f pni bmi2 md_clear ssse3 fma f16c avx sse4_1\n")!
    expect(x86.relevant).toEqual(["avx", "avx2", "avx512f", "bmi2", "f16c", "fma", "pni", "sse", "sse2", "sse4_1", "ssse3"])
    expect(x86.all).toMatch(/^[0-9a-f]{16}$/)
    // The order flags are listed in does not matter; any other flag changes only the hash.
    expect(bake.cpuFlags("flags : avx2 sse2 fpu sse4_1 ssse3 pni md_clear hypervisor sse avx512f bmi2 fma f16c avx\n")).toEqual(x86)
    expect(bake.cpuFlags("flags : avx2 sse2 fpu sse4_1 ssse3 pni sse avx512f bmi2 fma f16c avx\n")!.all).not.toBe(x86.all)
    expect(bake.cpuFlags("Features\t: fp asimd evtstrm aes sve2 crc32\n")!.relevant).toEqual(["asimd", "sve2"])
    expect(bake.cpuFlags("model name : nothing\n")).toBe(null)
  })
  it("refuse a browser without WebGL2, or with WebGL on anything but SwiftShader, before any GL job", () => {
    const ok = { version: "WebGL 2.0 (OpenGL ES 3.0 Chromium)", renderer: toolchain.renderer, vendor: toolchain.vendor, maxSamples: 4 }
    expect(bake.assertSwiftShader(ok)).toBe(ok)
    expect(() => bake.assertSwiftShader(null)).toThrow(/no WebGL2 context/)
    expect(() => bake.assertSwiftShader({ ...ok, version: "WebGL 1.0 (OpenGL ES 2.0 Chromium)" })).toThrow(/not WebGL 2/)
    expect(() => bake.assertSwiftShader({ ...ok, renderer: "ANGLE (Intel, Mesa Intel(R) UHD Graphics 620, OpenGL 4.6)" })).toThrow(/not SwiftShader/)
    expect(() => bake.assertSwiftShader({ ...ok, renderer: null })).toThrow(/renderer: hidden/)
  })
})

describe("the shipped looks' manifests", () => {
  const looks = readdirSync(LOOKS).filter((l) => existsSync(join(LOOKS, l, "wallpaper.scene.json")))
  it("are there for every look with a scene, and name the committed WebP, its scene and its palette as they are now", async () => {
    const { createHash } = await import("node:crypto")
    const { specHash } = await import("../src/wallpaper/spec")
    expect(looks.length).toBeGreaterThan(0)
    for (const l of looks) {
      const file = join(LOOKS, l, "wallpaper.bake.json")
      expect(existsSync(file), `${l}: no wallpaper.bake.json (node lab/scripts/wallpapers.cjs ${l})`).toBe(true)
      const m = JSON.parse(readFileSync(file, "utf8"))
      const webp = readFileSync(join(LOOKS, l, "wallpaper.webp"))
      expect(m.version, l).toBe(manifest.MANIFEST_VERSION)
      expect(m.look, l).toBe(l)
      expect(m.size, l).toEqual(bake.SHIP)
      expect(m.webp, `${l}: the manifest does not name the committed WebP: re-bake with wallpapers.cjs`).toEqual({ sha256: createHash("sha256").update(webp).digest("hex"), bytes: webp.length })
      expect(m.specHash, `${l}: the scene changed since its bake: re-bake with wallpapers.cjs`).toBe(specHash(JSON.parse(readFileSync(join(LOOKS, l, "wallpaper.scene.json"), "utf8"))))
      const palette = bake.paletteOf(derivePalette, parse(readFileSync(join(LOOKS, l, "look.toml"), "utf8")))
      expect(m.palette, `${l}: the look's palette changed since its bake: re-bake with wallpapers.cjs`).toBe(sceneHash(palette))
      const spec = validateSpec(readFileSync(join(LOOKS, l, "wallpaper.scene.json"), "utf8")).spec!
      const src = await bake.sourceOf({ renderSpec, defaultGeometry, jobKey }, spec, palette, { w: bake.SHIP[0], h: bake.SHIP[1] })
      expect(m.source, `${l}: the generator draws this look's wallpaper differently since its bake (or the bake's raster or GL code changed): re-bake with wallpapers.cjs`).toEqual(src)
      // Either a toolchain that reproduces the file, or the perceptual comparison it was adopted on.
      expect(m.toolchain !== null || (m.adopted && m.adopted.maxDeltaE <= 2), l).toBe(true)
    }
  })
})
