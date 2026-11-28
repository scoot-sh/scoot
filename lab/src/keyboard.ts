// In-page keyboard for the scene. The browser keeps Super for itself, so Alt
// stands in for scoot's Mod key, with scoot's default grammar
// (site/src/content/docs/scoot/keybindings.md): Mod+h/l focus column,
// Mod+j/k focus window, Mod+Shift+h/l move column, Mod+1..9 workspace,
// Mod+Ctrl+j/k workspace down/up, Mod+r cycle width, Mod+Return terminal,
// Mod+q close, Mod+Shift+t next look (edits are kept per look), Mod+Escape
// lock (the desktop profile's bind). Lab extras: Mod+d and Mod+Space
// launcher (Spotlight's chord); Escape closes the launcher, popup and lock.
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

// Shown with ⌘ for Super: on a Mac keyboard Super is the Command key, so
// the hints read like macOS shortcuts (the lab itself listens for Alt,
// since the browser keeps Super). ⌘ Space opens the launcher, as Spotlight.
export const KEYMAP: [string, string][] = [
  ["⌘ Space", "launcher"],
  ["⌘ h / l", "focus column"],
  ["⌘ j / k", "focus window"],
  ["⌘ ⇧ h / l", "move column"],
  ["⌘ 1–9", "workspace"],
  ["⌘ r", "cycle width"],
  ["⌘ ↵", "terminal"],
  ["⌘ q", "close"],
  ["⌘ d", "launcher"],
  ["⌘ ⇧ t", "next look"],
  ["⌘ Esc", "lock"],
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
  else if (k === "KeyD" || k === "Space") state.surfaces.launcher = !state.surfaces.launcher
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
