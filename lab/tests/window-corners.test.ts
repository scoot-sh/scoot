import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { computed, createSSRApp, defineComponent, h } from "vue"
import { renderToString } from "vue/server-renderer"
import Window from "../src/scene/Window.vue"
import { buildTheme, provideTheme } from "../src/scene/theme"
import { provideWallpaper } from "../src/scene/wallpaper"
import type { CompositorLook } from "../src/tokens/resolve"
import { GAP_BY_ID, LAB_APPROXIMATIONS, NATIVE_EFFECTS } from "../src/fidelity"
import { clampRing, windowCorners } from "../src/scene/layout"
import { defaultDesktop } from "../src/tokens/desktop"
import { activeGaps, LAB_LEAF_BY_KEY, RETIRED_LAB_KEYS } from "../src/tokens/lab-ext"
import { compositorLook, resolveLook } from "../src/tokens/resolve"
import { importLook } from "../src/tokens/toml"

// Window corners as the compositor cuts them (crates/scoot/src/compositor/
// rounded.rs): anti-aliased wherever a ring is painted around the window
// (the fringe under an opaque ring, the edge blend under a translucent
// one), the 1 px pixel-center staircase where none is
// (Appearance::painted_ring_width: width 0, or a ring color with alpha 0).

const looksDir = new URL("../../looks/", import.meta.url)
const shipped = (name: string) => readFileSync(fileURLToPath(new URL(`${name}/look.toml`, looksDir)), "utf8")

describe("window corners follow the painted ring", () => {
  it("a window under an opaque ring has smooth corners", () => {
    expect(windowCorners(2, "#ffb347")).toBe("smooth")
    expect(windowCorners(1, "#ffb347ff")).toBe("smooth")
  })

  it("a window under a translucent ring has smooth corners", () => {
    expect(windowCorners(1, "#f0e6dc3d")).toBe("smooth")
    expect(windowCorners(1, "#f0e6dc01")).toBe("smooth")
  })

  it("a window with no ring keeps the staircase", () => {
    expect(windowCorners(0, "#ffb347")).toBe("staircase")
    expect(windowCorners(0, "#ffb3473d")).toBe("staircase")
  })

  it("a width that is not a number counts as no ring", () => {
    expect(windowCorners(Number.NaN, "#ffb347")).toBe("staircase")
  })

  it("a ring color with alpha 00 counts as no ring", () => {
    expect(windowCorners(2, "#ffb34700")).toBe("staircase")
    expect(windowCorners(2, "#FFB34700")).toBe("staircase")
  })

  it("a color the lab cannot read is treated as opaque, never as no ring", () => {
    expect(windowCorners(2, "red")).toBe("smooth")
  })

  it("afterglow and linen give every window smooth corners, focused or not", () => {
    for (const name of ["afterglow", "linen"]) {
      const { look, errors } = importLook(shipped(name))
      expect(errors, name).toEqual([])
      const c = compositorLook(look!, resolveLook(look!))
      const gap = defaultDesktop().layout.gap
      expect(windowCorners(clampRing(c.ringWidth, gap), c.activeColor), `${name} focused`).toBe("smooth")
      expect(windowCorners(clampRing(c.ringInactiveWidth, gap), c.inactiveColor), `${name} unfocused`).toBe("smooth")
    }
  })
})

describe("fidelity names native window corners truthfully", () => {
  it("anti-aliased window corners are no longer a gap or a lab token", () => {
    expect(GAP_BY_ID.has("aa-window-corners")).toBe(false)
    expect(LAB_LEAF_BY_KEY.has("aa-corners")).toBe(false)
    for (const g of GAP_BY_ID.values()) expect(`${g.description} ${g.cheaperPath ?? ""}`, g.id).not.toContain("aa-window-corners")
  })

  it("the native list says smooth under a ring and a staircase without one", () => {
    const corners = NATIVE_EFFECTS.filter((e) => /window corners/i.test(e))
    expect(corners).toHaveLength(1)
    expect(corners[0]).toMatch(/anti-aliased/i)
    expect(corners[0]).toMatch(/no ring/i)
    expect(corners[0]).toMatch(/staircase/i)
  })

  it("what still differs is named: the pixman no-alpha cut and the browser's corner seam", () => {
    const entry = LAB_APPROXIMATIONS.find((a) => a.id === "window-corner-blend")
    expect(entry).toBeDefined()
    expect(entry!.what).toMatch(/Xrgb8888/)
    expect(entry!.what).toMatch(/pixman/)
    expect(entry!.what).toMatch(/box-shadow/)
  })

  it("the preview no longer claims scoot cuts every window corner as a staircase", () => {
    const preview = LAB_APPROXIMATIONS.find((a) => a.id === "preview-desktop-model")!
    expect(preview.what).not.toMatch(/where scoot cuts a 1 px staircase/)
  })
})

describe("old look files that set lab.aa-corners", () => {
  it("import quietly and switch on no gap", () => {
    expect(RETIRED_LAB_KEYS.has("aa-corners")).toBe(true)
    const text = `${shipped("afterglow")}\n# lab.aa-corners = true\n`
    const { look, errors, warnings } = importLook(text)
    expect(errors).toEqual([])
    expect(warnings.filter((w) => w.path.includes("aa-corners"))).toEqual([])
    expect(look!.lab?.["aa-corners" as never]).toBeUndefined()
    expect(activeGaps(look!.lab)).not.toContain("aa-window-corners")
  })

  it("no shipped or add-on look carries the retired token", () => {
    for (const path of ["afterglow/look.toml", "linen/look.toml", "../addons/looks/evergreen/look.toml"]) {
      expect(readFileSync(fileURLToPath(new URL(path, looksDir)), "utf8"), path).not.toContain("lab.aa-corners")
    }
  })
})

/** Window.vue rendered server-side in afterglow, the compositor's ring settings overridden by `comp`; the `.content` element's style. */
async function contentStyle(focused: boolean, comp: Partial<CompositorLook> = {}): Promise<string> {
  const { look } = importLook(shipped("afterglow"))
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
  const style = html.match(/<div class="content"[^>]*style="([^"]*)"/)?.[1]
  if (style === undefined) throw new Error("no .content in the rendered window")
  return style
}

describe("Window.vue cuts the corners the ring decides", () => {
  it("an afterglow window, focused or not, is clipped smooth (border-radius, no staircase)", async () => {
    for (const focused of [true, false]) {
      const style = await contentStyle(focused)
      expect(style, `focused=${focused}`).toMatch(/border-radius:\s*\d+px/)
      expect(style, `focused=${focused}`).not.toContain("clip-path")
    }
  })

  it("an unfocused window with no ring width is cut as the staircase", async () => {
    const style = await contentStyle(false, { ringInactiveWidth: 0 })
    expect(style).toMatch(/clip-path:\s*polygon\(/)
    expect(style).not.toContain("border-radius")
  })

  it("an unfocused window whose ring color has alpha 00 is cut as the staircase", async () => {
    const style = await contentStyle(false, { inactiveColor: "#f0e6dc00" })
    expect(style).toMatch(/clip-path:\s*polygon\(/)
  })

  it("a focused window with no ring width is cut as the staircase", async () => {
    const style = await contentStyle(true, { ringWidth: 0 })
    expect(style).toMatch(/clip-path:\s*polygon\(/)
  })
})
