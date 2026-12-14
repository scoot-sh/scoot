// The `--from-image` port against the Rust: given the same pixel maps, the
// lab's generator must produce what `scoot-look from-pixels` printed into
// tests/fixtures/from-image/ (scripts/from-image-fixtures.mjs writes them;
// tests/parity.test.ts re-runs the binary in CI so they cannot go stale).
// Also: the parser and sampler mirrors, the look the lab builds validating
// in the lab's own validator, and the export bundling an upload's bytes.

import { readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { bundleEntries, bundleOf, urlBytes } from "../src/design"
import { busyWarning, carry, defaultBase, lookFromPixels, NEUTRAL_CHROMA, paletteRoles, sanitizeDisplay, sniffImage, writtenFromBase } from "../src/look-from-image"
import { floors, wallpaperPairs } from "../src/tokens/wallpaper-contrast"
import { PRESETS } from "../src/tokens/presets"
import type { PaletteRole } from "../src/tokens/schema"
import { defaultDesktop } from "../src/tokens/desktop"
import { contrastRatio } from "../src/tokens/color"
import { boxDownsample, deltaE, generate, MIN_DELTA_E, parsePpm, quantize, targetSize, toHex, lchFromHex } from "../src/tokens/from-image"
import { scootPairs } from "../src/tokens/contrast"
import { resolveLook } from "../src/tokens/resolve"
import { checkLookText, exportLook } from "../src/tokens/toml"
import { validateLook } from "../src/tokens/validate"
import { storeZip } from "../src/tokens/zip"
import { CASES, SYNTHETIC } from "./from-image-cases"

const DIR = fileURLToPath(new URL("./fixtures/from-image/", import.meta.url))
const pixelsOf = (file: string) => parsePpm(new Uint8Array(readFileSync(join(DIR, file))))

/** Deep equality with floats compared to 1e-12 (relative): the two ports may round the last bit apart. */
function same(got: unknown, want: unknown, path = "$"): string | null {
  if (typeof want === "number" && typeof got === "number") {
    return Math.abs(got - want) <= 1e-12 * Math.max(1, Math.abs(want)) ? null : `${path}: ${got} != ${want}`
  }
  if (Array.isArray(want)) {
    if (!Array.isArray(got) || got.length !== want.length) return `${path}: length ${Array.isArray(got) ? got.length : "-"} != ${want.length}`
    for (let i = 0; i < want.length; i++) {
      const d = same(got[i], want[i], `${path}[${i}]`)
      if (d) return d
    }
    return null
  }
  if (want && typeof want === "object") {
    if (!got || typeof got !== "object") return `${path}: not an object`
    const keys = new Set([...Object.keys(want), ...Object.keys(got)])
    for (const k of keys) {
      const d = same((got as Record<string, unknown>)[k], (want as Record<string, unknown>)[k], `${path}.${k}`)
      if (d) return d
    }
    return null
  }
  return got === want ? null : `${path}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`
}

describe("the port matches scoot-look from-pixels", () => {
  it("has the synthetic pixel maps the fixture script writes", () => {
    for (const [name, make] of Object.entries(SYNTHETIC)) expect(new Uint8Array(readFileSync(join(DIR, `${name}.ppm`)))).toEqual(make())
  })

  it.each(CASES.map((c) => [c.name, c] as const))("%s", (_, c) => {
    const want = JSON.parse(readFileSync(join(DIR, `${c.name}.json`), "utf8")) as Record<string, unknown>
    expect(want.warnings).toEqual([])
    delete want.warnings
    const got = generate(pixelsOf(c.pixels), c.polarity)
    expect(same(got, want)).toBeNull()
  })
})

describe("the pieces", () => {
  it("quantizes to integer OKLab as the Rust does", () => {
    expect(quantize(255, 255, 255)).toEqual([10000, 0, 0])
    expect(quantize(0, 0, 0)).toEqual([0, 0, 0])
    expect(quantize(255, 0, 0)).toEqual([6280, 2249, 1258])
  })

  it("round-trips hex through OKLCH", () => {
    for (const hex of ["#000000", "#ffffff", "#2b3648", "#ffa45c", "#00ff00", "#123456"]) expect(toHex(lchFromHex(hex))[0]).toBe(hex)
  })

  it("parses exactly the P6 subset the Rust parses", () => {
    const enc = (s: string) => new TextEncoder().encode(s)
    expect(parsePpm(new Uint8Array([...enc("P6\n2 1\n255\n"), 1, 2, 3, 4, 5, 6])).width).toBe(2)
    for (const bad of ["P5\n1 1\n255\n\0", "", "P6\n# c\n1 1\n255\n\0\0\0", "P6\n1 1\n65535\n\0\0\0\0\0\0", "P6\n2 1\n255\n\0\0\0", "P6\n0 1\n255\n", "P6\n257 1\n255\n", "P6\n99999999999 1\n255\n", "P6\n1 1\n255"])
      expect(() => parsePpm(enc(bad)), JSON.stringify(bad)).toThrow()
  })

  it("samples as scootbg does: the same target sizes and exact box means", () => {
    expect(targetSize(1920, 1080)).toEqual([256, 144])
    expect(targetSize(1080, 1920)).toEqual([144, 256])
    expect(targetSize(200, 100)).toEqual([200, 100])
    expect(targetSize(1 << 20, 1)).toEqual([256, 1])
    // 4x2 RGBA to 2x1: the rounded mean of each 2x2 block.
    const rgba = new Uint8Array([0, 0, 0, 255, 10, 20, 30, 255, 100, 100, 100, 255, 200, 200, 200, 255, 1, 1, 1, 255, 11, 21, 31, 255, 101, 101, 101, 255, 201, 201, 201, 255])
    expect([...boxDownsample(rgba, 4, 2, 2, 1)]).toEqual([6, 11, 16, 151, 151, 151])
  })

  it("sniffs the formats scootbg shows, and nothing else", () => {
    expect(sniffImage(new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0]))?.ext).toBe("png")
    expect(sniffImage(new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 0, 0, 0, 0, 0, 0, 0, 0]))?.ext).toBe("jpg")
    expect(sniffImage(new TextEncoder().encode("GIF89a......"))?.ext).toBe("gif")
    expect(sniffImage(new TextEncoder().encode("RIFF....WEBP"))?.ext).toBe("webp")
    expect(sniffImage(new TextEncoder().encode("hello world!"))).toBeNull()
  })

  it("keeps display text inside the grammar", () => {
    expect(sanitizeDisplay('a"b[c]=d\\e', 120)).toBe("a-b-c--d-e")
    expect(sanitizeDisplay("x\n‮y", 120)).toBe("x  y")
    expect(new TextEncoder().encode(sanitizeDisplay("é".repeat(200), 120)).length).toBeLessThanOrEqual(120)
  })
})

