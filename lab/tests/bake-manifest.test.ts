// The bake manifest's rules (scripts/manifest.cjs) and the bake's own checks
// (scripts/bake.cjs) that need no browser: which toolchain difference sends
// a re-bake to the perceptual gates, which makes the shipped file stale, the
// CPU flags that count, the WebGL2-on-SwiftShader guard, and that every
// shipped look's manifest is there and still describes the scene, palette and
// what the generator draws from them (the source fingerprint, computed here
// without a browser: any change to the generator that moves a shipped
// picture fails this until the wallpaper is re-baked).
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs"
import { execFileSync } from "node:child_process"
import { createRequire } from "node:module"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { parse } from "smol-toml"
import { describe, expect, it } from "vitest"
import { jobKey } from "../src/wallpaper/gl/jobs"
import { sceneHash } from "../src/wallpaper/grain"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { LIMITS, validateSpec } from "../src/wallpaper/spec"
import { registerFixtureStages } from "./chain/fixture-stages"
import { SHIPPED_STAGES } from "../src/wallpaper/chain/stages/index"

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
  codeHash: (text: string) => string
  rasterHash: (source?: string) => string
  rasterize: (...a: unknown[]) => unknown
  MAX_MB: number
  MAX_MS: number
  BakeTimeout: new (m: string) => Error
  bakeLimits: (args: string[]) => { maxMs: number; maxMb: number; rest: string[] }
  estimateBytes: (w: number, h: number, jobs: { w: number; h: number }[], samples?: number, chain?: { targetPixels: number; gbuffer: boolean } | null) => number
  chainBuffers: (job: unknown, w: number, h: number) => Promise<{ targetPixels: number; gbuffer: boolean } | null>
  MSAA_SAMPLES: number
  withDeadline: <T>(browser: { close: () => Promise<void> }, label: string, ms: number, fn: () => Promise<T>) => Promise<T>
}
const LOOKS = resolve(__dirname, "../../looks")
const SCENES = resolve(__dirname, "../src/scenes")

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
      // Memory is a measurement too: a manifest from before it is not rewritten for it, nor for a new peak.
      expect(manifest.writeManifest(file, record({ specHash: "99999999", memory: { estimateMb: 44, jsHeapPeakMb: 3.1 } }))).toBe(false)
      expect(JSON.parse(readFileSync(file, "utf8")).memory).toBeUndefined()
      expect(manifest.writeManifest(file, record({ memory: { estimateMb: 44, jsHeapPeakMb: 3.1 } }))).toBe(true)
      expect(manifest.writeManifest(file, record({ memory: { estimateMb: 44, jsHeapPeakMb: 9.9 } }))).toBe(false)
      expect(JSON.parse(readFileSync(file, "utf8")).memory).toEqual({ estimateMb: 44, jsHeapPeakMb: 3.1 })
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

