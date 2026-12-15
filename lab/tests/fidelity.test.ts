// The fidelity entries that make a claim about native scoot, checked against
// the Rust they describe.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { GAP_BY_ID, GAPS } from "../src/fidelity"
import { BADGE_POSITIONS, badgeGroups, GREETER_PANEL_VARIANTS } from "../src/scene/badges"
import { SURFACES, type SurfaceKey } from "../src/state"

const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8")
const allowRs = read("../../crates/scoot-look/src/allowlist.rs")
const configRs = read("../../crates/scoot/src/compositor/config.rs")

/** The keys of scoot-look's `SCOOT_ALLOWLIST`: what a look may set in scoot. */
function scootAllowlist(): string[] {
  const body = /pub const SCOOT_ALLOWLIST: &\[&str\] = &\[([\s\S]*?)\];/.exec(allowRs)
  if (!body) throw new Error("no SCOOT_ALLOWLIST in allowlist.rs")
  return [...(body[1] ?? "").matchAll(/"([^"]+)"/g)].map((m) => m[1] ?? "")
}

describe("continuous-corners", () => {
  const gap = GAP_BY_ID.get("continuous-corners")!

  it("says the compositor already draws continuous window corners from [appearance] corner_profile", () => {
    expect(configRs).toMatch(/corner_profile: Option<String>/)
    expect(gap.description).toContain('[appearance] corner_profile = "continuous"')
    expect(gap.description).toMatch(/compositor already (cuts|draws) window corners and their ring on either curve/)
  })

  it("names a look's inability to choose the profile as the only window difference", () => {
    expect(scootAllowlist()).toContain("appearance.corner_radius")
    expect(scootAllowlist()).not.toContain("appearance.corner_profile")
    expect(gap.description).toMatch(/a look cannot (set|choose) it/)
    expect(gap.description).toMatch(/look allowlist/)
  })

  it("gives the look allowlist as the windows' cheaper path", () => {
    expect(gap.cheaperPath).toContain("appearance.corner_profile")
    expect(gap.cheaperPath).toMatch(/look allowlist/)
  })

  it("keeps windows badged, since a look's continuous corners still give circular native windows", () => {
    expect(gap.surfaces).toContain("windows")
  })
})

describe("continuous-corners on the greeter", () => {
  const gap = GAP_BY_ID.get("continuous-corners")!
  const greeterVue = read("../src/scene/greet/Greeter.vue")
  const desktopVue = read("../src/scene/Desktop.vue")
  /** Every surface shown, as a person who toggled the desktop on before opening the greeter. */
  const allShown = (over: Partial<Record<SurfaceKey, boolean>> = {}) =>
    ({ ...Object.fromEntries(SURFACES.map((s) => [s, true])), lock: false, ...over }) as Record<SurfaceKey, boolean>

  it("lists the greeter among the surfaces that draw circles natively", () => {
    expect(gap.surfaces).toContain("greeter")
    expect(gap.description).toMatch(/greeter/)
  })

  it("badges gap:continuous-corners on the greeter in the directions that draw a panel", () => {
    for (const v of ["card", "column"] as const)
      expect(badgeGroups(["continuous-corners"], allShown({ greeter: true }), v), v).toEqual([{ surface: "greeter", ids: ["continuous-corners"] }])
  })

  it("leaves continuous-corners off the greeter's badge where no panel is drawn, since capsules keep round ends", () => {
    for (const v of ["editorial", "hero"] as const) expect(badgeGroups(["continuous-corners"], allShown({ greeter: true }), v), v).toEqual([])
    // Each direction's panel, as Greeter.vue draws it: only card and column have one.
    expect(greeterVue).toMatch(/drawn === 'card'"[^>]*>[\s\S]*?class="panel calm"/)
    expect(greeterVue).toMatch(/<section v-else class="panel colpanel"/)
    expect(GREETER_PANEL_VARIANTS).toEqual(["card", "column"])
  })

  it("badges nothing for the desktop surfaces the greeter replaces", () => {
    const ids = GAPS.map((g) => g.id)
    const surfaces = badgeGroups(ids, allShown({ greeter: true }), "card").map((g) => g.surface)
    expect(surfaces).toEqual(["greeter"])
  })

  it("leaves the greeter's badge off continuous-corners when the look's corners are circular", () => {
    const groups = badgeGroups(["auth-password-field"], allShown({ greeter: true }), "card")
    expect(groups.flatMap((g) => g.ids)).not.toContain("continuous-corners")
  })

  it("badges no greeter while the greeter is closed", () => {
    const surfaces = badgeGroups(["continuous-corners"], allShown({ greeter: false })).map((g) => g.surface)
    expect(surfaces).not.toContain("greeter")
    expect(surfaces).toContain("bar")
  })

  it("places the greeter's badge at the top, clear of the power row at the bottom", () => {
    const p = BADGE_POSITIONS.greeter
    expect(p).toBeDefined()
    expect(p!.top).toBeTypeOf("number")
    expect(p!.bottom).toBeUndefined()
    expect(greeterVue).toMatch(/\.power-slot\s*\{[^}]*bottom:/)
  })

  it("mounts the badges over the greeter in aspirational mode", () => {
    const branch = /<template v-if="state\.surfaces\.greeter">([\s\S]*?)<\/template>/.exec(desktopVue)
    expect(branch).not.toBeNull()
    expect(branch![1]).toMatch(/<Badges v-if="state\.badges && state\.fidelity === 'aspirational'"/)
  })

  it("draws the look's corner shape on the greeter's panels, not only on its unrounded root", () => {
    // Through a variable: the card's panel sits inside .cardwrap, so `inherit` would take a plain round corner.
    expect(greeterVue).toMatch(/"--g-corner-shape": cornerShape\(t\.value\)\.cornerShape \?\? "round"/)
    expect(greeterVue).toMatch(/\.panel\s*\{[^}]*corner-shape:\s*var\(--g-corner-shape\)/)
  })
})