describe("the look the lab builds", () => {
  it.each(CASES.map((c) => [c.name, c] as const))("%s validates as a shipped look in the lab", (_, c) => {
    const { look, generated } = lookFromPixels(pixelsOf(c.pixels), { name: "from-test", polarity: c.polarity, file: "from-test.png", source: c.pixels })
    expect(validateLook(look, "user")).toEqual([])
    // Licensed, as a shipped look must be: then every refusing pair passes.
    expect(validateLook({ ...look, license: "MIT" })).toEqual([])
    expect(checkLookText(exportLook({ ...look, license: "MIT" }), "shipped")).toEqual([])
    for (const p of scootPairs(resolveLook(look), look)) expect(p.passWcag, `${p.name} ${p.ratio}`).toBe(true)
    // The ladder's pairs too: foreground on the pressed tint, accent on selected.
    expect(contrastRatio(look.palette.accent!, look.palette.background!)).toBeGreaterThanOrEqual(3)
    // The hued terminal slots stay apart.
    for (const row of [generated.terminal.slice(1, 7), generated.terminal.slice(9, 15)])
      for (let i = 0; i < row.length; i++) for (let j = i + 1; j < row.length; j++) expect(deltaE(row[i]!, row[j]!)).toBeGreaterThanOrEqual(MIN_DELTA_E - 1e-9)
  })

  it("warns about a busy bar band, and only then", () => {
    expect(busyWarning(generate(pixelsOf("busy-bar.ppm")))).toMatch(/busy behind the bar .* 90 % opaque/)
    expect(busyWarning(generate(pixelsOf("busy-bar.ppm")), 0.75)).toMatch(/75 % opaque/)
    // An opaque bar (a base that sets none) hides the image: no warning.
    expect(busyWarning(generate(pixelsOf("busy-bar.ppm")), 1)).toBeNull()
    expect(busyWarning(generate(pixelsOf("moonrise.ppm")))).toBeNull()
  })

  it("is deterministic", () => {
    const p = pixelsOf("radial-burst.ppm")
    expect(JSON.stringify(generate(p))).toBe(JSON.stringify(generate(p)))
  })
})

