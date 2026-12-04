// The look picker holds the keys while it is open, except where the lab's
// own chrome needs them (src/keyboard.ts): a surface's options take every
// key; Tab, Enter and Space in the header, the editor or the key hints
// move focus and press the focused control; and a key a focused chrome
// control handles itself (a menu's, a tab's, a radio's, ...) is that
// control's alone.
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { chromeTakes, handleKey } from "../src/keyboard"
import { openPicker, cancelPicker } from "../src/scene/picker/control"
import { state } from "../src/state"

/** A target that is inside the elements `inside` names (by selector), as Element.closest sees it. */
const target = (...inside: string[]) => control({ inside })
/**
 * A focused element as handleKey reads it: its tag, role, attributes and
 * tabIndex, and the containers Element.closest finds it in (by selector).
 */
const control = (o: { role?: string; tag?: string; attrs?: Record<string, string>; tabIndex?: number; inside?: string[] }) => ({
  tagName: o.tag ?? "BUTTON",
  tabIndex: o.tabIndex ?? 0,
  getAttribute: (name: string) => (name === "role" ? (o.role ?? null) : (o.attrs?.[name] ?? null)),
  closest: (sel: string) => (sel.split(",").some((s) => (o.inside ?? []).includes(s.trim())) ? {} : null),
})
const CHROME = "[data-lab-chrome]"
const LISTBOX = "[role='listbox']"
const key = (k: string, t: unknown, mods: Partial<KeyboardEvent> = {}) =>
  ({ key: k, code: k === "Tab" ? "Tab" : k.length === 1 ? `Key${k.toUpperCase()}` : k, altKey: false, shiftKey: false, ctrlKey: false, metaKey: false, target: t, ...mods }) as unknown as KeyboardEvent

beforeEach(() => {
  state.surfaces.lock = false
  openPicker()
})
afterEach(() => cancelPicker())

describe("the look picker's keys and the lab's chrome", () => {
  it("takes Tab from the page and the desktop, moving its wallpaper", () => {
    const before = state.picker.wallpaper
    expect(handleKey(key("Tab", null))).toBe(true)
    expect(state.picker.wallpaper).not.toBe(before)
    // A header inside the desktop (the auth kit's sheet has one) is not the lab's chrome.
    expect(handleKey(key("Tab", target("header.top")))).toBe(true)
  })

  it("leaves Tab in the header and the editor to move focus", () => {
    const before = state.picker.wallpaper
    expect(handleKey(key("Tab", target("[data-lab-chrome]")))).toBe(false)
    expect(handleKey(key("Tab", target("[data-lab-chrome]"), { shiftKey: true }))).toBe(false)
    expect(state.picker.wallpaper).toBe(before)
  })

  it("leaves Enter and Space in the chrome to press the focused control", () => {
    const keep = state.surfaces.picker
    const filter = state.picker.query
    for (const k of ["Enter", " "]) expect(handleKey(key(k, target("[data-lab-chrome]"))), JSON.stringify(k)).toBe(false)
    expect(state.surfaces.picker).toBe(keep)
    expect(state.picker.query).toBe(filter)
  })

  it("keeps Enter and Space the picker's on the desktop", () => {
    expect(handleKey(key(" ", null))).toBe(true)
    expect(state.picker.query).toBe(" ")
    expect(handleKey(key("Escape", null))).toBe(true)
    expect(handleKey(key("Enter", null))).toBe(true)
    expect(state.surfaces.picker).toBe(false)
  })

  it("still takes the other keys from the header (a toggle just pressed)", () => {
    const before = state.picker.focus
    expect(handleKey(key("ArrowRight", target("[data-lab-chrome]")))).toBe(true)
    expect(state.picker.focus).not.toBe(before)
  })

  it("leaves every key in a surface's options to the control", () => {
    const t = target("[data-own-keys]", "[data-lab-chrome]")
    for (const k of ["Tab", "Enter", "ArrowDown", "Escape", "a"]) expect(handleKey(key(k, t)), k).toBe(false)
    expect(state.surfaces.picker).toBe(true)
  })

  it("lets Escape in a surface's options close a menu, not the surface", () => {
    state.surfaces.lock = true
    cancelPicker()
    expect(handleKey(key("Escape", target("[data-own-keys]")))).toBe(false)
    expect(state.surfaces.lock).toBe(true)
    // Outside the options, Escape still closes the lock.
    expect(handleKey(key("Escape", null))).toBe(true)
    expect(state.surfaces.lock).toBe(false)
  })
})

