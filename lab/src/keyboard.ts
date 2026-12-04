// In-page keyboard for the scene. The browser keeps Super for itself, so Alt
// stands in for scoot's Mod key, with scoot's default grammar
// (site/src/content/docs/scoot/keybindings.md): Mod+h/l focus column,
// Mod+j/k focus window, Mod+Shift+h/l move column, Mod+1..9 workspace,
// Mod+Ctrl+j/k workspace down/up, Mod+r cycle width, Mod+Return terminal,
// Mod+q close, Mod+Shift+t next look (edits are kept per look), Mod+Escape
// lock (the desktop profile's bind), Mod+d launcher (the desktop profile's
// bind, site/src/content/docs/desktop/keys.md). Escape closes the launcher,
// popup and lock. Mod+Shift+p opens the look picker (scene/picker/,
// scoot's default bind for `scoot look pick`), which takes the keys while
// it is open.
import { onBeforeUnmount, onMounted } from "vue"
import { openPicker, pickerKey } from "./scene/picker/control"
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
// since the browser keeps Super). The launcher is Super+d, scoot's own
// bind; Super+Space is scoot's toggle-floating-focus, so the lab leaves it.
export const KEYMAP: [string, string][] = [
  ["⌘ h / l", "focus column"],
  ["⌘ j / k", "focus window"],
  ["⌘ ⇧ h / l", "move column"],
  ["⌘ 1–9", "workspace"],
  ["⌘ r", "cycle width"],
  ["⌘ ↵", "terminal"],
  ["⌘ q", "close"],
  ["⌘ d", "launcher"],
  ["⌘ ⇧ t", "next look"],
  ["⌘ ⇧ p", "look picker"],
  ["⌘ Esc", "lock"],
]

function inField(e: KeyboardEvent) {
  const el = e.target as HTMLElement | null
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)
}

const targetEl = (e: KeyboardEvent): Element | null => {
  const el = e.target as Element | null
  return el && typeof el.closest === "function" ? el : null
}

/**
 * A surface's options (options/, `data-own-keys`) take every key: Escape
 * closing one of their menus must not also close the surface they set,
 * and the look picker must not take the keys of its own options.
 */
const ownKeys = (e: KeyboardEvent) => !!targetEl(e)?.closest("[data-own-keys]")

/**
 * Tab, Enter and Space on the lab's own chrome (`data-lab-chrome`: the
 * header, the editor and the key hints) do what they do on any page, even
 * while the look picker holds the other keys: Tab moves focus, and Enter
 * and Space press the focused control. The picker's arrows still work from
 * there (a toggle just pressed keeps focus), and on the desktop every key
 * stays the picker's.
 */
const CHROME_KEYS = new Set(["Tab", "Enter", " "])
const chromeKey = (e: KeyboardEvent) => CHROME_KEYS.has(e.key) && !!targetEl(e)?.closest("[data-lab-chrome]")

export function handleKey(e: KeyboardEvent): boolean {
  if (ownKeys(e)) return false
  if (!inField(e) && !chromeKey(e) && pickerKey(e)) return true
  if (e.key === "Escape" && e.altKey && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
    state.surfaces.lock = !state.surfaces.lock
    return true
  }
  if (e.key === "Escape") {
    // The greeter covers everything else, so it takes Escape first, one level
    // at a time (ux-brief §1.7, §1.11): the power confirm, then the session
    // popup, then the greeter itself.
    if (state.surfaces.greeter) {
      if (state.greet.confirm) state.greet.confirm = null
      else if (state.greet.sessionOpen) state.greet.sessionOpen = false
      else state.surfaces.greeter = false
    } else if (state.surfaces.launcher) state.surfaces.launcher = false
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
  else if (k === "KeyP" && shift) openPicker()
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