describe("the export bundles the wallpaper's own bytes", () => {
  it("puts an uploaded image in the zip byte for byte, under the name the look gives it", async () => {
    const { look } = lookFromPixels(pixelsOf("two-color.ppm"), { name: "from-photo", file: "from-photo.jpg", source: "photo.jpg" })
    // Any bytes: the export must not re-encode them.
    const jpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 1, 2, 3, 4, 250, 251, 252, 0xff, 0xd9])
    const url = `data:image/jpeg;base64,${Buffer.from(jpeg).toString("base64")}`
    const bytes = await urlBytes(url)
    expect([...bytes]).toEqual([...jpeg])
    const b = bundleOf(look, defaultDesktop())
    expect(b.wallpaper).toBe("from-photo.jpg")
    expect(b.wallpaperFile).toBeNull()
    expect(b.nix).toContain("programs.scoot.looks = [ ./. ];")
    const entries = bundleEntries(b, bytes)
    expect(entries.map((e) => e.name)).toEqual(["scoot-looks/from-photo/look.toml", "scoot-looks/from-photo/look.nix", "scoot-looks/from-photo/from-photo.jpg"])
    const zip = storeZip(entries)
    // The stored (uncompressed) zip carries the JPEG's bytes verbatim.
    const hay = Buffer.from(zip)
    expect(hay.indexOf(Buffer.from(jpeg))).toBeGreaterThan(0)
    expect(new TextDecoder().decode(entries[0]!.data)).toContain('image = "from-photo.jpg"')
  })

  it("leaves the wallpaper out (and says so in the page) when there are no bytes", () => {
    const { look } = lookFromPixels(pixelsOf("gray.ppm"), { name: "from-gray", file: "from-gray.png", source: "g.png" })
    expect(bundleEntries(bundleOf(look, defaultDesktop()), null).map((e) => e.name)).not.toContain("scoot-looks/from-gray/from-gray.png")
  })
})

