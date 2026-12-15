import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { computed, createSSRApp, defineComponent, h } from "vue"
import { renderToString } from "vue/server-renderer"
import Strip from "../src/scene/Strip.vue"
import { workspace } from "../src/state"
import { buildTheme, provideTheme } from "../src/scene/theme"
import { provideWallpaper } from "../src/scene/wallpaper"
import { defaultDesktop } from "../src/tokens/desktop"
import { importLook } from "../src/tokens/toml"

// Where the windows' shadows land in the strip, as the compositor stacks
// them (render/elements.rs push_shadows): every tiled window's shadow
// under the whole strip (before the glow and the tiled windows), and each
// floating window's shadow directly under that window, over the strip and
// any floating window below it.

const looksDir = new URL("../../looks/", import.meta.url)

async function stripLayers(): Promise<string[]> {
  const { look } = importLook(readFileSync(fileURLToPath(new URL("afterglow/look.toml", looksDir)), "utf8"))
  const base = buildTheme(look!, defaultDesktop(), "afterglow", "native")
  const theme = computed(() => base)
  const Host = defineComponent({
    setup() {
      provideTheme(theme)
      provideWallpaper(theme)
      return () => h(Strip)
    },
  })
  const html = await renderToString(createSSRApp(Host))
  return [...html.matchAll(/<div class="(window-shadow|ring-glow|window)"/g)].map((m) => m[1]!)
}

describe("the windows' shadows in the strip", () => {
  it("the default workspace has tiled and floating windows and afterglow casts a shadow", () => {
    const ws = workspace.value
    expect(ws.columns.some((c) => c.windows.length > 0)).toBe(true)
    expect(ws.floating?.length ?? 0).toBeGreaterThan(0)
  })

  it("puts tiled shadows under the strip and each floating window's shadow right under it", async () => {
    const ws = workspace.value
    const tiled = ws.columns.reduce((n, c) => n + c.windows.length, 0)
    const floating = ws.floating?.length ?? 0
    const layers = await stripLayers()
    const strip = layers.slice(0, layers.length - 2 * floating)
    const glow = strip.filter((l) => l === "ring-glow").length
    expect(strip).toEqual([
      ...Array(tiled).fill("window-shadow"),
      ...Array(glow).fill("ring-glow"),
      ...Array(tiled).fill("window"),
    ])
    expect(layers.slice(layers.length - 2 * floating)).toEqual(Array(floating).fill(["window-shadow", "window"]).flat())
  })
})
