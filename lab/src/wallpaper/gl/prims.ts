// The two WebGL layer types, as catalog primitives: `shader` (a curated
// fragment-shader program, programs.ts) and `terrain3d` (a three.js
// heightfield, terrain.ts and draw.ts). Each resolves its params to a plain
// job (jobs.ts), asks the scene's GL source for that job's bitmap, and
// embeds the bitmap once in the defs with a `<use>` in the layer's place,
// so it composes in z-order with the SVG layers around it (a water mirror
// copies the `<use>`, not the pixels) and takes the scene's grain.
//
// Costs (cost.ts) are measured by lab/scripts/raster-fuzz.cjs like the SVG
// primitives': the blocking GL draw at 1080p plus painting the bitmap.

import type { Env, ParamDef, Params, Primitive } from "../catalog.ts"
import { box, CANVAS, clamp01, COST, span } from "../cost.ts"
import { RASTER_BUDGET } from "../budget.ts"
import { f } from "../svg.ts"
import type { ColorRef } from "../palette.ts"
import type { GrooveDisc, ShaderJob, TerrainJob } from "./jobs.ts"
import { AURORA, BLENDS, CLOUDS, MIST, NEBULA, nebulaRadius, PROGRAM_EVALS, PROGRAM_HELP, PROGRAMS, type Blend, type Program } from "./programs.ts"
import { checkLight, HOUR_LIGHT, HOURS, presetNote, resolveLight, type HourLight } from "./light.ts"
import { checkShape, resolveShape, SHAPE_AMP, SHAPE_PARAMS, SHAPES, shapeNoiseEvals, shapeNote, type Shape, type ShapeParam } from "./shapes.ts"

const num = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "number", min, max, default: d, help })
const int = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "int", min, max, default: d, help })
const N = (v: unknown) => v as number

/** The lowest a scene's horizon sits, as a fraction of the canvas (spec.ts refuses a higher one). */
export const HORIZON_MIN = 0.3
/** The largest a scene's horizon is, as a fraction of the canvas from the top (spec.ts refuses a larger one): the horizon at its lowest on screen. */
export const HORIZON_MAX = 0.95

/**
 * The share of the canvas a shader's octaves run over: its band. A sea
 * never draws above the scene's horizon, which is never above HORIZON_MIN,
 * so its band is at most the canvas below that, whatever `top` says; clouds
 * never draw below it, which is never below HORIZON_MAX, so theirs is at
 * most the canvas above that, whatever `bottom` says.
 */
export function shaderBand(p: Params): number {
  const band = span(p.top, p.bottom)
  if (p.program === "sea") {
    const below = typeof p.bottom === "number" ? clamp01(Math.min(p.bottom, 1) - HORIZON_MIN) : 1 - HORIZON_MIN
    return Math.min(band, below)
  }
  if (p.program === "clouds") {
    const above = typeof p.top === "number" ? clamp01(HORIZON_MAX - Math.max(p.top, 0)) : HORIZON_MAX
    return Math.min(band, above)
  }
  return band
}

/**
 * Noise evaluations a shader layer costs per pixel of the canvas (the cost
 * model's unit): the program's fixed shading over the canvas (over the
 * rectangle it covers for a banded program, which returns at once outside
 * it), then over that rectangle its octaves (warp, contours, mesh, sea) or
 * its drop cells and streaks (rain). An anchored edge counts as the whole
 * axis. grooves is scissored to its disc's box, so it costs its shading
 * over that box's share only.
 */
export function shaderEvals(p: Params): number {
  const e = PROGRAM_EVALS[p.program as Program] ?? PROGRAM_EVALS.warp
  if (p.program === "grooves") return e.fixed * discShare(p)
  if (p.program === "nebula") {
    // Stars and moon over the band; the glow and its noise only over its box.
    const covered = shaderBand(p) * span(p.left ?? 0, p.right ?? 1)
    const band = e.fixed + (N(p.stars ?? NEBULA.stars) > 0 ? (e.stars ?? 0) + (e.perStarSize ?? 0) * N(p.starSize ?? NEBULA.starSize) : 0) + (N(p.moon ?? NEBULA.moon) > 0 ? (e.moon ?? 0) : 0)
    return band * covered + ((e.glow ?? 0) + e.perOctave * N(p.octaves)) * Math.min(covered, nebulaShare(p))
  }
  const inside = e.perOctave * N(p.octaves) + (e.area ?? 0) + (e.perDensity ?? 0) * N(p.density ?? RAIN.density) + (e.perStreak ?? 0) * N(p.streaks ?? RAIN.streaks) + (e.perCurtain ?? 0) * N(p.curtains ?? AURORA.curtains)
  const covered = shaderBand(p) * span(p.left ?? 0, p.right ?? 1)
  return e.fixed * (e.banded ? covered : 1) + inside * covered
}

/** The share of the output size a shader layer draws at (its `resolution`, 1 when unset). */
export const RESOLUTIONS = [1, 0.5, 0.25] as const

/**
 * A shader layer's bitmap size for an output: `resolution` of each side,
 * rounded, never below 1 px. The embed stretches it over the whole output.
 */
export function bitmapSize(out: { w: number; h: number }, resolution: number): { w: number; h: number } {
  const r = RESOLUTIONS.includes(resolution as (typeof RESOLUTIONS)[number]) ? resolution : 1
  return { w: Math.max(1, Math.round(out.w * r)), h: Math.max(1, Math.round(out.h * r)) }
}

/**
 * A shader layer's raster cost: the bitmap (COST.gl, whatever its
 * resolution: the readback and the paint over the canvas stay), its draw
 * (evaluations per pixel, times the share of the pixels drawn,
 * resolution squared), and for `add` the blended composite.
 */
