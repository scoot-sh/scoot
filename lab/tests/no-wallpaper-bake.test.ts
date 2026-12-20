// The lab bakes no shipped wallpaper: afterglow and linen wear credited
// photographs, so the bake that turned a look's wallpaper.scene.json into
// its committed WebP, its manifests and their re-bake check are gone, and
// nothing tells anyone to run them. The scene engine stays for a person's
// own looks (the Scene and Generate tabs, and the export). That no doc,
// workflow or lab file names the bake is a repo rule (scripts/check-repo-rules),
// which runs on every change.
import { existsSync, readFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { describe, expect, it } from "vitest"

const LAB = resolve(__dirname, "..")

describe("the shipped-wallpaper bake", () => {
  it("is gone: no bake script, manifest module or re-bake check, and no scene library module", () => {
    for (const f of ["scripts/wallpapers.cjs", "scripts/verify-bakes.cjs", "scripts/manifest.cjs", "src/wallpaper/library.ts", "tests/bake-manifest.test.ts"]) expect(existsSync(join(LAB, f)), f).toBe(false)
  })
  it("leaves no skipped placeholder for a shipped look's scene in the parity suites", () => {
    expect(readFileSync(join(LAB, "tests", "parity.test.ts"), "utf8")).not.toContain("no shipped look wears a scene")
  })
})
