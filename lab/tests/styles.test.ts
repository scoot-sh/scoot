// The flat, line-art, duotone and pixel-art layers: fill, emblem and
// linework draw new things; duotone, pixelate and outline are filters over
// everything drawn before them (Primitive.wraps). Their params, validation,
// cost terms, how a filter wraps the layers below it (and only those), the
// ramp's order under a light and a dark look, the pixel grid at the output's
// resolution, the BMP strips, composition, and determinism. Drawing itself
// needs a browser: scripts/raster-fuzz.cjs (STYLE=only) and
// scripts/gl-determinism.cjs cover it.
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"
import { CATALOG, PRIMITIVE_BY_TYPE, type Env } from "../src/wallpaper/catalog"
import { COST } from "../src/wallpaper/cost"
import { derivePalette, resolveColor, type ColorRef } from "../src/wallpaper/palette"
import { defaultGeometry, focusSpan, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, rasterCost, sceneJsonSchema, validateSpec } from "../src/wallpaper/spec"
import { bmpStrip, MAX_DEVICE_CELL, pixelGrid, rampOf } from "../src/wallpaper/filters"
import { EMBLEMS } from "../src/wallpaper/emblems"
import { hexToOklab } from "../src/tokens/color"

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const light = derivePalette({ background: "#f7f2ea", foreground: "#1d2433", accent: "#2f5596", polarity: "light", terminal: ["#3b3833", "#c4462f", "#4f7a3a", "#a26f17", "#2f62a8", "#8e4d93", "#2b7a75"] })
const minimal = (layers: unknown[], extra: object = {}) => ({ version: 1, seed: 1, ...extra, layers })
const spec = (layers: unknown[], extra: object = {}) => {
  const v = validateSpec(minimal(layers, extra))
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const NEW = ["fill", "emblem", "linework", "duotone", "pixelate", "outline"]
const FILTERS = ["duotone", "pixelate", "outline"]

describe("the style layer types", () => {
  it("are in the catalog, the schema and describeCatalog, with examples that validate", () => {
    const types = CATALOG.map((p) => p.type)
    for (const t of NEW) expect(types, t).toContain(t)
    expect(CATALOG.filter((p) => p.wraps).map((p) => p.type)).toEqual(FILTERS)
    const schemaTypes = ((sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: { type: { const: string } } }[] } } } }).properties.layers.items.oneOf).map((o) => o.properties.type.const)
    for (const t of NEW) expect(schemaTypes, t).toContain(t)
    const d = describeCatalog()
    for (const t of NEW) {
      expect(validateSpec(minimal([{ type: "sky" }, PRIMITIVE_BY_TYPE.get(t)!.example])).errors, t).toEqual([])
      expect(d.primitives.find((p) => p.type === t)?.wraps, t).toBe(FILTERS.includes(t))
    }
    expect(Object.keys(d.styles)).toEqual(["flat", "duotone", "lineart", "pixel"])
    // The lab ships no library scene, so no recipe points at one.
    for (const [style, text] of Object.entries(d.styles)) expect(text, style).not.toMatch(/Library:/)
  })
  it("cost something, by their own terms", () => {
    const own = (layers: unknown[]) => rasterCost(spec(layers).layers)
    for (const t of NEW) expect(own([{ type: t }]), t).toBeGreaterThan(0)
    const base = own([{ type: "sky" }])
    expect(own([{ type: "sky" }, { type: "duotone" }]) - base).toBeCloseTo(COST.layer + COST.duotone + 2 * COST.element, 6)
    expect(own([{ type: "sky" }, { type: "pixelate", smooth: 0 }]) - base).toBeCloseTo(COST.layer + COST.pixelate + 30 * COST.element, 6)
    expect(own([{ type: "sky" }, { type: "pixelate", smooth: 0.1 }]) - own([{ type: "sky" }, { type: "pixelate", smooth: 0 }])).toBeCloseTo(COST.pixelateSmooth, 6)
    expect(own([{ type: "outline", weight: 12 }]) - own([{ type: "outline", weight: 2 }])).toBeCloseTo(10 * COST.outlineWeight, 6)
    // A linework's strokes cost by count and width.
    expect(own([{ type: "linework", hatch: 12, width: 8 }])).toBeGreaterThan(own([{ type: "linework", hatch: 0, width: 8 }]))
    expect(own([{ type: "linework", hatch: 6, width: 8 }])).toBeGreaterThan(own([{ type: "linework", hatch: 6, width: 1 }]))
  })
  it("refuses a luma range with no width, and more filters than the limit", () => {
    for (const t of ["duotone", "pixelate"]) {
      const r = validateSpec(minimal([{ type: "sky" }, { type: t, low: 0.6, high: 0.6 }]))
      expect(r.spec, t).toBeNull()
      expect(r.errors.join(), t).toContain("high must be at least 0.05 above low")
    }
    const four = validateSpec(minimal([{ type: "sky" }, ...Array.from({ length: LIMITS.wraps + 1 }, () => ({ type: "duotone" }))]))
    expect(four.spec).toBeNull()
    expect(four.errors.join()).toContain(`at most ${LIMITS.wraps} duotone, pixelate or outline layers`)
    expect(validateSpec(minimal([{ type: "sky" }, ...Array.from({ length: LIMITS.wraps }, () => ({ type: "duotone" }))])).spec).not.toBeNull()
    // Out-of-range params, like every other primitive's.
    expect(validateSpec(minimal([{ type: "pixelate", cell: 2 }])).errors.join()).toContain("cell: must be 4 to 96")
    expect(validateSpec(minimal([{ type: "emblem", kind: "unicorn" }])).errors.join()).toContain("kind: must be one of")
    expect(validateSpec(minimal([{ type: "duotone", colors: ["ground"] }])).errors.join()).toContain("colors: must be 2 to 4 colors")
    expect(validateSpec(minimal([{ type: "outline", line: "#ff0000" }])).errors.join()).toContain("line: must be a role")
  })
  it("refuses a hostile luma range: the check runs on normalized params, never throws", () => {
    for (const bad of [{ low: "x" }, { high: null }, { low: Infinity }, { low: -1, high: 2 }])
      expect(() => validateSpec(minimal([{ type: "duotone", ...bad }]))).not.toThrow()
  })
})