describe("the source fingerprint's code hashes", () => {
  it("ignore comments, whitespace and a bundler's path annotations, and see any change to the code", () => {
    const code = "function f(a) {\n  return a * 2 + 1\n}\nf(3)"
    expect(bake.codeHash("// lab/src/wallpaper/gl/terrain.ts\n" + code.replace("return", "/* why */ return").replace("\n  ", "\n\t\t"))).toBe(bake.codeHash(code))
    expect(bake.codeHash("// src/wallpaper/gl/terrain.ts\n" + code)).toBe(bake.codeHash(code))
    expect(bake.codeHash(code.replace("2", "3"))).not.toBe(bake.codeHash(code))
    // A regex with comment-like text, a template literal and a string keep their contents.
    const tricky = "const r = /\\/\\/x/g; const t = `a ${1} // b`; const s = '/* c */'"
    expect(bake.codeHash(tricky)).not.toBe(bake.codeHash(tricky.replace("// b", "// c")))
    expect(bake.codeHash(tricky)).not.toBe(bake.codeHash(tricky.replace("/* c */", "/* d */")))
  })
  it("leave the raster hash alone for a comment inside rasterize, and move it for a code change", () => {
    const src = bake.rasterize.toString()
    expect(bake.rasterHash(src.replace("{", "{\n  // a note that changes no pixel\n"))).toBe(bake.rasterHash())
    expect(bake.rasterHash(src.replace("1664525", "1664527"))).not.toBe(bake.rasterHash())
  })
  it("give the GL bundle the same hash from any working directory", () => {
    const at = (cwd: string) =>
      execFileSync(process.execPath, ["-e", `require(${JSON.stringify(resolve(__dirname, "../scripts/bake.cjs"))}).glSourceHash().then((h) => process.stdout.write(h))`], { cwd, encoding: "utf8" })
    const fromRoot = at(resolve(__dirname, "../.."))
    expect(fromRoot).toMatch(/^[0-9a-f]{16}$/)
    expect(at(resolve(__dirname, ".."))).toBe(fromRoot)
    expect(at(resolve(__dirname, "../scripts"))).toBe(fromRoot)
  }, 60_000)
  it("fingerprint a styled scene's chain: its job in the SVG hash, and the page bundle that runs it", async () => {
    const off = registerFixtureStages()
    try {
      const palette = bake.paletteOf(derivePalette, parse(readFileSync(join(LOOKS, "afterglow", "look.toml"), "utf8")))
      const scene = { version: 1, seed: 5, grain: 0, layers: [{ type: "sky" }] }
      const source = (style?: unknown[]) => bake.sourceOf({ renderSpec, defaultGeometry, jobKey }, validateSpec(style ? { ...scene, style } : scene).spec!, palette, { w: 1920, h: 1080 })
      const plain = await source()
      const styled = await source([{ type: "invert" }])
      expect(plain.gl).toBeNull()
      expect(styled.gl).toMatch(/^[0-9a-f]{16}$/)
      expect(styled.svg).not.toBe(plain.svg)
      expect((await source([{ type: "invert", amount: 0.5 }])).svg).not.toBe(styled.svg)
      expect(await source([])).toEqual(plain)
    } finally {
      off()
    }
  }, 60_000)
})

