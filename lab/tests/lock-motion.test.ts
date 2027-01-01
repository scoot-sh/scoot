// The lock's field moves as scootlock's does: the kit's PasswordField on
// the look's curve, with reduced motion when the look has none (as
// scootlock reads `motion` from greet.toml) or scoot asks for it. The lab's tests run without a
// DOM, so these read the screen's source and the resolved looks.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { LAB_APPROXIMATIONS } from "../src/fidelity"

const sfc = readFileSync(fileURLToPath(new URL("../src/scene/lock/LockScreen.vue", import.meta.url)), "utf8")

describe("the lock's field motion", () => {
  it("takes reduced motion from a look with no motion, and from scoot's setting", () => {
    expect(sfc).toContain('provideAuthTheme(() => ({ reducedMotion: t.value.r.effects.motion === "none" || t.value.desktop.accessibility.reduceMotion }))')
  })

  it("names what still differs from scootlock, not a settled native field", () => {
    const gap = LAB_APPROXIMATIONS.find((g) => g.id === "lock-field-motion")
    expect(gap).toBeDefined()
    expect(gap!.what).toContain("FieldClock")
    expect(gap!.what).not.toContain("paints it settled")
    expect(gap!.what).toContain("prefers-reduced-motion")
  })
})
