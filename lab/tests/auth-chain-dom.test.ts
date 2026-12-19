// The auth focus chain's DOM wiring (scene/auth/chain.ts useFocusChain),
// mounted in a Vue component and driven by focus, attribute and key events:
// parking on a control that goes off (the focusout, the microtask that parks,
// the MutationObserver that gives focus back), unparking when focus leaves
// the screen, the parked screen's accessible name, keys that must not reach
// the lab's own shortcuts, a key in the user picker's open menu staying
// there and one on its closed row typing into the field, the
// browser window losing focus, and unmount. The lab's tests run without a DOM, so
// the component mounts through a custom renderer over a small fake DOM that
// models what the chain reads: focus and its focusout/focusin order, a
// focused button that goes disabled blurring to the body, an element that
// stops being focusable losing focus, bubbling key events, and attribute
// mutations delivered in a microtask.
import { afterAll, afterEach, beforeAll, describe, expect, it } from "vitest"
import { createRenderer, defineComponent, h, markRaw, nextTick, ref, shallowRef, ssrContextKey, type Ref } from "vue"
import { parkedLabel, useFocusChain } from "../src/scene/auth/chain"

type Listener = (e: FakeEvent) => void
interface FakeEvent {
  type: string
  target: El
  relatedTarget: El | null
  key: string
  shiftKey: boolean
  ctrlKey: boolean
  altKey: boolean
  metaKey: boolean
  defaultPrevented: boolean
  stopped: boolean
  preventDefault(): void
  stopPropagation(): void
}

const observers = new Set<FakeObserver>()
class FakeObserver {
  private target: El | null = null
  private filter: string[] = []
  private pending = false
  constructor(private fn: () => void) {}
  observe(target: El, opts: { attributeFilter?: string[] }) {
    this.target = target
    this.filter = opts.attributeFilter ?? []
    observers.add(this)
  }
  disconnect() {
    this.target = null
    observers.delete(this)
  }
  notify(on: El, name: string) {
    if (!this.target || !this.target.contains(on) || !this.filter.includes(name) || this.pending) return
    this.pending = true
    queueMicrotask(() => {
      this.pending = false
      if (this.target) this.fn()
    })
  }
}

class El {
  children: El[] = []
  parent: El | null = null
  attrs = new Map<string, string>()
  listeners = new Map<string, Set<Listener>>()
  style: Record<string, string> = {}
  text = ""
  constructor(public tagName: string) {
    // A real element is never made reactive (Vue skips host objects); nor is this one.
    markRaw(this)
  }
  get isConnected(): boolean {
    let n: El | null = this
    while (n) {
      if (n === doc.body) return true
      n = n.parent
    }
    return false
  }
  hasAttribute(n: string) {
    return this.attrs.has(n)
  }
  getAttribute(n: string) {
    return this.attrs.get(n) ?? null
  }
  setAttribute(n: string, v: string) {
    this.attrs.set(n, v)
    this.changed(n)
  }
  removeAttribute(n: string) {
    if (!this.attrs.delete(n)) return
    this.changed(n)
  }
  private changed(n: string) {
    for (const o of observers) o.notify(this, n)
    // Focus fixup: the focused element stopped being focusable.
    if (doc.activeElement === this && !this.focusable()) doc.blurTo(doc.body)
  }
  get disabled() {
    return this.attrs.has("disabled")
  }
  set disabled(on: boolean) {
    if (on) this.setAttribute("disabled", "")
    else this.removeAttribute("disabled")
  }
  get tabIndex() {
    const t = this.attrs.get("tabindex")
    return t !== undefined ? Number(t) : this.tagName === "BUTTON" ? 0 : -1
  }
  set tabIndex(v: number) {
    this.setAttribute("tabindex", String(v))
  }
  get offsetParent(): El | null {
    return this.isConnected ? this.parent : null
  }
  focusable() {
    return this.isConnected && !this.disabled && (this.tagName === "BUTTON" || this.attrs.has("tabindex"))
  }
  contains(o: El | null): boolean {
    for (let n = o; n; n = n.parent) if (n === this) return true
    return false
  }
  private all(): El[] {
    return this.children.flatMap((c) => [c, ...c.all()])
  }
  querySelectorAll(sel: string): El[] {
    const attr = /^\[([\w-]+)\]$/.exec(sel)![1]!
    return this.all().filter((e) => e.attrs.has(attr))
  }
  closest(sel: string): El | null {
    const attr = /^\[([\w-]+)\]$/.exec(sel)![1]!
    for (let n: El | null = this; n; n = n.parent) if (n.attrs.has(attr)) return n
    return null
  }
  querySelector(sel: string): El | null {
    return this.querySelectorAll(sel)[0] ?? null
  }
  compareDocumentPosition(o: El): number {
    const order = doc.body.all()
    return order.indexOf(o) > order.indexOf(this) ? 4 : 2
  }
  addEventListener(type: string, fn: Listener) {
    if (!this.listeners.has(type)) this.listeners.set(type, new Set())
    this.listeners.get(type)!.add(fn)
  }
  removeEventListener(type: string, fn: Listener) {
    this.listeners.get(type)?.delete(fn)
  }
  dispatch(e: FakeEvent) {
    for (let n: El | null = this; n && !e.stopped; n = n.parent) for (const fn of [...(n.listeners.get(e.type) ?? [])]) fn(e)
  }
  focus() {
    if (!this.focusable() || doc.activeElement === this) return
    doc.moveFocus(this)
  }
}