export function shaderRaster(p: Params): number {
  const r = RESOLUTIONS.includes(N(p.resolution) as (typeof RESOLUTIONS)[number]) ? N(p.resolution) : 1
  return COST.gl + COST.shaderEval * r * r * shaderEvals(p) + (p.blend === "add" ? COST.add : 0)
}

/**
 * The share of the canvas a grooves disc's box covers: 2r wide, 2r(1 - tilt)
 * tall, no taller than its band. Unplaced (an anchor depends on the
 * desktop), so costed as if it lay wholly on the canvas, like every box.
 */
export function discShare(p: Params): number {
  const r = N(p.r)
  return box(2 * r, Math.min(2 * r * (1 - N(p.tilt)), span(p.top, p.bottom) * CANVAS.h))
}

/**
 * The share of the canvas a nebula's glow covers: the box around its
 * reach (nebulaRadius), no taller than its band. Unplaced, so costed as if
 * it lay wholly on the canvas, like every box; 0 with no glow (reach 0).
 */
export function nebulaShare(p: Params): number {
  const r = nebulaRadius(N(p.reach ?? NEBULA.reach), N(p.warp), N(p.stretch), CANVAS.h)
  return box(2 * r, Math.min(2 * r, span(p.top, p.bottom) * CANVAS.h))
}

/** A grooves layer to start from (describeCatalog lists it with the program): a record sun setting into the horizon. */
export const GROOVES_EXAMPLE: Params = {
  type: "shader",
  program: "grooves",
  x: "focus",
  y: "horizon",
  r: 210,
  tilt: 0.12,
  colors: ["sun", "sun-low", "far"],
  label: "accent",
  labelR: 0.32,
  grooves: 48,
  tracks: 4,
  sheen: 0.55,
  sheenAngle: 35,
  bottom: "horizon",
}

/** A grooves-only param. */
const GROOVES = { param: "program", is: ["grooves"] } as const
const g = (def: ParamDef): ParamDef => ({ ...def, only: GROOVES })
/** x and y: the grooves disc's center, or the nebula's. */
const CENTERED = { param: "program", is: ["grooves", "nebula"] } as const
const NEBULA_ONLY = { param: "program", is: ["nebula"] } as const
const nebulaOnly = (def: ParamDef): ParamDef => ({ ...def, only: NEBULA_ONLY })
const SEA = { param: "program", is: ["sea"] } as const
const seaOnly = (def: ParamDef): ParamDef => ({ ...def, only: SEA })
const CLOUDS_ONLY = { param: "program", is: ["clouds"] } as const
const cloudsOnly = (def: ParamDef): ParamDef => ({ ...def, only: CLOUDS_ONLY })
const MIST_ONLY = { param: "program", is: ["mist"] } as const
const mistOnly = (def: ParamDef): ParamDef => ({ ...def, only: MIST_ONLY })
const AURORA_ONLY = { param: "program", is: ["aurora"] } as const
const auroraOnly = (def: ParamDef): ParamDef => ({ ...def, only: AURORA_ONLY })

/**
 * How many times over a terrain's land is drawn: steep land (tall for its
 * feature size, amp / scale) stands its triangles up toward the camera,
 * and each pixel is shaded under several of them. The price (COST.terrainSteep)
 * sits above the measurements: amp 40 over scale 2 is charged about 9.7 times
 * the default's draw (amp 9, scale 14); one measurement drew 6.5 times.
 */
export function terrainOverdraw(p: Params): number {
  return 1 + COST.terrainSteep * Math.max(0, terrainSteepness(p) - 0.7)
}

/** A terrain's shape (left out: mountains). */
export const terrainShape = (p: Params): Shape => (p.shape ?? "mountains") as Shape

/**
 * How steep a terrain's land stands, as height over feature size: amp /
 * scale for mountains and snowfield. Mesas' caps stand at amp (a mountain's
 * peaks reach about 0.6 of it), so their land is amp / scale over 0.6.
 * Dunes' feature is the wavelength between crests.
 */
export function terrainSteepness(p: Params): number {
  const amp = N(p.amp)
  switch (terrainShape(p)) {
    case "dunes":
      return amp / N(p.wavelength ?? SHAPE_PARAMS.wavelength.default)
    case "mesas":
      return amp / N(p.scale) / 0.6
    default:
      return amp / N(p.scale)
  }
}

/**
 * A terrain's framing (camera height, horizon, depth, fov, plains) gets no
 * discount: measured jointly with steep land, a low horizon or a deep view
 * can cost three times what it saves in another framing, so the price is
 * the costliest framing's (lab/scripts/raster-fuzz.cjs, GL=framing). Only a
 * wireframe's lines, which cost more in every framing measured, raise it.
 */
export function terrainFraming(p: Params): number {
  return p.style === "wireframe" ? 1.2 : 1
}

/** Whether a terrain is lit by a golden or blue hour (the lit shader), rather than day's. */
export const terrainLit = (p: Params): boolean => (p.hour ?? "day") !== "day"

/** Whether a terrain bakes its key light's shadow: a lit hour, with shadows above 0. */
export function terrainShadowed(p: Params): boolean {
  if (!terrainLit(p)) return false
  return N(p.shadows ?? HOUR_LIGHT[p.hour as "golden" | "blue"].shadows) > 0
}

/** A light param left out of the normalized spec: its hour decides it. */
const lightNum = (k: keyof HourLight, min: number, max: number, help: string): ParamDef => ({ kind: "number", min, max, default: HOUR_LIGHT.golden[k] as number, help, absent: presetNote(k) })
const lightColor = (k: keyof HourLight, help: string): ParamDef => ({ kind: "color", default: HOUR_LIGHT.golden[k] as ColorRef, help, absent: presetNote(k) })
/** A shape param left out of the normalized spec: its default applies, and only its shapes take it. */
const shapeNum = (k: ShapeParam, kind: "number" | "int", min: number, max: number, help: string): ParamDef => ({ kind, min, max, default: SHAPE_PARAMS[k].default, help, absent: shapeNote(k) })

