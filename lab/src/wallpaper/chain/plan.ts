// Planning a chain: which passes it draws, what each one's fragment shader
// is, which buffers each reads and writes, and what it costs.
//
// The merging rule (pmndrs/postprocessing's, rewritten): consecutive
// point-wise stages merge into one pass, and point-wise stages right after a
// convolution stage merge into that stage's last pass; a convolution stage's
// passes are each a pass of their own. So a chain's pass count is its
// convolution passes, plus one when it starts with a point-wise stage.
//
// Buffers are numbered: 0 is the chain's input (the raster), every pass
// writes a new one. The runner takes a render target per buffer and gives
// it back to its pool after its last reader, where a later pass of the same
// size reuses it, so memory follows the chain's actual needs (a point-wise
// chain uses one target; peakTargetPixels counts them).
//
// Pure: the validator plans to count passes and price the chain; the runner
// plans to draw.

import type { Params } from "../catalog.ts"
import { COST } from "../cost.ts"
import { CHAIN_PRELUDE, GBUFFER_PRELUDE, renamed, slotUniforms } from "./glsl.ts"
import { stageByType } from "./registry.ts"
import { PASS_SCALES, type PassScale, type StageDef, type StyleJob } from "./types.ts"

/**
 * What a pass costs besides its taps, in taps: the draw itself and the write
 * of every pixel (measured: six one-tap-radius blurs, twelve passes of three
 * taps, cost what a 66-tap model says; see cost.ts).
 */
export const PASS_TAPS = 2

/** What planning needs of a stage: its type, its normalized params, and whether it is scoped to layers. */
export interface PlanStage {
  type: string
  params: Params
  /** Its `layers` or `exceptLayers` is set: the runner masks it by the G-buffer. */
  scoped?: boolean
}

export interface PlannedPass {
  /** The fragment shader (three.js adds the #version line). */
  fragment: string
  scale: PassScale
  /** The buffer it writes. */
  out: number
  /** Its samplers: uniform name, buffer it reads. */
  inputs: [string, number][]
  /** The chain stages it runs, by the prefix their names carry in it. */
  slots: { prefix: string; stage: number }[]
  /** Texture taps per pixel of this pass (or their ALU equivalent), its own reads and PASS_TAPS included. */
  taps: number
}

export interface Plan {
  passes: PlannedPass[]
  /** The buffer holding the result. */
  out: number
  /** Whether a stage reads the G-buffer. */
  gbuffer: boolean
}

interface Slot {
  prefix: string
  stage: number
  def: StageDef
  /** Masked by its layer scope (its final blend). */
  scoped: boolean
}

/** The weight a stage's result is blended in with: mix, its region and its layer scope. */
const weight = (s: Slot) => `${s.prefix}mix * sRegionW(p, ${s.prefix}region)${s.scoped ? ` * sScopeW(ip, ${s.prefix}scope)` : ""}`