function event(type: string, target: El, over: Partial<FakeEvent> = {}): FakeEvent {
  const e: FakeEvent = {
    type,
    target,
    relatedTarget: null,
    key: "",
    shiftKey: false,
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    defaultPrevented: false,
    stopped: false,
    preventDefault: () => void (e.defaultPrevented = true),
    stopPropagation: () => void (e.stopped = true),
    ...over,
  }
  return e
}

const doc = {
  body: new El("BODY"),
  activeElement: null as El | null,
  /** The browser window has focus (document.hasFocus()). */
  windowFocused: true,
  hasFocus() {
    return this.windowFocused
  },
  moveFocus(to: El) {
    const from = this.activeElement
    if (from && from !== this.body) from.dispatch(event("focusout", from, { relatedTarget: to }))
    this.activeElement = to
    to.dispatch(event("focusin", to, { relatedTarget: from === this.body ? null : from }))
  },
  /** Focus goes to the body (a click on nothing focusable, a blur). */
  blurTo(body: El) {
    const from = this.activeElement
    this.activeElement = body
    if (from && from !== body) from.dispatch(event("focusout", from, { relatedTarget: null }))
  },
  /** The browser window loses focus (another app, DevTools): the focused element gets a focusout to nothing but stays the active element. */
  windowBlur() {
    this.windowFocused = false
    const at = this.activeElement
    if (at && at !== this.body) at.dispatch(event("focusout", at, { relatedTarget: null }))
  },
  /** The window gets focus back: the active element gets a focusin from nothing. */
  windowFocus() {
    this.windowFocused = true
    const at = this.activeElement
    if (at && at !== this.body) at.dispatch(event("focusin", at, { relatedTarget: null }))
  },
}
doc.activeElement = doc.body

// The renderer: Vue builds the screen out of fake elements.
const { createApp } = createRenderer<El, El>({
  createElement: (tag) => new El(tag.toUpperCase()),
  createText: (text) => Object.assign(new El("#text"), { text }),
  createComment: (text) => Object.assign(new El("#comment"), { text }),
  setText: (n, text) => void (n.text = text),
  setElementText: (n, text) => {
    n.children = []
    n.text = text
  },
  insert: (child, parent, anchor) => {
    child.parent = parent
    const i = anchor ? parent.children.indexOf(anchor) : -1
    if (i >= 0) parent.children.splice(i, 0, child)
    else parent.children.push(child)
  },
  remove: (child) => {
    const was = doc.activeElement && child.contains(doc.activeElement)
    child.parent?.children.splice(child.parent.children.indexOf(child), 1)
    child.parent = null
    if (was) doc.blurTo(doc.body)
  },
  parentNode: (n) => n.parent,
  nextSibling: (n) => n.parent?.children[n.parent.children.indexOf(n) + 1] ?? null,
  patchProp: (el, key, prev, next) => {
    if (/^on[A-Z]/.test(key)) {
      const type = key.slice(2).toLowerCase()
      if (prev) el.removeEventListener(type, prev as Listener)
      if (next) el.addEventListener(type, next as Listener)
    } else if (key === "disabled") el.disabled = !!next
    else if (next === null || next === undefined || next === false) el.removeAttribute(key)
    else el.setAttribute(key, next === true ? "" : String(next))
  },
})

