// The lab's transition player: loads both wallpapers at the output size,
// computes the arrival field once, and blends frames into the canvas the
// wallpaper layer shows while a transition runs (TransitionCanvas.vue).
// Chrome themes come from chrome.ts through `transitionThemes`.
//
// `lab.transition()` (agent.ts) drives it: it applies the incoming look to
// slot A (so the desktop ends where `look apply` would leave it), then
// freezes at `t` for a screenshot or plays over `durationMs`. Frames that
// play are blended at half size (the field math is size-independent); a
// frozen frame is blended at full size.

import { computed, reactive, watch, type ComputedRef } from "vue"
import { applyPreset, OUTPUTS, state } from "../state"
import { presetByName } from "../tokens/presets"
import type { Look } from "../tokens/schema"
import { parseHex } from "../tokens/color"
import { buildTheme, isStill, type Theme } from "../scene/theme"
import { flatOf } from "../scene/wallpaper"
import { clearPhoto, photoFromUrl } from "../photo/photo"
import { arrivalField, blendFrame, ease, FEATHER, featherOf, GLOW_STRENGTH, isKind, KINDS, lumaGrid, type Easing, type Field, type FieldInputs, type Kind, type Pt } from "./field"
import { chromeProgress, mixLook, mixRing } from "./chrome"

/** scootbg's defaults for a transition without parameters: 500 ms, ease-out. */
export const DEFAULT_DURATION_MS = 500
export const DEFAULT_EASING: Easing = "ease-out"

/** Feathered wipe and grow: the edge in px, 3 % of the output's short side by default, at least 1 (scootbg's feather_px). */
export function defaultFeatherPx(w: number, h: number): number {
  return Math.max(1, Math.round(0.03 * Math.min(w, h)))
}

/** A look's `position` ("X,Y" fractions) in output px, or null. */
export function positionPx(position: string | undefined, w: number, h: number): Pt | null {
  if (!position) return null
  const [x, y] = position.split(",").map(Number)
  return Number.isFinite(x) && Number.isFinite(y) ? { x: x! * w, y: y! * h } : null
}

export interface TransitionOpts {
  /** Absent: the incoming look's own transition (its `wallpaper.transition`), else a fade. */
  kind?: Kind
  /** Shipped look names. */
  from: string
  to: string
  /** Eased progress to freeze at (0..1); absent with play: true, it plays. */
  t?: number
  play?: boolean
  durationMs?: number
  /** wipe and grow: the soft edge in px (0: hard). The other kinds carry their own (FEATHER). */
  feather?: number
  /** grow, bloom: where it opens, output px. Absent: the incoming look's `position`, else (bloom) its brightest region, else the center. */
  origin?: Pt
  /** wipe, curtain: degrees clockwise from +x. */
  angle?: number
  /** The glow in the soft front, `#rrggbb`, or null for none. Absent: the incoming look's `glow`. */
  glow?: string | null
  /** A photo-set id or link for the incoming wallpaper (bring your own). */
  photo?: string
  easing?: Easing
}

interface Buffers {
  w: number
  h: number
  old: ImageData
  neu: ImageData
  out: ImageData
}

// Heavy data stays out of the reactive store.
let full: Buffers | null = null
let half: Buffers | null = null
let field: Field | null = null
let rowA = new Float32Array(1)
let canvas: HTMLCanvasElement | null = null
let raf = 0
let generation = 0
let fromTheme: Theme | null = null

/** What the scene reads (reactive). */
export const tx = reactive({
  active: false,
  kind: "fade" as Kind,
  from: null as Look | null,
  fromName: "",
  toName: "",
  /** Eased progress of the frame shown. */
  t: 0,
  playing: false,
  feather: 0,
  /** The glow's strength (0: none) and color. */
  lead: 0,
  leadRgb: [0, 0, 0] as [number, number, number],
  origin: null as Pt | null,
  /** ms to compute the field, and to blend the last frame. */
  fieldMs: 0,
  frameMs: 0,
  /** Pixels in the feather band in the last frame. */
  band: 0,
})

async function loadImage(url: string): Promise<HTMLImageElement> {
  const img = new Image()
  if (/^https?:/.test(url) && !url.startsWith(location.origin)) img.crossOrigin = "anonymous"
  img.src = url
  await img.decode()
  return img
}

/** A picture at w x h the way scootbg's fill mode places it (cover, centered), or a flat color. */
function pictureAt(src: HTMLImageElement | string, w: number, h: number): ImageData {
  const c = document.createElement("canvas")
  c.width = w
  c.height = h
  const ctx = c.getContext("2d", { willReadFrequently: true })!
  if (typeof src === "string") {
    ctx.fillStyle = src
    ctx.fillRect(0, 0, w, h)
  } else {
    const s = Math.max(w / src.naturalWidth, h / src.naturalHeight)
    const dw = src.naturalWidth * s
    const dh = src.naturalHeight * s
    ctx.imageSmoothingQuality = "high"
    ctx.drawImage(src, (w - dw) / 2, (h - dh) / 2, dw, dh)
  }
  return ctx.getImageData(0, 0, w, h)
}

