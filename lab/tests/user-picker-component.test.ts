// UserPicker.vue mounted and updated (not only rendered once): what it draws
// follows the typed-name hold (user-rows.ts useListHold, the twin of
// scootui's UserPicker), and unmounting it stops its web-font listener.
// The lab's tests run without a DOM, so the picker mounts through a
// minimal renderer over plain objects (its lifecycle and reactivity run;
// what it draws is read from the mode its template switches on), with a stub document whose canvas
// measures a line at a sixth of the one-em fit (a font narrower than
// UserPicker::set_users' first fit, as real glyphs are).
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest"
import { computed, createRenderer, defineComponent, h, nextTick, ref, shallowRef, ssrContextKey, type VNode } from "vue"
import UserPicker from "../src/scene/auth/UserPicker.vue"
import { provideAuthTheme } from "../src/scene/auth/theme"
import type { AuthUser } from "../src/scene/auth/types"
import { pickerList } from "../src/scene/auth/user-rows"
import { provideTheme, themeFor } from "../src/scene/theme"

type Node = { tag: string; children: Node[]; parent: Node | null; text?: string; props: Record<string, unknown> }
const node = (tag: string): Node => ({ tag, children: [], parent: null, props: {} })
const { createApp } = createRenderer<Node, Node>({
  createElement: node,
  createText: (text) => ({ ...node("#text"), text }),
  createComment: (text) => ({ ...node("#comment"), text }),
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

const marks = ["​", "‌"]
// Drawn alike at one em a character, apart in the stub's narrower font.
const alike: AuthUser[] = marks.flatMap((a) => marks.map((b) => ({ user: "​".repeat(8) + a + b, name: "Same" })))
const apart: AuthUser[] = [
  { user: "ada", name: "Ada" },
  { user: "sam", name: "Sam" },
]

const listeners = new Set<() => void>()
let ready!: () => void
const fonts = {
  ready: new Promise<void>((r) => (ready = r)),
  addEventListener: vi.fn((_type: string, fn: () => void) => listeners.add(fn)),
  removeEventListener: vi.fn((_type: string, fn: () => void) => listeners.delete(fn)),
}
const g = globalThis as Record<string, unknown>
const saved = { document: g.document, getComputedStyle: g.getComputedStyle }
beforeAll(() => {
  const ctx = { font: "", measureText: (line: string) => ({ width: [...line].length * 2 }) }
  g.document = { fonts, createElement: () => ({ getContext: () => ctx }) }
  g.getComputedStyle = () => ({ fontFamily: "sans-serif" })
})
afterAll(() => Object.assign(g, saved))

describe("UserPicker.vue mounted", () => {
  it("premise: the look-alike list draws alike at one em a character", () => {
    expect(pickerList(alike)).toBeNull()
  })

  it("draws the typed name or the list as the hold decides, and stops listening for fonts once unmounted", async () => {
    const users = shallowRef<AuthUser[]>(alike)
    const typed = ref("alice")
    const shown = ref(true)
    let picker: VNode | null = null
    const Kit = defineComponent(() => {
      provideAuthTheme(() => ({}))
      return () => (shown.value ? (picker = h(UserPicker, { users: users.value, selected: null, mode: "menu", typed: typed.value })) : null)
    })
    const Host = defineComponent(() => {
      const theme = themeFor("a")
      provideTheme(computed(() => theme.value!))
      return () => h(Kit)
    })
    const root = node("root")
    const app = createApp(Host)
    // The SFC compiles for SSR under vitest's node environment; this marks the render as client-side.
    app.provide(ssrContextKey, {})
    app.mount(root)
    // Vitest compiles the SFC for SSR only (no client render function), so this reads the mode the template draws from.
    const drawn = () => (picker?.component?.isUnmounted === false ? (picker.component as unknown as { setupState: { shownMode: string } }).setupState.shownMode : "none")

    // A list that draws alike at one em, with a name typed: typed, though the font tells the rows apart.
    expect(drawn()).toBe("typed")
    expect(listeners.size).toBe(1)
    // Clearing the field alone keeps it typed.
    typed.value = ""
    await nextTick()
    expect(drawn()).toBe("typed")
    // The next re-measure (the fonts are ready) lists the users.
    ready()
    await fonts.ready
    await nextTick()
    expect(drawn()).toBe("menu")
    // Typing alone never swaps it back.
    typed.value = "bob"
    await nextTick()
    expect(drawn()).toBe("menu")
    // A new list decides afresh: alike at one em with a name typed holds; apart lists.
    users.value = [...alike]
    await nextTick()
    expect(drawn()).toBe("typed")
    users.value = apart
    await nextTick()
    expect(drawn()).toBe("menu")
    // An empty list shows the typed name, whatever mode asks for.
    users.value = []
    await nextTick()
    expect(drawn()).toBe("typed")

    shown.value = false
    await nextTick()
    expect(drawn()).toBe("none")
    expect(listeners.size).toBe(0)
    expect(fonts.removeEventListener).toHaveBeenCalledWith("loadingdone", fonts.addEventListener.mock.calls[0]![1])
    app.unmount()
  })
})