describe("filter layers", () => {
  const render = (layers: unknown[], pal = dark, size?: { w: number; h: number }, extra: object = {}) => renderSpec(spec(layers, extra), pal, defaultGeometry(), size)
  it("wrap every layer before them in one filtered group, and leave the layers after them outside it", () => {
    for (const t of FILTERS) {
      const r = render([{ type: "sky" }, { type: "sun" }, { type: t }, { type: "stars", count: 3 }])
      expect(r.errors, t).toEqual([])
      const body = r.svg.slice(r.svg.indexOf("</defs>") + 7, -"</svg>".length)
      expect(body.startsWith('<g filter="url(#fx'), t).toBe(true)
      const close = body.lastIndexOf("</g>")
      // The sun's disc is inside the group, the stars after it.
      expect(body.slice(0, close).includes("<circle"), t).toBe(true)
      expect(body.slice(close).includes("<circle"), t).toBe(true)
      expect(r.svg, t).toContain('color-interpolation-filters="sRGB"')
      expect(r.svg, t).toContain('filterUnits="userSpaceOnUse"')
    }
  })
  it("nest: a second filter wraps the first", () => {
    const r = render([{ type: "sky" }, { type: "duotone" }, { type: "outline" }])
    const body = r.svg.slice(r.svg.indexOf("</defs>") + 7)
    const m = body.match(/^<g filter="url\(#fx(\d+)\)"><g filter="url\(#fx(\d+)\)">/)!
    expect(Number(m[1])).toBeGreaterThan(Number(m[2]))
  })
  it("compose with a water mirror and a shadow after them", () => {
    const r = render([{ type: "sky" }, { type: "pixelate", smooth: 0 }, { type: "water", mirror: 0.5 }])
    expect(r.errors).toEqual([])
    // The mirror copies the filtered group.
    const id = r.svg.match(/<g filter="url\(#(fx\d+)\)">/)![1]
    expect(r.svg.split(`filter="url(#${id})"`).length - 1).toBe(2)
    expect(render([{ type: "sky" }, { type: "duotone" }, { type: "shadowed" }]).errors).toEqual([])
  })
  it("as the first layer wrap nothing, without an error", () => {
    for (const t of FILTERS) expect(render([{ type: t }]).errors, t).toEqual([])
  })
  it("undo themselves whole when they pass the character limit, keeping every layer before them", () => {
    const s = spec([{ type: "sky" }, { type: "sun" }, { type: "pixelate", cell: 4 }])
    const before = renderSpec(spec([{ type: "sky" }, { type: "sun" }]), dark, defaultGeometry())
    // A limit the first two layers fit under and the filter's defs do not.
    const r = renderSpec(s, dark, defaultGeometry(), undefined, { chars: before.svg.length + 200, ms: 10_000 })
    expect(r.errors.join()).toContain("character render limit")
    expect(r.svg).not.toContain("<filter")
    expect(r.svg).toContain("<circle")
    expect(r.svg.length).toBeGreaterThan(before.svg.length - 400)
  })
  it("order a ramp by the look's lightness (so a scene keeps its tones under a light and a dark look), and invert on request", () => {
    for (const pal of [dark, light]) {
      const e = { color: (v: unknown) => resolveColor(pal, v as ColorRef) } as unknown as Env
      const roles = ["paper", "ground", "accent", "sky-top"]
      const ramp = rampOf(e, roles, false)
      const L = ramp.map((h) => hexToOklab(h).L)
      for (let i = 1; i < L.length; i++) expect(L[i]!).toBeGreaterThanOrEqual(L[i - 1]!)
      expect(rampOf(e, roles, true)).toEqual([...ramp].reverse())
      expect(new Set(ramp)).toEqual(new Set(roles.map((r) => resolveColor(pal, r as ColorRef))))
    }
  })
  it("write a duotone's ramp as tables and a pixelate's as discrete bands", () => {
    const d = render([{ type: "sky" }, { type: "duotone", colors: ["black", "white"] }])
    expect(d.svg).toContain('<feFuncR type="table" tableValues="0 1"/>')
    const p = render([{ type: "sky" }, { type: "pixelate", colors: ["white", "black", "red"] }])
    const red = resolveColor(dark, "red")
    const r = Number((parseInt(red.slice(1, 3), 16) / 255).toFixed(4))
    expect(p.svg).toMatch(new RegExp(`<feFuncR type="discrete" tableValues="0 [\\d.]+ 1"/>`))
    expect(p.svg).toContain(`${r}`)
    // Color mode quantizes nothing.
    expect(render([{ type: "sky" }, { type: "pixelate", mode: "color" }]).svg).not.toContain("feFuncR")
    // No dither: no Bayer floods.
    expect(render([{ type: "sky" }, { type: "pixelate", dither: 0 }]).svg).not.toContain("<feTile in=\"bt\"")
  })
  it("mix a partial duotone with the picture, and skip the mix at full strength", () => {
    expect(render([{ type: "sky" }, { type: "duotone", amount: 0.3 }]).svg).toContain('k2="0.3" k3="0.7"')
    expect(render([{ type: "sky" }, { type: "duotone" }]).svg).not.toContain("operator=\"arithmetic\"")
  })
  it("draw an outline over a ground or over the picture", () => {
    expect(render([{ type: "sky" }, { type: "outline", ground: "bg" }]).svg).toContain(`flood-color="${dark.bg}" result="ground"`)
    const over = render([{ type: "sky" }, { type: "outline", ground: "none" }]).svg
    expect(over).toContain('<feMergeNode in="SourceGraphic"/><feMergeNode in="ink"/>')
    expect(over).not.toContain('result="ground"')
  })
})

