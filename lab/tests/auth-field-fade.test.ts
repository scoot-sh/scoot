// The password field's placeholder fades over the reveal either way, as
// scootui's FieldClock fades it. Vue's ph-* classes set its opacity, so
// an inline `opacity` on the element would beat them and the fade would
// pop at the transition's end instead. The lab's tests run without a
// DOM, so these read the component's source; scripts/auth-field-check.cjs
// samples the fade itself in Chromium.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"

const sfc = readFileSync(fileURLToPath(new URL("../src/scene/auth/PasswordField.vue", import.meta.url)), "utf8")
const style = sfc.slice(sfc.indexOf("<style scoped>"))
const rule = (selector: string) => {
  const at = style.indexOf(`${selector} {`)
  expect(at, selector).toBeGreaterThanOrEqual(0)
  return style.slice(at, style.indexOf("}", at))
}

describe("the placeholder's fade", () => {
  it("sets its alpha without an inline opacity the transition classes can't beat", () => {
    const tag = sfc.match(/<span\s+v-if="n === 0"\s+class="placeholder"[\s\S]*?>/)
    expect(tag).not.toBeNull()
    const binding = tag![0].match(/:style="([^"]*)"/)![1]
    expect(binding).not.toMatch(/\bopacity\s*:/)
    expect(binding).toContain("'--ph-alpha': placeholderAlpha")
    // The transition's length and curve, which the ph-* rule reads: the
    // reveal's, ease-out (scootui's FieldClock fades it the same).
    expect(binding).toContain("'--d': `${a.ms(REVEAL_MS)}ms`")
    expect(binding).toContain("'--e': a.easeOut")
    expect(rule(".placeholder")).toMatch(/opacity:\s*var\(--ph-alpha\)/)
  })

  it("fades from and to nothing over the reveal, after the base rule", () => {
    expect(sfc).toMatch(/<Transition name="ph" :duration="a\.ms\(REVEAL_MS\)">/)
    expect(rule(".ph-enter-active,\n.ph-leave-active")).toMatch(/transition:\s*opacity var\(--d\) var\(--e\)/)
    expect(rule(".ph-enter-from,\n.ph-leave-to")).toMatch(/opacity:\s*0;/)
    // Equal specificity, so the later rule wins while the class is on.
    expect(style.indexOf(".ph-enter-from")).toBeGreaterThan(style.indexOf(".placeholder {"))
  })
})
