// scripts/gl-determinism.cjs renders scripts/gl-determinism-scenes.ts by
// default. These tests keep that set honest: every scene validates cleanly,
// and between them the scenes draw every layer kind the engine has, so a new
// kind cannot land without a determinism check.
import { describe, expect, it } from "vitest"
import { GL_DETERMINISM_SCENES } from "../scripts/gl-determinism-scenes"
import { SHIPPED_STAGES } from "../src/wallpaper/chain/stages/index"
import { PROGRAMS } from "../src/wallpaper/gl/programs"
import { HOURS } from "../src/wallpaper/gl/light"
import { SHAPES } from "../src/wallpaper/gl/shapes"
import { describeCatalog, specHash, usesGl, validateSpec } from "../src/wallpaper/spec"

type Layer = Record<string, unknown>
const scenes = Object.entries(GL_DETERMINISM_SCENES)
const layers = scenes.flatMap(([, s]) => s.layers as Layer[])
const style = scenes.flatMap(([, s]) => (s.style ?? []) as Layer[])
const missing = (want: readonly string[], have: Iterable<unknown>) => {
  const got = new Set(have)
  return want.filter((w) => !got.has(w))
}

describe("the GL determinism scenes", () => {
  it("each validate with no error and no warning, within the raster budget", () => {
    expect(scenes.length).toBeGreaterThan(0)
    for (const [name, s] of scenes) {
      const v = validateSpec(s)
      expect(v.errors, name).toEqual([])
      expect(v.warnings, name).toEqual([])
    }
  })
  it("draw every catalog primitive", () => {
    const types = describeCatalog().primitives.map((p) => p.type)
    expect(types.length).toBeGreaterThan(30)
    expect(missing(types, layers.map((l) => l.type))).toEqual([])
  })
  it("draw every shader program", () => {
    expect(missing(PROGRAMS, layers.filter((l) => l.type === "shader").map((l) => l.program ?? "warp"))).toEqual([])
  })
  it("draw every terrain3d shape and every terrain3d style", () => {
    const terrain = layers.filter((l) => l.type === "terrain3d")
    expect(missing(SHAPES, terrain.map((l) => l.shape ?? "mountains"))).toEqual([])
    const styles = (describeCatalog().primitives.find((p) => p.type === "terrain3d")!.params.style as unknown as { options: string[] }).options
    expect(missing(styles, terrain.map((l) => l.style ?? "solid"))).toEqual([])
  })
  it("draw terrain3d at every hour (a lit hour compiles its own terrain shader and bakes the cast shadow)", () => {
    const terrain = layers.filter((l) => l.type === "terrain3d")
    expect(missing(HOURS, terrain.map((l) => l.hour ?? "day"))).toEqual([])
  })
  it("draw every scene3d prop", () => {
    const props = describeCatalog().props.map((p) => p.kind)
    const nodes = layers.filter((l) => l.type === "scene3d").flatMap((l) => (l.nodes as Layer[]).map((n) => n.kind))
    expect(missing(props, nodes)).toEqual([])
  })
  it("run every shipped style stage, and one chain that reads the G-buffer over a GL layer", () => {
    expect(missing(SHIPPED_STAGES.map((s) => s.type), style.map((s) => s.type))).toEqual([])
    const ids = scenes.filter(([, s]) => {
      const v = validateSpec(s).spec!
      return usesGl(v) && (v.style ?? []).some((st) => st.layers !== undefined)
    })
    expect(ids.length).toBeGreaterThan(0)
  })
  // Between them the scenes hold every layer kind, so these pins catch a
  // change to any kind's normalized form: a new param that is not `late`, or
  // a default moved into the spec, renames every saved scene that uses it.
  // Re-pin only on purpose, and only after editing a scene here.
  it("keep a pinned specHash each, so no layer kind's normalized form changes unnoticed", () => {
    const PINS: Record<string, string> = {
      "cpu-land": "eaea8002",
      "cpu-field": "7619cd8d",
      "cpu-places": "2d0ac15e",
      "filter-duotone": "e5c3fd10",
      "filter-pixelate": "037e2edf",
      "filter-lineart": "621c9c4c",
      "chain-shipped": "7ae3477b",
      "shader-warp": "7de3051b",
      "shader-contours": "be66a2eb",
      "shader-mesh-clouds": "dd620380",
      "shader-aurora": "32d9be15",
      "shader-nebula": "049713e2",
      "shader-low": "52480ce5",
      room: "3f3b28e0",
      "terrain-mountains-golden": "3bf0c45e",
      "terrain-dunes-blue-contour": "e1522ab3",
      "terrain-mesas-wireframe": "a4333142",
      "terrain-snowfield-ids": "eb81ce85",
    }
    expect(Object.keys(PINS).sort()).toEqual(scenes.map(([n]) => n).sort())
    for (const [name, s] of scenes) expect(specHash(s), name).toBe(PINS[name])
  })
  it("hold an added layer and a part-resolution one (the direct composite's two blends)", () => {
    const shaders = layers.filter((l) => l.type === "shader")
    expect(shaders.some((l) => l.blend === "add")).toBe(true)
    expect(shaders.some((l) => typeof l.resolution === "number" && l.resolution < 1)).toBe(true)
  })
})
