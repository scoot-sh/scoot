// The Look tab's "Edit license" button (editLicense): it scrolls the
// license field into view and focuses it, and a pointer double-click keeps
// it there. The first click scrolls the panel, so the second press lands on
// whatever slid under the pointer; that press is the double-click's, not a
// press of its own, and must neither drop the field's focus nor reach what
// is now under it. Any other press goes through. The window is a real
// EventTarget (Node has one, though with no tree to propagate through): an
// event the guard on it stops (stopImmediatePropagation sets cancelBubble)
// never reaches the page below.
// look-panel-license.test.ts mounts the real panel.
import { afterEach, describe, expect, it } from "vitest"
import { DOUBLE_CLICK_MS, DOUBLE_CLICK_PX, editLicense, focusLicenseField } from "../src/editor/license-field"

function fakeRoot(withField = true) {
  const calls: string[] = []
  const field = {
    scrollIntoView: (o?: ScrollIntoViewOptions) => void calls.push(`scroll:${o?.block ?? ""}`),
    focus: (o?: FocusOptions) => void calls.push(`focus:${o?.preventScroll ? "still" : "scroll"}`),
  }
  const root = { querySelector: (sel: string) => (withField && sel === '[aria-label="license"]' ? field : null) }
  return { root: root as unknown as ParentNode, calls }
}

const PRESS = ["pointerdown", "mousedown", "pointerup", "mouseup", "click", "dblclick"] as const
type At = { x: number; y: number; t: number }

/** A window and what of each press reached the page. */
function fakeWindow() {
  const win = new EventTarget()
  const reached: string[] = []
  const prevented: string[] = []
  /** One event as the browser dispatches it. */
  function fire(type: string, at: At, detail: number) {
    const e = new Event(type, { cancelable: true })
    Object.defineProperties(e, { clientX: { value: at.x }, clientY: { value: at.y }, detail: { value: detail }, timeStamp: { value: at.t } })
    win.dispatchEvent(e)
    if (!e.cancelBubble) reached.push(type)
    if (e.defaultPrevented) prevented.push(type)
  }
  /** A whole pointer press: its events in the browser's order. */
  function press(at: At, detail: number) {
    for (const type of PRESS.slice(0, 5)) fire(type, at, detail)
    if (detail === 2) fire("dblclick", at, detail)
  }
  return { win: win as unknown as Window, reached, prevented, fire, press }
}

/** The button's click: a pointer click at `at`, or a keyboard one (detail 0, at 0,0). */
function click(win: Window, at: At, detail = 1) {
  return { view: win, detail, clientX: at.x, clientY: at.y, timeStamp: at.t } as unknown as MouseEvent
}

const first: At = { x: 200, y: 400, t: 1000 }
const soon = (dx = 0, dy = 0, dt = 180): At => ({ x: first.x + dx, y: first.y + dy, t: first.t + dt })

let w = fakeWindow()
afterEach(() => {
  // Disarm whatever a test left armed: an unrelated press goes through.
  w.press({ x: -999, y: -999, t: 1e9 }, 1)
  w = fakeWindow()
})

describe("the Edit license button", () => {
  it("scrolls the license field into view and focuses it", () => {
    const { root, calls } = fakeRoot()
    expect(editLicense(root, click(w.win, first))).toBe(true)
    expect(calls).toEqual(["scroll:center", "focus:still"])
  })

  it("does nothing, and says so, when there is no license field or no panel", () => {
    const { root, calls } = fakeRoot(false)
    expect(editLicense(root, click(w.win, first))).toBe(false)
    expect(editLicense(null, click(w.win, first))).toBe(false)
    expect(calls).toEqual([])
    // Nothing moved, so nothing to guard: the next press goes through.
    w.press(soon(), 2)
    expect(w.reached).toEqual([...PRESS])
  })

  it("swallows the second press of a double-click, so the field keeps its focus and nothing under the pointer is pressed", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    w.press(soon(), 2)
    expect(w.reached).toEqual([])
    // Its default (moving focus to what is under the pointer) is prevented too.
    expect(w.prevented).toEqual([...PRESS])
  })

  it("swallows the second press within the double-click distance and interval, at their edges", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    w.press(soon(DOUBLE_CLICK_PX, -DOUBLE_CLICK_PX, DOUBLE_CLICK_MS), 2)
    expect(w.reached).toEqual([])
  })

  it("lets the press after the double-click through", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    w.press(soon(), 2)
    w.press(soon(0, 0, 400), 1)
    expect(w.reached).toEqual(PRESS.slice(0, 5))
  })

  it("lets a press too far from the click through, and disarms", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    w.press(soon(DOUBLE_CLICK_PX + 1, 0), 1)
    expect(w.reached).toEqual(PRESS.slice(0, 5))
    // Disarmed: a press back on the spot goes through too.
    w.press(soon(0, 0, 200), 1)
    expect(w.reached).toHaveLength(10)
  })

  it("lets a press after the double-click interval through", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    w.press(soon(0, 0, DOUBLE_CLICK_MS + 1), 1)
    expect(w.reached).toEqual(PRESS.slice(0, 5))
  })

  it("arms nothing when activated from the keyboard", () => {
    const { root, calls } = fakeRoot()
    editLicense(root, click(w.win, { x: 0, y: 0, t: 1000 }, 0))
    expect(calls).toEqual(["scroll:center", "focus:still"])
    // A press right away at the same spot is the user's own.
    w.press({ x: 0, y: 0, t: 1100 }, 1)
    expect(w.reached).toEqual(PRESS.slice(0, 5))
  })

  it("lets a keyboard click through while it waits for the second press", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    // Enter on a focused button: a click with no press before it.
    w.fire("click", { x: 0, y: 0, t: 1050 }, 0)
    expect(w.reached).toEqual(["click"])
  })

  it("lets a keyboard click through after a swallowed second press that sent no dblclick", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    w.press(soon(), 1)
    expect(w.reached).toEqual([])
    w.fire("click", { x: 0, y: 0, t: 1300 }, 0)
    expect(w.reached).toEqual(["click"])
  })

  it("guards only the latest click's double-click when clicked again", () => {
    const { root } = fakeRoot()
    editLicense(root, click(w.win, first))
    const later: At = { x: 600, y: 100, t: 5000 }
    editLicense(root, click(w.win, later))
    // At the first click's spot: not this double-click.
    w.press({ ...first, t: 5100 }, 2)
    expect(w.reached).toHaveLength(6)
    editLicense(root, click(w.win, later))
    w.press({ ...later, t: 5200 }, 2)
    expect(w.reached).toHaveLength(6)
  })
})

describe("focusLicenseField", () => {
  it("brings the field into view and focuses it without a second scroll", () => {
    const { root, calls } = fakeRoot()
    expect(focusLicenseField(root)).toBe(true)
    expect(calls).toEqual(["scroll:center", "focus:still"])
  })
})
