// Scene variant sets (src/wallpaper/variants.ts, spec.ts): validation of a
// scene's variants, the hash leaving them out, the time preset, and the
// selection rule, checked against the cases scootbg's tests read too.
import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { LIMITS, specHash, validateSpec, variantSpec } from "../src/wallpaper/spec"
import { selectVariant, timePalette, VARIANT_LIMITS, type VariantNow, type VariantWhen } from "../src/wallpaper/variants"

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const read = (rel: string) => readFileSync(new URL(rel, import.meta.url), "utf8")

const base = () => ({
  version: 1,
  seed: 3,
  layers: [
    { type: "sky", id: "sky", stops: [[0, "sky-top"], [1, "horizon"]] },
    { type: "sun", id: "sun", x: "focus", y: 0.5, r: 120 },
  ],
})
const withVariants = (variants: unknown[]) => ({ ...base(), variants })
const night = { name: "night", when: { time: "night" }, patch: { time: "night", layers: { sun: { r: 60 } } } }
const errorsOf = (spec: unknown) => validateSpec(spec).errors

describe("the selection rule, shared with scootbg", () => {
  const { cases } = JSON.parse(read("../../crates/scootbg/src/variant/cases.json")) as {
    cases: { name: string; variants: { name: string; when: VariantWhen }[]; now: VariantNow; pick: string | null }[]
  }
  it("has cases to check", () => expect(cases.length).toBeGreaterThan(10))
  for (const c of cases) it(c.name, () => expect(selectVariant(c.variants, c.now)).toBe(c.pick))
})

