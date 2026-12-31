// scoot's `[accessibility] reduce-motion`, as the lab's scenes take it: every
// surface at rest, the look's own tokens as they were.
import { afterEach, describe, expect, it } from "vitest"
import { PRESETS } from "../src/tokens/presets"
import { buildTheme } from "../src/scene/theme"
import { state } from "../src/state"
import { defaultDesktop, desktopFromExamples } from "../src/tokens/desktop"
import { lookNix } from "../src/tokens/nix"
import { slideCss } from "../src/scene/motion"

const look = PRESETS.find((p) => p.name === "afterglow")!.look
const curves = (reduceMotion: boolean) => {
  const d = defaultDesktop()
  d.accessibility.reduceMotion = reduceMotion
  const t = buildTheme(look, d, "afterglow")
  return { apps: [t.bar.motion, t.launch.motion, t.notify.motion], look: t.r.effects.motion }
}

afterEach(() => {
  state.reducedMotion = false
})

describe("reduced motion", () => {
  it("is off as usual: each app has the look's curve", () => {
    expect(defaultDesktop().accessibility.reduceMotion).toBe(false)
    const c = curves(false)
    expect(c.look).not.toBe("none")
    expect(c.apps).not.toContain("none")
  })

  it("stills every app and leaves the look's tokens", () => {
    expect(curves(true)).toEqual({ apps: ["none", "none", "none"], look: curves(false).look })
    state.reducedMotion = true
    expect(curves(false).apps).toEqual(["none", "none", "none"])
  })

  it("stops the windows' slides", () => {
    const a = { enabled: true, durationMs: 150, easing: "linear" }
    expect(slideCss(a, false)).toBe("left 150ms linear, top 150ms linear, width 150ms linear, height 150ms linear")
    expect(slideCss(a, true)).toBe("none")
    expect(slideCss({ ...a, enabled: false }, false)).toBe("none")
  })

  it("is read from scoot's config, and exported only when set", () => {
    const on = desktopFromExamples({ scoot: "[accessibility]\nreduce-motion = true\n" })
    expect(on.accessibility).toEqual({ reduceTransparency: false, reduceMotion: true })
    expect(lookNix(look, on)).toMatch(/reduce-motion = (lib\.mkDefault )?true;/)
    expect(lookNix(look, on)).not.toContain("reduce-transparency")
    expect(lookNix(look, defaultDesktop())).not.toContain("accessibility")
  })
})
