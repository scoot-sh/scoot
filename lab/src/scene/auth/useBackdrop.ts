// The showcase's backdrop pipeline: sample the blurred wallpaper the page
// paints, solve the scrim for the text column (brief §1.1, run once per
// wallpaper and output, as the native bake does), and measure every text
// marked `data-ink` against the pixels composited behind it. The result
// is the contrast panel and lab.authKitReport().

import { computed, nextTick, reactive, ref, watch, type ComputedRef, type Ref } from "vue"
import { OUTPUTS, state } from "../../state"
import { defaultScrim, solveScrim, worstIn, type Composite, type Glow, type Pixels, type Rect, type ScrimAlphas, type Side } from "./backdrop"
import { sampleWallpaper } from "./sample"
import { HINT } from "../../tokens/auth"
import { provideFullInk, type AuthTheme } from "./theme"

export interface InkReport {
  label: string
  ratio: number
  /** 4.5 for text, 3 for the large clock. */
  need: number
}

export interface AuthReport {
  view: string
  sampled: boolean
  /** The solved scrim (alphas 0..1), and whether it reached 4.5:1. */
  scrim: ScrimAlphas
  reached: boolean
  inks: InkReport[]
  worst: number | null
}

export const authReport = reactive<AuthReport>({ view: "", sampled: false, scrim: { text: 0, subject: 0 }, reached: true, inks: [], worst: null })

export function useBackdrop(opts: {
  a: ComputedRef<AuthTheme>
  picture: () => Record<string, string> | undefined
  side: () => Side
  /** The text column the scrim is solved for, in output px. */
  column: () => Rect
  glow: () => Glow | null
  root: Ref<HTMLElement | null>
  view: () => string
}) {
  const pixels = ref<Pixels | null>(null)
  const scrim = ref<ScrimAlphas>(defaultScrim(opts.a.value.dark))
  provideFullInk(
    computed(() => !!scrim.value.full),
    computed(() => !!scrim.value.hint),
  )
  let token = 0

  async function resample() {
    const mine = ++token
    const out = OUTPUTS[state.output]
    const pic = opts.picture()
    const px = pic ? await sampleWallpaper(pic, out.w, out.h) : null
    if (mine !== token) return
    pixels.value = px
    solve()
  }
  function composite(s: ScrimAlphas): Composite | null {
    const out = OUTPUTS[state.output]
    const A = opts.a.value
    if (!pixels.value) return null
    return { img: pixels.value, w: out.w, h: out.h, bg: A.bg, side: opts.side(), scrim: s, highContrast: A.hc, accent: A.accent, glow: s.full ? null : opts.glow(), dark: A.dark }
  }
  function solve() {
    const A = opts.a.value
    const start = defaultScrim(A.dark)
    const c = composite(start)
    if (!c) {
      scrim.value = start
      authReport.sampled = false
      authReport.reached = true
    } else {
      const r = solveScrim(c, start, opts.column(), A.fg)
      const after = composite(r.scrim)
      scrim.value = { ...r.scrim, hint: !!r.scrim.full || (!!after && worstIn(after, opts.column(), A.fg, HINT.alpha).ratio < 4.55) }
      authReport.sampled = true
      authReport.reached = r.reached
    }
    authReport.scrim = { ...scrim.value }
    nextTick(measure)
  }

  /** Every `data-ink` text against what is behind it. */
  async function measure() {
    authReport.view = opts.view()
    const root = opts.root.value
    const c = composite(scrim.value)
    if (!root || !c) {
      authReport.inks = []
      authReport.worst = null
      return
    }
    await (document as Document & { fonts?: { ready: Promise<unknown> } }).fonts?.ready
    const box = root.getBoundingClientRect()
    const k = box.width / c.w || 1
    const inks: InkReport[] = []
    // Disabled controls are exempt from the text contrast rule (WCAG 1.4.3).
    for (const el of root.querySelectorAll<HTMLElement>("[data-ink]:not([data-ink-exempt])")) {
      const r = el.getBoundingClientRect()
      if (!r.width || !r.height) continue
      const rect: Rect = { x: (r.left - box.left) / k, y: (r.top - box.top) / k, w: r.width / k, h: r.height / k }
      const ink = el.dataset.inkColor ?? opts.a.value.fg
      const alpha = Number(el.dataset.inkAlpha ?? 1)
      const fill = el.dataset.inkFill ? { color: el.dataset.inkFill, alpha: Number(el.dataset.inkFillAlpha ?? 0.8) } : undefined
      const { ratio } = worstIn(c, rect, ink, Number.isFinite(alpha) ? alpha : 1, fill)
      const label = (el.dataset.inkLabel ?? el.textContent ?? "").trim().slice(0, 40)
      inks.push({ label, ratio: Math.round(ratio * 100) / 100, need: el.dataset.inkLarge !== undefined ? 3 : 4.5 })
    }
    authReport.inks = inks
    authReport.worst = inks.length ? Math.min(...inks.map((i) => i.ratio / i.need)) : null
  }

  watch(
    () => [JSON.stringify(opts.picture() ?? {}), state.output, opts.a.value.dark],
    () => void resample(),
    { immediate: true },
  )
  watch(
    () => [opts.side(), JSON.stringify(opts.column()), opts.a.value.hc, opts.a.value.bg, opts.a.value.fg, JSON.stringify(opts.glow())],
    () => solve(),
  )
  return { scrim, measure, pixels }
}
