// The fidelity entries that make a claim about native scoot, checked against
// the Rust they describe, and the gap badges they put on the greeter, read
// from the rendered components.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { GAP_BY_ID, GAPS } from "../src/fidelity"
import { badgeGroups } from "../src/scene/badges"
import { drawnGaps, OUTPUTS, state, SURFACES, type SurfaceKey } from "../src/state"
import { computed, createSSRApp, defineComponent, h, toRaw } from "vue"
import { renderToString } from "vue/server-renderer"
import Badges from "../src/scene/Badges.vue"
import Desktop from "../src/scene/Desktop.vue"
import Greeter from "../src/scene/greet/Greeter.vue"
import { greetDrawn } from "../src/scene/greet/direction"
import { provideTheme, themeFor } from "../src/scene/theme"
import { GREET_VARIANTS, type GreetVariant } from "../src/greet"
import { editorialSide } from "../src/tokens/greet"
import type { SceneComposition } from "../src/wallpaper/spec"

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
  /** Every surface shown, as a person who toggled the desktop on before opening the greeter. */
  const allShown = (over: Partial<Record<SurfaceKey, boolean>> = {}) =>
    ({ ...Object.fromEntries(SURFACES.map((s) => [s, true])), lock: false, ...over }) as Record<SurfaceKey, boolean>

  it("lists the greeter among the surfaces that draw circles natively", () => {
    expect(gap.surfaces).toContain("greeter")
    expect(gap.description).toMatch(/greeter/)
  })

  it("badges continuous corners on the greeter exactly where the drawn direction draws a panel", async () => {
    const seen = new Set<string>()
    await onGreeter({}, async () => {
      for (const variant of GREET_VARIANTS)
        for (const composition of COMPOSITIONS) {
          const s = await scene({ variant, composition })
          const label = `${variant} over a ${composition ?? "plain"} composition, drawn ${s.drawn}`
          seen.add(`${variant}>${s.drawn}`)
          expect(s.panels > 0, label).toBe(s.drawn === "card" || s.drawn === "column")
          expect(s.badge("greeter").includes("continuous-corners"), label).toBe(s.panels > 0)
        }
    })
    // The matrix reaches the fallback, where the drawn direction is not the one asked for.
    expect(seen).toContain("editorial>hero")
  })

  it("badges no continuous corners on the greeter for a look with circular corners, in any direction", async () => {
    await onGreeter({}, async () => {
      // The control: the same look with continuous corners badges them on a panel.
      state.look.lab = { ...state.look.lab, corners: "continuous" }
      expect(drawnGaps(state.look, "aspirational")).toContain("continuous-corners")
      expect((await scene({ variant: "card" })).badge("greeter")).toContain("continuous-corners")
      state.look.lab = { ...state.look.lab, corners: "circular" }
      expect(drawnGaps(state.look, "aspirational")).not.toContain("continuous-corners")
      for (const variant of GREET_VARIANTS) {
        const s = await scene({ variant })
        expect(s.badge("greeter"), variant).not.toContain("continuous-corners")
        // The look's shape reaches the greeter's panels through a variable: round here, the squircle above.
        expect(s.cornerShape, variant).toBe("round")
      }
      state.look.lab = { ...state.look.lab, corners: "continuous" }
      expect((await scene({ variant: "column" })).cornerShape).toBe("squircle")
    })
  })

  it("names the greeter's own gaps on its badge while it shows, and no lock-only auth gap", async () => {
    const own = ["greeter", ...GAPS.filter((g) => g.id.startsWith("auth-") && g.rendered && (g.surfaces as readonly string[]).includes("greeter")).map((g) => g.id)]
    const lockOnly = GAPS.filter((g) => g.id.startsWith("auth-") && !(g.surfaces as readonly string[]).includes("greeter")).map((g) => g.id)
    expect(own.length).toBeGreaterThan(2)
    expect(lockOnly.length).toBeGreaterThan(0)
    await onGreeter({ authkit: true }, async () => {
      for (const variant of GREET_VARIANTS) {
        const s = await scene({ variant })
        expect(s.surfaces, variant).toEqual(["greeter"])
        expect(s.badge("greeter"), variant).toEqual(expect.arrayContaining(own))
        for (const id of lockOnly) expect(s.badge("greeter"), `${variant} ${id}`).not.toContain(id)
      }
      expect(drawnGaps(state.look, "aspirational")).toEqual(expect.arrayContaining(own))
      for (const id of lockOnly) expect(drawnGaps(state.look, "aspirational"), id).not.toContain(id)
      expect(drawnGaps(state.look, "native")).toEqual([])
    })
  })

  it("badges nothing for the desktop surfaces the greeter replaces", () => {
    const ids = GAPS.map((g) => g.id)
    const surfaces = badgeGroups(ids, allShown({ greeter: true }), "card").map((g) => g.surface)
    expect(surfaces).toEqual(["greeter"])
  })

  it("badges no greeter while the greeter is closed", () => {
    const surfaces = badgeGroups(["continuous-corners"], allShown({ greeter: false })).map((g) => g.surface)
    expect(surfaces).not.toContain("greeter")
    expect(surfaces).toContain("bar")
  })

  it("places the greeter's badge at the top, clear of the power row at the bottom", async () => {
    await onGreeter({}, async () => {
      const style = (await scene({ variant: "card" })).style("greeter")
      expect(style).toMatch(/\btop:\d+px/)
      expect(style).not.toMatch(/bottom:/)
    })
    // Scoped CSS: SSR leaves it out, so this one reads the rule.
    expect(greeterVue).toMatch(/\.power-slot\s*\{[^}]*bottom:/)
  })

  it("draws the badges over the greeter in aspirational mode only, and not when badges are off", async () => {
    await onGreeter({}, async () => {
      const desktop = async () => badgeSurfaces(await renderToString(createSSRApp(defineComponent(() => () => h(Desktop, { side: "a" })))))
      expect(await desktop()).toEqual(["greeter"])
      state.badges = false
      expect(await desktop()).toEqual([])
      state.badges = true
      state.fidelity = "native"
      expect(await desktop()).toEqual([])
    })
  })

  it("draws the look's corner shape on the greeter's panels, not only on its unrounded root", () => {
    // Scoped CSS: SSR leaves it out, so this reads the rule. The variable's value is pinned by rendering above.
    expect(greeterVue).toMatch(/\.panel\s*\{[^}]*corner-shape:\s*var\(--g-corner-shape\)/)
  })
})

