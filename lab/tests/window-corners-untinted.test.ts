import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it, vi } from "vitest"
import { computed, createSSRApp, defineComponent, h } from "vue"
import { renderToString } from "vue/server-renderer"
import Window from "../src/scene/Window.vue"
import { buildTheme, provideTheme } from "../src/scene/theme"
import { provideWallpaper } from "../src/scene/wallpaper"
import { defaultDesktop } from "../src/tokens/desktop"
import type { CompositorLook } from "../src/tokens/resolve"
import { importLook } from "../src/tokens/toml"

// scoot picks a window's corner cut from the ring's configured color, before
// focus_ring_app_tint (Appearance::painted_ring_width reads
// focus_ring_active_color). The real tint keeps the alpha, so the tinted and
// configured colors always agree on "painted or not". To see which one
// Window.vue reads, the tint here is replaced by one that paints an opaque
// color: reading the tinted ring would turn a no-ring staircase smooth.
vi.mock("../src/tokens/app-color", async (importOriginal) => {
  const real = await importOriginal<typeof import("../src/tokens/app-color")>()
  return { ...real, tintedRing: () => "#123456" }
})

const looksDir = new URL("../../looks/", import.meta.url)

/** Window.vue rendered server-side in afterglow with `comp` overriding the ring settings: the `.content` element's style. */
async function contentStyle(focused: boolean, comp: Partial<CompositorLook>): Promise<string> {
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
  const style = html.match(/<div class="content"[^>]*style="([^"]*)"/)?.[1]
  if (style === undefined) throw new Error("no .content in the rendered window")
  return style
}

describe("Window.vue cuts the corners from the untinted ring color", () => {
  it("a focused window whose configured ring has alpha 00 keeps the staircase whatever the tint paints", async () => {
    const style = await contentStyle(true, { activeColor: "#ff880000", ringTint: 0.3, ringWidth: 2 })
    expect(style).toMatch(/clip-path:\s*polygon\(/)
    expect(style).not.toContain("border-radius")
  })

  it("the same window with an opaque configured ring is cut smooth", async () => {
    const style = await contentStyle(true, { activeColor: "#ff8800", ringTint: 0.3, ringWidth: 2 })
    expect(style).toMatch(/border-radius:\s*\d+px/)
    expect(style).not.toContain("clip-path")
  })
})
