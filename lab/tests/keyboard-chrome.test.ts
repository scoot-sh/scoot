// The look picker holds the keys while it is open, except where the lab's
// own chrome needs them (src/keyboard.ts): a surface's options take every
// key, and Tab, Enter and Space in the header, the editor or the key hints
// move focus and press the focused control.
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { handleKey } from "../src/keyboard"
import { openPicker, cancelPicker } from "../src/scene/picker/control"
import { state } from "../src/state"

/** A target that is inside the elements `inside` names (by selector), as Element.closest sees it. */
const target = (...inside: string[]) => ({ closest: (sel: string) => (sel.split(",").some((s) => inside.includes(s.trim())) ? {} : null), tagName: "BUTTON" })
const key = (k: string, t: unknown, mods: Partial<KeyboardEvent> = {}) =>
  ({ key: k, code: k === "Tab" ? "Tab" : `Key${k.toUpperCase()}`, altKey: false, shiftKey: false, ctrlKey: false, metaKey: false, target: t, ...mods }) as unknown as KeyboardEvent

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
