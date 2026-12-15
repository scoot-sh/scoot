// @vitest-environment vue-client
// The real Look tab (LookPanel.vue, its TokenFields and their ui-sdk
// controls) mounted, and its "Edit license" button pressed: it must find
// the license field the panel draws and focus it. A change that renames
// the field's control, moves the field out of the panel or loses the
// button's root fails here. The lab's tests run without a DOM, so the panel
// mounts through a custom renderer over a minimal fake DOM, as
// user-picker-component.test.ts does; the `vue-client` environment
// (tests/vue-client-env.ts) compiles the SFCs for the client, so their
// templates really render.
import { setMaxListeners } from "node:events"
import { beforeAll, describe, expect, it } from "vitest"
import { createRenderer, nextTick, type App } from "vue"

let focused: El | null = null
/** The document the fake elements belong to: events go nowhere, focus is `focused`. */
const doc = Object.defineProperty(new EventTarget(), "activeElement", { get: () => focused })
// Each ui-sdk text field listens on its document for form resets: a whole panel's worth.
setMaxListeners(Infinity, doc)

class El {
  children: El[] = []
  parent: El | null = null
  props: Record<string, unknown> = {}
  text = ""
  calls: string[] = []
  constructor(readonly tag: string) {}
  /** Not a plain object to Vue, as a real element is not: a template ref holds it as is, never in a reactive proxy. */
  get [Symbol.toStringTag]() {
    return "HTMLElement"
  }
  #value = ""
  /** An accessor, as on HTMLInputElement: ui-sdk's text field wraps it to watch writes. */
  get value() {
    return this.#value
  }
  set value(v: string) {
    this.#value = v
  }
  /** `[name="value"]` selectors, the form focusLicenseField asks with; anything else matches nothing. */
  querySelector(sel: string): El | null {
    const m = /^\[([\w-]+)="([^"]*)"\]$/.exec(sel)
    if (!m) return null
    for (const c of this.children) {
      if (c.props[m[1]!] === m[2]) return c
      const deeper = c.querySelector(sel)
      if (deeper) return deeper
    }
    return null
  }
  scrollIntoView(o?: ScrollIntoViewOptions) {
    this.calls.push(`scroll:${o?.block ?? ""}`)
  }
  focus(o?: FocusOptions) {
    this.calls.push(`focus:${o?.preventScroll ? "still" : "scroll"}`)
    focused = this
  }
  blur() {
    if (focused === this) focused = null
  }
  get textContent(): string {
    return this.text + this.children.map((c) => c.textContent).join("")
  }
  addEventListener() {}
  removeEventListener() {}
  dispatchEvent() {
    return true
  }
  // What ui-sdk's controls read from their element as they bind.
  readonly ownerDocument = doc
  readonly style = { setProperty() {}, removeProperty() {}, getPropertyValue: () => "" }
  selected = false
  selectedIndex = -1
  /** A <select>'s options, which `v-model` walks. */
  get options(): El[] {
    return all(this, (e) => e.tag === "option")
  }
  readonly form = null
  readonly labels = []
  get id() {
    return String(this.props.id ?? "")
  }
  get isConnected() {
    let n: El = this
    while (n.parent) n = n.parent
    return n.tag === "root"
  }
  contains(other: El | null): boolean {
    for (let n = other; n; n = n.parent) if (n === this) return true
    return false
  }
  getRootNode() {
    return doc
  }
  matches() {
    return false
  }
  closest() {
    return null
  }
  getBoundingClientRect() {
    return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: 0, width: 0, height: 0 }
  }
  hasAttribute(k: string) {
    return k in this.props && this.props[k] !== false && this.props[k] != null
  }
  toggleAttribute(k: string, force?: boolean) {
    const on = force ?? !this.hasAttribute(k)
    if (on) this.props[k] = ""
    else delete this.props[k]
    return on
  }
  setAttribute(k: string, v: string) {
    this.props[k] = v
  }
  removeAttribute(k: string) {
    delete this.props[k]
  }
  getAttribute(k: string) {
    const v = this.props[k]
    return v === undefined || v === null ? null : String(v)
  }
}

