// The browser's article does not repeat a wallpaper's motif: no landscape
// story in its words, and no wallpaper-generator art on its page.
import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { ARTICLE } from "../src/scene/clients/article"

describe("the browser's article", () => {
  const LANDSCAPE = /\b(sun|sunset|sunrise|mountains?|peaks?|ridges?|valley|alps|alpine|snow|frost|lake|sea|ocean|waves?|forest|pines?|sky|horizon|moon|dunes?|hills?)\b/i
  it("tells no landscape story", () => {
    const text = [ARTICLE.site, ARTICLE.title, ARTICLE.url, ARTICLE.eyebrow, ARTICLE.dek, ARTICLE.quote, ARTICLE.caption, ...ARTICLE.paragraphs].join(" ")
    expect(text).not.toMatch(LANDSCAPE)
  })
  it("draws no wallpaper-generator art", () => {
    const src = readFileSync(new URL("../src/scene/clients/Browser.vue", import.meta.url), "utf8")
    expect(src).not.toMatch(/useArt\(|from "\.\/art"|wallpaper\/render|renderSpec|svgDataUrl/)
  })
})