/** Build one pass's fragment source. `conv` is the convolution pass it runs (if any); `points` the point-wise stages after it. */
function fragment(conv: { slot: Slot; glsl: string; samplers: string[]; final: boolean } | null, points: Slot[]): string {
  const parts = [CHAIN_PRELUDE]
  const slots = [...(conv ? [conv.slot] : []), ...points]
  // The G-buffer only in a pass that reads it, so a chain without one compiles as it always did.
  if (slots.some((s) => s.def.gbuffer || (s.scoped && (s !== conv?.slot || conv.final)))) parts.push(GBUFFER_PRELUDE)
  if (!conv) parts.push("uniform sampler2D uSrc;\n")
  for (const s of slots) {
    parts.push(slotUniforms(s.prefix))
    if (s.scoped && (s !== conv?.slot || conv.final)) parts.push(`uniform uint ${s.prefix}scope[8];\n`)
  }
  if (conv) {
    for (const name of conv.samplers) parts.push(`uniform sampler2D ${name};\n`)
    parts.push(renamed(conv.glsl, conv.slot.prefix), "\n")
  }
  for (const s of points) parts.push(renamed((s.def as { glsl: string }).glsl, s.prefix), "\n")
  const main = ["void main() {", "  ivec2 ip = ivec2(gl_FragCoord.xy);", "  vec2 p = gl_FragCoord.xy / (uScale * uK);"]
  if (conv) {
    const q = conv.slot.prefix
    main.push("  vec2 uv = gl_FragCoord.xy / uRes;", `  vec4 o = ${q}pass(p, ip, uv, sQuietW(p, ${q}quiet));`)
    if (!conv.final) {
      main.push("  outColor = o;", "}")
      return parts.join("") + main.join("\n") + "\n"
    }
    main.push(`  vec4 src = texelFetch(${q}in, ip, 0);`, `  vec3 c = mix(src.rgb, o.rgb, ${weight(conv.slot)});`)
  } else main.push("  vec4 src = texelFetch(uSrc, ip, 0);", "  vec3 c = src.rgb;")
  for (const s of points) main.push(`  c = mix(c, ${s.prefix}apply(c, p, ip, sQuietW(p, ${s.prefix}quiet)), ${weight(s)});`)
  main.push("  outColor = vec4(clamp(c, 0.0, 1.0), src.a);", "}")
  return parts.join("") + main.join("\n") + "\n"
}

/**
 * Plan a chain at `k` output px per design px (1: the 1920-wide reference
 * the raster budget is priced at). Throws on an unknown stage or a malformed one (a
 * convolution stage with no passes, a scale not 1, 1/2 or 1/4, a last pass
 * not at scale 1, a read of a pass that is not earlier, a pass count that
 * changes with `k`): stage-author errors, which the validator reports
 * rather than throws.
 */
export function planChain(stages: readonly PlanStage[], k = 1): Plan {
  const passes: PlannedPass[] = []
  let cur = 0
  let buffers = 0
  let gbuffer = false
  // The pass point-wise stages can still merge into, and its parts.
  let open: { pass: PlannedPass; conv: Parameters<typeof fragment>[0]; points: Slot[] } | null = null
  const close = () => {
    if (open) open.pass.fragment = fragment(open.conv, open.points)
    open = null
  }
  stages.forEach((st, i) => {
    const def = stageByType(st.type)
    if (!def) throw new Error(`style[${i}]: no stage "${st.type}"`)
    const scoped = st.scoped === true
    if (def.gbuffer || scoped) gbuffer = true
    // A scope reads one G-buffer texel per pixel.
    const scopeTaps = scoped ? 1 : 0
    if (def.kind === "point") {
      if (!open) {
        const pass: PlannedPass = { fragment: "", scale: 1, out: ++buffers, inputs: [["uSrc", cur]], slots: [], taps: 1 + PASS_TAPS }
        passes.push(pass)
        open = { pass, conv: null, points: [] }
        cur = pass.out
      }
      const prefix = `s${open.pass.slots.length}_`
      open.pass.slots.push({ prefix, stage: i })
      open.points.push({ prefix, stage: i, def, scoped })
      open.pass.taps += stageTaps(def.taps(st.params, k), i) + scopeTaps
      return
    }
    close()
    const list = def.passes(st.params, k)
    if (!list.length) throw new Error(`style[${i}] ${def.type}: a convolution stage needs at least one pass`)
    // The validator counts passes at k = 1: an export at any other size must draw as many.
    if (k !== 1 && def.passes(st.params, 1).length !== list.length) throw new Error(`style[${i}] ${def.type}: its pass count changes with the output size`)
    const stageIn = cur
    const outs: number[] = []
    list.forEach((cp, j) => {
      if (!PASS_SCALES.includes(cp.scale)) throw new Error(`style[${i}] ${def.type}: pass ${j}'s scale must be 1, 0.5 or 0.25`)
      const final = j === list.length - 1
      if (final && cp.scale !== 1) throw new Error(`style[${i}] ${def.type}: its last pass must draw at scale 1`)
      const slot: Slot = { prefix: "s0_", stage: i, def, scoped }
      const inputs: [string, number][] = [
        ["s0_src", j === 0 ? stageIn : outs[j - 1]!],
        ["s0_in", stageIn],
      ]
      for (const r of cp.reads ?? []) {
        if (!Number.isInteger(r) || r < 0 || r >= j) throw new Error(`style[${i}] ${def.type}: pass ${j} reads pass ${r}, which is not an earlier pass`)
        inputs.push([`s0_p${r}`, outs[r]!])
      }
      const pass: PlannedPass = { fragment: "", scale: cp.scale, out: ++buffers, inputs, slots: [{ prefix: "s0_", stage: i }], taps: stageTaps(cp.taps, i) + PASS_TAPS + (final ? 1 + scopeTaps : 0) }
      passes.push(pass)
      outs.push(pass.out)
      const conv = { slot, glsl: cp.glsl, samplers: inputs.map(([n]) => n), final }
      if (final) open = { pass, conv, points: [] }
      else pass.fragment = fragment(conv, [])
    })
    cur = outs[outs.length - 1]!
  })
  close()
  return { passes, out: cur, gbuffer }
}

