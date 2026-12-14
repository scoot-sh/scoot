import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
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