/** Rain's params when a layer leaves them out (they stay out of the normalized spec: an older shader scene keeps its hash and job key). */
export const RAIN = { density: 0.3, size: 1, streaks: 30 } as const

/**
 * One worked layer per program (lab.describeCatalog lists them). Rain's
 * edges are fractions around a window's glass: set:window.tl and
 * set:window.br give the glass's box, but an anchored edge is priced as
 * the whole axis, which a scene3d layer beside it rarely leaves room for.
 */
export const PROGRAM_EXAMPLES: Record<Program, Params> = {
  warp: { type: "shader", program: "warp", colors: ["sky-top", "sky-mid", "horizon", "glow"], scale: 2.4, warp: 0.9, octaves: 4, bottom: "horizon", feather: 160 },
  contours: { type: "shader", program: "contours", colors: ["sky-top", "sky-mid", "horizon", "accent"], lines: 18, lineWidth: 1.2, octaves: 4 },
  mesh: { type: "shader", program: "mesh", colors: ["sky-top", "accent-2", "horizon", "glow"], warp: 0.6, octaves: 3 },
  rain: { type: "shader", program: "rain", colors: [{ mix: ["sky-top", "ground"], t: 0.5 }, "sky-mid", "horizon"], top: 0.1, bottom: 0.55, left: 0.42, right: 0.88, density: 0.3, size: 1, streaks: 30 },
  grooves: GROOVES_EXAMPLE,
  sea: { type: "shader", program: "sea", colors: ["ground", "horizon", "sky-mid", "sun"], scale: 6, octaves: 4, stretch: 2.5 },
  clouds: { type: "shader", program: "clouds", colors: [{ mix: ["sky-mid", "ground"], t: 0.35 }, "haze", "glow", "sun"], top: "bar", feather: 120, bottom: "horizon", scale: 3, stretch: 1.6, octaves: 5, coverage: 0.4, resolution: 0.5 },
  mist: { type: "shader", program: "mist", colors: ["far", "haze", "glow"], top: { at: "horizon", d: -0.25 }, feather: 80, floor: { at: "horizon", d: 0.03 }, rise: 70, fog: 4, wisp: 0.8, scale: 2.2, stretch: 3.5, octaves: 5, resolution: 0.5 },
  nebula: { type: "shader", program: "nebula", colors: [{ mix: ["sky-top", "black"], t: 0.5 }, { mix: ["ground", "black"], t: 0.55 }, { mix: ["magenta", "black"], t: 0.15 }, { mix: ["blue", "black"], t: 0.1 }, "paper"], top: "bar", feather: 90, bottom: "horizon", x: { at: "focus", d: -0.4 }, y: 0.44, reach: 170, scale: 2.4, warp: 1.1, octaves: 4, stretch: 2.2, angle: 332, dust: 0.7, stars: 0.6, bright: 0.2, moon: 30, moonX: { at: "focus", d: 0.06 }, moonY: 0.24, phase: 0.16, maria: 0.6 },
  aurora: { type: "shader", program: "aurora", colors: [{ mix: ["green", "white"], t: 0.25 }, "green", { mix: ["magenta", "blue"], t: 0.4 }], blend: "add", top: "bar", feather: 120, bottom: "horizon", hem: { at: "horizon", d: -0.15 }, curtains: 2, fold: 0.6, height: 150, rays: 0.6, scale: 1.6 },
}

/** A grooves layer's disc, its anchors resolved to design px and its label to hex. */
function grooveDisc(p: Params, e: Env): GrooveDisc {
  return {
    x: e.x(p.x),
    y: e.y(p.y),
    r: N(p.r),
    tilt: N(p.tilt),
    label: e.color(p.label),
    labelR: N(p.labelR),
    grooves: N(p.grooves),
    tracks: N(p.tracks),
    sheen: N(p.sheen),
    sheenAngle: N(p.sheenAngle),
  }
}

/**
 * Embed a bitmap (or nothing yet) in the layer's place, stretched over the
 * canvas (a bitmap drawn below the output size is upscaled smoothly by the
 * rasterizer). `add` adds its light to what is behind it: the bitmap's
 * pixels are premultiplied with alpha at their brightest channel
 * (programs.ts), so plus-lighter gives dst + rgb.
 */
export function embed(e: Env, url: string | null, blend: Blend = "normal"): string {
  if (url === null) return ""
  const id = e.c.uid("gl")
  e.c.defs.push(`<image id="${id}" href="${url}" x="0" y="0" width="${e.c.W}" height="${f(e.c.H)}" preserveAspectRatio="none"/>`)
  return blend === "add" ? `<use href="#${id}" style="mix-blend-mode:plus-lighter"/>` : `<use href="#${id}"/>`
}