describe("the pixel grid", () => {
  it("is whole output pixels, and maps back to design px exactly", () => {
    for (const [cell, fw] of [[12, 1920], [12, 2560], [4, 1366], [96, 3840], [7, 2560], [33, 5120]] as const) {
      const g = pixelGrid(cell, 1920, fw)
      expect(Number.isInteger(g.dc)).toBe(true)
      expect(g.dc).toBeGreaterThanOrEqual(2)
      expect(g.cu * (fw / 1920)).toBeCloseTo(g.dc, 9)
      expect(Math.abs(g.dc - cell * (fw / 1920))).toBeLessThanOrEqual(0.5)
    }
  })
  it("clamps a degenerate or huge output instead of producing a zero, NaN or unbounded cell", () => {
    for (const fw of [0, -5, NaN, Infinity]) {
      const g = pixelGrid(12, 1920, fw)
      expect(g.dc, String(fw)).toBe(12)
      expect(Number.isFinite(g.cu)).toBe(true)
    }
    expect(pixelGrid(96, 1920, 1920 * 100).dc).toBe(MAX_DEVICE_CELL)
    expect(pixelGrid(4, 1920, 100).dc).toBe(2)
  })
  it("draws the sampling strips at the output's resolution: a 2560 px wide output gets 16 px cells for cell 12", () => {
    const r = renderSpec(spec([{ type: "sky" }, { type: "pixelate", cell: 12 }]), dark, defaultGeometry(2560, 1440), { w: 2560, h: 1440 })
    expect(r.errors).toEqual([])
    const m = r.svg.match(/<feImage href="data:image\/bmp;base64,([^"]+)"/)!
    const bytes = Uint8Array.from(atob(m[1]!), (c) => c.charCodeAt(0))
    expect(bytes[18]).toBe(16) // width
    expect(r.svg).toContain('width="12" height="12" preserveAspectRatio="none"')
  })
})

