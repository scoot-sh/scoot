// The picker's behavior, the twin of crates/scootlaunch/src/looks/
// (model.rs, keys.rs, preview.rs): shared by the keyboard (keyboard.ts),
// the agent bridge (agent.ts) and the mock's own clicks. The layout only
// draws `state.picker`.
//
// The focused look and wallpaper are applied to the desktop as the focus
// moves (natively after 150 ms of rest, one apply at a time), so the
// windows, bar and wallpaper show the look for real. Enter keeps them; Esc
// puts back the look and wallpaper the picker opened on. With no look
// applied there is nothing to put back, so nothing previews.

import { applyPreset, state } from "../../state"
import { allLooks, clampIndex, filtered, wallpapersFor, type PickerLook } from "./model"

/** The longest filter, in characters (model.rs QUERY_MAX). */
export const QUERY_MAX = 64

export function focusedLook(): PickerLook | null {
  const list = filtered(state.picker.query)
  return list.length ? list[clampIndex(state.picker.focus, list.length)]! : null
}

/** Put the focused look and wallpaper on the desktop. */
function preview() {
  const look = focusedLook()
  if (!look) return
  if (state.basePreset !== look.name) applyPreset(look.name)
  const walls = wallpapersFor(look)
  const w = walls[clampIndex(state.picker.wallpaper, walls.length)]
  state.photo = w && state.picker.wallpaper > 0 && w.url ? { url: w.url, name: `${w.title} wallpaper` } : null
}

export function openPicker() {
  if (!state.surfaces.picker) state.picker.original = { look: state.basePreset, photo: state.photo }
  state.picker.query = ""
  const i = allLooks().findIndex((l) => l.name === state.basePreset)
  state.picker.focus = Math.max(0, i)
  state.picker.wallpaper = 0
  state.surfaces.picker = true
}

/** Esc: back to the look and wallpaper the picker opened on. */
export function cancelPicker() {
  const o = state.picker.original
  if (o) {
    if (state.basePreset !== o.look) applyPreset(o.look)
    state.photo = o.photo
  }
  state.picker.original = null
  state.surfaces.picker = false
}

/** Enter: keep the focused look and wallpaper. */
export function keepPicker() {
  if (focusedLook()) preview()
  state.picker.original = null
  state.surfaces.picker = false
}

/** Focus a look by its index in the filtered list, on its own wallpaper. */
export function focusLook(i: number) {
  const n = filtered(state.picker.query).length
  const to = clampIndex(i, n)
  if (to !== state.picker.focus) state.picker.wallpaper = 0
  state.picker.focus = to
  preview()
}

export function focusWallpaper(i: number) {
  const look = focusedLook()
  if (!look) return
  state.picker.wallpaper = clampIndex(i, wallpapersFor(look).length)
  preview()
}

/** Arrows, Ctrl+h/j/k/l and Tab (keys.rs): left and right between looks, up and down through the focused look's wallpapers. Neither wraps. */
export function movePicker(dx: number, dy: number) {
  if (!filtered(state.picker.query).length) return
  if (dx) focusLook(state.picker.focus + dx)
  else focusWallpaper(state.picker.wallpaper + dy)
}

/** Type-to-filter: the focus stays on its look while it still matches, else the first match. */
export function setQuery(q: string) {
  const before = focusedLook()
  state.picker.query = [...q].filter((c) => !/\p{Cc}/u.test(c)).slice(0, QUERY_MAX).join("")
  const list = filtered(state.picker.query)
  const i = before ? list.findIndex((l) => l.name === before.name) : -1
  state.picker.focus = i >= 0 ? i : 0
  if (i < 0) state.picker.wallpaper = 0
  if (list.length) preview()
}

/** Keys while the picker is open (keys.rs); true when it took the key. */
export function pickerKey(e: KeyboardEvent): boolean {
  if (!state.surfaces.picker) return false
  const k = e.key
  // Ctrl+h/j/k/l, as natively (keys.rs): Super+h/j/k/l (Alt in the lab)
  // stay the desktop's focus binds, and Alt+letter neither moves nor types.
  const held = e.ctrlKey && !e.metaKey
  if (k === "Escape") {
    if (state.picker.query) setQuery("")
    else cancelPicker()
    return true
  }
  if (k === "Enter") {
    if (focusedLook()) keepPicker()
    return true
  }
  if (k === "Tab") return movePicker(0, e.shiftKey ? -1 : 1), true
  const dir: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }
  const vim: Record<string, [number, number]> = { KeyH: [-1, 0], KeyL: [1, 0], KeyK: [0, -1], KeyJ: [0, 1] }
  const d = dir[k] ?? (held ? vim[e.code] : undefined)
  if (d) return movePicker(d[0], d[1]), true
  if (k === "Backspace") return setQuery(state.picker.query.slice(0, -1)), true
  if (k.length === 1 && !e.altKey && !e.ctrlKey && !e.metaKey) return setQuery(state.picker.query + k), true
  return held
}