export const GL_PRIMITIVES: Primitive[] = [
  {
    type: "shader",
    help: `A fragment-shader field over the canvas or a band of it, from a curated program: ${PROGRAMS.map((p) => `${p}: ${PROGRAM_HELP[p]}`).join("; ")}. Colors are a ramp of roles. Seeded and deterministic; drawn with WebGL2 and baked into the WebP (scoot itself only loads the file). At most 3 GL layers. Raw GLSL is not accepted (a glsl key is an unknown param): a shader's cost could not be known before it runs, and a runaway loop stalls the GPU process or SwiftShader for seconds. A full-canvas shader with many octaves eats the raster budget: a full-canvas warp at 6 octaves costs about ${shaderRaster({ type: "shader", program: "warp", octaves: 6 }).toFixed(1)} of the ${RASTER_BUDGET}-pass raster budget, so three GL layers fit only when most are small or drawn below full resolution.`,
    cost: "moderate",
    gl: true,
    // A subject only as the groove sun; subjectWhen describes the rule for an agent.
    subject: (l) => l.program === "grooves",
    subjectWhen: GROOVES,
    params: {
      program: { kind: "enum", options: PROGRAMS, default: "warp", help: "which curated program draws the field (the layer's description says what each draws and takes); a program's own params are refused on any other" },
      colors: { kind: "colors", min: 2, max: 5, default: ["sky-top", "sky-mid", "horizon", "glow"], help: "the ramp, low to high (contours: the last color draws the lines; mesh: one point per color; grooves: the disc ramps top to bottom over all but the last, which tints the grooves, e.g. [sun, sun-low, far]). Some programs take an exact count, and any other is refused: sea 4 (the deep water, what you see looking down; the sky low, matched to the sky layer's color at the horizon so the far water meets it without a seam; the sky high, what the wave faces turned up reflect; the glint, the path and its sparks), clouds 4 (shadow: dense cores and the sides away from the sun; body: the cloud in its own light; lit: the side toward the sun; rim: the silver lining), mist 3 (shade: deep in the bank; body; lit: thin fog toward the sun), aurora 3 (hem, body and crown, from the hem up), nebula 5 (the void, the sky itself; the dust; two emission colors; the stars and moon)" },
      scale: num(0.2, 12, 2.2, "features across the canvas width (sea: about how many long swells cross the canvas at the bottom edge, 6 reads as open sea at desktop size; clouds: about how many clouds cross it at its top edge; aurora: about how many folds cross it)"),
      warp: num(0, 2, 0.8, "how far the noise folds into itself"),
      octaves: int(1, 6, 4, "noise detail, finer with each (sea: finer chop); each octave costs (see the cost line)"),
      angle: num(0, 360, 0, "direction of the stretch, degrees (sea, clouds, mist: the wind; sea at 0: crests run along the horizon)"),
      stretch: num(0.25, 4, 1, "stretch along the angle (> 1 streaks; sea: lengthens the crests across the wind; clouds above about 2: streaks of cirrus; mist above 2: long low banks; nebula above 2: a long band, like the Milky Way)"),
      contrast: num(0.2, 3, 1, "how hard the ramp is driven (mesh: how crisp the blend is)"),
      lines: int(2, 80, 18, "contours: lines across the value range"),
      lineWidth: num(0.5, 6, 1.2, "contours: line width, px at 1080p"),
      top: { kind: "pos", axis: "y", default: 0, help: "top of the band it covers (sea: never above the scene's horizon, so top only matters below it, say behind a ridge; clouds, mist, aurora and nebula: \"bar\" or below, clear of the bar band)" },
      bottom: { kind: "pos", axis: "y", default: 1, help: "bottom of the band (sea: a bottom above the horizon draws nothing; clouds: never below the scene's horizon, a lower bottom stops there; mist: opaque from its floor down to here)" },
      left: { kind: "pos", axis: "x", default: 0, help: "left edge of what it covers (a hard edge)", absent: "left out: the canvas's left edge" },
      right: { kind: "pos", axis: "x", default: 1, help: "right edge of what it covers (a hard edge)", absent: "left out: the canvas's right edge" },
      feather: num(0, 600, 0, "soft edge at the band's top and bottom, px (clouds, mist, aurora and nebula: top plus feather must reach no lower than the bar band's bottom)"),
      density: { ...num(0, 1, RAIN.density, "rain: the share of the glass's grid cells that hold a drop (calm at 0.3)"), absent: "left out: 0.3 (rain only)" },
      size: { ...num(0.4, 2.5, RAIN.size, "rain: scales the drops and streaks (1: drops about 7 to 16 px across at 1080p)"), absent: "left out: 1 (rain only)" },
      streaks: { ...int(0, 48, RAIN.streaks, "rain: trails running down the glass"), absent: "left out: 30 (rain only)" },
      opacity: num(0, 1, 1, "opacity"),
      x: { kind: "pos", axis: "x", default: "focus", help: "grooves: the disc's center; nebula: the glow's center (refused on other programs)", only: CENTERED },
      y: {
        kind: "pos",
        axis: "y",
        default: { at: "horizon", d: -0.1 },
        help: "grooves: the disc's center (on the horizon with bottom: \"horizon\" to set it; left out: 0.1 of the height above the horizon, { at: \"horizon\", d: -0.1 }); nebula: the glow's center (left out: 0.35)",
        only: CENTERED,
        defaultFrom: (named) => (named.program === "nebula" ? 0.35 : { at: "horizon", d: -0.1 }),
      },
      r: g(num(40, 600, 200, "grooves: the disc's radius, px")),
      tilt: g(num(0, 0.6, 0, "grooves: the record tilted away: its height is 1 - tilt of its width")),
      label: g({ kind: "color", default: "accent", help: "grooves: the label's color" }),
      labelR: g(num(0, 0.5, 0.32, "grooves: the label's radius as a fraction of r (0: no label and no spindle hole)")),
      grooves: g(int(8, 160, 48, "grooves: grooves across the radius; where they would be finer than about 2 output px they fade to an even tint (no moire)")),
      tracks: g(int(0, 6, 4, "grooves: track gaps, bands of smooth vinyl at seeded radii")),
      sheen: g(num(0, 1, 0.5, "grooves: the bow-tie highlight's strength (0: none)")),
      sheenAngle: g(num(-180, 180, 35, "grooves: the direction the bow-tie runs through the center, degrees counterclockwise from the right")),
      blend: { kind: "enum", options: BLENDS, default: "normal", help: "normal: paint over the layers behind; add: add its light to them (dark parts change nothing, bright parts brighten: aurora, glints, glow). An add layer over a bright sky clips to white: lower its opacity. A shadowed layer cannot follow an add layer (the shadow takes that layer out of the scene to filter it, so its light would be painted instead of added), and the validator refuses it; a water mirror and the filter layers take everything below them, so an add layer keeps adding there. add costs 0.65 more of the raster budget", late: true },
      resolution: {
        kind: "number",
        min: 0.25,
        max: 1,
        default: 1,
        steps: RESOLUTIONS,
        help: "draw at this share of the output's width and height (1, 0.5 or 0.25) and stretch it smoothly over the output: softer, and the draw costs resolution squared (0.5 a quarter, 0.25 a sixteenth; the bitmap's 1.4 stays). For soft fields such as clouds, mist and smoke; fine detail and contours lines go soft, and aurora rays need full resolution. Positions, scale and feather keep their meaning, so the field keeps its shape. A layer drawn below full resolution is dithered at its own resolution and the stretch smooths that away; keep the scene's grain above 0 for a soft gradient at 0.25, or it can band",
        late: true,
      },
      sunX: { kind: "pos", axis: "x", default: "sun", sun: true, help: "where the light comes from, for programs that light their field (sea, clouds and mist read it; the others ignore it): sun (the default) is the scene's first sun, crescent or emblem with kind sun, wherever it is in the list, so the light lines up with the disc drawn; with none, where a default sun would stand (the focus, 12% of the canvas height above the horizon). Any position works, and { at: sun, d: 0.05 } offsets from the sun (only sunX and sunY take the sun anchor)", late: true },
      sunY: { kind: "pos", axis: "y", default: "sun", sun: true, help: "the light's height (sun: as sunX)", late: true },
      swell: seaOnly(num(0, 3, 1, "sea: how steep the waves are (0: a mirror that shows the sun's reflection as one soft spot; above about 1.5 the path breaks up and dims)")),
      glint: seaOnly(num(0, 1, 0.7, "sea: how bright the sun's path and its sparks are (0: none, the water lit by the sky alone)")),
      shininess: seaOnly(num(20, 3000, 400, "sea: how tight the sun's reflection is (higher: a narrower path of finer glints; lower: a broad, soft one)")),
      haze: seaOnly(num(0, 1, 0.5, "sea: how far toward the horizon the water fades into the sky low (tinted with the glint under the sun)")),
      coverage: cloudsOnly(num(0, 1, CLOUDS.coverage, "clouds: about the share of the sky the deck covers (0: none, 1: overcast; above about 0.6 it reads busy behind windows)")),
      softness: cloudsOnly(num(0.02, 0.5, CLOUDS.softness, "clouds: how soft their edges are")),
      lining: cloudsOnly(num(0, 1, CLOUDS.lining, "clouds: the silver lining, thin cloud near the sun glowing in the rim color (0: none, for a flat look)")),
      thickness: cloudsOnly(num(0, 3, CLOUDS.thickness, "clouds: how dense they are: the cores darken toward the shadow color and the sides away from the sun shade (0: thin, evenly lit veils)")),
      floor: mistOnly({ kind: "pos", axis: "y", default: MIST.floor, help: "mist: where the bank lies, opaque there and below it down to the band's bottom (put it just below a far ridges layer's line; a nearer ridges layer after the mist covers the rest)" }),
      rise: mistOnly(num(10, 400, MIST.rise, "mist: how high the bank reaches: it thins by e every rise px above its floor, at 1080p")),
      fog: mistOnly(num(0.5, 12, MIST.fog, "mist: how thick the bank is, its optical depth at the floor (higher: opaque further up, and denser fog shades toward the shade color)")),
      wisp: mistOnly(num(0, 2, MIST.wisp, "mist: how ragged the bank's top is, in heights of rise per deviation of the noise (0: a smooth bank)")),
      curtains: auroraOnly(int(1, 3, AURORA.curtains, "aurora: how many curtains; each one behind stands 70 px higher (at 1080p) and dimmer")),
      hem: auroraOnly({ kind: "pos", axis: "y", default: AURORA.hem, help: "aurora: the lowest hem's baseline (left out: 20% of the canvas above the horizon); every hem rises from its own baseline, and nothing is drawn below this" }),
      fold: auroraOnly(num(0, 1, AURORA.fold, "aurora: how far the hems fold into S-bends (each rises up to 120 px times fold above its baseline, at 1080p)")),
      height: auroraOnly(num(20, 600, AURORA.height, "aurora: how tall the curtains glow: their light falls by e every height px above the hem, at 1080p")),
      rays: auroraOnly(num(0, 1, AURORA.rays, "aurora: how strongly the curtains are combed into vertical rays, about 9 px apart (0: smooth); rays are fine detail, so draw an aurora at full resolution")),
      reach: nebulaOnly(num(0, 900, NEBULA.reach, "nebula: how far the glow reaches from x, y: it fades by e at reach px (at 1080p), sqrt(stretch) times further along the angle, and nothing is drawn past about 2.5 times that (0: no nebula, only stars and the moon)")),
      dust: nebulaOnly(num(0, 1, NEBULA.dust, "nebula: how dark the dust lanes through the glow are (0: none); they run where the two emissions meet and pass red more than blue")),
      stars: nebulaOnly(num(0, 1, NEBULA.stars, "nebula: how many stars (the share of star cells holding one; 0: none); most faint and a few bright, each tinted a little toward one emission or the other")),
      starSize: nebulaOnly(num(0.3, 1.5, NEBULA.starSize, "nebula: the stars' size, px at 1080p (the brightest about 1.6 times it). A smaller star is also fainter: one under a pixel spreads its light over the pixel. A star keeps its light at any output size, so a 4K bake has the same sky")),
      bright: nebulaOnly(num(0, 0.5, NEBULA.bright, "nebula: the share of the largest stars drawn bright, with a soft cross")),
      moon: nebulaOnly(num(0, 160, NEBULA.moon, "nebula: the moon's radius, px at 1080p (0: no moon); its night side keeps a faint earthshine, and a faint halo reaches one radius past its edge")),
      moonX: nebulaOnly({ kind: "pos", axis: "x", default: "focus", help: "nebula: the moon's center" }),
      moonY: nebulaOnly({ kind: "pos", axis: "y", default: 0.3, help: "nebula: the moon's center; the moon is a crisp body and its halo reaches one radius past its edge, so its light (moonY less twice moon, at 1080p) must stay below the bar band" }),
      phase: nebulaOnly(num(0, 1, NEBULA.phase, "nebula: the moon's phase (0 new, 0.25 lit on the right, 0.5 full, 0.75 lit on the left)")),
      maria: nebulaOnly(num(0, 1, NEBULA.maria, "nebula: how dark the moon's seas are (0: none)")),
    },
    check: (p) => {
      if (p.program === "sea" && (p.colors as unknown[]).length !== 4) return 'program "sea" takes 4 colors: deep water, the sky low, the sky high and the glint'
      if (p.program === "clouds" && (p.colors as unknown[]).length !== 4) return 'program "clouds" takes 4 colors: shadow, body, lit and rim'
      if (p.program === "mist" && (p.colors as unknown[]).length !== 3) return 'program "mist" takes 3 colors: shade, body and lit'
      if (p.program === "aurora" && (p.colors as unknown[]).length !== 3) return 'program "aurora" takes 3 colors: hem, body and crown'
      if (p.program === "aurora" && p.blend !== "add") return 'program "aurora" adds light: set blend to "add"'
      if (p.program === "nebula" && (p.colors as unknown[]).length !== 5) return 'program "nebula" takes 5 colors: void, dust, the two emissions and the stars'
      if (p.program === "nebula" && p.blend === "add") return 'program "nebula" paints a whole sky: leave blend "normal"'
      const l = p.left
      const r = p.right
      return typeof l === "number" && typeof r === "number" && r <= l ? "right must be right of left" : null
    },
    elements: () => 2,
    // The blocking GL draw (in noise evaluations: the program's fixed
    // shading over the whole canvas, its octaves over the band; grooves'
    // shading over its disc's box), times the share of the pixels drawn,
    // and its bitmap: read back, decoded, painted over the canvas.
    raster: shaderRaster,
    example: { type: "shader", program: "warp", colors: ["sky-top", "sky-mid", "horizon", "glow"], scale: 2.4, warp: 0.9, octaves: 4, bottom: "horizon", feather: 160 },
    render: (p, e) => {
      const size = bitmapSize(e.frame, N(p.resolution))
      const job: ShaderJob = {
        kind: "shader",
        W: e.c.W,
        H: e.c.H,
        w: size.w,
        h: size.h,
        seed: e.seed,
        program: p.program as Program,
        colors: (p.colors as unknown[]).map(e.color),
        scale: N(p.scale),
        warp: N(p.warp),
        octaves: N(p.octaves),
        angle: N(p.angle),
        stretch: N(p.stretch),
        contrast: N(p.contrast),
        lines: N(p.lines),
        // Px of the bitmap: a contour line keeps its width on the output.
        lineWidth: N(p.lineWidth) * (size.w / 1920),
        // A sea starts at the horizon: above it, no ray meets the water.
        top: p.program === "sea" ? Math.max(e.y(p.top), e.y("horizon")) : e.y(p.top),
        // Clouds end at the horizon: below it, no ray meets the deck.
        bottom: p.program === "clouds" ? Math.min(e.y(p.bottom), e.y("horizon")) : e.y(p.bottom),
        // Left and right only when named, rain's own params only for rain: an
        // older shader scene's job (and so its bitmap's key) stays as it was.
        ...(p.left !== undefined ? { left: e.x(p.left) } : {}),
        ...(p.right !== undefined ? { right: e.x(p.right) } : {}),
        feather: N(p.feather),
        ...(p.program === "rain" ? { density: N(p.density ?? RAIN.density), size: N(p.size ?? RAIN.size), streaks: N(p.streaks ?? RAIN.streaks) } : {}),
        opacity: N(p.opacity),
        blend: p.blend === "add" ? "add" : "normal",
        sun: [e.x(p.sunX), e.y(p.sunY)],
        horizon: e.y("horizon"),
        // The sea's own params only for a sea, as rain's: every other program's job stays as it was.
        ...(p.program === "sea" ? { swell: N(p.swell), glint: N(p.glint), shininess: N(p.shininess), haze: N(p.haze) } : {}),
        ...(p.program === "clouds" ? { coverage: N(p.coverage), softness: N(p.softness), lining: N(p.lining), thickness: N(p.thickness) } : {}),
        ...(p.program === "mist" ? { floor: e.y(p.floor), rise: N(p.rise), fog: N(p.fog), wisp: N(p.wisp) } : {}),
        ...(p.program === "aurora" ? { curtains: N(p.curtains), hem: e.y(p.hem), fold: N(p.fold), height: N(p.height), rays: N(p.rays) } : {}),
        ...(p.program === "nebula"
          ? {
              center: [e.x(p.x), e.y(p.y)] as [number, number],
              reach: N(p.reach),
              dust: N(p.dust),
              stars: N(p.stars),
              starSize: N(p.starSize),
              bright: N(p.bright),
              moonAt: [e.x(p.moonX), e.y(p.moonY)] as [number, number],
              moon: N(p.moon),
              phase: N(p.phase),
              maria: N(p.maria),
            }
          : {}),
      }
      if (p.program === "grooves") job.disc = grooveDisc(p, e)
      return embed(e, e.gl(job), job.blend)
    },
  },
  {
    type: "terrain3d",
    help: "A 3D heightfield seen from a low camera (three.js): seeded land (mountains of ridged noise, dunes, mesas or a snowfield) flattened into plains near the camera and carved into a valley toward a point on screen, shaded solid, as a wireframe grid or with contour lines, lit from one side and fading into fog at the horizon. Its sky is transparent, so the layers before it show above the land. Set fogColor to the sky's color at the horizon and the far range melts into it. Like every optional param, one left out stays out of the validated spec, so a scene's hash, baked file name and pixels change only when it names the param. The grid cannot hold detail finer than its own spacing, so far away the ripples fade out and the rims and terraces round off instead of breaking into stair noise. The valley is carved toward valleyAt assuming a level camera. Drawn with WebGL2 and baked into the WebP (scoot itself only loads the file). At most 3 GL layers. Its cost grows with detail (vertices), octaves, the lit hours (golden, blue) and their shadow bake, and with steep land (amp large for its scale), which stands its triangles up toward the camera; its framing gets no discount: every terrain is priced at the costliest framing found. With 8 ridged octaves, detail 330 costs about 8 and a lit hour fits about detail 270.",
    cost: "expensive",
    gl: true,
    params: {
      style: { kind: "enum", options: ["solid", "wireframe", "contour"], default: "solid", help: "solid: shaded land; wireframe: a lit grid over a dim fill; contour: height lines over shaded land" },
      horizon: { kind: "pos", axis: "y", default: "horizon", help: "where the flat ground's vanishing line falls (the camera pitches to put it there; the scene's horizon by default, so a sun, glow or water anchored there lines up with the land)" },
      fov: num(20, 100, 55, "vertical field of view, degrees"),
      height: num(0.1, 20, 1.6, "camera height above the ground in front of it"),
      depth: num(10, 200, 70, "how far the land reaches"),
      shape: {
        kind: "enum",
        options: SHAPES,
        default: "mountains",
        help: "the land. Every shape takes plains, valley, the hours, their shadows and fog, and every style; a shape's own params (wind, wavelength, crest for dunes; terraces, ledge, cap, strata for mesas; wind for a snowfield) are refused for a shape that does not use them. mountains: ridged noise (ridged sets how sharp the ridges are). dunes: crests across the wind, each a long windward rise and a slip face at sand's angle of repose, bent into crescents where they run low, with ripples (octaves of them) on top. mesas: the mountains' land cut flat into caps and stepped into terraces with cliffs between them, the cliffs banded into strata colors from low, high and line; low ridged (0 to 0.3) and 3 or 4 octaves give clean buttes, sharp ridged noise jagged ones. snowfield: smooth, low-gain land stretched along the wind and flattened into a plateau; snow (snow, or high when snow is none) lies on every gentle slope, the hollows turn partway toward low (a blue role reads as blue shadow) and steep scarps toward high; amp 2 to 5 keeps it calm, and it pairs with hour blue. lab.describeCatalog().shapes explains the shapes",
        absent: "left out: mountains",
      },
      amp: {
        ...num(0, 40, 9, "land height (mesas: the caps' height; dunes: the tallest crest, keep wavelength above about 5 times it: a dune too tall for its wavelength cannot keep its slip face at the angle of repose and turns symmetric). Left out: 9 for mountains and mesas, dunes 1.8, snowfield 3.5"),
        defaultFrom: (named) => SHAPE_AMP[terrainShape(named)],
      },
      scale: num(2, 80, 14, "feature size (larger: broader land; dunes size their crests by wavelength, and scale only widens the valley)"),
      octaves: int(1, 8, 5, "detail (dunes: ripple octaves)"),
      ridged: num(0, 1, 0.6, "mountains and mesas: 0 rolling hills .. 1 sharp ridges (unused by dunes and snowfield)"),
      wind: shapeNum("wind", "number", -180, 180, "dunes and snowfield: the direction the wind blows from, degrees from straight ahead (crests run across it, drifts along it)"),
      wavelength: shapeNum("wavelength", "number", 2, 40, "dunes: the distance between crests, in world units"),
      crest: shapeNum("crest", "number", 0, 1, "dunes: how sharp the brink is (0 rounded .. 1 a knife edge over a steep slip face)"),
      terraces: shapeNum("terraces", "int", 1, 12, "mesas: steps between the plain and the caps"),
      ledge: shapeNum("ledge", "number", 0.05, 1, "mesas: the share of each step that is cliff (low: sheer cliffs and wide benches)"),
      cap: shapeNum("cap", "number", 0.1, 1, "mesas: the share of the land's height cut flat into caps (lower: more and broader mesas)"),
      strata: shapeNum("strata", "int", 0, 24, "mesas: color bands up the cliffs, from low, high and line (0 none)"),
      plains: num(0, 1, 0.6, "how flat the land is near the camera"),
      valley: num(0, 1, 0.6, "depth of a valley running toward valleyAt"),
      valleyAt: { kind: "pos", axis: "x", default: "focus", help: "where the valley runs to" },
      detail: int(32, 400, 220, "grid resolution per side (cost: see the cost line)"),
      facets: { kind: "bool", default: false, help: "flat-shaded facets (a low-poly look)" },
      low: { kind: "color", default: "ground", help: "the land's lowest color" },
      high: { kind: "color", default: "far", help: "the land's highest color" },
      snow: { kind: "color", default: "none", optional: true, help: "snow on high, gentle slopes, or none" },
      line: { kind: "color", default: "accent", help: "wireframe and contour line color; mesas: the strata's accent band" },
      lit: { kind: "color", default: "glow", help: "hour day: the light's tint on sunlit slopes (golden and blue use key)" },
      fogColor: { kind: "color", default: "horizon", help: "the fog (match the sky at the horizon)" },
      fog: num(0, 1, 0.55, "fog density toward the horizon"),
      azimuth: num(-180, 180, -40, "light direction from straight ahead, degrees (0: backlit)"),
      elevation: num(0, 90, 22, "light height, degrees (golden and blue: the angle shadows fall at)"),
      hour: {
        kind: "enum",
        options: HOURS,
        default: "day",
        help: "the light. day: one light tinted by lit, fog by distance. golden: a warm key from azimuth and elevation that casts long, soft shadows with warm edges, a cool fill from the sky and a bounce from the side away from the sun, then fog that pools in the valleys and glows toward the sun. blue: the sun has set for all but the peaks, which catch a pink rim over a land lit by the sky (pair it with a blue-hour sky, no sun disc, and a violet fogColor). golden and blue preset every light param below (lab.describeCatalog().light lists each hour's presets); name one to change it. The light params are refused with hour day, and lit is unused with golden or blue. Left out, the scene's top-level time decides it (dawn and dusk: golden, night: blue)",
        absent: "left out: day",
      },
      key: lightColor("key", "golden and blue: the sunlight's color"),
      fill: lightColor("fill", "golden and blue: the sky's light from above, on every face"),
      bounce: lightColor("bounce", "golden and blue: light thrown back from the side away from the sun"),
      sunGlow: lightColor("sunGlow", "golden and blue: the color the fog turns toward the sun"),
      keyStrength: lightNum("keyStrength", 0, 6, "golden and blue: the sunlight's strength"),
      penumbra: lightNum("penumbra", 0, 1, "golden and blue: how warm shadow edges turn (0 gray)"),
      shadows: lightNum("shadows", 0, 1, "golden and blue: how dark the cast shadows are (0 none: no shadow bake, see the cost line)"),
      keyLine: lightNum("keyLine", 0, 0.95, "golden and blue: the height, as a fraction of the highest peak, below which the sun has set"),
      fogHeight: lightNum("fogHeight", 0, 1, "golden and blue: fog that pools in valleys and thins on peaks, on top of fog"),
      fogSun: lightNum("fogSun", 0, 1, "golden and blue: how much the fog brightens toward the sun, into sunGlow"),
      grid: num(0.2, 10, 1.4, "wireframe spacing, or the contour interval in height units"),
      lineWidth: num(0.5, 4, 1.2, "line width, px at 1080p"),
      opacity: num(0, 1, 1, "opacity"),
    },
    check: (p) => [checkShape(p), checkLight(p)].filter(Boolean).join("; ") || null,
    elements: () => 2,
    // The blocking GL draw: the mesh (per vertex, plus its height's noise
    // evaluations, shapes.ts: shapeNoiseEvals, plus the shadow bake's march
    // when the hour casts shadows) and the shaded raster (more for a lit hour),
    // both times the overdraw of steep land (terrainOverdraw) and a
    // wireframe's lines (terrainFraming), then the bitmap's readback and paint.
    raster: (p) =>
      COST.gl +
      terrainOverdraw(p) *
        terrainFraming(p) *
        (COST.terrainPixel +
          (terrainLit(p) ? COST.terrainLight : 0) +
          (N(p.detail) + 1) ** 2 * (COST.terrainVertex + COST.terrainNoise * shapeNoiseEvals(terrainShape(p), N(p.octaves), N(p.ridged)) + (terrainShadowed(p) ? COST.terrainShadow : 0))),
    example: { type: "terrain3d", style: "solid", horizon: "horizon", amp: 10, ridged: 0.7, valley: 0.7, snow: "paper", fog: 0.6 },
    render: (p, e) => {
      const fr = e.frame
      const job: TerrainJob = {
        kind: "terrain3d",
        W: e.c.W,
        H: e.c.H,
        w: fr.w,
        h: fr.h,
        seed: e.seed,
        style: p.style as TerrainJob["style"],
        horizon: e.y(p.horizon),
        valleyAt: e.x(p.valleyAt),
        fov: fitFov(N(p.fov), e.c),
        height: N(p.height),
        depth: N(p.depth),
        amp: N(p.amp),
        scale: N(p.scale),
        octaves: N(p.octaves),
        ridged: N(p.ridged),
        plains: N(p.plains),
        valley: N(p.valley),
        detail: N(p.detail),
        facets: p.facets as boolean,
        low: e.color(p.low),
        high: e.color(p.high),
        snow: p.snow === "none" ? null : e.color(p.snow),
        line: e.color(p.line),
        lit: e.color(p.lit),
        fogColor: e.color(p.fogColor),
        fog: N(p.fog),
        azimuth: N(p.azimuth),
        elevation: N(p.elevation),
        grid: N(p.grid),
        lineWidth: N(p.lineWidth) * (fr.w / 1920),
        opacity: N(p.opacity),
      }
      // Day leaves `light` out, and mountains `shape`: such a job (and its cache key) is what it always was.
      const light = resolveLight(p, e.color)
      if (light) job.light = light
      const shape = resolveShape(p)
      if (shape) job.shape = shape
      return embed(e, e.gl(job))
    },
  },
]

/**
 * A terrain3d layer's vertical field of view on this canvas: `fov` as
 * given, or with a horizontal fit (spec `outputs.fit`) the one that keeps
 * the 16:9 frame's horizontal span, so a portrait output sees the same
 * width of land rather than a narrow slice of it. Equal to `fov` at 16:9.
 */
export function fitFov(fov: number, c: { W: number; H: number; fit?: "horizontal" }): number {
  if (c.fit !== "horizontal" || !(c.W > 0) || !(c.H > 0)) return fov
  const t = Math.tan(((fov * Math.PI) / 180) / 2) * (16 / 9) / (c.W / c.H)
  return Math.min(170, (2 * Math.atan(t) * 180) / Math.PI)
}