describe("the BMP strip", () => {
  it("is a valid top-down 24-bit BMP with the pixels given", () => {
    for (const horizontal of [true, false]) {
      const url = bmpStrip(5, horizontal, (i) => [i * 10, 200, 7])
      expect(url.startsWith("data:image/bmp;base64,")).toBe(true)
      const b = Uint8Array.from(atob(url.slice(22)), (c) => c.charCodeAt(0))
      const u32 = (o: number) => b[o]! | (b[o + 1]! << 8) | (b[o + 2]! << 16) | (b[o + 3]! << 24)
      expect(String.fromCharCode(b[0]!, b[1]!)).toBe("BM")
      expect(u32(2)).toBe(b.length)
      expect(u32(18)).toBe(horizontal ? 5 : 1)
      expect(u32(22)).toBe(horizontal ? -1 : -5)
      expect(b[28]).toBe(24)
      const row = horizontal ? 16 : 4
      for (let i = 0; i < 5; i++) {
        const o = 54 + (horizontal ? i * 3 : i * row)
        expect([b[o + 2], b[o + 1], b[o]]).toEqual([i * 10, 200, 7])
      }
    }
  })
})

describe("emblem and fill", () => {
  it("land the emblem in the third the composition names", () => {
    for (const side of ["left", "center", "right"] as const) {
      const r = renderSpec(spec([{ type: "fill" }, { type: "emblem" }], { composition: side }), dark, defaultGeometry())
      expect(r.errors).toEqual([])
      const sub = r.subjects.find((s) => s.type === "emblem")!
      const span = focusSpan(1920, side)
      expect(sub.x, side).toBeGreaterThan(span.x0)
      expect(sub.x, side).toBeLessThan(span.x1)
      expect(sub.half).toBe(200)
    }
  })
  it("leave the detail out of the shadow when the emblem has none", () => {
    const shadowOf = (detail: string) => {
      const svg = renderSpec(spec([{ type: "emblem", kind: "sun", detail, highlight: "none", shadow: "black" }]), dark, defaultGeometry()).svg
      const g = svg.slice(svg.indexOf("<g transform="), svg.indexOf("</g>") + 4)
      return g
    }
    // The sun's detail is its ring: a stroke in the shadow color only when there is a detail.
    expect(shadowOf("ground")).toContain('stroke="#000000"')
    expect(shadowOf("none")).not.toContain("stroke=")
  })
  it("draw every kind, with and without the optional colors", () => {
    for (const kind of EMBLEMS)
      for (const o of [{}, { detail: "none", highlight: "none", shadow: "none" }, { shadow: "black", dx: -120, dy: 120 }]) {
        const r = renderSpec(spec([{ type: "emblem", kind, ...o }]), light, defaultGeometry())
        expect(r.errors, kind).toEqual([])
        expect(r.svg, kind).not.toContain("NaN")
        expect(r.svg, kind).not.toContain("undefined")
      }
  })
  it("draw a fill band, and nothing for an empty or off-canvas band", () => {
    const body = (layers: unknown[]) => {
      const svg = renderSpec(spec(layers), dark, defaultGeometry()).svg
      return svg.slice(svg.indexOf("</defs>") + 7)
    }
    expect(body([{ type: "fill", top: 0.5 }])).toContain('<rect x="0" y="540"')
    expect(body([{ type: "fill", top: 0.5, bottom: 0.5 }])).toBe("</svg>")
    expect(body([{ type: "fill", top: 1.2, bottom: 1.5 }])).toBe("</svg>")
    // Top and bottom the wrong way round still fill the band between them.
    expect(body([{ type: "fill", top: 0.8, bottom: 0.2 }])).toContain('y="216"')
  })
})