describe("the greeter's drawn direction", () => {
  it("falls back from editorial to hero where the composition leaves no side, and keeps every other direction", () => {
    for (const variant of GREET_VARIANTS)
      for (const side of ["left", "right", "center"] as const)
        expect(greetDrawn(variant, side), `${variant} ${side}`).toBe(variant === "editorial" && side === "center" ? "hero" : variant)
  })

  it("is the direction Greeter.vue draws", async () => {
    await onGreeter({}, async () => {
      for (const variant of GREET_VARIANTS)
        for (const composition of COMPOSITIONS) {
          const s = await scene({ variant, composition })
          const side = editorialSide(composition, OUTPUTS[state.output].w, OUTPUTS[state.output].h)
          expect(s.drawn, `${variant} ${composition}`).toBe(greetDrawn(variant, side))
        }
    })
  })
})

// The real components rendered to HTML (Vue's server renderer: vitest runs
// without a DOM). Scoped CSS is not in the output.
const COMPOSITIONS = [undefined, "left", "center", "right"] as const

/** Run `fn` with the greeter open in aspirational mode, the stage's other state put back after. */
async function onGreeter(surfaces: Partial<Record<SurfaceKey, boolean>>, fn: () => Promise<void>) {
  const saved = {
    look: structuredClone(toRaw(state.look)),
    surfaces: { ...state.surfaces },
    variant: state.greet.variant,
    fidelity: state.fidelity,
    badges: state.badges,
    photo: state.photo,
  }
  Object.assign(state.surfaces, { greeter: true, lock: false, ...surfaces })
  state.fidelity = "aspirational"
  state.badges = true
  state.photo = null
  try {
    await fn()
  } finally {
    state.look = saved.look
    Object.assign(state.surfaces, saved.surfaces)
    state.greet.variant = saved.variant
    state.fidelity = saved.fidelity
    state.badges = saved.badges
    state.photo = saved.photo
  }
}

/** The greeter and its badges as slot A draws them, in `variant` over a scene of `composition`. */
async function scene(o: { variant: GreetVariant; composition?: SceneComposition }) {
  state.greet.variant = o.variant
  const lab = { ...state.look.lab } as Record<string, unknown>
  if (o.composition) lab["wallpaper-scene"] = { ...(lab["wallpaper-scene"] as object), composition: o.composition }
  else if (lab["wallpaper-scene"]) lab["wallpaper-scene"] = { ...(lab["wallpaper-scene"] as object), composition: undefined }
  state.look.lab = lab as typeof state.look.lab
  const Host = defineComponent(() => {
    const t = themeFor("a")
    provideTheme(computed(() => t.value!))
    return () => [h(Greeter), h(Badges)]
  })
  const html = await renderToString(createSSRApp(Host))
  const badges = [...html.matchAll(/<div class="badge" style="([^"]*)" title="([^"]*)"[^>]*><i[^>]*><\/i>([a-z]+) ·/g)]
  const of = (surface: string) => badges.find((m) => m[3] === surface)
  return {
    drawn: /data-greet-drawn="([a-z]+)"/.exec(html)?.[1],
    panels: (html.match(/class="panel[ "]/g) ?? []).length,
    cornerShape: /--g-corner-shape:([^;"]+)/.exec(html)?.[1],
    surfaces: badges.map((m) => m[3]),
    badge: (surface: string) => (of(surface)?.[2] ?? "").split(" ").filter(Boolean).map((t) => t.replace(/^gap:/, "")),
    style: (surface: string) => of(surface)?.[1] ?? "",
  }
}

const badgeSurfaces = (html: string) => [...html.matchAll(/<div class="badge"[^>]*><i[^>]*><\/i>([a-z]+) ·/g)].map((m) => m[1])
