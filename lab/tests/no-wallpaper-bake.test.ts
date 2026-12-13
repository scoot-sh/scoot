// The lab bakes no shipped wallpaper: afterglow and linen wear credited
// photographs, so the bake that turned a look's wallpaper.scene.json into
// its committed WebP, its manifests and their re-bake check are gone, and
// nothing tells anyone to run them. The scene engine stays for a person's
// own looks (the Scene and Generate tabs, and the export).
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import { join, relative, resolve } from "node:path"
import { describe, expect, it } from "vitest"

const ROOT = resolve(__dirname, "../..")
const LAB = resolve(__dirname, "..")
const RETIRED = ["wallpapers.cjs", "verify-bakes", "manifest.cjs", "wallpaper.bake.json"]

/** Every file under `dir` (relative to the repository), skipping node_modules and build output. */
function walk(dir: string, out: string[] = []): string[] {
  if (!existsSync(dir)) return out
  for (const name of readdirSync(dir)) {
    if (name === "node_modules" || name === "dist" || name === ".astro") continue
    const p = join(dir, name)
    if (statSync(p).isDirectory()) walk(p, out)
    else out.push(p)
  }
  return out
}

describe("the shipped-wallpaper bake", () => {
  it("is gone: no bake script, manifest module or re-bake check, and no scene library module", () => {
    for (const f of ["scripts/wallpapers.cjs", "scripts/verify-bakes.cjs", "scripts/manifest.cjs", "src/wallpaper/library.ts", "tests/bake-manifest.test.ts"]) expect(existsSync(join(LAB, f)), f).toBe(false)
  })
  it("is named by no doc, CI workflow, lab source, script or test", () => {
    const files = [
      join(LAB, "README.md"),
      join(LAB, "LOOKS.md"),
      ...walk(join(LAB, "src")),
      ...walk(join(LAB, "scripts")),
      ...walk(join(LAB, "tests")).filter((f) => !f.endsWith("no-wallpaper-bake.test.ts")),
      ...walk(join(ROOT, "site", "src", "content")),
      ...walk(join(ROOT, "docs")).filter((f) => /\.(md|toml)$/.test(f)),
      ...walk(join(ROOT, ".github", "workflows")),
      join(ROOT, "scripts", "test_check_ci_filters.py"),
    ].filter((f) => /\.(md|mdx|ts|vue|cjs|mjs|js|json|yml|yaml|py|toml|sh)$/.test(f))
    const hits: string[] = []
    for (const f of files) {
      const text = readFileSync(f, "utf8")
      for (const name of RETIRED) if (text.includes(name)) hits.push(`${relative(ROOT, f)}: ${name}`)
    }
    expect(hits).toEqual([])
  })
  it("leaves no skipped placeholder for a shipped look's scene in the parity suites", () => {
    expect(readFileSync(join(LAB, "tests", "parity.test.ts"), "utf8")).not.toContain("no shipped look wears a scene")
  })
})
