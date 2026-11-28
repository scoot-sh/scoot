// In-page keyboard for the scene. The browser keeps Super for itself, so Alt
// stands in for scoot's Mod key, with scoot's default grammar
// (site/src/content/docs/scoot/keybindings.md): Mod+h/l focus column,
// Mod+j/k focus window, Mod+Shift+h/l move column, Mod+1..9 workspace,
// Mod+Ctrl+j/k workspace down/up, Mod+r cycle width, Mod+Return terminal,
// Mod+q close, Mod+Shift+t next look (edits are kept per look), Mod+d
// launcher and Mod+Escape lock (the desktop profile's binds), Escape closes
// the launcher, popup and lock.
import { onBeforeUnmount, onMounted } from "vue"
import {
  applyPreset,
  closeWindow,
  cycleWidth,
  focusColumn,
  focusWindow,
  focusWorkspace,
  moveColumn,
  openTerminal,
  state,
} from "./state"
import { PRESETS } from "./tokens/presets"

export const KEYMAP: [string, string][] = [
  ["Alt h / l", "focus column"],
  ["Alt j / k", "focus window"],
  ["Alt ⇧ h / l", "move column"],
  ["Alt 1–9", "workspace"],
  ["Alt r", "cycle width"],
  ["Alt ↵", "terminal"],
  ["Alt q", "close"],
  ["Alt d", "launcher"],
  ["Alt ⇧ t", "next look"],
  ["Alt Esc", "lock"],
]

function inField(e: KeyboardEvent) {
  const el = e.target as HTMLElement | null
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)
}

export function handleKey(e: KeyboardEvent): boolean {
  if (e.key === "Escape" && e.altKey && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
    state.surfaces.lock = !state.surfaces.lock
    return true
  }
  if (e.key === "Escape") {
    if (state.surfaces.launcher) state.surfaces.launcher = false
    else if (state.surfaces.popup) state.surfaces.popup = false
    else if (state.surfaces.lock) state.surfaces.lock = false
    else return false
    return true
  }
  if (!e.altKey || e.metaKey) return false
  if (inField(e) && !state.surfaces.launcher) return false
  const k = e.code
  const shift = e.shiftKey
  const ctrl = e.ctrlKey
  if (k === "KeyH") shift ? moveColumn(-1) : focusColumn(-1)
  else if (k === "KeyL") shift ? moveColumn(1) : focusColumn(1)
  else if (k === "KeyJ") ctrl ? focusWorkspace(state.activeWorkspace + 1) : focusWindow(1)
  else if (k === "KeyK") ctrl ? focusWorkspace(state.activeWorkspace - 1) : focusWindow(-1)
  else if (/^Digit[1-9]$/.test(k)) focusWorkspace(Number(k.slice(5)) - 1)
  else if (k === "KeyR") cycleWidth(state.desktop.layout.columnWidths.length)
  else if (k === "Enter") openTerminal()
  else if (k === "KeyQ") closeWindow()
  else if (k === "KeyD") state.surfaces.launcher = !state.surfaces.launcher
  else if (k === "KeyT" && shift) {
    // applyPreset keeps the current look's edits as a draft and restores them on the way back.
    if (!PRESETS.length) return true
    const i = PRESETS.findIndex((p) => p.name === state.basePreset)
    applyPreset(PRESETS[(i + 1) % PRESETS.length]!.name)
  } else return false
  return true
}

export function useSceneKeys() {
  const on = (e: KeyboardEvent) => {
    if (handleKey(e)) e.preventDefault()
  }
  onMounted(() => window.addEventListener("keydown", on))
  onBeforeUnmount(() => window.removeEventListener("keydown", on))
}