describe("linework", () => {
  it("strokes the lines of the land layer before it, a stroke and its hatching per line", () => {
    const r = renderSpec(spec([{ type: "ridges", count: 3 }, { type: "linework", hatch: 2 }]), dark, defaultGeometry())
    expect(r.errors).toEqual([])
    expect(r.svg.match(/<polyline id="lw/g)?.length).toBe(3)
    expect(r.svg.match(/<use href="#lw/g)?.length).toBe(9)
  })
  it("keeps its markup under its estimate with the most lines a land layer publishes, at every hatch", () => {
    const lw = PRIMITIVE_BY_TYPE.get("linework")!
    for (const hatch of [0, 6, 12])
      for (const ground of ["none", "bg"]) {
        const ridges = { type: "ridges", count: 8, amp: 500, roughness: 1 }
        const alone = renderSpec(spec([ridges]), dark, defaultGeometry()).svg.length
        const v = validateSpec(minimal([ridges, { type: "linework", hatch, ground, width: 0.5 }]))
        const r = renderSpec(v.spec!, dark, defaultGeometry())
        expect(r.errors).toEqual([])
        expect(r.svg.length - alone, `hatch ${hatch} ground ${ground}`).toBeLessThanOrEqual(lw.elements(v.spec!.layers[1]!) * lw.chars!)
      }
  })
  it("draws only its ground with no land layer before it", () => {
    const r = renderSpec(spec([{ type: "sky" }, { type: "linework", ground: "bg" }]), dark, defaultGeometry())
    expect(r.errors).toEqual([])
    expect(r.svg).not.toContain("<polyline")
    expect(r.svg).toContain(`fill="${dark.bg}"`)
  })
  it("covers what is below with a ground, and hides far hatching behind near land", () => {
    const r = renderSpec(spec([{ type: "ridges", count: 2 }, { type: "linework", ground: "bg", hatch: 1 }]), dark, defaultGeometry())
    const body = r.svg.slice(r.svg.indexOf("</defs>") + 7)
    const lw = body.indexOf(`<rect x="0" y="0" width="1920"`)
    expect(lw).toBeGreaterThan(0)
    // occluder, stroke, hatch; occluder, stroke, hatch.
    const order = [...body.slice(lw).matchAll(/<(polygon|use)/g)].map((m) => m[1])
    expect(order).toEqual(["polygon", "use", "use", "polygon", "use", "use"])
  })
})

describe("determinism and composition", () => {
  it("renders the same markup for the same spec and seed", () => {
    const layers = [{ type: "sky" }, { type: "ridges" }, { type: "emblem" }, { type: "linework" }, { type: "duotone" }, { type: "pixelate", smooth: 0 }, { type: "outline", ground: "none", weight: 2 }]
    const a = renderSpec(spec(layers), dark, defaultGeometry(2560, 1440), { w: 2560, h: 1440 }).svg
    const b = renderSpec(spec(layers), dark, defaultGeometry(2560, 1440), { w: 2560, h: 1440 }).svg
    expect(a).toBe(b)
  })
  it("keeps each style's subject in the focus third under all three compositions, dark and light", () => {
    // One small scene per style: flat (fill and emblem), duotone, pixelate, line art.
    const scenes: Record<string, unknown[]> = {
      flat: [{ type: "fill", color: "accent" }, { type: "fill", color: "ground", top: 0.8 }, { type: "emblem", x: "focus", y: "focus" }],
      duotone: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 100 }, { type: "ridges", count: 2 }, { type: "duotone", colors: ["ground", "sun"] }],
      pixelate: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 100 }, { type: "pixelate", cell: 10 }],
      lineart: [{ type: "ridges", count: 3 }, { type: "linework", ground: "bg" }, { type: "emblem", kind: "planet", x: "focus", y: 0.4, size: 120 }, { type: "outline", ground: "none" }],
    }
    for (const [name, layers] of Object.entries(scenes))
      for (const side of ["left", "center", "right"] as const)
        for (const pal of [dark, light]) {
          const r = renderSpec(spec(layers, { composition: side }), pal, defaultGeometry())
          expect(r.errors, `${name} ${side}`).toEqual([])
          expect(r.subjects.length, `${name} ${side}`).toBeGreaterThan(0)
          const span = focusSpan(1920, side)
          for (const sub of r.subjects) {
            expect(sub.x, `${name} ${side} ${sub.type}`).toBeGreaterThan(span.x0 - 1)
            expect(sub.x, `${name} ${side} ${sub.type}`).toBeLessThan(span.x1 + 1)
          }
        }
  })
})

