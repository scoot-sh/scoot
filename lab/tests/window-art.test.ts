// The app windows' procedural art (album covers): every piece builds in
// every look, a piece that cannot build is loud, and the browser's article
// does not repeat a wallpaper's motif.
import { readFileSync } from "node:fs"
import { afterEach, describe, expect, it, vi } from "vitest"
import { PRESETS } from "../src/tokens/presets"
import { buildTheme } from "../src/scene/theme"
import { wallPaletteOf } from "../src/scene/wallpaper"
import { ART_NAMES, artOrReport, buildArt, buildArtSpec } from "../src/scene/clients/art"
import { ARTICLE } from "../src/scene/clients/article"

afterEach(() => vi.restoreAllMocks())

describe("window art", () => {
  it("every album cover builds in every look", () => {
    expect(ART_NAMES).toEqual(expect.arrayContaining(["cover-a", "cover-b", "cover-c"]))
    for (const p of PRESETS) {
      const palette = wallPaletteOf(buildTheme(p.look, p.desktop, p.name, "native"))
      for (const art of ART_NAMES) {
        const url = buildArt(art, palette, 320, 320)
        expect(url, `${p.name} ${art}`).toMatch(/^data:image\/svg\+xml/)
      }
    }
  })

  it("a spec that fails to build throws, naming the art and the reason", () => {
    const p = PRESETS[0]!
    const palette = wallPaletteOf(buildTheme(p.look, p.desktop, p.name, "native"))
    expect(() => buildArtSpec("broken", { version: 1, seed: 1, layers: [{ type: "no-such-layer" }] }, palette, 96, 96)).toThrow(/broken/)
  })

  it("a failed build throws in dev and logs an error in a production build, never a silent blank", () => {
    const fail = () => {
      throw new Error("window art cover-x: refused")
    }
    expect(() => artOrReport(fail, true)).toThrow(/cover-x/)
    const err = vi.spyOn(console, "error").mockImplementation(() => {})
    expect(artOrReport(fail, false)).toBe("")
    expect(err).toHaveBeenCalledWith(expect.stringContaining("cover-x"))
    expect(artOrReport(() => "data:ok", true)).toBe("data:ok")
  })
})

describe("the browser's article", () => {
  const LANDSCAPE = /\b(sun|sunset|sunrise|mountains?|peaks?|ridges?|valley|alps|alpine|snow|frost|lake|sea|ocean|waves?|forest|pines?|sky|horizon|moon|dunes?|hills?)\b/i
  it("tells no landscape story", () => {
    const text = [ARTICLE.site, ARTICLE.title, ARTICLE.url, ARTICLE.eyebrow, ARTICLE.dek, ARTICLE.quote, ARTICLE.caption, ...ARTICLE.paragraphs].join(" ")
    expect(text).not.toMatch(LANDSCAPE)
  })
  it("draws no wallpaper-generator art", () => {
    const src = readFileSync(new URL("../src/scene/clients/Browser.vue", import.meta.url), "utf8")
    expect(src).not.toMatch(/useArt\(/)
    expect(ART_NAMES).not.toContain("hero")
  })
})
