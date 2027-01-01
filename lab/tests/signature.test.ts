import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { constant, drawn, native } from "./native"
import { contrastRatio } from "../src/tokens/color"
import { activeGaps } from "../src/tokens/lab-ext"
import { cardColors, centerSideMargin, HEADER_CARD, NATIVE_CARD, NATIVE_CENTER, nativeColors, primaryFill } from "../src/tokens/notify"
import { ACCENT_CHROMA, appColor as cardAccent, appHash, appHue, appKey, HUE_OFFSET, HUE_STEPS, KNOWN_HUES, rotateTowardHue, scaleChroma, tintedRing } from "../src/tokens/app-color"
import { GAP, PAD, ROW_INSET, ROW_RADIUS, WASH_ALPHA, WASH_REACH_PCT } from "../src/tokens/surface"
import { BUILTIN_PATHS } from "../src/scene/icons"
import { PRESETS } from "../src/tokens/presets"
import { notifyLook, resolveLook } from "../src/tokens/resolve"
import { minimap, minimapMark, minimapOutline, tetherPlan, TETHER } from "../src/scene/layout"

describe("header-first notification card", () => {
  it("resolves its roles as opaque colors over the fill, faint at 3:1 or more", () => {
    for (const [fill, fg, dim] of [
      ["#262524", "#ece8e1", "#9a948b"],
      ["#ffffff", "#1f1d1a", "#6f6a63"],
    ] as const) {
      const c = cardColors(fill, fg, dim)
      expect(contrastRatio(c.faint, fill)).toBeGreaterThanOrEqual(3)
      expect(contrastRatio(c.faint, fill)).toBeLessThan(contrastRatio(dim, fill) + 1e-9)
      expect(contrastRatio(c.hairline, fill)).toBeLessThan(1.3)
      expect(contrastRatio(c.track, fill)).toBeGreaterThan(contrastRatio(c.hairline, fill))
    }
  })

  it("keeps the spec's geometry", () => {
    expect(HEADER_CARD).toMatchObject({ width: 400, radius: 20, padding: 16, header: 20 })
    expect(HEADER_CARD.title).toEqual({ size: 13, line: 20 })
    expect(HEADER_CARD.enter).toMatchObject({ offset: 48, scale: 0.97 })
  })
})