function buffers(oldSrc: HTMLImageElement | string, newSrc: HTMLImageElement | string, w: number, h: number): Buffers {
  return { w, h, old: pictureAt(oldSrc, w, h), neu: pictureAt(newSrc, w, h), out: new ImageData(w, h) }
}

/** The wallpaper a theme shows natively: its image file, else its flat color (flatOf). */
async function pictureOf(t: Theme): Promise<HTMLImageElement | string> {
  const wp = t.r.wallpaper
  if (!wp.color && t.wallpaperUrl) return loadImage(t.wallpaperUrl)
  return flatOf(t)
}

function draw() {
  const b = tx.playing ? half : full
  if (!b || !field) return
  const t0 = performance.now()
  if (rowA.length < field.gw) rowA = new Float32Array(field.gw)
  tx.band = blendFrame(b.out.data, b.old.data, b.neu.data, b.w, b.h, field, { t: tx.t, feather: tx.feather, lead: { rgb: tx.leadRgb, k: tx.lead } }, OUTPUTS[state.output].w / b.w, rowA)
  tx.frameMs = Math.round((performance.now() - t0) * 10) / 10
  paint()
}

function paint() {
  const b = tx.playing ? half : full
  if (!canvas || !b) return
  if (canvas.width !== b.w || canvas.height !== b.h) {
    canvas.width = b.w
    canvas.height = b.h
  }
  canvas.getContext("2d")!.putImageData(b.out, 0, 0)
}

/** The wallpaper layer's canvas mounts (or unmounts, with null). */
export function attachCanvas(el: HTMLCanvasElement | null) {
  canvas = el
  if (el) paint()
}

/** Stop and show the incoming look plainly. */
export function endTransition() {
  generation++
  cancelAnimationFrame(raf)
  tx.active = false
  tx.playing = false
  tx.from = null
  fromTheme = null
  full = half = field = null
}

/** Freeze an active transition at eased progress t. */
export function seek(t: number) {
  if (!tx.active) return
  cancelAnimationFrame(raf)
  tx.playing = false
  tx.t = Math.min(1, Math.max(0, t))
  draw()
}

function play(durationMs: number, easing: Easing, gen: number) {
  tx.playing = true
  const start = performance.now()
  const step = (now: number) => {
    if (gen !== generation) return
    const x = Math.min(1, (now - start) / durationMs)
    tx.t = ease(easing, x)
    if (x >= 1) {
      endTransition()
      return
    }
    draw()
    raf = requestAnimationFrame(step)
  }
  raf = requestAnimationFrame(step)
}

// Another look in slot A, or another output size, is not what the frames were
// made for: the transition ends and the desktop shows plainly.
watch([() => state.output, () => state.basePreset, () => state.photo?.url], () => {
  if (tx.active) endTransition()
})

