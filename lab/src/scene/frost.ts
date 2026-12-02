// The frosted backdrop of a floating surface, as scootui::frost lays it
// down natively: scootbg's blurred copy of the wallpaper (never the windows)
// under the surface's fill at the look's tint; the flat fill at the
// surface's opacity when the look sets no backdrop; an opaque fill when the
// session asks for reduced transparency ([accessibility]
// reduce-transparency). The wallpaper under a surface is the picture where
// the surface sits on the output, so a card floating over a window shows the
// frosted wallpaper behind that window, exactly as natively.

import { onMounted, onUpdated, reactive, type Ref } from "vue"
import { OUTPUTS, state } from "../state"
import type { Theme } from "./theme"
import type { WallpaperPaint } from "./wallpaper"

export interface Frost {
  tint: number
  blur: number
}

/** The fill's alpha and the backdrop under it (scootui::frost::Frost::under). */
export function fillOf(t: Theme, frost: Frost | null, opacity: number): { alpha: number; frost: Frost | null } {
  if (t.desktop.accessibility.reduceTransparency) return { alpha: 1, frost: null }
  if (frost) return { alpha: frost.tint, frost }
  return { alpha: opacity, frost: null }
}

/**
 * The style of the wallpaper copy inside a frosted surface whose top-left
 * corner sits at `at` on the output: the whole output's picture, shifted so
 * the part under the surface shows, blurred by the look's deviation (CSS
 * `blur(σ)` is a Gaussian of that deviation, as the native blur's three
 * box passes approximate).
 */
export function frostLayerStyle(paint: WallpaperPaint, frost: Frost, at: { x: number; y: number }): Record<string, string> {
  const out = OUTPUTS[state.output]
  return {
    left: `${-at.x}px`,
    top: `${-at.y}px`,
    width: `${out.w}px`,
    height: `${out.h}px`,
    filter: `blur(${frost.blur}px)`,
    ...paint.style,
  }
}

/** Where `el`'s top-left corner sits on the output (the `.output` box), in output px: layout offsets, unaffected by the stage's scale or a card's entrance transform. */
export function outputOffset(el: HTMLElement): { x: number; y: number } {
  let x = 0
  let y = 0
  let at: HTMLElement | null = el
  while (at && !at.classList.contains("output")) {
    x += at.offsetLeft
    y += at.offsetTop
    at = at.offsetParent as HTMLElement | null
  }
  return { x, y }
}

/**
 * Keeps `offsets[key]` at the output position of each element `els` holds,
 * measured after every render (the layout is the DOM's, as the native
 * layout is the app's). Writes only what moved, so a measure never loops.
 */
export function useOffsets(els: Ref<Map<string | number, HTMLElement>>) {
  const offsets = reactive<Record<string, { x: number; y: number }>>({})
  const measure = () => {
    for (const [key, el] of els.value) {
      const at = outputOffset(el)
      const was = offsets[key]
      if (!was || was.x !== at.x || was.y !== at.y) offsets[key] = at
    }
  }
  onMounted(measure)
  onUpdated(measure)
  return offsets
}
