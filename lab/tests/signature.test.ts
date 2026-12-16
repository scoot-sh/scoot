import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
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
  // scootbar's own metrics at 1x (crates/scootbar/src/modules/minimap):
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
    const f = JSON.parse(readFileSync(fileURLToPath(new URL("../../crates/scootbar/src/modules/minimap/layout/plan-fixture.json", import.meta.url)), "utf8")) as {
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
    // The one fixture both the Rust test and this one read.
    const f = JSON.parse(
      readFileSync(fileURLToPath(new URL("../../crates/scootnotify/src/view/layout/tether-fixture.json", import.meta.url)), "utf8"),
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

describe("scootnotify's native card (twin of crates/scootnotify view/layout.rs, scoot-look app_color.rs)", () => {
  it("hashes app names as name_hash does (the Rust test pins the same values)", () => {
    expect(appHash("")).toBe(0xab3e7c0b)
    expect(appHash("  FireFox ")).toBe(appHash("firefox"))
    expect(appHash("firefox") % 360).toBe(280)
    expect(appHash("Screenshot") % 360).toBe(250)
    expect(appHash("foot") % 360).toBe(345)
  })

  it("keeps the layout's numbers (read from view/layout.rs)", () => {
    const rust = readFileSync(fileURLToPath(new URL("../../crates/scootnotify/src/view/layout.rs", import.meta.url)), "utf8")
    const konst = (name: string) => Number(new RegExp(`pub const ${name}: u\\w+ = (\\d+);`).exec(rust)?.[1])
    // The pad and the wash are the shared surface tokens (scootui surface.rs, pinned by surface.test.ts).
    expect(rust).toContain("pub const PAD: u32 = scootui::surface::PAD;")
    expect(rust).toContain("pub use scootui::surface::{WASH_ALPHA, WASH_REACH_PCT, wash_at};")
    expect(NATIVE_CARD.pad).toBe(PAD)
    expect(NATIVE_CARD.gap).toBe(konst("GAP"))
    expect(NATIVE_CARD.tile).toBe(konst("TILE_PX"))
    expect(NATIVE_CARD.tileRadius).toBe(konst("TILE_RADIUS"))
    expect(NATIVE_CARD.tileGap).toBe(konst("TILE_GAP"))
    expect(NATIVE_CARD.close).toBe(konst("CLOSE_PX"))
    expect(NATIVE_CARD.closeInset).toBe(konst("CLOSE_INSET"))
    expect(NATIVE_CARD.metaAbove).toBe(konst("META_ABOVE"))
    expect(NATIVE_CARD.wash).toBe(WASH_ALPHA)
    expect(NATIVE_CARD.washReach).toBe(WASH_REACH_PCT)
    expect(NATIVE_CARD.badge.size).toBe(konst("BADGE_PX"))
    expect(NATIVE_CARD.badge.overlap).toBe(konst("BADGE_OVERLAP"))
    expect(NATIVE_CARD.image.size).toBe(konst("IMAGE_PX"))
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

  it("computes the same accents as app_accent (the Rust test pins the same three)", () => {
    expect(cardAccent("Screenshot", "#1b1d1c", "#f1efea")).toEqual({ fill: "#a96dc3", ink: "#1b1d1c" })
    expect(cardAccent("foot", "#1b1d1c", "#f1efea")).toEqual({ fill: "#c3639c", ink: "#1b1d1c" })
    expect(cardAccent("firefox", "#fbf8f1", "#2a2723")).toEqual({ fill: "#bb4f5c", ink: "#fbf8f1" })
  })

  it("uses app_color.rs's hue table, steps and chroma (the one source of truth)", () => {
    const style = readFileSync(fileURLToPath(new URL("../../crates/scoot-look/src/app_color.rs", import.meta.url)), "utf8")
    const table = /pub const KNOWN_HUES: \[\(&str, u32\); \d+\] = \[([\s\S]*?)\];/.exec(style)?.[1] ?? ""
    const rustHues = [...table.matchAll(/\("([^"]+)", (\d+)\)/g)].map((m) => [m[1], Number(m[2])])
    expect(rustHues.length).toBeGreaterThan(0)
    expect(KNOWN_HUES.map(([k, h]) => [k, h])).toEqual(rustHues)
    expect(HUE_STEPS).toBe(Number(/pub const HUE_STEPS: u32 = (\d+);/.exec(style)?.[1]))
    expect(HUE_OFFSET).toBe(Number(/pub const HUE_OFFSET: u32 = (\d+);/.exec(style)?.[1]))
    expect(ACCENT_CHROMA).toBe(Number(/pub const ACCENT_CHROMA: f64 = ([\d.]+);/.exec(style)?.[1]))
  })

  it("keys an app as app_key does: desktop ids, reverse-DNS app_ids and short names agree", () => {
    expect(appKey("org.gnome.Nautilus.desktop")).toBe("Nautilus")
    // The same table as app_color.rs only_reverse_dns_ids_key_on_their_last_segment.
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
    expect(cardAccent("org.gnome.Nautilus", "#1b1d1c", "#f1efea")).toEqual(cardAccent("nautilus", "#1b1d1c", "#f1efea"))
  })

  it("has no accent for an empty name", () => {
    expect(cardAccent("  ", "#000000", "#ffffff")).toBeNull()
  })
})

describe("scootnotify's notification center (twin of crates/scootnotify center/layout.rs)", () => {
  const rust = readFileSync(fileURLToPath(new URL("../../crates/scootnotify/src/center/layout.rs", import.meta.url)), "utf8")
  const constant = (name: string) => {
    const found = rust.match(new RegExp(`pub const ${name}: u32 = (\\d+);`))
    if (!found) throw new Error(`no ${name} in center/layout.rs`)
    return Number(found[1])
  }
  it("matches the native geometry", () => {
    expect(rust).toContain("pub const PAD: u32 = scootui::surface::PAD;")
    expect(rust).toContain("pub const GAP: u32 = scootui::surface::GAP;")
    expect(rust).toContain("pub const BLOCK_PAD: u32 = GAP;")
    expect(NATIVE_CENTER.pad).toBe(PAD)
    expect(NATIVE_CENTER.gap).toBe(GAP)
    expect(NATIVE_CENTER.block.pad).toBe(GAP)
    expect(NATIVE_CENTER.header).toBe(constant("TITLE_H"))
    expect(NATIVE_CENTER.clear).toEqual({ height: constant("CLEAR_H"), padX: constant("CLEAR_PAD_X") })
    expect(NATIVE_CENTER.toggle).toEqual({ width: constant("SWITCH_W"), height: constant("SWITCH_H"), knob: constant("KNOB") })
    expect(NATIVE_CENTER.status).toBe(constant("STATUS_H"))
    expect(NATIVE_CENTER.statusAbove).toBe(constant("STATUS_ABOVE"))
    // The tile is the card's.
    expect(rust).toContain("pub const TILE_PX: u32 = card::TILE_PX;")
    expect(rust).toContain("pub const TILE_RADIUS: u32 = card::TILE_RADIUS;")
    expect(rust).toContain("pub const TILE_GAP: u32 = card::TILE_GAP;")
    expect(NATIVE_CENTER.group).toMatchObject({ tile: NATIVE_CARD.tile, tileRadius: NATIVE_CARD.tileRadius, tileGap: NATIVE_CARD.tileGap })
    expect(NATIVE_CENTER.entry.indent).toBe(NATIVE_CARD.tile + NATIVE_CARD.tileGap)
    expect(NATIVE_CENTER.group.head).toBe(constant("HEAD_H"))
    expect(NATIVE_CENTER.group.icon).toBe(constant("ICON_BOX"))
    expect(NATIVE_CENTER.group.peek).toBe(constant("PEEK_H"))
    expect(NATIVE_CENTER.entry.padY).toBe(constant("ENTRY_PAD_Y"))
    expect(NATIVE_CENTER.entry.dot).toBe(constant("DOT_PX"))
    expect(NATIVE_CENTER.entry.markGap).toBe(constant("MARK_GAP"))
    expect(NATIVE_CENTER.entry.metaAbove).toBe(constant("META_ABOVE"))
    expect(rust).toContain("pub const BADGE_PX: u32 = card::BADGE_PX;")
    expect(NATIVE_CENTER.entry.badge).toBe(NATIVE_CARD.badge.size)
    expect(rust).toContain("pub const PROGRESS_ABOVE: u32 = card::PROGRESS_ABOVE;")
    expect(NATIVE_CENTER.progress).toEqual(NATIVE_CARD.progress)
    expect(NATIVE_CENTER.button).toMatchObject({ above: constant("BUTTON_ABOVE"), height: constant("BUTTON_H"), padX: constant("BUTTON_PAD_X"), gap: constant("BUTTON_GAP") })
    expect(rust).toMatch(new RegExp(`pub const URGENT_TINT: u8 = ${NATIVE_CENTER.urgentTint};`))
    expect(rust).toContain("pub const FOCUS_INSET: u32 = scootui::surface::ROW_INSET;")
    expect(rust).toContain("pub const FOCUS_RADIUS: u32 = scootui::surface::ROW_RADIUS;")
    expect(NATIVE_CENTER.focusInset).toBe(ROW_INSET)
    expect(NATIVE_CENTER.focusRadius).toBe(ROW_RADIUS)
    expect(NATIVE_CENTER.empty).toBe(constant("EMPTY_H"))
    // No rule anywhere: the panel's parts are parted by the gap.
    expect(rust).not.toMatch(/RULE_ABOVE|RULE_BELOW|GROUP_GAP/)
    const motion = readFileSync(fileURLToPath(new URL("../../crates/scootnotify/src/center/motion.rs", import.meta.url)), "utf8")
    expect(motion).toMatch(new RegExp(`pub const SLIDE_OUT: f32 = ${NATIVE_CENTER.leave.slide}\\.0;`))
  })
  it("opens under the bell as center/anchor.rs does", () => {
    // The same cases as anchor/tests.rs: centered under the bell, held a
    // margin from either side, none without a bell or off the output.
    expect(1920 - centerSideMargin(918, 1920, 12, 400)! - 200).toBe(918)
    expect(centerSideMargin(1878, 1920, 12, 400)).toBe(12)
    expect(centerSideMargin(38, 1920, 12, 400)).toBe(1920 - 12 - 400)
    expect(centerSideMargin(null, 1920, 12, 400)).toBeNull()
    expect(centerSideMargin(5018, 1920, 12, 400)).toBeNull()
    expect(centerSideMargin(-482, 1920, 12, 400)).toBeNull()
    expect(centerSideMargin(118, 410, 12, 400)).toBeNull()
    const anchor = readFileSync(fileURLToPath(new URL("../../crates/scootnotify/src/center/anchor.rs", import.meta.url)), "utf8")
    expect(anchor).toContain("let left = (center - width / 2).clamp(margin, margin + room);")
  })
  it("draws the bell module's paths", () => {
    const bell = readFileSync(fileURLToPath(new URL("../../crates/scootbar/src/modules/bell.rs", import.meta.url)), "utf8")
    const path = (name: string) => bell.match(new RegExp(`pub const ${name}: &str = "([^"]+)";`))?.[1]
    expect(BUILTIN_PATHS.bell).toBe(path("BELL"))
    expect(BUILTIN_PATHS["bell:quiet"]).toBe(path("MOON"))
  })
  it("draws the power module's own symbol", () => {
    const power = readFileSync(fileURLToPath(new URL("../../crates/scootbar/src/modules/power/mod.rs", import.meta.url)), "utf8")
    expect(BUILTIN_PATHS.power).toBe(power.match(/pub const ICON_PATH: &str = "([^"]+)";/)?.[1])
  })
})

describe("the ring tint (twin of app_color.rs rotate_toward_hue)", () => {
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
