// The checks of the bake's browser harness (scripts/bake.cjs, which
// gl-determinism.cjs and the engine's check scripts draw scenes with) that
// need no browser: the CPU flags that count, the WebGL2-on-SwiftShader
// guard, and each render's bounds (--max-ms and --max-mb).
import { readdirSync, readFileSync } from "node:fs"
import { createRequire } from "node:module"
import { join, resolve } from "node:path"
import { parse } from "smol-toml"
import { describe, expect, it } from "vitest"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { LIMITS, validateSpec } from "../src/wallpaper/spec"
import { SHIPPED_STAGES } from "../src/wallpaper/chain/stages/index"

const require = createRequire(import.meta.url)
// A plain CommonJS script (Node runs it as it is): typed here as far as the tests use it.
const bake = require("../scripts/bake.cjs") as {
  ARGS: string[]
  SHIP: [number, number]
  cpuFlags: (cpuinfo?: string) => { relevant: string[]; all: string } | null
  assertSwiftShader: <T>(gl: T) => T
  paletteOf: (derive: typeof derivePalette, look: unknown) => ReturnType<typeof derivePalette>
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
const SCENES = resolve(__dirname, "./fixtures/scenes/library")
const RENDERER = "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)"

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
    const ok = { version: "WebGL 2.0 (OpenGL ES 3.0 Chromium)", renderer: RENDERER, vendor: "Google Inc. (Google)", maxSamples: 4 }
    expect(bake.assertSwiftShader(ok)).toBe(ok)
    expect(() => bake.assertSwiftShader(null)).toThrow(/no WebGL2 context/)
    expect(() => bake.assertSwiftShader({ ...ok, version: "WebGL 1.0 (OpenGL ES 2.0 Chromium)" })).toThrow(/not WebGL 2/)
    expect(() => bake.assertSwiftShader({ ...ok, renderer: "ANGLE (Intel, Mesa Intel(R) UHD Graphics 620, OpenGL 4.6)" })).toThrow(/not SwiftShader/)
    expect(() => bake.assertSwiftShader({ ...ok, renderer: null })).toThrow(/renderer: hidden/)
  })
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
    // Plus the chain that holds the most targets: two lens films, scoped (so it reads the G-buffer), fill the
    // 12-pass budget. Each holds two half-size and two quarter-size targets at once, and the first one's
    // full-size result stays live as the second's input: two full frames, two half, two quarter. A point-wise
    // stage merges into a film's last pass (no target), and anything before the first film is a 13th pass.
    // Film is the only shipped convolution stage: another one changes this.
    expect(SHIPPED_STAGES.filter((d) => d.kind === "convolution").map((d) => d.type)).toEqual(["film"])
    const lensFilm = { type: "film", grain: 0, layers: [0] }
    const styled = validateSpec(JSON.stringify({ version: 1, grain: 0, layers: [{ type: "sky" }], style: [lensFilm, lensFilm] }))
    expect(styled.errors).toEqual([])
    const palette0 = derivePalette({ background: "#101418", foreground: "#e8e4dc", accent: "#d08040", polarity: "dark" } as never)
    const job = renderSpec(styled.spec!, palette0, defaultGeometry(1920, 1080), { w: 3840, h: 2160 }).style
    const most = await bake.chainBuffers(job, 3840, 2160)
    expect(most).toEqual({ targetPixels: 2 * 3840 * 2160 + 2 * 1920 * 1080 + 2 * 960 * 540, gbuffer: true })
    expect(bake.estimateBytes(3840, 2160, gl(3840, 2160), bake.MSAA_SAMPLES, most) / 1e6).toBeLessThan(bake.MAX_MB)
    expect(bake.estimateBytes(7680, 4320, gl(7680, 4320)) / 1e6).toBeGreaterThan(bake.MAX_MB)
    // And the engine's test scenes, as they are.
    const files = readdirSync(SCENES).filter((f) => f.endsWith(".scene.json")).map((f) => join(SCENES, f))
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