const g = globalThis as Record<string, unknown>
const saved = { document: g.document, MutationObserver: g.MutationObserver }
beforeAll(() => {
  g.document = doc
  g.MutationObserver = FakeObserver
})
afterAll(() => Object.assign(g, saved))

/** The screen: the user picker, the field, then Suspend, Restart and Shut down; a lab button outside it; the lab's shortcut listener on the body. */
async function mountScreen(opts: { canType?: boolean } = {}) {
  const restartOn = ref(true)
  const fieldLive = ref(true)
  const canType = ref(opts.canType ?? true)
  const typed: number[] = []
  const shortcuts: string[] = []
  let backs = 0
  let root!: Ref<El | null>
  const Screen = defineComponent(() => {
    root = shallowRef<El | null>(null)
    const chain = useFocusChain(root as unknown as Ref<HTMLElement | null>, { typeIntoField: (n) => typed.push(n), canType: () => canType.value, backFromField: () => backs++ })
    return () =>
      h("div", { ref: root, class: "screen", onKeydown: chain.onKeydown }, [
        h("button", { "data-chain": "", "data-user-picker": "", "aria-label": "User Ada" }),
        h("div", { "data-field": "", "data-chain": fieldLive.value ? "" : undefined, tabindex: fieldLive.value ? 0 : -1, "aria-disabled": fieldLive.value ? undefined : "true" }),
        h("button", { "data-chain": "", "aria-label": "Suspend" }),
        h("button", { "data-chain": "", "aria-label": "Restart", disabled: !restartOn.value }),
        h("button", { "data-chain": "", "aria-label": "Shut down" }),
      ])
  })
  const host = new El("DIV")
  host.parent = doc.body
  doc.body.children = [host]
  const outside = new El("BUTTON")
  outside.setAttribute("aria-label", "Lab tab")
  outside.parent = doc.body
  doc.body.children.push(outside)
  const shortcut = (e: FakeEvent) => shortcuts.push(e.key)
  doc.body.addEventListener("keydown", shortcut)
  const app = createApp(Screen)
  app.provide(ssrContextKey, {})
  app.mount(host)
  // The chain attaches its focus listeners once the root's ref is set, after the first render.
  await nextTick()
  const el = root.value!
  const [picker, field, suspend, restart, shutdown] = el.children as [El, El, El, El, El]
  /** A key pressed where focus is, as the browser targets it. */
  const press = (key: string, over: Partial<FakeEvent> = {}) => {
    const at = doc.activeElement ?? doc.body
    const e = event("keydown", at, { key, ...over })
    at.dispatch(e)
    return e
  }
  const unmount = () => {
    app.unmount()
    doc.body.removeEventListener("keydown", shortcut)
  }
  return { el, picker, field, suspend, restart, shutdown, outside, restartOn, fieldLive, canType, typed, shortcuts, press, unmount, backs: () => backs }
}

/** Parks focus on Restart: it has focus and goes off. */
async function parkOnRestart(s: Awaited<ReturnType<typeof mountScreen>>) {
  s.restart.focus()
  s.restartOn.value = false
  await nextTick()
  await Promise.resolve()
  await Promise.resolve()
}

let current: Awaited<ReturnType<typeof mountScreen>> | null = null
const screen = async (opts?: { canType?: boolean }) => (current = await mountScreen(opts))
afterEach(() => {
  current?.unmount()
  current = null
  doc.activeElement = doc.body
  doc.windowFocused = true
})

