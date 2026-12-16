// @vitest-environment vue-client
// The Scene schema card (RefSchema.vue), mounted through a minimal renderer
// over plain objects (the lab's tests run without a DOM): what a folded
// entry shows, what opening it adds, and that no schema text is lost.
import { describe, expect, it, vi } from "vitest"
import { createRenderer, nextTick, type Component } from "vue"
import RefSchema from "../src/editor/reference/RefSchema.vue"
import SchemaEntry from "../src/editor/reference/SchemaEntry.vue"
import { LEAD_MAX } from "../src/editor/reference/format"
import schema from "../src/wallpaper/scene.schema.json"

vi.mock("../src/agent", async () => ({ lab: { wallpaperSchema: () => schema } }))
vi.mock("../src/editor/reference/CopyJson.vue", () => ({ default: { render: () => null } }))

type Node = { tag: string; children: Node[]; parent: Node | null; text: string; props: Record<string, unknown> }
const node = (tag: string, text = ""): Node => ({ tag, children: [], parent: null, text, props: {} })
const { createApp } = createRenderer<Node, Node>({
  createElement: (tag) => node(tag),
  createText: (text) => node("#text", text),
  createComment: () => node("#comment"),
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

const all = (n: Node, hit: (n: Node) => boolean): Node[] => [...(hit(n) ? [n] : []), ...n.children.flatMap((c) => all(c, hit))]
/** What a screen reader gets: no hidden or aria-hidden text. */
const read = (n: Node): string => (n.props.hidden || n.props["aria-hidden"] === "true" ? "" : n.text + n.children.map(read).join(""))
const buttons = (n: Node) => all(n, (x) => x.tag === "button")
const press = async (b: Node, event = "onClick") => {
  ;(b.props[event] as () => void)()
  await nextTick()
}
function mount(c: Component, props?: Record<string, unknown>) {
  const root = node("root")
  const app = createApp(c, props)
  app.mount(root)
  return { root, unmount: () => app.unmount() }
}

const LONG = `The first sentence. ${"More about it. ".repeat(20)}The end.`

describe("a schema entry", () => {
  it("shows a short text whole, with nothing to press", () => {
    const { root } = mount(SchemaEntry, { name: "short", text: "Fill the canvas. CPU: free." })
    expect(buttons(root)).toEqual([])
    expect(read(root)).toContain("Fill the canvas. CPU: free.")
  })

  it("shows a long text's first sentence, and the rest once pressed, and folds it again", async () => {
    const { root } = mount(SchemaEntry, { name: "long", kind: "object", text: LONG })
    const [b] = buttons(root)
    const rest = all(root, (n) => n.props.id === b!.props["aria-controls"])
    expect(rest).toHaveLength(1)
    expect(read(b!)).toMatch(/^long object/)
    expect(b!.props["aria-expanded"]).toBe(false)
    expect(read(root)).toContain("The first sentence.")
    expect(read(root)).not.toContain("More about it.")
    await press(b!)
    expect(b!.props["aria-expanded"]).toBe(true)
    expect(read(root)).toContain(LONG)
    await press(b!)
    expect(b!.props["aria-expanded"]).toBe(false)
    expect(read(root)).not.toContain("More about it.")
  })

  it("opens when find-in-page matches its folded text", async () => {
    const { root } = mount(SchemaEntry, { name: "found", text: LONG })
    const rest = all(root, (n) => n.props.hidden === "until-found")
    expect(rest).toHaveLength(1)
    await press(rest[0]!, "onBeforematch")
    expect(buttons(root)[0]!.props["aria-expanded"]).toBe(true)
    expect(read(root)).toContain(LONG)
  })

  it("is as it was left when the tab comes back", async () => {
    const first = mount(SchemaEntry, { name: "kept", text: LONG })
    await press(buttons(first.root)[0]!)
    first.unmount()
    expect(read(mount(SchemaEntry, { name: "kept", text: LONG }).root)).toContain(LONG)
  })
})

describe("the Scene schema card", () => {
  const entries = [
    { name: "The scene format", text: schema.description },
    ...Object.entries(schema.properties).map(([name, p]) => ({ name, text: p.description })),
    ...schema.properties.layers.items.oneOf.map((l) => ({ name: l.properties.type.const, text: l.description })),
  ]

  it("names each entry once, so no two open together", () => {
    expect(new Set(entries.map((e) => e.name)).size).toBe(entries.length)
  })

  it("folds every text longer than the limit and gives all of it once opened", async () => {
    const { root } = mount(RefSchema)
    const items = all(root, (n) => n.tag === "li")
    expect(items).toHaveLength(entries.length)
    for (const [i, { name, text }] of entries.entries()) {
      const b = buttons(items[i]!)
      expect(b.length, name).toBe(text.length > LEAD_MAX ? 1 : 0)
      const shown = all(items[i]!, (n) => n.props.class === "l-ref-p")[0]!
      expect(read(shown).length, name).toBeLessThanOrEqual(LEAD_MAX)
      if (b[0]) await press(b[0])
      expect(read(shown), name).toBe(text)
    }
    expect(items.filter((i) => buttons(i).length).length).toBeGreaterThan(0)
  })
})
