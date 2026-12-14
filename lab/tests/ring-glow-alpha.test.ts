import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { computed, createSSRApp, defineComponent, h } from "vue"
import { renderToString } from "vue/server-renderer"
import Strip from "../src/scene/Strip.vue"
import { workspace } from "../src/state"
import { buildTheme, provideTheme } from "../src/scene/theme"
import { provideWallpaper } from "../src/scene/wallpaper"
import { tintedRing } from "../src/tokens/app-color"
import { rgba } from "../src/tokens/color"
import { defaultDesktop } from "../src/tokens/desktop"
import type { CompositorLook } from "../src/tokens/resolve"
import { importLook } from "../src/tokens/toml"
import { mixRing } from "../src/transition/chrome"

// The focused ring's glow on a `#rrggbbaa` ring color, as the compositor
// draws it (decorations/glow.rs): the premultiplied ring pixel scaled by
// GLOW_PEAK (0.55) times the strength, so the bloom composites as the
// ring's RGB at (alpha / 255) x 0.55 x strength, and a ring with alpha 0
// draws no glow at all.

const looksDir = new URL("../../looks/", import.meta.url)

/** Strip.vue rendered server-side in afterglow with `comp` overriding the ring settings. */
async function renderStrip(comp: Partial<CompositorLook>): Promise<string> {
  const { look } = importLook(readFileSync(fileURLToPath(new URL("afterglow/look.toml", looksDir)), "utf8"))
  const base = buildTheme(look!, defaultDesktop(), "afterglow", "native")
  const theme = computed(() => ({ ...base, comp: { ...base.comp, ringWidth: 2, ...comp } }))
  const Host = defineComponent({
    setup() {
      provideTheme(theme)
      provideWallpaper(theme)
      return () => h(Strip)
    },
  })
  return renderToString(createSSRApp(Host))
}

/** The glow element's box-shadow color, or null when no glow is drawn. */
async function glowColor(comp: Partial<CompositorLook>): Promise<string | null> {
  const html = await renderStrip(comp)
  const style = html.match(/<div class="ring-glow"[^>]*style="([^"]*)"/)?.[1]
  if (style === undefined) return null
  const shadow = style.match(/box-shadow:\s*0 0 12px 1px (rgb\([^)]*\))/)?.[1]
  if (shadow === undefined) throw new Error(`no glow box-shadow in ${style}`)
  return shadow
}

/** The focused window's app in the lab's default workspace. */
function focusedApp(): string {
  const ws = workspace.value
  const col = ws.columns[ws.focused]!
  return col.windows[col.focused]!.app ?? ""
}

/** The alpha of an `rgb(r g b / a)` string. */
const alphaOf = (css: string) => Number(css.match(/\/\s*([0-9.e-]+)\)/)![1])
/** The `r g b` of an `rgb(r g b / a)` string. */
const rgbOf = (css: string) => css.match(/rgb\((\d+ \d+ \d+)/)![1]

describe("the focused ring's glow on a color with an alpha byte", () => {
  it("renders without throwing for an 8-digit ring, with no tint", async () => {
    await expect(glowColor({ activeColor: "#ff88003d", ringGlow: 0.35, ringTint: 0 })).resolves.not.toBeNull()
  })

  it("renders without throwing for an 8-digit ring with ring-tint set", async () => {
    const glow = await glowColor({ activeColor: "#ff88003d", ringGlow: 0.35, ringTint: 0.5 })
    expect(glow).not.toBeNull()
    // The tint turns the RGB as it turns the 6-digit color.
    expect(rgbOf(glow!)).toBe(rgbOf(rgba(tintedRing("#ff8800", focusedApp(), 0.5), 1)))
  })

  it("a translucent ring's glow is fainter by the ring's alpha, as native's premultiplied bloom", async () => {
    const glow = await glowColor({ activeColor: "#ff880080", ringGlow: 0.35, ringTint: 0 })
    expect(rgbOf(glow!)).toBe("255 136 0")
    expect(alphaOf(glow!)).toBeCloseTo((0x80 / 255) * 0.55 * 0.35, 9)
  })

  it("an opaque 8-digit ring glows exactly as its 6-digit color", async () => {
    for (const tint of [0, 0.4]) {
      const eight = await glowColor({ activeColor: "#ff8800ff", ringGlow: 0.35, ringTint: tint })
      const six = await glowColor({ activeColor: "#ff8800", ringGlow: 0.35, ringTint: tint })
      expect(eight).toBe(six)
    }
  })

  it("a ring with alpha 00 draws no glow", async () => {
    expect(await glowColor({ activeColor: "#ff880000", ringGlow: 0.35, ringTint: 0 })).toBeNull()
    expect(await glowColor({ activeColor: "#FF880000", ringGlow: 1, ringTint: 0.5 })).toBeNull()
  })

  it("a 6-digit ring's glow is unchanged: its tinted color at 0.55 x the strength", async () => {
    for (const tint of [0, 0.5]) {
      const glow = await glowColor({ activeColor: "#ff8800", ringGlow: 0.35, ringTint: tint })
      expect(glow).toBe(rgba(tintedRing("#ff8800", focusedApp(), tint), 0.35 * 0.55))
    }
  })

  it("no glow strength still means no glow, whatever the ring's alpha", async () => {
    expect(await glowColor({ activeColor: "#ff88003d", ringGlow: 0, ringTint: 0 })).toBeNull()
    expect(await glowColor({ activeColor: "#ff8800", ringGlow: 0, ringTint: 0 })).toBeNull()
  })
})

describe("a look cross-fade with an 8-digit active ring color", () => {
  const ring = (activeColor: string) => ({ activeColor, inactiveColor: "#000000", background: "#808080", ringTint: 0, ringGlow: 0.35 })

  it("mixes without throwing, its alpha lerped as scoot's chrome fade does", () => {
    const mid = mixRing(ring("#ff000080"), ring("#0000ff"), 0.5).activeColor
    expect(mid).toMatch(/^#[0-9a-f]{8}$/)
    // (128 + 255) / 2 = 191.5, rounded to 192 = 0xc0.
    expect(mid.slice(7)).toBe("c0")
    expect(mixRing(ring("#ff00003d"), ring("#0000ff3d"), 0.3).activeColor.slice(7)).toBe("3d")
  })

  it("lands on each end exactly", () => {
    expect(mixRing(ring("#ff000080"), ring("#0000ff"), 0).activeColor).toBe("#ff000080")
    expect(mixRing(ring("#ff000080"), ring("#0000ff"), 1).activeColor).toBe("#0000ff")
    expect(mixRing(ring("#ff0000"), ring("#0000ff3d"), 1).activeColor).toBe("#0000ff3d")
  })

  it("two 6-digit ends mix to a 6-digit color, as before", () => {
    expect(mixRing(ring("#ff0000"), ring("#0000ff"), 0.5).activeColor).toMatch(/^#[0-9a-f]{6}$/)
  })
})
