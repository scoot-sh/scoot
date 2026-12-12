// The add-on looks (../addons/looks/): looks outside scoot's shipped
// catalog because their wallpaper is not free (evergreen wears an Unsplash
// License photo). The lab shows their tokens; a public build carries none of
// their wallpaper pixels, and the bundle gate refuses them if one slips in.

import { spawnSync } from "node:child_process"
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { FREE_WALLPAPER_LICENSES, checkBundle, lookCredits, shippedWallpapers, shippedWallpapersChecked } from "../scripts/check-bundle.mjs"
import { computed } from "vue"
import { applyPreset, state } from "../src/state"
import { buildTheme } from "../src/scene/theme"
import { flatOf, useWallpaper } from "../src/scene/wallpaper"
import { sourceOf } from "../src/critique/picture"
import { PRESETS } from "../src/tokens/presets"
import { LOOKS_DIRS } from "../vite-licenses"

const ADDONS = fileURLToPath(new URL("../../addons/looks/", import.meta.url))
const EVERGREEN = join(ADDONS, "evergreen")

describe("the add-on looks in the lab", () => {
  it("loads evergreen as an add-on preset, listed after every shipped look", () => {
    const i = PRESETS.findIndex((p) => p.name === "evergreen")
    expect(i).toBeGreaterThan(-1)
    expect(PRESETS[i]!.origin).toBe("addon")
    expect(PRESETS[i]!.look.polarity).toBe("dark")
    const lastShipped = PRESETS.map((p) => p.origin).lastIndexOf("shipped")
    expect(i).toBeGreaterThan(lastShipped)
  })

  it("carries none of evergreen's wallpaper files unless the lab runs with SCOOT_LAB_UNFREE=1", () => {
    const evergreen = PRESETS.find((p) => p.name === "evergreen")!
    expect(evergreen.assets).toEqual({})
    // The look still names its photo; the lab draws the fill in its place.
    expect(evergreen.look.wallpaper?.image).toBe("wallpaper.webp")
  })

  it("paints evergreen's fill, not its near-black background, where the public lab has no photo (desktop, lock and picker share this paint)", () => {
    state.drafts = {}
    state.output = "1920x1080"
    applyPreset("evergreen", "a", { fresh: true })
    for (const mode of ["native", "aspirational"] as const) {
      const t = buildTheme(state.look, state.desktop, state.basePreset, mode)
      expect(t.wallpaperUrl).toBeNull()
      expect(t.r.wallpaper.fill.toLowerCase()).toBe("#dfdfdf")
      expect(flatOf(t)).toBe(t.r.wallpaper.fill)
      expect(useWallpaper(computed(() => t)).value.style).toEqual({ background: t.r.wallpaper.fill })
      expect(sourceOf(t)).toEqual({ kind: "color", color: t.r.wallpaper.fill })
    }
  })

  it("keeps the compositor background for a look with neither an image nor a color", () => {
    applyPreset("evergreen", "a", { fresh: true })
    const t = buildTheme(state.look, state.desktop, state.basePreset, "native")
    const bare = { ...t, r: { ...t.r, wallpaper: { ...t.r.wallpaper, image: null, color: null } } } as typeof t
    expect(flatOf(bare)).toBe(t.comp.background)
  })

  it("crops evergreen's photo so the tree sits in the right third, clear of two 1/3 columns", () => {
    const credits = JSON.parse(readFileSync(join(EVERGREEN, "credits.json"), "utf8"))
    const [sx, sy, sw, sh] = credits.subject.box as number[]
    expect(credits.files).toHaveLength(4)
    for (const f of credits.files as { file: string; crop: number[] }[]) {
      const [x, y, w, h] = f.crop
      expect((sx! - x!) / w!, `${f.file} tree left edge`).toBeGreaterThan(2 / 3)
      expect((sx! + sw! - x!) / w!, `${f.file} tree right edge`).toBeLessThan(0.95)
      expect(sy! - y!, `${f.file} tree top`).toBeGreaterThan(0)
      expect(sy! + sh! - y!, `${f.file} tree foot`).toBeLessThan(h!)
    }
  })
})

describe("check-bundle: a look wallpaper under a licence that is not free", () => {
  it("checks evergreen's credits file by file: Unsplash License, every crop listed and matching", () => {
    const r = lookCredits(EVERGREEN)
    expect(r.errors).toEqual([])
    expect(r.hashes.size).toBe(4)
    expect(r.license).toBe("Unsplash")
  })

  it("lets none of evergreen's files into the public bundle, even with its directory handed to the gate", () => {
    const r = shippedWallpapersChecked([ADDONS])
    expect(r.hashes.size).toBe(0)
    expect(r.errors).toEqual([expect.stringContaining('licence "Unsplash" is not free')])
    const root = mkdtempSync(join(tmpdir(), "lab-addon-"))
    try {
      const dist = join(root, "dist")
      mkdirSync(join(dist, "assets"), { recursive: true })
      writeFileSync(join(dist, "index.html"), "<!doctype html>")
      copyFileSync(join(EVERGREEN, "wallpaper.webp"), join(dist, "assets", "wallpaper-Ev3rgr.webp"))
      expect(checkBundle(dist, shippedWallpapers(...LOOKS_DIRS, ADDONS), { trials: [] })).toEqual([expect.stringContaining("wallpaper-Ev3rgr.webp: an image that is no look's wallpaper")])
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  it("counts only licences nixpkgs calls free as fit for the public bundle", () => {
    expect([...FREE_WALLPAPER_LICENSES].sort()).toEqual(["CC-BY-2.0", "CC-BY-3.0", "CC-BY-4.0", "CC0-1.0", "PDM-1.0"])
  })
})

describe("the add-on looks' app files", () => {
  it("match lab/scripts/look-leaves.py --addons", () => {
    const script = fileURLToPath(new URL("../scripts/look-leaves.py", import.meta.url))
    const r = spawnSync("python3", [script, "--check", "--addons"], { encoding: "utf8", timeout: 60_000 })
    if (r.error) throw r.error
    expect(r.status, `${r.stdout}${r.stderr}`).toBe(0)
  })
})