describe("the bake's bounds", () => {
  it("read --max-ms and --max-mb, leaving the other args, and refuse a value that is not a positive number", () => {
    expect(bake.bakeLimits(["afterglow", "--svg"])).toEqual({ maxMs: bake.MAX_MS, maxMb: bake.MAX_MB, rest: ["afterglow", "--svg"] })
    expect(bake.bakeLimits(["--max-ms", "500", "linen", "--max-mb", "64"])).toEqual({ maxMs: 500, maxMb: 64, rest: ["linen"] })
    expect(bake.bakeLimits(["--max-ms=500", "linen", "--max-mb=64"])).toEqual({ maxMs: 500, maxMb: 64, rest: ["linen"] })
    for (const bad of [["--max-ms"], ["--max-ms", "0"], ["--max-mb", "-1"], ["--max-mb", "lots"], ["--max-ms", "Infinity"], ["--max-ms="], ["--max-mb=x"]]) expect(() => bake.bakeLimits(bad), bad.join(" ")).toThrow(/positive number/)
    // setTimeout fires at once past 2^31 - 1 ms: refused, not a kill in 1 ms.
    expect(bake.bakeLimits(["--max-ms", String(2 ** 31 - 1)]).maxMs).toBe(2 ** 31 - 1)
    expect(() => bake.bakeLimits(["--max-ms", String(2 ** 31)])).toThrow(/at most 2147483647/)
    // The refusal prints the defaults from the constants, so no usage text can drift from them.
    expect(() => bake.bakeLimits(["--max-gb", "1"])).toThrow(`--max-gb: not a bake flag (--max-ms N, default ${bake.MAX_MS}; --max-mb N, default ${bake.MAX_MB})`)
  })
  it("estimate a job's buffers: three frames, and per GL layer its MSAA samples plus three", () => {
    const frame = 2560 * 1440 * 4
    expect(bake.estimateBytes(2560, 1440, [])).toBe(3 * frame)
    expect(bake.estimateBytes(2560, 1440, [{ w: 2560, h: 1440 }])).toBe(3 * frame + 7 * frame)
    expect(bake.estimateBytes(2560, 1440, [{ w: 2560, h: 1440 }], 8)).toBe(3 * frame + 11 * frame)
    // A style chain: four frames (its getImageData copy, its input texture, the upload's and the readback's) and its targets; the G-buffer four frames more.
    expect(bake.estimateBytes(2560, 1440, [], 4, { targetPixels: 2560 * 1440, gbuffer: false })).toBe(3 * frame + 5 * frame)
    expect(bake.estimateBytes(2560, 1440, [], 4, { targetPixels: 2560 * 1440, gbuffer: true })).toBe(3 * frame + 9 * frame)
    // Calibrated against the browser's resident memory at 4K (bake.cjs): a one-target chain measured 176 MB, a scoped one about 315.
    const mb = (gbuffer: boolean) => (bake.estimateBytes(3840, 2160, [], 4, { targetPixels: 3840 * 2160, gbuffer }) - bake.estimateBytes(3840, 2160, [])) / 1e6
    expect(mb(false)).toBeGreaterThan(176 * 0.9)
    expect(mb(true)).toBeGreaterThan(315 * 0.9)
  })
  it("count a chain's targets at their peak, each at its pass's scale", async () => {
    const job = (stages: unknown[]) => renderSpec(validateSpec(JSON.stringify({ version: 1, grain: 0, layers: [{ type: "sky" }], style: stages })).spec!, derivePalette({ background: "#101418", foreground: "#e8e4dc", accent: "#d08040", polarity: "dark" } as never), defaultGeometry(1920, 1080), { w: 1920, h: 1080 }).style
    const px = 1920 * 1080
    expect(await bake.chainBuffers(null, 1920, 1080)).toBeNull()
    // Point-wise stages merge into one pass: one target.
    expect(await bake.chainBuffers(job([{ type: "quantize", roles: ["ink", "paper"], dither: "none" }]), 1920, 1080)).toEqual({ targetPixels: px, gbuffer: false })
    // A scope reads the G-buffer.
    expect(await bake.chainBuffers(job([{ type: "quantize", roles: ["ink", "paper"], dither: "none", layers: [0] }]), 1920, 1080)).toEqual({ targetPixels: px, gbuffer: true })
  })
  it("pass every valid scene up to 4K under the default budget, and refuse the most a scene can hold at 8K", async () => {
    const gl = (w: number, h: number) => Array.from({ length: LIMITS.gl }, () => ({ w, h }))
    expect(bake.estimateBytes(3840, 2160, gl(3840, 2160)) / 1e6).toBeLessThan(bake.MAX_MB)
    // Plus the chain that holds the most targets. Two lens films, scoped (so it reads the G-buffer), fill the
    // 12-pass budget. Each holds two half-size and two quarter-size targets at once, and the first one's
    // full-size result stays live as the second's input: two full frames, two half, two quarter. A point-wise
    // stage merges into a film's last pass (no target), and anything before the first film is a 13th pass.
    // A lens film then riso (8 passes) holds one more full frame: the film's result stays live as the print's
    // input beside the separation's. A point stage before the film, or a second riso, adds none (or is refused).
    // Film and riso are the shipped convolution stages: another one changes this.
    expect(SHIPPED_STAGES.filter((d) => d.kind === "convolution").map((d) => d.type)).toEqual(["film", "riso"])
    const lensFilm = { type: "film", grain: 0, layers: [0] }
    const palette0 = derivePalette({ background: "#101418", foreground: "#e8e4dc", accent: "#d08040", polarity: "dark" } as never)
    const held = async (chain: unknown[]) => {
      const v = validateSpec(JSON.stringify({ version: 1, grain: 0, layers: [{ type: "sky" }], style: chain }))
      expect(v.errors).toEqual([])
      return bake.chainBuffers(renderSpec(v.spec!, palette0, defaultGeometry(1920, 1080), { w: 3840, h: 2160 }).style, 3840, 2160)
    }
    expect(await held([lensFilm, lensFilm])).toEqual({ targetPixels: 2 * 3840 * 2160 + 2 * 1920 * 1080 + 2 * 960 * 540, gbuffer: true })
    const riso = { type: "riso", layers: [0] }
    const duotone = { ...riso, offset: 0, rotate: 0, grain: 0, screen: "none" }
    const most = (await held([lensFilm, riso]))!
    expect(most).toEqual({ targetPixels: 3 * 3840 * 2160 + 2 * 1920 * 1080 + 2 * 960 * 540, gbuffer: true })
    expect((await held([riso]))!.targetPixels).toBeLessThan(most.targetPixels)
    expect((await held([{ type: "quantize", roles: ["ink", "paper"], dither: "none" }, lensFilm, duotone]))!.targetPixels).toBeLessThanOrEqual(most.targetPixels)
    expect(bake.estimateBytes(3840, 2160, gl(3840, 2160), bake.MSAA_SAMPLES, most) / 1e6).toBeLessThan(bake.MAX_MB)
    expect(bake.estimateBytes(7680, 4320, gl(7680, 4320)) / 1e6).toBeGreaterThan(bake.MAX_MB)
    // And the shipped ones, as they are.
    const scenes = readdirSync(SCENES).map((f) => join(SCENES, f))
    const files = [...readdirSync(LOOKS).map((l) => join(LOOKS, l, "wallpaper.scene.json")).filter(existsSync), ...scenes.filter((f) => f.endsWith(".scene.json"))]
    const palette = bake.paletteOf(derivePalette, parse(readFileSync(join(LOOKS, "afterglow", "look.toml"), "utf8")))
    for (const f of files)
      for (const [w, h] of [bake.SHIP, [3840, 2160]] as const) {
        const r = renderSpec(validateSpec(readFileSync(f, "utf8")).spec!, palette, defaultGeometry(1920, 1080), { w, h })
        expect(bake.estimateBytes(w, h, r.gl.jobs, bake.MSAA_SAMPLES, await bake.chainBuffers(r.style, w, h)) / 1e6, `${f} at ${w}x${h}`).toBeLessThan(bake.MAX_MB)
      }
  })
  it("kill the browser and name the job when one passes its wall clock", async () => {
    let closed = 0
    const browser = { close: async () => void closed++ }
    const stuck = bake.withDeadline(browser, "slow under linen at 2560x1440", 20, () => new Promise(() => {}))
    await expect(stuck).rejects.toThrow(/^slow under linen at 2560x1440: the bake passed --max-ms 20 ms; killed the browser$/)
    await expect(stuck).rejects.toBeInstanceOf(bake.BakeTimeout)
    expect(closed).toBe(1)
    // In time: its result, and the browser stays.
    expect(await bake.withDeadline(browser, "quick", 1000, async () => 7)).toBe(7)
    // Its own failure is its own, not a kill.
    await expect(bake.withDeadline(browser, "broken", 1000, async () => Promise.reject(new Error("no")))).rejects.toThrow(/^no$/)
    expect(closed).toBe(1)
  })
})