/** Validate the options; a reason when refused. */
export function checkOpts(o: unknown): string | null {
  if (!o || typeof o !== "object") return "options must be an object"
  const v = o as Record<string, unknown>
  if (v.kind !== undefined && !isKind(v.kind)) return `kind must be one of ${KINDS.join(", ")}`
  if (typeof v.from !== "string" || !presetByName(v.from)) return "from must name a shipped look"
  if (typeof v.to !== "string" || !presetByName(v.to)) return "to must name a shipped look"
  const num = (k: string, lo: number, hi: number) =>
    v[k] !== undefined && (typeof v[k] !== "number" || !Number.isFinite(v[k]) || (v[k] as number) < lo || (v[k] as number) > hi) ? `${k} must be a number from ${lo} to ${hi}` : null
  return (
    num("t", 0, 1) ??
    num("durationMs", 50, 10_000) ??
    num("feather", 0, 8192) ??
    num("angle", -360, 360) ??
    (v.glow !== undefined && v.glow !== null && !(typeof v.glow === "string" && /^#[0-9a-fA-F]{6}$/.test(v.glow)) ? "glow must be #rrggbb or null" : null) ??
    (v.origin !== undefined && !(v.origin && typeof v.origin === "object" && Number.isFinite((v.origin as Pt).x) && Number.isFinite((v.origin as Pt).y)) ? "origin must be { x, y } in output px" : null) ??
    (v.photo !== undefined && typeof v.photo !== "string" ? "photo must be a photo-set id or a link" : null)
  )
}

/**
 * Start a transition from look `from` to look `to`. Resolves once the first
 * frame is drawn (frozen) or playback has started.
 */
export async function startTransition(o: TransitionOpts): Promise<{ ok: true; kind: Kind; t: number; origin: Pt | null; fieldMs: number; frameMs: number; band: number } | { ok: false; error: string }> {
  const bad = checkOpts(o)
  if (bad) return { ok: false, error: bad }
  endTransition()
  const gen = generation
  const fromP = presetByName(o.from)!
  const toP = presetByName(o.to)!
  fromTheme = buildTheme(fromP.look, fromP.desktop, fromP.name)
  const fromPicture = await pictureOf(fromTheme).catch(() => fromTheme!.comp.background)
  // Asked before the incoming look's desktop takes the place of this one.
  const still = (o.play || o.t === undefined) && isStill(state.desktop)
  // The desktop ends where `look apply` leaves it.
  applyPreset(toP.name, "a", { fresh: true })
  if (o.photo) {
    const e = photoFromUrl(o.photo)
    if (e) return { ok: false, error: e }
  } else clearPhoto()
  const toTheme = buildTheme(state.look, state.desktop, state.basePreset)
  let toPicture: HTMLImageElement | string
  try {
    toPicture = o.photo && state.photo ? await loadImage(state.photo.url) : await pictureOf(toTheme)
  } catch {
    return { ok: false, error: "the incoming wallpaper did not load" }
  }
  if (gen !== generation) return { ok: false, error: "superseded by a newer transition" }
  const out = OUTPUTS[state.output]
  const t0 = performance.now()
  full = buffers(fromPicture, toPicture, out.w, out.h)
  half = buffers(fromPicture, toPicture, Math.round(out.w / 2), Math.round(out.h / 2))
  // What `look apply` hands scootbg: the incoming look's own transition
  // and its tunables (its subject's position, its glow, its duration), each
  // overridable here.
  const wp = toP.look.wallpaper
  const kind: Kind = o.kind ?? (wp?.transition && isKind(wp.transition) ? wp.transition : "fade")
  // A photo is not the look's picture: its subject is unknown, so bloom
  // finds the photo's brightest region, as scootbg does with any image.
  const position = o.photo ? null : positionPx(wp?.position, out.w, out.h)
  const inputs: FieldInputs = {
    w: out.w,
    h: out.h,
    luma: lumaGrid(full.neu.data, out.w, out.h),
    origin: o.origin ?? position,
    angleDeg: o.angle,
  }
  field = arrivalField(kind, inputs)
  tx.fieldMs = Math.round(performance.now() - t0)
  const px = o.feather ?? wp?.feather ?? defaultFeatherPx(out.w, out.h)
  tx.feather = kind === "wipe" || kind === "grow" ? featherOf(field, 0, px) : featherOf(field, FEATHER[kind])
  const glow = o.glow !== undefined ? o.glow : (wp?.glow ?? null)
  tx.lead = glow ? GLOW_STRENGTH[kind] : 0
  const rgb = parseHex(glow ?? "#000000")
  tx.leadRgb = [rgb.r, rgb.g, rgb.b]
  tx.kind = kind
  tx.from = fromP.look
  tx.fromName = fromP.name
  tx.toName = toP.name
  tx.origin = field.origin
  // scootbg shows the new picture at once then. A frame asked for by `t` is a
  // picture to look at, not motion.
  if (still) {
    const r = { ok: true as const, kind, t: 1, origin: tx.origin, fieldMs: tx.fieldMs, frameMs: 0, band: tx.band }
    endTransition()
    return r
  }
  tx.active = true
  if (o.play || o.t === undefined) {
    tx.t = 0
    draw()
    play(o.durationMs ?? wp?.["duration-ms"] ?? DEFAULT_DURATION_MS, o.easing ?? DEFAULT_EASING, gen)
  } else {
    tx.playing = false
    tx.t = o.t
    draw()
  }
  return { ok: true, kind, t: tx.t, origin: tx.origin, fieldMs: tx.fieldMs, frameMs: tx.frameMs, band: tx.band }
}

/**
 * The chrome themes while a transition runs on slot A: the incoming look
 * with its colors mixed from the outgoing one (chrome.ts), the bar on its
 * own lead window; the windows show the outgoing look's clients until the
 * midpoint, inside the focus ring's own cross-fade. Null when none runs.
 */
export function transitionThemes(base: ComputedRef<Theme | null>): ComputedRef<{ rest: Theme; bar: Theme; strip: Theme } | null> {
  return computed(() => {
    const b = base.value
    const from = fromTheme
    if (!tx.active || !tx.from || !b || !from) return null
    const p = chromeProgress(tx.kind, tx.t)
    const themed = (k: number) => (k >= 1 ? b : k <= 0 ? from : buildTheme(mixLook(tx.from!, b.look, k), b.desktop, state.basePreset))
    const rest = themed(p.rest)
    const bar = p.bar === p.rest ? rest : themed(p.bar)
    const clients = p.clients ? b : from
    const ring = mixRing(from.comp, b.comp, p.ring)
    return { rest, bar, strip: { ...clients, comp: { ...b.comp, ...ring } } }
  })
}