describe("a scene's variants validate", () => {
  it("accepts a scene with a variant and keeps it in the normalized spec", () => {
    const v = validateSpec(withVariants([night]))
    expect(v.errors).toEqual([])
    expect(v.spec?.variants?.map((x) => x.name)).toEqual(["night"])
    expect(v.spec?.layers[1]?.id).toBe("sun")
  })
  it("a variant is the base with its patch merged in, validated as a scene", () => {
    const r = variantSpec(withVariants([night]), "night")
    expect(r.errors).toEqual([])
    expect(r.spec?.layers[1]?.r).toBe(60)
    expect(r.spec?.time).toBe("night")
    expect(r.spec?.variants).toBeUndefined()
  })
  it("names an unknown variant", () => expect(variantSpec(withVariants([night]), "dusk").errors[0]).toMatch(/no variant "dusk"/))
  it("reports a merged variant's own errors under variants[i]", () => {
    const bad = { name: "night", when: { time: "night" }, patch: { layers: { sun: { r: -5 } } } }
    expect(errorsOf(withVariants([bad])).join("\n")).toMatch(/variants\[0\]: layers\[1\]\.r: must be/)
  })
  it("refuses a patch to a layer id the scene does not have", () =>
    expect(errorsOf(withVariants([{ ...night, patch: { layers: { moon: { r: 5 } } } }])).join("\n")).toMatch(/variants\[0\]\.patch\.layers\.moon: no layer has this id/))
  it("refuses a patch to type or id", () => {
    expect(errorsOf(withVariants([{ ...night, patch: { layers: { sun: { type: "blob" } } } }])).join("\n")).toMatch(/patch\.layers\.sun\.type: a patch cannot change/)
    expect(errorsOf(withVariants([{ ...night, patch: { layers: { sun: { id: "moon" } } } }])).join("\n")).toMatch(/patch\.layers\.sun\.id: a patch cannot change/)
  })
  it("refuses an empty when, and an unknown condition value", () => {
    expect(errorsOf(withVariants([{ ...night, when: {} }])).join("\n")).toMatch(/variants\[0\]\.when: needs at least one of scheme, time, season/)
    expect(errorsOf(withVariants([{ ...night, when: { time: "noon" } }])).join("\n")).toMatch(/variants\[0\]\.when\.time: must be one of dawn, day, dusk, night/)
    expect(errorsOf(withVariants([{ ...night, when: { mode: "dark" } }])).join("\n")).toMatch(/variants\[0\]\.when\.mode: unknown key/)
  })
  it("refuses two variants with one when", () =>
    expect(errorsOf(withVariants([night, { ...night, name: "late" }])).join("\n")).toMatch(/variants\[1\]\.when: the same as variants\[0\]'s/))
  it("refuses two variants with one name, and a bad name", () => {
    expect(errorsOf(withVariants([night, { ...night, when: { time: "dusk" } }])).join("\n")).toMatch(/variants\[1\]\.name: "night" is taken/)
    expect(errorsOf(withVariants([{ ...night, name: "Night" }])).join("\n")).toMatch(/variants\[0\]\.name: must match/)
  })
  it(`refuses more than ${VARIANT_LIMITS.variants} variants`, () => {
    const many = ["dawn", "day", "dusk", "night"].flatMap((time) => ["dark", "light"].map((scheme) => ({ name: `${scheme}-${time}`, when: { time, scheme }, patch: {} })))
    expect(errorsOf(withVariants(many))).toEqual([])
    expect(errorsOf(withVariants([...many, { name: "winter", when: { season: "winter" }, patch: {} }])).join("\n")).toMatch(/variants: at most 8/)
  })
  it("refuses a role remap outside the roles", () => {
    expect(errorsOf(withVariants([{ ...night, patch: { roles: { "sky-top": "plum" } } }])).join("\n")).toMatch(/patch\.roles\.sky-top: must be a role/)
    expect(errorsOf(withVariants([{ ...night, patch: { roles: { plum: "sky-top" } } }])).join("\n")).toMatch(/patch\.roles\.plum: not a role/)
  })
  it("a role remap touches only color, stops and colors params", () => {
    const r = variantSpec(withVariants([{ ...night, patch: { roles: { horizon: "glow", "sky-top": "sun" } } }]), "night")
    expect(r.errors).toEqual([])
    expect(r.spec?.layers[0]?.stops).toEqual([[0, "sun"], [1, "glow"]])
    expect(r.spec?.layers[1]?.x).toBe("focus")
  })
  it("refuses a bad or repeated layer id", () => {
    const twice = { ...base(), layers: [base().layers[0], { ...base().layers[1], id: "sky" }] }
    expect(errorsOf(twice).join("\n")).toMatch(/layers\[1\]\.id: "sky" is taken by layers\[0\]/)
    const bad = { ...base(), layers: [{ ...base().layers[0], id: "9sky" }, base().layers[1]] }
    expect(errorsOf(bad).join("\n")).toMatch(/layers\[0\]\.id: must match/)
  })
  it(`budgets the base and every variant's raster together (${VARIANT_LIMITS.raster} passes)`, () => {
    // A heavy scene, near the one-scene budget: a few variants of it pass the shared one.
    const heavy = { version: 1, seed: 1, layers: [{ type: "blob", id: "b", x: 0.5, y: 0.5, rx: 900, ry: 900, blur: 240 }, ...Array.from({ length: 5 }, () => ({ type: "blob", x: 0.5, y: 0.5, rx: 900, ry: 900, blur: 240 }))] }
    const one = validateSpec(heavy)
    expect(one.errors).toEqual([])
    const n = Math.floor(VARIANT_LIMITS.raster / one.raster)
    const times = ["dawn", "day", "dusk", "night"] as const
    const variants = (k: number) => Array.from({ length: k }, (_, i) => ({ name: `v${i}`, when: { time: times[i % 4], scheme: i < 4 ? "dark" : "light" }, patch: { layers: { b: { opacity: 0.5 } } } }))
    expect(one.raster * n).toBeLessThanOrEqual(VARIANT_LIMITS.raster)
    expect(errorsOf({ ...heavy, variants: variants(n - 1) })).toEqual([])
    expect(errorsOf({ ...heavy, variants: variants(n) }).join("\n")).toMatch(/variants: too slow to rasterize together/)
    expect(LIMITS.variantRaster).toBe(VARIANT_LIMITS.raster)
  })
})

describe("the hash leaves variants and layer ids out", () => {
  it("a scene with variants hashes as the same scene without them", () => expect(specHash(withVariants([night]))).toBe(specHash(base())))
  it("layer ids never change the hash", () => {
    const plain = { ...base(), layers: base().layers.map(({ id: _, ...l }) => l) }
    expect(specHash(plain)).toBe(specHash(base()))
  })
  it("every shipped look's scene keeps its file name", () => {
    // afterglow and linen wear photos: no scene, no bake.
    for (const look of ["hearth", "graphite", "nocturne", "frostline", "sumi", "matte-ink"]) {
      const bake = JSON.parse(read(`../../looks/${look}/wallpaper.bake.json`)) as { specHash: string }
      const scene = JSON.parse(read(`../../looks/${look}/wallpaper.scene.json`))
      expect(specHash(scene), look).toBe(bake.specHash)
    }
  })
  it("a variant hashes as its own scene, apart from the base", () => {
    const v = variantSpec(withVariants([night]), "night").spec
    expect(specHash(v)).not.toBe(specHash(base()))
  })
})

describe("the time preset", () => {
  it("day and no time draw the same palette", () => {
    expect(timePalette(dark, "day")).toEqual(dark)
    expect(timePalette(dark, undefined)).toEqual(dark)
  })
  it("night moves the sky toward a night sky and the sun toward paper", () => {
    const n = timePalette(dark, "night")
    const lum = (hex: string) => parseInt(hex.slice(1, 3), 16) + parseInt(hex.slice(3, 5), 16) + parseInt(hex.slice(5, 7), 16)
    for (const r of ["horizon", "glow", "haze"] as const) expect(lum(n[r]), r).toBeLessThan(lum(dark[r]))
    expect(n.sun).not.toBe(dark.sun)
    const toPaper = (hex: string) => Math.abs(lum(hex) - lum(dark.paper))
    expect(toPaper(n.sun)).toBeLessThan(toPaper(dark.sun))
  })
  it("dawn and dusk warm the horizon toward sun-low", () => {
    for (const t of ["dawn", "dusk"] as const) {
      const p = timePalette(dark, t)
      expect(p.horizon, t).not.toBe(dark.horizon)
      expect(p["sky-top"], t).toBe(dark["sky-top"])
    }
  })
  it("a scene's time shows in its render, and in its hash", () => {
    const at = (time?: string) => renderSpec(validateSpec({ ...base(), ...(time ? { time } : {}) }).spec!, dark, defaultGeometry()).svg
    expect(at("night")).not.toBe(at())
    expect(specHash({ ...base(), time: "night" })).not.toBe(specHash(base()))
    expect(errorsOf({ ...base(), time: "noon" }).join("\n")).toMatch(/time: must be one of dawn, day, dusk, night/)
  })
  it("gives a terrain3d layer with no hour the time's light, and keeps a named one", () => {
    const terrain = (o: object = {}) => ({ version: 1, seed: 1, layers: [{ type: "sky" }, { type: "terrain3d", ...o }] })
    expect(validateSpec({ ...terrain(), time: "night" }).spec?.layers[1]?.hour).toBe("blue")
    expect(validateSpec({ ...terrain(), time: "dusk" }).spec?.layers[1]?.hour).toBe("golden")
    expect(validateSpec({ ...terrain(), time: "day" }).spec?.layers[1]?.hour).toBeUndefined()
    expect(validateSpec({ ...terrain({ hour: "golden" }), time: "night" }).spec?.layers[1]?.hour).toBe("golden")
  })
})
