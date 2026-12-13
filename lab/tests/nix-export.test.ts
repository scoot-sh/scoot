// The Nix export, checked against scoot's own home-manager modules.
// Runs scripts/check-nix-export.sh (a parse plus a module evaluation; see
// its header) over three exported bundles: two lab flagships and a seeded
// look. Needs Nix and the repository's flake inputs, so it runs only with
// NIX_EXPORT_CHECK=1; the pure printer tests below always run.
import { execFileSync } from "node:child_process"
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { describe, expect, it } from "vitest"
import { bundleOf } from "../src/design"
import { presetByName } from "../src/tokens/presets"
import { generateFromSeeds } from "../src/tokens/seeds"
import { nixKey, nixString, nixValue, barSettings } from "../src/tokens/nix"

describe("nix printer", () => {
  it("quotes keys and strings that need it", () => {
    expect(nixKey("pill-shape")).toBe("pill-shape")
    expect(nixKey("window-title")).toBe("window-title")
    expect(nixKey("in")).toBe('"in"')
    expect(nixKey("2x")).toBe('"2x"')
    expect(nixString('a"b${c}\\d')).toBe('"a\\"b\\${c}\\\\d"')
  })
  it("prints values", () => {
    expect(nixValue({ a: 1, b: [0.5, true], c: "x" })).toBe('{\n  a = 1;\n  b = [ 0.5 true ];\n  c = "x";\n}')
    expect(nixValue(0.3333333333333333)).toBe("0.3333333333333333")
  })
  it("maps the bar to bar.toml's own keys", () => {
    const b = barSettings(presetByName("afterglow")!.desktop)
    expect(b.bar).toMatchObject({ height: 36, margin: "gap", radius: 18 })
    expect(Object.keys(b)).toEqual(expect.arrayContaining(["left", "center", "right", "bar", "workspaces"]))
  })
  it("look.nix imports its own folder and declares the look", () => {
    const p = presetByName("linen")!
    const nix = bundleOf(p.look, p.desktop).nix
    expect(nix).toContain("looks = [ ./. ];")
    expect(nix).toContain('programs.scoot.look = lib.mkDefault "linen";')
    expect(nix).toContain("gap = lib.mkDefault ")
    expect(nix).toMatch(/^{ lib, \.\.\. }:$/m)
    expect(nix).toContain("programs.scootbar.settings")
    expect(nix).toContain("#   lab.window-glass")
  })
})

const run = process.env.NIX_EXPORT_CHECK === "1"
describe.skipIf(!run)("nix export evaluates against nix/modules/home.nix", () => {
  it("parses and evaluates three bundles", () => {
    // NIX_EXPORT_DIR keeps the bundles (for inspection); otherwise a temp dir.
    const keep = process.env.NIX_EXPORT_DIR
    const root = keep ?? mkdtempSync(join(tmpdir(), "scoot-nix-export-"))
    try {
      const looks = resolve(__dirname, "../../looks")
      const afterglow = presetByName("afterglow")!
      const linen = presetByName("linen")!
      const seeded = generateFromSeeds({ base: "#1a1b26", accent: "#7aa2f7", contrast: 60 }, "seeded-night", afterglow.look).look
      const cases = [
        { look: afterglow.look, desktop: afterglow.desktop, wall: join(looks, "afterglow/wallpaper.webp") },
        { look: linen.look, desktop: linen.desktop, wall: join(looks, "linen/wallpaper.webp") },
        { look: seeded, desktop: afterglow.desktop, wall: join(looks, "afterglow/wallpaper.webp") },
      ]
      const dirs = cases.map(({ look, desktop, wall }) => {
        const b = bundleOf(look, desktop)
        const dir = join(root, "scoot-looks", b.name)
        mkdirSync(dir, { recursive: true })
        writeFileSync(join(dir, "look.toml"), b.toml)
        writeFileSync(join(dir, "look.nix"), b.nix)
        if (b.scene) writeFileSync(join(dir, "wallpaper.scene.json"), b.scene)
        if (b.wallpaper) copyFileSync(wall, join(dir, b.wallpaper))
        return dir
      })
      const out = execFileSync(resolve(__dirname, "../scripts/check-nix-export.sh"), dirs, { encoding: "utf8", timeout: 600_000 })
      expect(out).toContain("eval ok: 3 bundle(s)")
      const json = JSON.parse(out.split("\n").find((l) => l.startsWith("["))!) as { name: string }[]
      expect(json.map((j) => j.name)).toEqual(["afterglow", "linen", "seeded-night"])
    } finally {
      if (!keep) rmSync(root, { recursive: true, force: true })
    }
  }, 600_000)
})