describe("keys a focused chrome control handles itself", () => {
  // An option of an open Select in the editor (ui-sdk moves focus onto it), e.g. the Scene tab's "Scene to load".
  const option = control({ role: "option", inside: [CHROME, LISTBOX] })
  const unchanged = () => ({ wallpaper: state.picker.wallpaper, focus: state.picker.focus, query: state.picker.query, open: state.surfaces.picker })

  it("keeps an open menu's arrows, letters and Escape from the picker", () => {
    const before = unchanged()
    for (const k of ["ArrowDown", "ArrowDown", "ArrowUp", "Home", "End", "PageDown", "l", "L", "Escape"]) expect(handleKey(key(k, option)), k).toBe(false)
    expect(unchanged()).toEqual(before)
  })

  it("keeps an open Select's trigger's keys too", () => {
    const before = unchanged()
    const open = control({ role: "combobox", attrs: { "aria-expanded": "true" }, inside: [CHROME] })
    for (const k of ["ArrowDown", "s", "Escape"]) expect(handleKey(key(k, open)), k).toBe(false)
    expect(unchanged()).toEqual(before)
  })

  it("keeps a tab's and a radio's arrows, so ArrowRight on the editor tabs leaves the look alone", () => {
    const before = unchanged()
    for (const role of ["tab", "radio"]) for (const k of ["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown", "Home", "End"]) expect(handleKey(key(k, control({ role, inside: [CHROME] }))), `${role} ${k}`).toBe(false)
    expect(unchanged()).toEqual(before)
  })

  it("leaves Escape on a closed trigger, a tab or a radio to the picker", () => {
    state.picker.query = ""
    expect(handleKey(key("Escape", control({ role: "combobox", attrs: { "aria-expanded": "false" }, inside: [CHROME] })))).toBe(true)
    expect(state.surfaces.picker).toBe(false)
  })

  it("leaves Backspace in a menu to the picker's filter (the menu does nothing with it)", () => {
    state.picker.query = "ab"
    expect(handleKey(key("Backspace", option))).toBe(true)
    expect(state.picker.query).toBe("a")
  })

  it("still lets the arrows drive the picker from a plain button, such as its own toggle", () => {
    const before = state.picker.focus
    expect(handleKey(key("ArrowRight", control({ attrs: { "aria-pressed": "true" }, inside: [CHROME] })))).toBe(true)
    expect(state.picker.focus).not.toEqual(before)
  })

  it("changes nothing on the desktop: the picker's own list still takes every key", () => {
    const own = control({ role: "option", inside: [LISTBOX] })
    const before = state.picker.wallpaper
    expect(handleKey(key("ArrowDown", own))).toBe(true)
    expect(state.picker.wallpaper).not.toBe(before)
    expect(handleKey(key("l", own))).toBe(true)
    expect(state.picker.query).toBe("l")
    expect(handleKey(key("Escape", own))).toBe(true)
    expect(state.picker.query).toBe("")
  })

  it("leaves modified keys to the desktop and the picker", () => {
    const tab = control({ role: "tab", inside: [CHROME] })
    const before = state.picker.focus
    // Ctrl+l moves the picker, as natively.
    expect(handleKey(key("l", tab, { ctrlKey: true, code: "KeyL" }))).toBe(true)
    expect(state.picker.focus).not.toEqual(before)
    cancelPicker()
    // Alt+Escape still locks from an open menu.
    expect(handleKey(key("Escape", option, { altKey: true }))).toBe(true)
    expect(state.surfaces.lock).toBe(true)
  })

  it("keeps Escape in an editor menu from closing a surface, picker or not", () => {
    cancelPicker()
    state.surfaces.launcher = true
    expect(handleKey(key("Escape", option))).toBe(false)
    expect(state.surfaces.launcher).toBe(true)
    // From a plain button it still closes it.
    expect(handleKey(key("Escape", target(CHROME)))).toBe(true)
    expect(state.surfaces.launcher).toBe(false)
  })

  it("names the keys each kind of control takes", () => {
    const k = (key: string, mods: Partial<KeyboardEvent> = {}) => ({ key, altKey: false, ctrlKey: false, metaKey: false, ...mods })
    const el = (o: Parameters<typeof control>[0]) => control(o) as unknown as Element
    // A slider and a spin button also page.
    for (const role of ["slider", "spinbutton"]) {
      expect(chromeTakes(el({ role }), k("PageUp")), role).toBe(true)
      expect(chromeTakes(el({ role }), k("a")), role).toBe(false)
    }
    // A tab does not page or type.
    expect(chromeTakes(el({ role: "tab" }), k("PageDown"))).toBe(false)
    expect(chromeTakes(el({ role: "tab" }), k("a"))).toBe(false)
    // A closed trigger opens on ArrowDown and picks on a letter, but leaves ArrowLeft and Escape.
    const closed = el({ role: "combobox", attrs: { "aria-expanded": "false" } })
    expect(chromeTakes(closed, k("ArrowDown"))).toBe(true)
    expect(chromeTakes(closed, k("q"))).toBe(true)
    expect(chromeTakes(closed, k("ArrowLeft"))).toBe(false)
    expect(chromeTakes(closed, k("Escape"))).toBe(false)
    // A native select.
    expect(chromeTakes(el({ tag: "SELECT" }), k("ArrowDown"))).toBe(true)
    expect(chromeTakes(el({ tag: "SELECT" }), k("d"))).toBe(true)
    // A focusable code block scrolls; one out of the tab order is not focusable by key anyway.
    expect(chromeTakes(el({ role: "region", tabIndex: 0 }), k("ArrowDown"))).toBe(true)
    expect(chromeTakes(el({ role: "region", tabIndex: -1 }), k("ArrowDown"))).toBe(false)
    // Buttons and switches take none of these; Space is Enter's, not a letter.
    for (const role of [undefined, "switch", "checkbox"]) for (const key of ["ArrowDown", "Escape", "a", " "]) expect(chromeTakes(el({ role }), k(key)), `${role} ${key}`).toBe(false)
    expect(chromeTakes(el({ role: "option", inside: [LISTBOX] }), k(" "))).toBe(false)
    // Never with a modifier.
    for (const mods of [{ altKey: true }, { ctrlKey: true }, { metaKey: true }]) expect(chromeTakes(el({ role: "option", inside: [LISTBOX] }), k("ArrowDown", mods))).toBe(false)
  })
})
