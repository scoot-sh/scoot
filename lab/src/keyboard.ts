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
 * The lab's own chrome (`data-lab-chrome`: the header, the editor and the
 * key hints) keeps the keys a page gives its controls, even while the look
 * picker holds the others:
 *
 * - every key the focused control handles itself (chromeTakes: an open
 *   menu's arrows, letters and Escape, a tab's or a radio's arrows, ...) is
 *   the control's alone: it reaches neither the picker nor the desktop's
 *   Escape;
 * - Tab, Enter and Space do what they do on any page: Tab moves focus,
 *   and Enter and Space press the focused control.
 *
 * Any other key still drives the picker: its arrows work from a plain
 * button (its own toggle keeps focus once pressed), and on the desktop
 * every key stays the picker's. Text fields keep every key anywhere
 * (inField).
 */
const CHROME_KEYS = new Set(["Tab", "Enter", " "])
const MOVE_KEYS = new Set(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"])
const PAGE_KEYS = new Set(["PageUp", "PageDown"])
const LISTS = "[role='listbox'], [role='menu'], [role='menubar'], [role='tree'], [role='grid']"

/**
 * Whether a focused control takes this key itself, by its role (ui-sdk's
 * controls are buttons with ARIA roles; a native select by its tag). Never
 * a key with Alt, Ctrl or Meta: those are the desktop's binds (Alt stands
 * in for Super) and the picker's Ctrl+h/j/k/l.
 *
 * - In an open list or menu (focus on its option or item), and on an open
 *   Select's trigger: the arrows, Home, End, Page Up and Down, letters
 *   (typeahead) and Escape (which closes the menu).
 * - A closed Select's trigger: ArrowUp, ArrowDown, Home and End (they open
 *   it) and letters (they pick an item).
 * - A native select: the arrows, Home, End, Page Up and Down and letters.
 * - A tab or a radio: the arrows, Home and End (they move along the group).
 * - A slider or a spin button: those and Page Up and Down.
 * - A focusable region (a scrolling code block): the arrows, Home, End,
 *   Page Up and Down (they scroll it).
 *
 * Buttons, switches and checkboxes take only Enter and Space.
 */
export function chromeTakes(el: Element, e: Pick<KeyboardEvent, "key" | "altKey" | "ctrlKey" | "metaKey">): boolean {
  if (e.altKey || e.ctrlKey || e.metaKey) return false
  const k = e.key
  const move = MOVE_KEYS.has(k)
  const scroll = move || PAGE_KEYS.has(k)
  const typed = k.length === 1 && k !== " "
  const role = el.getAttribute("role")
  if (el.closest(LISTS) || (role === "combobox" && el.getAttribute("aria-expanded") === "true")) return scroll || typed || k === "Escape"
  if (role === "combobox") return k === "ArrowUp" || k === "ArrowDown" || k === "Home" || k === "End" || typed
  if (el.tagName === "SELECT") return scroll || typed
  if (role === "tab" || role === "radio") return move
  if (role === "slider" || role === "spinbutton") return scroll
  if (role === "region" && (el as HTMLElement).tabIndex >= 0) return scroll
  return false
}

const inChrome = (e: KeyboardEvent): Element | null => {
  const el = targetEl(e)
  return el?.closest("[data-lab-chrome]") ? el : null
}

export function handleKey(e: KeyboardEvent): boolean {
  if (ownKeys(e)) return false
  const chrome = inChrome(e)
  if (chrome && chromeTakes(chrome, e)) return false
  const chromeKey = !!chrome && CHROME_KEYS.has(e.key)
  if (!inField(e) && !chromeKey && pickerKey(e)) return true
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
