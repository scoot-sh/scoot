// The editor's slot switch (src/editor/slot.ts) and the Bar tab's variants
// (src/bar/variants.ts): which look the token tabs edit, and several bar
// designs from consecutive seeds.
import { beforeEach, describe, expect, it } from "vitest"
import { nextTick } from "vue"
import { setToken } from "../src/edit"
import { editDesktop, editLook, editSlot, setEditSlot, slotNote } from "../src/editor/slot"
import { barVariants, SEED_MAX } from "../src/bar/variants"
import { generateBar } from "../src/bar/generate"
import { applyPreset, state } from "../src/state"
import { PRESETS } from "../src/tokens/presets"

beforeEach(() => {
  state.drafts = {}
  state.compare = null
  applyPreset(PRESETS[0]!.name, "a", { fresh: true })
  setEditSlot("a")
  slotNote.value = ""
})

describe("the editor's slot switch", () => {
  it("edits slot A by default, the look on the stage", () => {
    expect(editSlot.value).toBe("a")
    expect(editLook.value).toBe(state.look)
    expect(editDesktop.value).toBe(state.desktop)
  })

  it("turns compare on with slot A's shipped look when B is chosen, and edits B from then on", () => {
    setEditSlot("b")
    expect(state.compare?.basePreset).toBe(state.basePreset)
    expect(editSlot.value).toBe("b")
    expect(editLook.value).toBe(state.compare!.look)
    expect(editDesktop.value).toBe(state.compare!.desktop)
    expect(slotNote.value).toMatch(/^Editing slot B/)
    // An edit through the edited slot lands on B and leaves A alone.
    const a = state.look.palette.accent
    expect(setToken("palette.accent", "#123456", editSlot.value)).toBeNull()
    expect(state.compare!.look.palette.accent).toBe("#123456")
    expect(state.look.palette.accent).toBe(a)
  })

  it("keeps an existing look B rather than replacing it", () => {
    const other = PRESETS.find((p) => p.name !== state.basePreset)!
    applyPreset(other.name, "b")
    setEditSlot("b")
    expect(state.compare?.basePreset).toBe(other.name)
  })

  it("falls back to A, and says so, when compare is turned off while B is edited", async () => {
    setEditSlot("b")
    state.compare = null
    // The computed falls back at once; the note follows on the watcher's flush.
    expect(editSlot.value).toBe("a")
    expect(editLook.value).toBe(state.look)
    await nextTick()
    expect(slotNote.value).toMatch(/Compare is off/)
    // Compare back on (from the header) does not silently switch the editor back to B.
    applyPreset(PRESETS[0]!.name, "b")
    expect(editSlot.value).toBe("a")
  })

  it("stays on A, and says so, when slot B cannot be made", () => {
    state.basePreset = "no-such-look"
    setEditSlot("b")
    expect(state.compare).toBeNull()
    expect(editSlot.value).toBe("a")
    expect(slotNote.value).toMatch(/could not/)
  })

  it("ignores a value that is not a slot", () => {
    setEditSlot("c" as never)
    expect(editSlot.value).toBe("a")
    expect(state.compare).toBeNull()
  })
})

describe("bar variants", () => {
  it("are the generator's designs at consecutive seeds, each once", () => {
    const r = barVariants({ seed: 10, mood: "dense", look: "afterglow" }, 4)
    expect(r.ok).toBe(true)
    if (!r.ok) return
    expect(r.variants.length).toBeGreaterThan(0)
    expect(r.variants.length).toBeLessThanOrEqual(4)
    const keys = r.variants.map((v) => JSON.stringify(v.design))
    expect(new Set(keys).size).toBe(keys.length)
    for (const v of r.variants) {
      const g = generateBar({ seed: v.seed, mood: "dense", look: "afterglow" })
      expect(g.ok && g.design).toEqual(v.design)
      expect(v.mood).toBe("dense")
    }
    expect(r.variants.map((v) => v.n)).toEqual(r.variants.map((_, i) => i + 1))
    expect(r.variants[0]!.seed).toBe(10)
  })

  it("wraps past the largest seed to 0", () => {
    const r = barVariants({ seed: SEED_MAX - 1 }, 6, 4)
    expect(r.ok).toBe(true)
    if (!r.ok) return
    expect(r.variants.every((v) => v.seed >= 0 && v.seed <= SEED_MAX)).toBe(true)
    expect(r.last).toBe(1)
    expect(r.variants[0]!.seed).toBe(SEED_MAX - 1)
  })

  it("stops after the tries it was given, with fewer designs when seeds repeat one", () => {
    const r = barVariants({ seed: 0, mood: "flush" }, 50, 5)
    expect(r.ok && r.last).toBe(4)
    expect(r.ok && r.variants.length).toBeLessThanOrEqual(5)
  })

  it("refuses a bad seed, mood or look with a reason", () => {
    for (const seed of [-1, 1.5, SEED_MAX + 1, Number.NaN, null, "3"]) {
      const r = barVariants({ seed })
      expect(r.ok, String(seed)).toBe(false)
      expect(!r.ok && r.error).toMatch(/^seed:/)
    }
    expect(barVariants({ seed: 1, mood: "loud" as never })).toMatchObject({ ok: false, error: expect.stringMatching(/^mood:/) })
    expect(barVariants({ seed: 1, look: "no-such-look" })).toMatchObject({ ok: false, error: expect.stringMatching(/^look:/) })
  })
})
