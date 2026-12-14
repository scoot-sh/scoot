// The bar's column minimap as Bar.vue renders it (server-side, the same
// template the lab shows): the viewport outline comes with the first
// column and leaves with the last, while the capsule keeps its width.
// signature.test.ts pins minimapOutline() alone; this pins the template's
// use of it.
import { describe, expect, it } from "vitest"
import { computed, createSSRApp, defineComponent, h } from "vue"
import { renderToString } from "vue/server-renderer"
import Bar from "../src/scene/bar/Bar.vue"
import { state } from "../src/state"
import { provideTheme, themeFor } from "../src/scene/theme"

/** Bar.vue rendered with every module placed (the minimap among them). */
async function renderBar(): Promise<string> {
  const Host = defineComponent({
    setup() {
      const theme = themeFor("a")
      provideTheme(computed(() => theme.value!))
      return () => h(Bar)
    },
  })
  return renderToString(createSSRApp(Host))
}

/** The minimap's `<svg>`: its width and the stroked (outline) rects in it. */
function minimap(html: string) {
  const svg = html.match(/<svg class="mini"[^>]*>[\s\S]*?<\/svg>/)?.[0]
  if (!svg) throw new Error("no minimap in the rendered bar")
  return {
    width: svg.match(/<svg class="mini"[^>]*\swidth="(\d+)"/)?.[1],
    outlines: svg.match(/<rect\b[^>]*\bstroke="[^"]*"[^>]*>/g) ?? [],
    blocks: (svg.match(/<rect\b[^>]*>/g) ?? []).length,
  }
}

describe("Bar.vue column minimap", () => {
  it("outlines the viewport when the workspace has a column, and drops it when the last one goes", async () => {
    const saved = JSON.parse(JSON.stringify({ workspaces: state.workspaces, active: state.activeWorkspace, layout: state.barLayout }))
    try {
      state.barLayout = "all"
      state.activeWorkspace = 0
      const full = minimap(await renderBar())
      expect(full.outlines).toHaveLength(1)
      expect(full.blocks).toBeGreaterThan(1)

      state.workspaces[0]!.columns = []
      state.workspaces[0]!.floating = []
      const empty = minimap(await renderBar())
      expect(empty.outlines).toHaveLength(0)
      expect(empty.blocks).toBe(0)
      // The capsule keeps its room, so the bar does not shift.
      expect(empty.width).toBe(full.width)
    } finally {
      state.workspaces = saved.workspaces
      state.activeWorkspace = saved.active
      state.barLayout = saved.layout
    }
  })
})