describe("column minimap", () => {
  // scootbar's own metrics at 1x (src/scootbar):
  // the same fixtures as its layout tests, so the two plans stay one.
  const M = { inner: 50, gap: 2, minBlock: 3, hint: 5 }
  const strip = (widths: number[], windows = 1) => {
    let x = 0
    return widths.map((width) => {
      const c = { x, width, windows }
      x += width + 16
      return c
    })
  }

  it("pins the same numbers as scootbar's plan", () => {
    // The fixture scootbar's own layout test reads (`the_plan_is_pinned_for_the_lab`).
    const f = JSON.parse(readFileSync(fileURLToPath(new URL("./fixtures/minimap-plan.json", import.meta.url)), "utf8")) as {
      metrics: { inner: number; gap: number; min_block: number; hint: number }
      widths: number[]
      gap: number
      focused: number
      view_width: number
      blocks: [number, number][]
      viewport: [number, number]
    }
    let x = 0
    const columns = f.widths.map((width) => {
      const c = { x, width, windows: 1 }
      x += width + f.gap
      return c
    })
    const end = columns[columns.length - 1]!.x + columns[columns.length - 1]!.width
    const metrics = { inner: f.metrics.inner, gap: f.metrics.gap, minBlock: f.metrics.min_block, hint: f.metrics.hint }
    const plan = minimap(columns, f.focused, end - f.view_width, f.view_width, metrics)
    expect(plan.blocks.map((b) => [b.x, b.w])).toEqual(f.blocks)
    expect(plan.viewport).toEqual({ from: f.viewport[0], to: f.viewport[1] })
  })

  it("gives one half column half the capsule, the viewport all of it", () => {
    const plan = minimap(strip([936]), 0, 0, 1888, M)
    expect(plan.blocks[0]!.w).toBeGreaterThanOrEqual(24)
    expect(plan.blocks[0]!.w).toBeLessThanOrEqual(26)
    expect(plan.viewport).toEqual({ from: 0, to: 50 })
  })

  it("fills the capsule with columns that fill the screen", () => {
    const plan = minimap(strip([936, 936]), 1, 0, 1888, M)
    expect(plan.blocks[0]!.x).toBe(0)
    expect(plan.blocks[1]!.x + plan.blocks[1]!.w).toBe(50)
    expect(plan.blocks[0]!.w).toBe(plan.blocks[1]!.w)
  })

  it("is empty-safe and gives tiny columns a visible width", () => {
    expect(minimap([], null, 0, 1888, M).blocks).toEqual([])
    expect(minimap(strip([1, 1888]), 0, 0, 1888, M).blocks[0]!.w).toBe(3)
  })

  it("outlines nothing on an empty workspace", () => {
    // scootbar's custom_draw: no outline around nothing.
    expect(minimapOutline(0)).toBe(false)
    expect(minimapOutline(1)).toBe(true)
    expect(minimapOutline(3)).toBe(true)
  })

  it("marks only a source column on this workspace", () => {
    expect(minimapMark(1, 4, 3, 3)).toBe(0)
    expect(minimapMark(4, 4, 3, 3)).toBe(3)
    expect(minimapMark(5, 4, 3, 3)).toBe(null)
    expect(minimapMark(0, 4, 3, 3)).toBe(null)
    expect(minimapMark(null, 4, 3, 3)).toBe(null)
    expect(minimapMark(1.5, 4, 3, 3)).toBe(null)
    expect(minimapMark(1, 4, 0, 3)).toBe(null)
  })

  it("clips many columns around focus, with a dot each clipped side", () => {
    const plan = minimap(strip(Array(40).fill(500)), 20, 0, 1888, M)
    const shown = plan.blocks.map((b) => b.column)
    expect(shown).toContain(20)
    expect(plan.moreLeft).toBe(true)
    expect(plan.moreRight).toBe(true)
    expect(plan.blocks[0]!.x).toBeGreaterThanOrEqual(M.hint)
  })
})

describe("notification tether", () => {
  it("pins the same column plan as scootnotify's layout", () => {
    // The one fixture both the native test and this one read.
    const f = JSON.parse(
      readFileSync(fileURLToPath(new URL("./fixtures/tether-plan.json", import.meta.url)), "utf8"),
    ) as {
      metrics: { cell: number; height: number; gap: number; min_cell: number; max_cells: number; hint: number; above: number; radius: number }
      cases: { columns: number; column: number; available: number; first: number; count: number; cell: number; more_left: boolean; more_right: boolean }[]
    }
    expect(TETHER).toMatchObject({ cell: f.metrics.cell, height: f.metrics.height, gap: f.metrics.gap, minCell: f.metrics.min_cell, maxCells: f.metrics.max_cells, hint: f.metrics.hint, above: f.metrics.above, radius: f.metrics.radius })
    for (const c of f.cases) {
      expect(tetherPlan(c.columns, c.column, c.available), JSON.stringify(c)).toEqual({
        first: c.first,
        count: c.count,
        cell: c.cell,
        moreLeft: c.more_left,
        moreRight: c.more_right,
      })
    }
  })

  it("draws one lit cell for one column and a window with hints for a hundred", () => {
    expect(tetherPlan(1, 1, 316)).toMatchObject({ first: 0, count: 1, moreLeft: false, moreRight: false })
    const many = tetherPlan(100, 50, 316)
    expect(many.count).toBe(TETHER.maxCells)
    expect(many.moreLeft && many.moreRight).toBe(true)
    expect(many.first).toBeLessThan(49)
    expect(many.first + many.count).toBeGreaterThan(49)
  })
})

