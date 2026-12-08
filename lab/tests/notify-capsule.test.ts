// The capsule's rules, as scootnotify applies them (view/layout.rs, look.rs).

import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { capsuleLine, dedupeTimes, isCapsule, RING_TRACK_ALPHA } from "../src/tokens/notify"

const card = (id: string, extra: { progress?: number; urgency?: string } = {}) => ({ id, urgency: "normal", ...extra })

describe("the notification capsule", () => {
  it("is a value hint on a card that is not critical", () => {
    expect(isCapsule(card("a", { progress: 0 }))).toBe(true)
    expect(isCapsule(card("a", { progress: 50, urgency: "critical" }))).toBe(false)
    expect(isCapsule(card("a"))).toBe(false)
  })

  it("does not suppress the next card's time", () => {
    const times = dedupeTimes([card("build", { progress: 63 }), card("shot"), card("agent")], () => "now")
    expect(times.build).toBeUndefined()
    expect(times.shot).toBe("now")
    expect(times.agent).toBe("")
  })

  it("says the body's first line when the summary is empty, else the app", () => {
    const say = (summary: string, body: string) => capsuleLine({ summary, body, app: "foot" })
    expect(say("cargo build", "Compiling")).toBe("cargo build")
    expect(say(" ", "\n<b>Downloading</b> ubuntu\nfrom a mirror")).toBe("Downloading ubuntu")
    expect(say("", "<b></b>")).toBe("foot")
  })

  it("tracks the native ring alpha", () => {
    const rust = readFileSync(fileURLToPath(new URL("../../crates/scootnotify/src/look.rs", import.meta.url)), "utf8")
    expect(rust).toContain(`RING_TRACK_ALPHA: u8 = ${RING_TRACK_ALPHA};`)
  })
})