describe("over a base (--base)", () => {
  const baseOf = (name: string) => {
    const p = PRESETS.find((x) => x.name === name)!
    return { look: p.look, palette: resolveLook(p.look).palette as Record<PaletteRole, string> }
  }

  it.each(PRESETS.map((p) => [p.name] as const))("every image over %s validates and keeps the base's structure", (name) => {
    const base = baseOf(name)
    for (const c of CASES) {
      const { look, generated } = lookFromPixels(pixelsOf(c.pixels), { name: "from-test", polarity: c.polarity, file: "from-test.png", source: c.pixels }, base)
      expect(validateLook(look, "user"), `${c.name} over ${name}`).toEqual([])
      for (const p of scootPairs(resolveLook(look), look)) expect(p.passWcag, `${c.name} over ${name}: ${p.name} ${p.ratio}`).toBe(true)
      // Structure from the base; an opacity only ever raised, as far as the
      // new text needs over any wallpaper.
      expect(look.fonts).toEqual(base.look.fonts)
      expect(look.shape).toEqual(base.look.shape)
      expect(look.effects).toEqual(base.look.effects)
      const was = resolveLook(base.look).opacity
      const now = resolveLook(look).opacity
      for (const k of ["bar", "popups", "terminal"] as const) expect(now[k]).toBeGreaterThanOrEqual(was[k])
      expect(Object.values(floors(look, resolveLook(look))).every((v) => v === null)).toBe(true)
      // Colors from the image: every role, the derived five carried from the base.
      expect(look.palette).toEqual(paletteRoles(generated.palette, writtenFromBase(base.palette, generated.palette)))
      const roles = Object.values(paletteRoles(generated.palette))
      const oldRoles = ["background", "foreground", "dim", "accent", "urgent", "surface", "border", "accent-fg"].map((k) => base.palette[k as PaletteRole].toLowerCase())
      for (const [app, table] of Object.entries(base.look.apps))
        for (const [key, value] of Object.entries(table)) {
          const now = look.apps[app]?.[key]
          if (typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value)) {
            if (oldRoles.includes(value.toLowerCase())) expect(roles, `${app}.${key}`).toContain(now)
            else if (lchFromHex(value).c < NEUTRAL_CHROMA) expect(lchFromHex(now as string).c, `${app}.${key}`).toBeLessThanOrEqual(0.05)
            else expect(Object.values(generated.palette), `${app}.${key}`).toContain(now)
          } else if (app === "scootlock" && key === "text-side") expect(now, "the base's lock side described its picture").toBeUndefined()
          else if (key !== "bar.opacity") expect(now).toEqual(value)
        }
      expect(look.wallpaper).toEqual({ image: "from-test.png", mode: "fill" })
      // The base's scene would draw instead of the image: it is gone.
      expect(look.lab?.["wallpaper-scene"]).toBeUndefined()
    }
  })

  it("drops the base's lock text-side, credits and licence, as from_image/tests.rs does", () => {
    // The shipped bases set the lock text opposite their own picture's
    // subject; a look made over another image has a subject nobody knows.
    for (const name of ["afterglow", "linen"]) {
      const base = baseOf(name)
      expect(base.look.apps.scootlock?.["text-side"], `the premise: ${name} sets a lock side`).toBeDefined()
      expect(base.look.credits?.length, `the premise: ${name} credits its art`).toBeGreaterThan(0)
      const { look } = lookFromPixels(pixelsOf(CASES[0]!.pixels), { name: "from-test", file: "x.png", source: "x" }, base)
      expect(look.apps.scootlock ?? {}, name).not.toHaveProperty("text-side")
      expect(look.credits, name).toBeUndefined()
      expect(look.license, name).toBeUndefined()
    }
  })

  it("carries a base's colors as the Rust does", () => {
    // The same cases as crates/scoot-look/src/from_image/base/tests.rs.
    const r = { background: "#0a1725", surface: "#142131", foreground: "#e1e9f2", dim: "#7f8d9e", border: "#4d5f73", accent: "#67b3ff", "accent-fg": "#0a1725", urgent: "#f66d67" }
    // Rust's fixed base: afterglow's palette from before it wore a photo (the cases test the carry, not the look).
    const afterglow = { background: "#141615", foreground: "#f1efea", dim: "#8e918d", accent: "#fd8c60", urgent: "#ff5f6d", surface: "#1b1d1c", hover: "#f2b35c", focus: "#fd8c60", border: "#2a2d2b", "accent-fg": "#141615", selection: "#2a2c2b", "selection-text": "#f1efea", match: "#fd8c60" } as Record<PaletteRole, string>
    expect(carry("inactive-color", "#8e918d", afterglow, r)).toBe(r.dim)
    expect(carry("background", "#F1EFEA", afterglow, r)).toBe(r.foreground)
    expect(carry("accent-fg", "#141615", afterglow, r)).toBe(r["accent-fg"])
    expect(carry("hover", "#f2b35c", afterglow, r)).toBe(r.accent)
    expect(carry("inactive-color", "#9a8f6f", afterglow, r)).toBe(r.dim)
    // Afterglow's raised gray under `colors.focus` stays quiet, never the ring's accent.
    const quiet = carry("focus", "#2c2f2d", afterglow, r)
    expect(quiet).not.toBe(r.accent)
    expect(contrastRatio(quiet, r.background)).toBeLessThan(2)
    const w = writtenFromBase(afterglow, r)
    expect([w.focus, w.match, w.hover]).toEqual([r.accent, r.accent, r.accent])
    expect(w.selection).not.toBe(r.accent)
    expect(contrastRatio(w["selection-text"], w.selection)).toBeGreaterThanOrEqual(4.5)
  })

  it("raises a translucent surface only as far as the text needs", () => {
    const base = baseOf("afterglow")
    const { look } = lookFromPixels(pixelsOf("afterglow.ppm"), { name: "from-test", file: "x.png", source: "x" }, base)
    for (const p of wallpaperPairs(look, resolveLook(look))) expect(p.ratio, p.name).toBeGreaterThanOrEqual(p.threshold)
  })
})

describe("the default base", () => {
  it("is afterglow for a dark image and linen for a light one, as from_image.rs default_base", async () => {
    expect(defaultBase("dark")).toBe("afterglow")
    expect(defaultBase("light")).toBe("linen")
    const rust = readFileSync(fileURLToPath(new URL("../../crates/scoot-look/src/from_image.rs", import.meta.url)), "utf8")
    expect(rust).toContain('Polarity::Dark => "afterglow"')
    expect(rust).toContain('Polarity::Light => "linen"')
  })
})
