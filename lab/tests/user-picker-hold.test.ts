// The user picker's typed-name hold, the twin of scootui's UserPicker
// (set_users decides afresh; fit_login_lines holds a typed name; typing or
// clearing the field alone changes nothing), and its web-font listener.
import { describe, expect, it, vi } from "vitest"
import { effectScope, ref, type Ref } from "vue"
import { USER_NAME_MAX } from "../src/tokens/auth"
import { emWidth, fitLines, useListHold, userRows, watchFontLoads } from "../src/scene/auth/user-rows"

type User = { user: string; name: string }
const marks = ["​", "‌"]
// Four logins that differ only in invisibles past the cut, all named alike: their lines draw alike at the picker's width.
const alike: User[] = marks.flatMap((a) => marks.map((b) => ({ user: "​".repeat(8) + a + b, name: "Same" })))
const apart: User[] = [
  { user: "ada", name: "Ada" },
  { user: "sam", name: "Sam" },
]

/** A picker's inputs as its props and its measure give them: the list, the room a line fits in, the typed name. */
function picker(users: User[], typed = "", width = USER_NAME_MAX) {
  const list = ref(users) as Ref<User[]>
  const room = ref(width)
  const name = ref(typed)
  const scope = effectScope()
  const held = scope.run(() =>
    useListHold(
      () => list.value,
      () => fitLines(userRows(list.value), room.value, (l) => emWidth(l)),
      () => name.value,
    ),
  )!
  /** A re-measure of the same list (a web font loaded, the look or scale changed). */
  const refit = (to = room.value + 1) => (room.value = to)
  return { list, room, name, held, refit, stop: () => scope.stop() }
}

describe("the user picker's typed-name hold", () => {
  it("premise: the look-alike list draws alike at the picker's width and apart in a wide row", () => {
    expect(fitLines(userRows(alike), USER_NAME_MAX, (l) => emWidth(l))).toBeNull()
    expect(fitLines(userRows(alike), 1e6, (l) => emWidth(l))).not.toBeNull()
    expect(fitLines(userRows(apart), USER_NAME_MAX, (l) => emWidth(l))).not.toBeNull()
  })

  it("shows the typed name for a list that draws alike, and the list for one that draws apart", () => {
    expect(picker(alike).held.value).toBe(true)
    expect(picker(apart).held.value).toBe(false)
  })

  it("decides afresh when a new list arrives while a name is typed: one that draws apart is listed", () => {
    const p = picker(alike, "alice")
    expect(p.held.value).toBe(true)
    p.list.value = apart
    expect(p.held.value).toBe(false)
    p.stop()
  })

  it("stays typed when a new list arrives that still draws alike, typed name or not", () => {
    const p = picker(alike, "alice")
    p.list.value = [...alike]
    expect(p.held.value).toBe(true)
    p.name.value = ""
    p.list.value = [...alike]
    expect(p.held.value).toBe(true)
    p.stop()
  })

  it("holds a typed name through a re-measure of the same list, even one that now tells every row apart", () => {
    const p = picker(alike, "alice")
    p.refit(1e6)
    expect(p.held.value).toBe(true)
    p.stop()
  })

  it("stays typed when the field is cleared, until the next re-measure lists the users", () => {
    const p = picker(alike, "alice")
    p.refit(1e6)
    p.name.value = ""
    expect(p.held.value).toBe(true)
    p.refit()
    expect(p.held.value).toBe(false)
    p.stop()
  })

  it("stays typed after clearing when the re-measure still finds two rows alike", () => {
    const p = picker(alike, "alice")
    p.name.value = ""
    p.refit(USER_NAME_MAX + 1)
    expect(p.held.value).toBe(true)
    p.stop()
  })

  it("lists nobody once a re-measure of a listed list finds two rows alike, and lists them again at the next that tells them apart", () => {
    const p = picker(alike)
    p.refit(1e6)
    expect(p.held.value).toBe(false)
    p.refit(USER_NAME_MAX)
    expect(p.held.value).toBe(true)
    p.refit(1e6)
    expect(p.held.value).toBe(false)
    p.stop()
  })

  it("holds a typed name for a new list that draws alike at one em a character, though the font tells it apart", () => {
    // Natively set_users fits at one em first (typed, as the rows draw alike), then the font's refit keeps the typed name.
    const p = picker(alike, "alice", 1e6)
    expect(p.held.value).toBe(true)
    p.list.value = [...alike]
    expect(p.held.value).toBe(true)
    p.stop()
  })

  it("lists a new list that draws alike only at one em when no name is typed", () => {
    const p = picker(alike, "", 1e6)
    expect(p.held.value).toBe(false)
    p.list.value = [...alike]
    expect(p.held.value).toBe(false)
    p.stop()
  })

  it("shows the typed name for an empty list, at first, as a new list, and through a re-measure", () => {
    const p = picker([])
    expect(p.held.value).toBe(true)
    p.list.value = apart
    expect(p.held.value).toBe(false)
    p.list.value = []
    expect(p.held.value).toBe(true)
    p.refit()
    expect(p.held.value).toBe(true)
    p.stop()
  })

  it("never changes on typing alone", () => {
    const p = picker(apart)
    p.name.value = "a"
    expect(p.held.value).toBe(false)
    const q = picker(alike)
    q.name.value = "a"
    q.name.value = ""
    expect(q.held.value).toBe(true)
    p.stop()
    q.stop()
  })
})

describe("the user picker's web-font listener", () => {
  function fakeFonts() {
    let resolve!: () => void
    const listeners = new Set<() => void>()
    return {
      ready: new Promise<void>((r) => (resolve = r)),
      addEventListener: vi.fn((type: string, fn: () => void) => type === "loadingdone" && listeners.add(fn)),
      removeEventListener: vi.fn((type: string, fn: () => void) => type === "loadingdone" && listeners.delete(fn)),
      loaded: () => listeners.forEach((fn) => fn()),
      ready_: () => resolve(),
      listeners,
    }
  }

  it("re-measures on fonts.ready and on each loadingdone while mounted", async () => {
    const fonts = fakeFonts()
    const onLoad = vi.fn()
    watchFontLoads(fonts, onLoad)
    fonts.ready_()
    await fonts.ready
    fonts.loaded()
    expect(onLoad).toHaveBeenCalledTimes(2)
  })

  it("removes its listener when stopped, and a late load or fonts.ready changes nothing", async () => {
    const fonts = fakeFonts()
    const onLoad = vi.fn()
    const stop = watchFontLoads(fonts, onLoad)
    stop()
    expect(fonts.listeners.size).toBe(0)
    expect(fonts.removeEventListener).toHaveBeenCalledWith("loadingdone", fonts.addEventListener.mock.calls[0]![1])
    fonts.loaded()
    fonts.ready_()
    await fonts.ready
    await Promise.resolve()
    expect(onLoad).not.toHaveBeenCalled()
  })

  it("does nothing without a font set (no DOM)", () => {
    const onLoad = vi.fn()
    watchFontLoads(undefined, onLoad)()
    expect(onLoad).not.toHaveBeenCalled()
  })
})