describe("the shipped looks' manifests", () => {
  const looks = readdirSync(LOOKS).filter((l) => existsSync(join(LOOKS, l, "wallpaper.scene.json")))
  it("are there for every look with a scene, and name the committed WebP, its scene and its palette as they are now", async () => {
    const { createHash } = await import("node:crypto")
    const { specHash } = await import("../src/wallpaper/spec")
    expect(looks.length).toBeGreaterThan(0)
    // Every problem with every look, so one run lists all the looks to re-bake.
    const problems: string[] = []
    const check = (ok: boolean, why: string) => void (ok || problems.push(why))
    for (const l of looks) {
      const file = join(LOOKS, l, "wallpaper.bake.json")
      if (!existsSync(file)) {
        problems.push(`${l}: no wallpaper.bake.json (node lab/scripts/wallpapers.cjs ${l})`)
        continue
      }
      const m = JSON.parse(readFileSync(file, "utf8"))
      const webp = readFileSync(join(LOOKS, l, "wallpaper.webp"))
      check(m.version === manifest.MANIFEST_VERSION, `${l}: manifest version ${m.version}, not ${manifest.MANIFEST_VERSION}`)
      check(m.look === l, `${l}: the manifest is for ${m.look}`)
      check(JSON.stringify(m.size) === JSON.stringify(bake.SHIP), `${l}: the manifest's size is ${m.size}, not ${bake.SHIP}`)
      check(m.webp?.sha256 === createHash("sha256").update(webp).digest("hex") && m.webp?.bytes === webp.length, `${l}: the manifest does not name the committed WebP: re-bake with wallpapers.cjs`)
      check(m.specHash === specHash(JSON.parse(readFileSync(join(LOOKS, l, "wallpaper.scene.json"), "utf8"))), `${l}: the scene changed since its bake: re-bake with wallpapers.cjs`)
      const palette = bake.paletteOf(derivePalette, parse(readFileSync(join(LOOKS, l, "look.toml"), "utf8")))
      check(m.palette === sceneHash(palette), `${l}: the look's palette changed since its bake: re-bake with wallpapers.cjs`)
      const spec = validateSpec(readFileSync(join(LOOKS, l, "wallpaper.scene.json"), "utf8")).spec!
      const src = await bake.sourceOf({ renderSpec, defaultGeometry, jobKey }, spec, palette, { w: bake.SHIP[0], h: bake.SHIP[1] })
      check(JSON.stringify(m.source) === JSON.stringify(src), `${l}: the generator draws this look's wallpaper differently since its bake, or the bake's raster or GL code changed (${JSON.stringify(m.source)} → ${JSON.stringify(src)}): re-bake with wallpapers.cjs`)
      // Either a toolchain that reproduces the file, or the perceptual comparison it was adopted on.
      check(m.toolchain !== null || (m.adopted && m.adopted.maxDeltaE <= 2), `${l}: neither a toolchain nor an adoption within the gates`)
    }
    expect(problems).toEqual([])
  })

  it("name each aspect file's WebP, at its aspect's bake size, from the scene as it is now", async () => {
    const { createHash } = await import("node:crypto")
    const { specHash, variantSpec } = await import("../src/wallpaper/spec")
    const { aspectTag, bakeSize, parseAspects } = await import("../src/wallpaper/aspects")
    const problems: string[] = []
    const check = (ok: boolean, why: string) => void (ok || problems.push(why))
    for (const l of looks) {
      const text = readFileSync(join(LOOKS, l, "wallpaper.scene.json"), "utf8")
      const spec = validateSpec(text).spec!
      if (!spec.outputs) continue
      const parsed = parseAspects(spec.outputs.aspects.join(","), 1)
      if ("error" in parsed) {
        problems.push(`${l}: outputs.aspects: ${parsed.error}`)
        continue
      }
      const jobs = [{ stem: "wallpaper", spec }, ...(spec.variants ?? []).filter((v) => v.when.season === undefined).map((v) => ({ stem: `wallpaper.${v.name}`, spec: variantSpec(text, v.name).spec! }))]
      for (const aspect of parsed.aspects.slice(1))
        for (const job of jobs) {
          const stem = `${job.stem}.${aspectTag(aspect)}`
          const file = join(LOOKS, l, `${stem}.bake.json`)
          if (!existsSync(file)) {
            problems.push(`${l}: no ${stem}.bake.json (node lab/scripts/wallpapers.cjs ${l})`)
            continue
          }
          const m = JSON.parse(readFileSync(file, "utf8"))
          const webp = readFileSync(join(LOOKS, l, `${stem}.webp`))
          check(m.version === manifest.MANIFEST_VERSION, `${l}: ${stem}: manifest version ${m.version}`)
          check(JSON.stringify(m.size) === JSON.stringify(bakeSize(aspect)), `${l}: ${stem}: the manifest's size is ${m.size}, not ${bakeSize(aspect)}`)
          check(m.webp?.sha256 === createHash("sha256").update(webp).digest("hex") && m.webp?.bytes === webp.length, `${l}: ${stem}: the manifest does not name the committed WebP`)
          check(m.specHash === specHash(job.spec), `${l}: ${stem}: the scene changed since its bake`)
          check(m.toolchain !== null || (m.adopted && m.adopted.maxDeltaE <= 2), `${l}: ${stem}: neither a toolchain nor an adoption within the gates`)
        }
    }
    expect(problems).toEqual([])
  })
})
