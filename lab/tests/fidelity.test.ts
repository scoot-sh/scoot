// The fidelity entries that make a claim about native scoot, checked against
// the Rust they describe.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { GAP_BY_ID } from "../src/fidelity"

const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8")
const allowRs = read("../../crates/scoot-look/src/allowlist.rs")
const configRs = read("../../crates/scoot/src/compositor/config.rs")

/** The keys of scoot-look's `SCOOT_ALLOWLIST`: what a look may set in scoot. */
function scootAllowlist(): string[] {
  const body = /pub const SCOOT_ALLOWLIST: &\[&str\] = &\[([\s\S]*?)\];/.exec(allowRs)
  if (!body) throw new Error("no SCOOT_ALLOWLIST in allowlist.rs")
  return [...(body[1] ?? "").matchAll(/"([^"]+)"/g)].map((m) => m[1] ?? "")
}

describe("continuous-corners", () => {
  const gap = GAP_BY_ID.get("continuous-corners")!

  it("says the compositor already draws continuous window corners from [appearance] corner_profile", () => {
    expect(configRs).toMatch(/corner_profile: Option<String>/)
    expect(gap.description).toContain('[appearance] corner_profile = "continuous"')
    expect(gap.description).toMatch(/compositor already (cuts|draws) window corners and their ring on either curve/)
  })

  it("names a look's inability to choose the profile as the only window difference", () => {
    expect(scootAllowlist()).toContain("appearance.corner_radius")
    expect(scootAllowlist()).not.toContain("appearance.corner_profile")
    expect(gap.description).toMatch(/a look cannot (set|choose) it/)
    expect(gap.description).toMatch(/look allowlist/)
  })

  it("gives the look allowlist as the windows' cheaper path", () => {
    expect(gap.cheaperPath).toContain("appearance.corner_profile")
    expect(gap.cheaperPath).toMatch(/look allowlist/)
  })

  it("keeps windows badged, since a look's continuous corners still give circular native windows", () => {
    expect(gap.surfaces).toContain("windows")
  })
})
