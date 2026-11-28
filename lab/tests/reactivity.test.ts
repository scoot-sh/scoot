// Token reads stay reactive: a computed that found a leaf unset re-runs when it is set.
import { describe, expect, it } from "vitest"
import { computed, reactive } from "vue"
import { emptyLook, getLeaf, setLeaf } from "../src/tokens/schema"
import { validateRequired } from "../src/tokens/validate"

describe("reactivity", () => {
  it("getLeaf and validateRequired track keys that are not there yet", () => {
    const look = reactive(emptyLook("x"))
    const surface = computed(() => getLeaf(look, "palette.surface"))
    const missing = computed(() => validateRequired(look).some((e) => e.path === "palette.urgent"))
    expect(surface.value).toBeUndefined()
    expect(missing.value).toBe(true)
    setLeaf(look, "palette.surface", "#101010")
    look.palette.urgent = "#ff0000"
    expect(surface.value).toBe("#101010")
    expect(missing.value).toBe(false)
  })
})