/** Plan a job as the runner draws it: a stage with a scope is planned scoped (its blend masked), as the validator planned it. */
export const planJob = (job: Pick<StyleJob, "stages">, k: number): Plan => planChain(job.stages.map((s) => ({ type: s.type, params: s.params, scoped: s.scope !== null })), k)

/**
 * The pixels of every render target the runner makes for the plan at a w x h
 * output, each at its pass's scale (the input texture is not counted). The
 * runner (run.ts) takes a target for each pass's output and gives it back
 * to a pool, by size, once its last reader has drawn; a later pass reuses a
 * pooled target only of its own size, and the pool keeps every target until
 * the run ends. So each size holds as many targets as were ever live at that
 * size at once, and the total is the sum over sizes: [halfsoft, boxblur]
 * makes a half-size target and three full-size ones (3.25 frames), not the
 * three frames live at its busiest pass. A budget input for the bake's
 * --max-mb check (scripts/bake.cjs estimateBytes).
 */
export function peakTargetPixels(plan: Plan, w: number, h: number): number {
  const lastUse = new Map<number, number>()
  plan.passes.forEach((p, i) => {
    for (const [, b] of p.inputs) lastUse.set(b, i)
  })
  /** Each live buffer's size key. */
  const sizeOf = new Map<number, string>()
  /** Per size (as run.ts keys its pool): its pixels, the targets live now and the most ever live. */
  const sizes = new Map<string, { px: number; live: number; made: number }>()
  plan.passes.forEach((p, i) => {
    const tw = Math.max(1, Math.ceil(w * p.scale))
    const th = Math.max(1, Math.ceil(h * p.scale))
    const k = `${tw}x${th}`
    let s = sizes.get(k)
    if (!s) sizes.set(k, (s = { px: tw * th, live: 0, made: 0 }))
    s.live++
    s.made = Math.max(s.made, s.live)
    sizeOf.set(p.out, k)
    for (const [b, last] of lastUse) {
      if (last !== i || b === 0 || b === plan.out) continue
      const freed = sizes.get(sizeOf.get(b) ?? "")
      if (freed) freed.live--
      sizeOf.delete(b)
    }
  })
  let total = 0
  for (const s of sizes.values()) total += s.made * s.px
  return total
}

/** A declared tap count, checked: a stage's arithmetic must not make the cost NaN or negative. */
function stageTaps(n: number, i: number): number {
  if (!Number.isFinite(n) || n < 0) throw new Error(`style[${i}]: its taps must be a finite number 0 or more`)
  return n
}

/**
 * A planned chain's raster cost, in full-canvas passes (cost.ts): the fixed
 * part (reading the canvas, uploading it, reading the result back and
 * writing the canvas), each pass's taps over its share of the canvas, and
 * the G-buffer when a stage reads it.
 */
export function planCost(plan: Plan): number {
  if (!plan.passes.length) return 0
  let taps = 0
  for (const p of plan.passes) taps += p.taps * p.scale * p.scale
  return COST.styleBase + taps * COST.styleTap + (plan.gbuffer ? COST.gbuffer : 0)
}