describe("the bitmap cache key", () => {
  it("hashes every wallpaper module that decides a scene's pixels (vite.config.ts), these new ones included", () => {
    const config = readFileSync(resolve(__dirname, "../vite.config.ts"), "utf8")
    // The validator's limits, the cost model and the page's
    // bitmap cache decide no pixel; nor does the camera solver until a layer
    // calls it (then it joins the list), nor the bake checks' perceptual
    // comparison, nor the output-shape rule (which sizes are baked, never a
    // pixel at a size). Subdirectories (gl/, places/, ...) count too.
    const pixelFree = new Set(["spec.ts", "cost.ts", "solve.ts", "perceptual.ts", "gl/bitmaps.ts", "aspects.ts"])
    const root = resolve(__dirname, "../src/wallpaper")
    for (const f of pixelFree) expect(existsSync(resolve(root, f)), f).toBe(true)
    const files = (readdirSync(root, { recursive: true }) as string[]).map((f) => f.split("\\").join("/")).filter((f) => f.endsWith(".ts") && !pixelFree.has(f))
    expect(files).toContain("places/observatory.ts")
    expect(files).toContain("places/skyline.ts")
    expect(files).toContain("places/bridge.ts")
    // gl/scene3d/ and chain/ are hashed whole: the config walks those directories.
    const walkedDirs = ["gl/scene3d/", "chain/"]
    const walked = (f: string) => walkedDirs.some((d) => f.startsWith(d) && config.includes(`"./src/wallpaper/${d.slice(0, -1)}"`))
    for (const d of walkedDirs) expect(files.some((f) => f.startsWith(d))).toBe(true)
    for (const f of files) if (!walked(f)) expect(config, f).toContain(`"wallpaper/${f}"`)
  })
})