describe("the auth focus chain, mounted", () => {
  it("premise: a focused button that goes off parks focus on the screen, which ignores every key but Tab", async () => {
    const s = await screen()
    await parkOnRestart(s)
    expect(doc.activeElement).toBe(s.el)
    for (const key of ["h", "Escape", "Enter"]) expect(s.press(key).stopped, key).toBe(true)
    expect(s.typed).toEqual([])
    expect(s.shortcuts).toEqual([])
    expect(doc.activeElement).toBe(s.el)
  })

  it("while parked, the screen is a group named for the control focus is held on", async () => {
    const s = await screen()
    expect(s.el.getAttribute("role")).toBeNull()
    await parkOnRestart(s)
    expect(s.el.getAttribute("role")).toBe("group")
    expect(s.el.getAttribute("aria-label")).toBe("Restart, unavailable")
  })

  it("Shift+Tab from the field goes back to who signs in, dropping the attempt; Tab and Shift+Tab elsewhere do not", async () => {
    const s = await screen()
    s.field.focus()
    s.press("Tab")
    expect(doc.activeElement).toBe(s.suspend)
    s.press("Tab", { shiftKey: true })
    expect(doc.activeElement).toBe(s.field)
    expect(s.backs()).toBe(0)
    s.press("Tab", { shiftKey: true })
    expect(doc.activeElement).toBe(s.picker)
    expect(s.backs()).toBe(1)
  })

  it("a parked label names the control, and does not repeat that it is unavailable", () => {
    expect(parkedLabel("Restart")).toBe("Restart, unavailable")
    expect(parkedLabel("Restart: Not available on this system")).toBe("Restart: Not available on this system")
    expect(parkedLabel("  ")).toBe("Unavailable control")
    expect(parkedLabel(null)).toBe("Unavailable control")
  })

  it("when the control comes back while the screen holds focus, focus returns to it and the screen is as before", async () => {
    const s = await screen()
    await parkOnRestart(s)
    s.restartOn.value = true
    await nextTick()
    await Promise.resolve()
    expect(doc.activeElement).toBe(s.restart)
    expect(s.el.hasAttribute("tabindex")).toBe(false)
    expect(s.el.style.outline ?? "").toBe("")
    expect(s.el.getAttribute("role")).toBeNull()
    expect(s.el.getAttribute("aria-label")).toBeNull()
    // Escape from the live control backs out to the field again.
    s.press("Escape")
    expect(doc.activeElement).toBe(s.field)
  })

  it("Tab from a parked screen walks on from the parked control and puts the screen back", async () => {
    const s = await screen()
    await parkOnRestart(s)
    s.press("Tab")
    expect(doc.activeElement).toBe(s.shutdown)
    expect(s.el.hasAttribute("tabindex")).toBe(false)
    expect(s.el.getAttribute("role")).toBeNull()
    s.press("Tab", { shiftKey: true })
    expect(doc.activeElement).toBe(s.suspend)
  })

  it("focus leaving the screen for the page unparks it: no stale parked control when focus comes back (the stale-park repro)", async () => {
    const s = await screen()
    await parkOnRestart(s)
    // Click outside: focus goes to the page body.
    doc.blurTo(doc.body)
    expect(s.el.hasAttribute("tabindex")).toBe(false)
    expect(s.el.style.outline ?? "").toBe("")
    expect(s.el.getAttribute("role")).toBeNull()
    expect(s.el.getAttribute("aria-label")).toBeNull()
    // Restart comes back: nothing takes focus from the page.
    s.restartOn.value = true
    await nextTick()
    await Promise.resolve()
    expect(doc.activeElement).toBe(doc.body)
    // A click on a blank spot of the screen does not focus it.
    s.el.focus()
    expect(doc.activeElement).not.toBe(s.el)
    // Clicking Restart then works as any live control: h types, Escape backs out.
    s.restart.focus()
    s.press("h")
    expect(s.typed).toEqual([1])
    s.restart.focus()
    s.press("Escape")
    expect(doc.activeElement).toBe(s.field)
  })

  it("focus leaving the screen for another lab control unparks it too", async () => {
    const s = await screen()
    await parkOnRestart(s)
    s.outside.focus()
    expect(doc.activeElement).toBe(s.outside)
    expect(s.el.hasAttribute("tabindex")).toBe(false)
    expect(s.el.getAttribute("role")).toBeNull()
    s.restartOn.value = true
    await nextTick()
    await Promise.resolve()
    expect(doc.activeElement).toBe(s.outside)
  })

  it("a screen that already had a tabindex keeps it after unparking", async () => {
    const s = await screen()
    s.el.setAttribute("tabindex", "0")
    await parkOnRestart(s)
    expect(s.el.getAttribute("tabindex")).toBe("0")
    doc.blurTo(doc.body)
    expect(s.el.getAttribute("tabindex")).toBe("0")
  })

  it("focus leaving the screen while nothing is parked changes nothing", async () => {
    const s = await screen()
    s.suspend.focus()
    doc.blurTo(doc.body)
    expect(s.el.hasAttribute("tabindex")).toBe(false)
    expect(s.el.getAttribute("role")).toBeNull()
  })

  it("a button that goes off after focus already moved on does not park", async () => {
    const s = await screen()
    s.restart.focus()
    s.restartOn.value = false
    await nextTick()
    // Before the parking microtask runs, something takes focus.
    s.shutdown.focus()
    await Promise.resolve()
    await Promise.resolve()
    expect(doc.activeElement).toBe(s.shutdown)
    expect(s.el.getAttribute("role")).toBeNull()
  })

  it("a printable key off the field types into it only when the field is live and the screen can type, and never reaches the lab's shortcuts", async () => {
    for (const fieldLive of [true, false])
      for (const canType of [true, false]) {
        const s = await mountScreen({ canType })
        s.fieldLive.value = fieldLive
        await nextTick()
        s.suspend.focus()
        const e = s.press("h")
        const types = fieldLive && canType
        expect(s.typed, `field live: ${fieldLive}, can type: ${canType}`).toEqual(types ? [1] : [])
        expect(s.shortcuts, `field live: ${fieldLive}, can type: ${canType}`).toEqual([])
        expect(e.stopped).toBe(true)
        expect(doc.activeElement).toBe(types ? s.field : s.suspend)
        s.unmount()
        doc.activeElement = doc.body
      }
  })

  it("a key in the user picker's open menu stays with the menu; on the closed row it types into the field", async () => {
    const s = await screen()
    s.picker.setAttribute("aria-expanded", "true")
    for (const key of ["7", "0", ".", "-", "h"]) {
      s.picker.focus()
      const e = s.press(key)
      expect(doc.activeElement, key).toBe(s.picker)
      expect(e.stopped, key).toBe(true)
    }
    expect(s.typed).toEqual([])
    expect(s.shortcuts).toEqual([])
    // Closed: a password typed on the row is never taken for a person.
    s.picker.setAttribute("aria-expanded", "false")
    s.picker.focus()
    s.press("h")
    expect(s.typed).toEqual([1])
    expect(doc.activeElement).toBe(s.field)
    s.typed.length = 0
    // The same digit on a power button still moves to the field and types.
    s.suspend.focus()
    s.press("7")
    expect(s.typed).toEqual([1])
    expect(doc.activeElement).toBe(s.field)
  })

  it("the browser window losing focus keeps the park: keys are still ignored when it comes back, and focus returns to the control", async () => {
    const s = await screen()
    await parkOnRestart(s)
    doc.windowBlur()
    expect(s.el.getAttribute("role")).toBe("group")
    expect(s.el.getAttribute("aria-label")).toBe("Restart, unavailable")
    doc.windowFocus()
    expect(doc.activeElement).toBe(s.el)
    expect(s.el.getAttribute("role")).toBe("group")
    for (const key of ["h", "7", "Escape"]) expect(s.press(key).stopped, key).toBe(true)
    expect(s.typed).toEqual([])
    expect(doc.activeElement).toBe(s.el)
    s.restartOn.value = true
    await nextTick()
    await Promise.resolve()
    expect(doc.activeElement).toBe(s.restart)
    expect(s.el.getAttribute("role")).toBeNull()
    expect(s.el.hasAttribute("tabindex")).toBe(false)
  })

  it("the control coming back while the window is away still gets focus back", async () => {
    const s = await screen()
    await parkOnRestart(s)
    doc.windowBlur()
    s.restartOn.value = true
    await nextTick()
    await Promise.resolve()
    expect(doc.activeElement).toBe(s.restart)
    expect(s.el.getAttribute("role")).toBeNull()
  })

  it("after a window round trip, focus leaving the screen for the page still unparks it", async () => {
    const s = await screen()
    await parkOnRestart(s)
    doc.windowBlur()
    doc.windowFocus()
    doc.blurTo(doc.body)
    expect(s.el.getAttribute("role")).toBeNull()
    expect(s.el.hasAttribute("tabindex")).toBe(false)
    s.restartOn.value = true
    await nextTick()
    await Promise.resolve()
    expect(doc.activeElement).toBe(doc.body)
  })

  it("a control coming back takes focus straight from the screen, never through the page body", async () => {
    const s = await screen()
    await parkOnRestart(s)
    const lost: (El | null)[] = []
    s.el.addEventListener("focusout", (e) => e.target === s.el && lost.push(e.relatedTarget))
    s.restartOn.value = true
    await nextTick()
    await Promise.resolve()
    expect(lost).toEqual([s.restart])
    expect(doc.activeElement).toBe(s.restart)
  })

  it("unmounting while parked stops watching the control", async () => {
    const s = await screen()
    await parkOnRestart(s)
    s.unmount()
    current = null
    expect(observers.size).toBe(0)
  })
})
