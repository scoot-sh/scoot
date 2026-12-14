import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { computed, createSSRApp, defineComponent, h } from "vue"
import { renderToString } from "vue/server-renderer"
import Window from "../src/scene/Window.vue"
import { buildTheme, provideTheme } from "../src/scene/theme"
import { provideWallpaper } from "../src/scene/wallpaper"
import { tintedRing } from "../src/tokens/app-color"
import { defaultDesktop } from "../src/tokens/desktop"
import type { CompositorLook } from "../src/tokens/resolve"
import { importLook } from "../src/tokens/toml"

// The focused ring's app tint on a `#rrggbbaa` ring color, as the
// compositor does it (decorations/focus_tint.rs tint_toward_app): the
// straight RGB turns toward the app's hue, the alpha is kept as it was.

const sweep = JSON.parse(readFileSync(fileURLToPath(new URL("./fixtures/ring-tint-sweep.json", import.meta.url)), "utf8")) as {
  app?: string
  accent: string
  t: number
  ring: string
}[]

describe("the ring tint on a color with an alpha byte", () => {
  it("tints an 8-digit color without throwing and keeps its alpha", () => {
    const ring = tintedRing("#ff880000", "foot", 0.3)
    expect(ring).toMatch(/^#[0-9a-f]{6}00$/)
    expect(ring).not.toBe("#ff880000")
  })

  it("turns the RGB exactly as the 6-digit color turns, whatever the alpha (matches scoot-look's sweep)", () => {
    const withApp = sweep.filter((e) => e.app)
    expect(withApp.length).toBeGreaterThan(0)
    for (const e of withApp) {
      for (const alpha of ["00", "3d", "80", "ff", "AB"]) {
        expect(tintedRing(`${e.accent}${alpha}`, e.app!, e.t), `${e.accent}${alpha} t=${e.t} ${e.app}`).toBe(`${e.ring}${alpha}`)
      }
    }
  })

  it("leaves a 6-digit color 6 digits", () => {
    expect(tintedRing("#ff8800", "foot", 0.3)).toMatch(/^#[0-9a-f]{6}$/)
  })

  it("returns an 8-digit color unchanged with no tint or no app", () => {
    expect(tintedRing("#ff880000", "foot", 0)).toBe("#ff880000")
    expect(tintedRing("#ff880000", "  ", 0.5)).toBe("#ff880000")
    expect(tintedRing("#ff88003d", "foot", Number.NaN)).toBe("#ff88003d")
  })

  it("returns a color the lab cannot read unchanged instead of throwing", () => {
    for (const bad of ["red", "#f80", "#ff88", "#ff8800001", "#gg8800", ""]) {
      expect(tintedRing(bad, "foot", 0.5), JSON.stringify(bad)).toBe(bad)
    }
  })
})

const looksDir = new URL("../../looks/", import.meta.url)

/** Window.vue rendered server-side in afterglow with `comp` overriding the compositor's ring settings: the `.window` element's style. */
async function frameStyle(focused: boolean, comp: Partial<CompositorLook>): Promise<string> {
  const { look } = importLook(readFileSync(fileURLToPath(new URL("afterglow/look.toml", looksDir)), "utf8"))
  const base = buildTheme(look!, defaultDesktop(), "afterglow", "native")
  const theme = computed(() => ({ ...base, comp: { ...base.comp, ...comp } }))
  const Host = defineComponent({
    setup() {
      provideTheme(theme)
      provideWallpaper(theme)
      const model = { id: "w1", kind: "terminal" as const, title: "foot", app: "foot" }
      return () => h(Window, { rect: { x: 0, y: 0, w: 640, h: 400 }, model, focused, transition: "none" })
    },
  })
  const html = await renderToString(createSSRApp(Host))
  const style = html.match(/<div class="window"[^>]*style="([^"]*)"/)?.[1]
  if (style === undefined) throw new Error("no .window in the rendered window")
  return style
}

describe("a focused window whose ring color has an alpha byte, with ring-tint set", () => {
  it("renders, and a ring with alpha 00 stays invisible (its box-shadow keeps alpha 00)", async () => {
    const style = await frameStyle(true, { activeColor: "#ff880000", ringTint: 0.3, ringWidth: 2 })
    const ring = style.match(/box-shadow:\s*0 0 0 \d+px (#[0-9a-fA-F]+)/)?.[1]
    expect(ring, style).toBeDefined()
    expect(ring).toBe(tintedRing("#ff880000", "foot", 0.3))
    expect(ring).toMatch(/00$/)
  })

  it("a translucent ring keeps its alpha after the tint", async () => {
    const style = await frameStyle(true, { activeColor: "#ff88003d", ringTint: 0.5, ringWidth: 2 })
    expect(style).toMatch(/box-shadow:\s*0 0 0 \d+px #[0-9a-f]{6}3d/)
  })
})