describe("signature tokens", () => {
  it("switch on their gaps", () => {
    const ids = activeGaps({ parallax: 0.15, "notify-origin": true, "agent-color": "#7aa7ff", "launcher-style": "spotlight", "notify-card": "header", "color-emoji": true })
    expect(ids.sort()).toEqual(
      ["agent-presence", "color-emoji", "notify-header-card", "notify-origin", "spotlight-launcher", "wallpaper-parallax"].sort(),
    )
    expect(activeGaps({ "launcher-style": "native", "notify-card": "native", parallax: 0 })).toEqual([])
  })
})

describe("scootnotify's native card (twin of src/scootnotify/stack.blood, src/scootkit/hue.blood)", () => {
  it("hashes app names as name_hash does", () => {
    expect(appHash("")).toBe(0xab3e7c0b)
    expect(appHash("  FireFox ")).toBe(appHash("firefox"))
    expect(appHash("firefox") % 360).toBe(280)
    expect(appHash("Screenshot") % 360).toBe(250)
    expect(appHash("foot") % 360).toBe(345)
  })

  it("keeps the card's numbers (read from src/scootnotify/stack.blood)", () => {
    const stack = "scootnotify/stack.blood"
    // The pad, the gap and the wash are the shared surface tokens (src/scootui/draw/measure.blood, pinned by surface.test.ts).
    expect(native(stack)).toContain("priv const PAD: i64 = scootui.draw.measure.PAD\n")
    expect(native(stack)).toContain("priv const BETWEEN: i64 = scootui.draw.measure.GAP\n")
    expect(NATIVE_CARD.pad).toBe(PAD)
    expect(NATIVE_CARD.gap).toBe(GAP)
    expect(NATIVE_CARD.wash).toBe(WASH_ALPHA)
    expect(NATIVE_CARD.washReach).toBe(WASH_REACH_PCT)
    expect(NATIVE_CARD.tile).toBe(constant(stack, "TILE"))
    expect(NATIVE_CARD.tileRadius).toBe(constant("scootnotify/paint.blood", "TILE_RADIUS"))
    expect(NATIVE_CARD.tileGap).toBe(constant(stack, "TILE_GAP"))
    expect(NATIVE_CARD.close).toBe(constant(stack, "CROSS"))
    expect(NATIVE_CARD.closeInset).toBe(constant(stack, "CLOSE_INSET"))
    expect(NATIVE_CARD.metaAbove).toBe(constant(stack, "FOOT_ABOVE"))
    expect(NATIVE_CARD.badge).toEqual({ size: constant(stack, "BADGE"), overlap: constant(stack, "BADGE_OVER") })
    expect(NATIVE_CARD.image).toEqual({ size: constant(stack, "IMAGE"), gap: constant(stack, "PICTURE_GAP"), radius: constant("scootnotify/paint.blood", "IMAGE_RADIUS") })
    expect(NATIVE_CARD.progress).toEqual({ above: constant(stack, "BAR_ABOVE"), height: constant(stack, "BAR") })
    expect(NATIVE_CARD.button).toMatchObject({ above: constant(stack, "BUTTON_ABOVE"), height: constant(stack, "BUTTON"), padX: constant(stack, "BUTTON_PAD"), gap: constant(stack, "BUTTON_GAP") })
    expect(NATIVE_CARD.pill).toEqual({ height: constant(stack, "PILL"), padX: constant(stack, "PILL_PAD") })
    expect(NATIVE_CARD).toMatchObject({ width: 400, ring: 1 })
    expect(NATIVE_CARD.button).toMatchObject({ height: 26, padX: 12, gap: 6, radius: 7 })
    expect(NATIVE_CARD.pill).toEqual({ height: 26, padX: 12 })
  })

  it("gives every app a readable tile in every shipped look", () => {
    const shipped = PRESETS.filter((p) => p.origin === "shipped")
    expect(shipped.length).toBeGreaterThanOrEqual(2)
    for (const p of shipped) {
      const n = notifyLook(p.look, resolveLook(p.look)).colors
      for (let i = 0; i < 360; i++) {
        const a = cardAccent(`app-${i}`, n.surface, n.foreground)!
        expect(contrastRatio(a.fill, n.surface), `${p.name} app-${i} tile`).toBeGreaterThanOrEqual(3)
        expect(contrastRatio(a.ink, a.fill), `${p.name} app-${i} letter`).toBeGreaterThanOrEqual(4.5)
        const label = contrastRatio(n.foreground, primaryFill(n.surface, a.fill))
        expect(label, `${p.name} app-${i} first button`).toBeGreaterThanOrEqual(4.5)
      }
      const c = nativeColors(n.surface, n.foreground, n.dim)
      expect(contrastRatio(c.body, n.surface), `${p.name} body`).toBeGreaterThanOrEqual(4.5)
    }
  })

  it("computes the accents that src/scootkit/hue_tests.blood pins too", () => {
    expect(cardAccent("Screenshot", "#1b1d1c", "#f1efea")).toEqual({ fill: "#a96dc3", ink: "#1b1d1c" })
    expect(cardAccent("foot", "#1b1d1c", "#f1efea")).toEqual({ fill: "#c3639c", ink: "#1b1d1c" })
    expect(cardAccent("firefox", "#fbf8f1", "#2a2723")).toEqual({ fill: "#bb4f5c", ink: "#fbf8f1" })
  })

  it("uses src/scootkit/hue.blood's hue table, steps and chroma (the one source of truth)", () => {
    const hue = "scootkit/hue.blood"
    const table = /const KNOWN: \[\(str, u32\); \d+\] = \[([\s\S]*?)\n\]/.exec(native(hue))?.[1] ?? ""
    const hues = [...table.matchAll(/\("([^"]+)", (\d+)\)/g)].map((m) => [m[1], Number(m[2])])
    expect(hues.length).toBeGreaterThan(0)
    expect(KNOWN_HUES.map(([k, h]) => [k, h])).toEqual(hues)
    expect(HUE_STEPS).toBe(drawn(hue, "(hash ^ hash >> 16) % # * 30 + 15"))
    expect(360 / HUE_STEPS).toBe(drawn(hue, "(hash ^ hash >> 16) % 12 * # + 15"))
    expect(HUE_OFFSET).toBe(drawn(hue, "(hash ^ hash >> 16) % 12 * 30 + #"))
    expect(ACCENT_CHROMA).toBe(drawn(hue, "oklch(light.to_f64() / 100.0, #, hue)"))
  })

  it("keys an app as app_key does: desktop ids, reverse-DNS app_ids and short names agree", () => {
    expect(appKey("org.gnome.Nautilus.desktop")).toBe("Nautilus")
    for (const [name, key] of [
      ["Thunderbird 128.3", "Thunderbird 128.3"], ["Element.io", "Element.io"], ["python3.12", "python3.12"],
      ["notes.txt", "notes.txt"], ["app.v2.10", "app.v2.10"], ["org..Nautilus", "org..Nautilus"],
      ["org.gnome. Nautilus", "org.gnome. Nautilus"], ["foo.", "foo."], [".", "."], [".desktop", ".desktop"],
      ["a.b.c", "c"], ["com.visualstudio.code", "code"], ["org.gnome.Nautilus", "Nautilus"],
    ] as const) expect(appKey(name), name).toBe(key)
    expect(appKey("Visual Studio Code")).toBe("Visual Studio Code")
    for (const group of [["org.gnome.Nautilus", "nautilus", "org.gnome.Nautilus.desktop"], ["code", "Code", "code.desktop", "com.visualstudio.code"], ["org.mozilla.firefox", "firefox"], ["io.element.Element", "element"]]) {
      for (const name of group) expect(appHue(name), name).toBe(appHue(group[0]!))
    }
    // Ids whose last part says nothing are known whole, as hue.blood's own test has them.
    for (const [id, name] of [["com.spotify.Client", "spotify"], ["org.telegram.desktop", "telegram"], ["com.obsproject.Studio", "obs"], ["com.bitwarden.desktop", "bitwarden"]] as const)
      for (const app of [id, ` ${id} `, `${id}.desktop`]) expect(appHue(app), app).toBe(appHue(name))
    expect(appHue("org.example.Client")).toBe(appHue("client"))
    expect(cardAccent("org.gnome.Nautilus", "#1b1d1c", "#f1efea")).toEqual(cardAccent("nautilus", "#1b1d1c", "#f1efea"))
  })

  it("has no accent for an empty name", () => {
    expect(cardAccent("  ", "#000000", "#ffffff")).toBeNull()
  })
})

describe("scootnotify's notification center (twin of src/scootnotify/panel.blood)", () => {
  const panel = "scootnotify/panel.blood"
  it("matches the native geometry", () => {
    // The panel's pad, gap, tile, badge and progress bar are the card's, which it draws with.
    for (const own of ["PAD", "BETWEEN", "TILE", "TILE_GAP", "BADGE", "BAR", "BAR_ABOVE", "BUTTON_GAP"]) expect(native(panel), own).not.toMatch(new RegExp(`const ${own}:`))
    expect(NATIVE_CENTER.pad).toBe(PAD)
    expect(NATIVE_CENTER.gap).toBe(GAP)
    expect(NATIVE_CENTER.block.pad).toBe(GAP)
    expect(NATIVE_CENTER.header).toBe(constant(panel, "TITLE_ROW"))
    expect(NATIVE_CENTER.clear).toEqual({ height: constant(panel, "CLEAR_BOX"), padX: constant(panel, "CLEAR_PAD") })
    expect(NATIVE_CENTER.toggle).toEqual({ width: constant(panel, "SWITCH"), height: constant(panel, "SWITCH_ROW"), knob: constant(panel, "KNOB") })
    expect(NATIVE_CENTER.status).toBe(constant(panel, "STATUS_ROW"))
    expect(NATIVE_CENTER.statusAbove).toBe(constant(panel, "STATUS_ABOVE"))
    expect(native(panel)).toContain("pub const TEXT_AT: i64 = BETWEEN + TILE + TILE_GAP\n")
    expect(NATIVE_CENTER.group).toMatchObject({ tile: NATIVE_CARD.tile, tileRadius: NATIVE_CARD.tileRadius, tileGap: NATIVE_CARD.tileGap })
    expect(NATIVE_CENTER.entry.indent).toBe(NATIVE_CARD.tile + NATIVE_CARD.tileGap)
    expect(NATIVE_CENTER.group.head).toBe(constant(panel, "HEAD_ROW"))
    expect(NATIVE_CENTER.group.icon).toBe(constant(panel, "ICON_BOX"))
    expect(NATIVE_CENTER.group.peek).toBe(constant(panel, "PEEK_ROW"))
    expect(NATIVE_CENTER.entry.padY).toBe(constant(panel, "ITEM_PAD"))
    expect(NATIVE_CENTER.entry.bodyLines).toBe(constant(panel, "ITEM_LINES"))
    expect(NATIVE_CENTER.entry.dot).toBe(constant(panel, "NEW_DOT"))
    expect(NATIVE_CENTER.entry.markGap).toBe(constant(panel, "AFTER_WORDS"))
    expect(NATIVE_CENTER.entry.metaAbove).toBe(constant(panel, "META_ABOVE"))
    expect(NATIVE_CENTER.entry.badge).toBe(NATIVE_CARD.badge.size)
    expect(NATIVE_CENTER.progress).toEqual(NATIVE_CARD.progress)
    expect(NATIVE_CENTER.button).toMatchObject({ above: constant(panel, "ITEM_BUTTON_ABOVE"), height: constant(panel, "ITEM_BUTTON"), padX: constant(panel, "ITEM_BUTTON_PAD"), gap: NATIVE_CARD.button.gap })
    expect(NATIVE_CENTER.urgentTint).toBe(constant("scootnotify/tones.blood", "URGENT"))
    expect(native(panel)).toContain("priv const ROW_INSET: i64 = scootui.draw.measure.ROW_INSET\n")
    expect(native("scootnotify/panel_paint.blood")).toContain("priv const ROW_RADIUS: i64 = scootui.draw.measure.ROW_RADIUS\n")
    expect(NATIVE_CENTER.focusInset).toBe(ROW_INSET)
    expect(NATIVE_CENTER.focusRadius).toBe(ROW_RADIUS)
    expect(NATIVE_CENTER.empty).toBe(constant(panel, "EMPTY_ROW"))
    expect(NATIVE_CENTER.leave.slide).toBe(constant("scootnotify/glide.blood", "SLIDE_OUT"))
  })
  it("opens under the bell as src/scootnotify/stow.blood does", () => {
    // Centered under the bell, held a
    // margin from either side, none without a bell or off the output.
    expect(1920 - centerSideMargin(918, 1920, 12, 400)! - 200).toBe(918)
    expect(centerSideMargin(1878, 1920, 12, 400)).toBe(12)
    expect(centerSideMargin(38, 1920, 12, 400)).toBe(1920 - 12 - 400)
    expect(centerSideMargin(null, 1920, 12, 400)).toBeNull()
    expect(centerSideMargin(5018, 1920, 12, 400)).toBeNull()
    expect(centerSideMargin(-482, 1920, 12, 400)).toBeNull()
    expect(centerSideMargin(118, 410, 12, 400)).toBeNull()
    expect(native("scootnotify/stow.blood")).toContain("std.num.clamp(center - width / 2, margin, margin + room)")
  })
  it("draws the bar's own symbols for the bell and power", () => {
    const drawnBy = (file: string, name: string) => new RegExp(`const ${name}: str = "([^"]+)"`).exec(native(file))?.[1]
    expect(BUILTIN_PATHS.bell).toBe(drawnBy("scootbar/bell.blood", "BELL"))
    expect(BUILTIN_PATHS["bell:quiet"]).toBe(drawnBy("scootkit/art.blood", "MOON"))
    expect(BUILTIN_PATHS.power).toBe(drawnBy("scootbar/power.blood", "ICON"))
  })
})

describe("the ring tint (twin of src/scootkit/hue.blood)", () => {
  const sweep = JSON.parse(readFileSync(fileURLToPath(new URL("./fixtures/ring-tint-sweep.json", import.meta.url)), "utf8")) as { accent: string; t: number; hue: number; app?: string; ring: string }[]
  it("matches scoot-look over every hue step and the real app ids", () => {
    // 3 accents x 5 tints x (12 hue steps + 8 app ids).
    expect(sweep.length).toBe(300)
    for (const e of sweep) {
      if (e.app) expect(appHue(e.app), e.app).toBe(e.hue)
      expect(rotateTowardHue(e.accent, e.hue, e.t), `${e.accent} t=${e.t} hue=${e.hue}`).toBe(e.ring)
      if (e.app) expect(tintedRing(e.accent, e.app, e.t)).toBe(e.ring)
    }
  })
  it("returns the accent for a hue that is not finite", () => {
    for (const hue of [NaN, Infinity, -Infinity]) expect(rotateTowardHue("#fd8c60", hue, 0.5)).toBe("#fd8c60")
  })
  it("is the accent itself with no tint or no app", () => {
    expect(tintedRing("#fd8c60", "firefox", 0)).toBe("#fd8c60")
    expect(tintedRing("#fd8c60", "  ", 0.5)).toBe("#fd8c60")
  })
})

describe("the ring chroma (twin of app_color.rs scale_chroma)", () => {
  const sweep = JSON.parse(readFileSync(fileURLToPath(new URL("./fixtures/ring-chroma-sweep.json", import.meta.url)), "utf8")) as { color: string; k: number; ring: string }[]
  it("matches scoot-look over the shipped focus colors and gamut-edge primaries", () => {
    // 10 colors x 6 shares.
    expect(sweep.length).toBe(60)
    for (const e of sweep) expect(scaleChroma(e.color, e.k), `${e.color} k=${e.k}`).toBe(e.ring)
  })
  it("returns the color itself at a share of 1 or more, or NaN", () => {
    for (const k of [1, 1.5, NaN]) expect(scaleChroma("#FD8C60", k)).toBe("#FD8C60")
  })
})