const { createApp } = createRenderer<El, El>({
  createElement: (tag) => new El(tag),
  createText: (text) => Object.assign(new El("#text"), { text }),
  createComment: () => new El("#comment"),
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
  remove: (child) => void child.parent?.children.splice(child.parent.children.indexOf(child), 1),
  parentNode: (n) => n.parent,
  nextSibling: (n) => n.parent?.children[n.parent.children.indexOf(n) + 1] ?? null,
  patchProp: (el, key, _prev, next) => void (el.props[key] = next),
})

function all(n: El, match: (e: El) => boolean, out: El[] = []): El[] {
  if (match(n)) out.push(n)
  for (const c of n.children) all(c, match, out)
  return out
}
const editLicenseButton = (root: El) => all(root, (e) => e.tag === "button" && e.textContent === "Edit license")[0] ?? null

const saved = new Map<string, string>()
let design: typeof import("../src/design")
let LookPanel: typeof import("../src/editor/LookPanel.vue").default
beforeAll(async () => {
  const g = globalThis as Record<string, unknown>
  g.localStorage ??= {
    getItem: (k: string) => saved.get(k) ?? null,
    setItem: (k: string, v: string) => void saved.set(k, v),
    removeItem: (k: string) => void saved.delete(k),
  }
  // agent.ts publishes itself on `window`.
  g.window ??= globalThis
  design = await import("../src/design")
  LookPanel = (await import("../src/editor/LookPanel.vue")).default
})

function mount(): { root: El; app: App<El> } {
  const root = new El("root")
  const app = createApp(LookPanel)
  app.mount(root)
  return { root, app }
}

describe("the Look tab's Edit license button, in the real panel", () => {
  it("premise: the panel's license field is the real TokenField control, named by its path", () => {
    const { root, app } = mount()
    const field = root.querySelector('[aria-label="license"]')
    expect(field?.tag).toBe("input")
    app.unmount()
  })

  it("shows no Edit license button while no license was kept", () => {
    const { root, app } = mount()
    expect(editLicenseButton(root)).toBeNull()
    app.unmount()
  })

  let pictures = 0
  /** The panel with a kept license: a license typed, then a new picture, so the note offers to edit it. */
  async function withKeptLicense() {
    const m = mount()
    const license = `CC-BY-${++pictures}.0`
    expect(design.setLookToken("license", license, "a")).toBeNull()
    expect(design.setLookToken("wallpaper.image", `picture-${pictures}.png`, "a")).toBeNull()
    await nextTick()
    const button = editLicenseButton(m.root)
    expect(button).not.toBeNull()
    const field = m.root.querySelector('[aria-label="license"]')!
    expect(field.props.value).toBe(license)
    focused = null
    return { ...m, field, press: button!.props.onClick as (e: MouseEvent) => void }
  }

  it("finds the panel's license field and focuses it when activated from the keyboard", async () => {
    const { app, field, press } = await withKeptLicense()
    press({ detail: 0, clientX: 0, clientY: 0, timeStamp: 0, view: new EventTarget() } as unknown as MouseEvent)
    expect(field.calls).toEqual(["scroll:center", "focus:still"])
    expect(focused === field).toBe(true)
    app.unmount()
  })

  it("keeps the license field focused through a double-click: the second press reaches nothing", async () => {
    const { app, field, press } = await withKeptLicense()
    const win = new EventTarget()
    const reached: string[] = []
    press({ detail: 1, clientX: 300, clientY: 500, timeStamp: 1000, view: win } as unknown as MouseEvent)
    expect(focused === field).toBe(true)
    for (const type of ["pointerdown", "mousedown", "pointerup", "mouseup", "click", "dblclick"]) {
      const e = new Event(type, { cancelable: true })
      Object.defineProperties(e, { clientX: { value: 301 }, clientY: { value: 500 }, detail: { value: 2 }, timeStamp: { value: 1200 } })
      win.dispatchEvent(e)
      // Not stopped at the window: it reaches the label under the pointer, which takes the focus.
      if (!e.cancelBubble) {
        reached.push(type)
        if (type === "mousedown") focused = null
      }
    }
    expect(reached).toEqual([])
    expect(focused === field).toBe(true)
    app.unmount()
  })
})
