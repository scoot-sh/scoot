// The scoot-look rules the lab ports (grammar.rs, allowlist.rs, targets.rs,
// schema.rs), and import robustness: malformed files return errors, never
// throw. tests/parity.test.ts checks the same cases against the real binary.
import { describe, expect, it } from "vitest"
import {
  checkDisplayText,
  checkGlyph,
  checkRelativePath,
  checkWallpaperUrl,
  isNixAttrPath,
  isWallpaperOverrideKey,
  overrideKind,
} from "../src/tokens/grammar"
import { appValueKind, emptyLook, getLeaf, setLeaf } from "../src/tokens/schema"
import { checkLookText, exportLook, importLook } from "../src/tokens/toml"
import { checkAppValue, validateLook } from "../src/tokens/validate"
import { effectiveBarOpacity, wallpaperPairs } from "../src/tokens/wallpaper-contrast"
import { resolveLook } from "../src/tokens/resolve"
import { MINIMAL, MUST_ACCEPT_USER, MUST_REFUSE, SHIPPED_ONLY_REFUSE } from "./fixtures"

describe("grammar ports", () => {
  it("display text refuses = [ ] \" \\ and control characters", () => {
    for (const bad of ["a = b", "a [b", "a ]", 'say "hi"', "a \\ b", "a\u0007", "a\u0085"]) expect(checkDisplayText(bad, 64)).not.toBeNull()
    expect(checkDisplayText("Tiny ✦ 小", 64)).toBeNull()
    expect(checkDisplayText("é".repeat(33), 64)).toBe("longer than 64 bytes")
  })

  it("glyphs are 1 to 8 scalar values without punctuation or format characters", () => {
    expect(checkGlyph("\u{F0150}")).toBeNull()
    expect(checkGlyph("12345678")).toBeNull()
    for (const bad of ["", "123456789", "a!", "a-b", "a​b", "﻿", "a\tb"]) expect(checkGlyph(bad)).not.toBeNull()
  })

  it("relative paths must be normalized", () => {
    expect(checkRelativePath("walls/wp.png")).toBeNull()
    for (const bad of ["", "/wp.png", "../wp.png", "./wp.png", "a//b.png", "a/./b.png", "dir/", "a\\b.png"]) expect(checkRelativePath(bad)).not.toBeNull()
  })

  it("wallpaper URLs must name a public DNS host", () => {
    expect(checkWallpaperUrl("https://images.example.com/walls/wp.png")).toBeNull()
    expect(checkWallpaperUrl("https://images.example.com./wp.png")).toBeNull()
    for (const bad of [
      "https://localhost/a.png",
      "https://x.localhost/a.png",
      "https://nas.local/a.png",
      "https://a.internal/a.png",
      "https://router.home.arpa/a.png",
      "https://127.0.0.1/a.png",
      "https://127.1/a.png",
      "https://0x7f.0.0.1/a.png",
      "https://[::1]/a.png",
      "https://example.com:8443/a.png",
      "https://me@example.com/a.png",
      "https://example/a.png",
      "https://example.com/a.png?x",
      "https://example.com/a%20b.png",
      "https://example..com/a.png",
      "https://example.com/a b.png",
      "http://example.com/a.png",
    ])
      expect(checkWallpaperUrl(bad), bad).not.toBeNull()
  })

  it("Nix attribute paths", () => {
    expect(isNixAttrPath("nerd-fonts.jetbrains-mono")).toBe(true)
    expect(isNixAttrPath("_x.y'z")).toBe(true)
    for (const bad of ["", "1abc", "pkgs.(evil)", "a..b", "a.b.c.d.e.f.g.h.i", "a" + "b".repeat(64)]) expect(isNixAttrPath(bad)).toBe(false)
  })

  it("wallpaper override keys", () => {
    for (const ok of ["wallpaper.output.DP-1.color", "wallpaper.workspace.2.mode", "wallpaper.output.HDMI-A-1.workspace.web.transition", "wallpaper.output.eDP 1.fill"])
      expect(isWallpaperOverrideKey(ok), ok).toBe(true)
    for (const bad of ["wallpaper.output.DP-1.image", "wallpaper.workspace.a.workspace.b.color", "wallpaper.output.a=b.color", "wallpaper.output..color", "wallpaper.color"])
      expect(isWallpaperOverrideKey(bad), bad).toBe(false)
    expect(appValueKind("scoot", "wallpaper.output.DP-1.color")).toEqual({ type: "color" })
    expect(appValueKind("scootbar", "wallpaper.output.DP-1.color")).toBeNull()
  })

  it("target override kinds", () => {
    expect(overrideKind("palette.accent-fg")).toBe("color")
    expect(overrideKind("terminal.color15")).toBe("color")
    expect(overrideKind("terminal.color16")).toBeNull()
    expect(overrideKind("terminal.color015")).toBeNull()
    expect(overrideKind("fonts.size")).toBe("size")
    expect(overrideKind("output")).toBeNull()
  })

  it("app value ranges follow allowlist.rs", () => {
    expect(checkAppValue("scootbar", "bar.radius", 512)).toBeNull()
    expect(checkAppValue("scootbar", "bar.radius", 513)).not.toBeNull()
    expect(checkAppValue("scootbar", "workspaces.item-gap", 0)).toBeNull()
    expect(checkAppValue("scootbar", "workspaces.item-gap", 1024)).toBeNull()
    expect(checkAppValue("scootbar", "workspaces.pill-radius", 1024)).toBeNull()
    expect(checkAppValue("scootbar", "workspaces.pill-inset", 1024)).toBeNull()
    expect(checkAppValue("scoot", "wallpaper.image", "https://example.com/a.png")).toMatch(/cannot be overridden per app/)
    expect(checkAppValue("scoot", "wallpaper.image", "walls/a.png")).toBeNull()
    expect(checkAppValue("scootbar", "clock.icon", "a!")).not.toBeNull()
    expect(checkAppValue("constructor", "x", 1)).not.toBeNull()
  })

  it("takes the lock's text-side as left, right or center and nothing else under [apps.scootlock]", () => {
    for (const side of ["left", "right", "center"]) expect(checkAppValue("scootlock", "text-side", side)).toBeNull()
    for (const bad of ["top", "", "Left", 1]) expect(checkAppValue("scootlock", "text-side", bad)).not.toBeNull()
    expect(checkAppValue("scootlock", "radius", 3)).not.toBeNull()
    expect(checkAppValue("scootgreet", "text-side", "left")).not.toBeNull()
  })

  it("takes fonts.display as a family name", () => {
    expect(checkLookText(MINIMAL.replace("[fonts]", '[fonts]\ndisplay = "Inter Display"'), "user")).toEqual([])
    expect(checkLookText(MINIMAL.replace("[fonts]", '[fonts]\ndisplay = "../x"'), "user").length).toBeGreaterThan(0)
  })
})

describe("import (scoot-look's verdict, no throwing)", () => {
  it.each(Object.entries(MUST_REFUSE))("refuses: %s", (_, text) => {
    expect(() => importLook(text)).not.toThrow()
    expect(checkLookText(text, "user").length).toBeGreaterThan(0)
  })

  it.each(Object.entries(MUST_ACCEPT_USER))("accepts for the user origin: %s", (label, text) => {
    expect(checkLookText(text, "user")).toEqual([])
    const shipped = checkLookText(text, "shipped")
    if (SHIPPED_ONLY_REFUSE.includes(label) || label === "extends another look") expect(shipped.length).toBeGreaterThan(0)
    else expect(shipped).toEqual([])
  })

  it("type-checks before reading strings: credits = \"me\", wallpaper image = 3", () => {
    const a = importLook(MINIMAL.replace('license = "MIT"', 'license = "MIT"\ncredits = "me"'))
    expect(a.look).toBeNull()
    expect(a.errors).toContainEqual({ path: "credits", message: "invalid type: expected an array of strings" })
    const b = importLook(`${MINIMAL}\n[wallpaper]\nimage = 3\n`)
    expect(b.errors).toContainEqual({ path: "wallpaper.image", message: "invalid type: expected a string" })
  })

  it("never throws on hostile input", () => {
    for (const text of ["", "[[palette]]\nx = 1", "apps = [1, 2]", "targets = 1", "schema = 99999999999999999999", "name = { a = 1 }", "\u0000", "x".repeat(70_000)])
      expect(() => importLook(text)).not.toThrow()
    expect(importLook(undefined as unknown as string).errors.length).toBe(1)
  })

  it("refuses __proto__ without touching any prototype", () => {
    const r = importLook(`${MINIMAL}\n[apps.__proto__]\npolluted = 1\n`)
    expect(r.look).toBeNull()
    expect(({} as Record<string, unknown>).polluted).toBeUndefined()
  })

  it("keeps nested app tables as tables, refused by name", () => {
    const r = importLook(`${MINIMAL}\n[apps.scootbar.bar]\npadding = 10\n`)
    expect(r.errors).toContainEqual({ path: "apps.scootbar[bar]", message: "key `bar` is not in the `scootbar` look allowlist" })
  })

  it("a stray # lab. comment warns and is ignored", () => {
    const r = importLook(`${MINIMAL}\n# lab.foo = 3\n# lab.hairline = 9\n# lab.highlight = 0.1\n`)
    expect(r.errors).toEqual([])
    expect(r.warnings.map((w) => w.path)).toEqual(["lab.foo", "lab.hairline"])
    expect(r.look?.lab).toEqual({ highlight: 0.1 })
  })

  it("a bundled font needs a license whatever the origin", () => {
    const text = `${MINIMAL.replace('license = "MIT"\n', "")}\n[fonts.files]\nui = "fonts/Inter.ttf"\n`
    expect(checkLookText(text, "user")).toContainEqual({ path: "license", message: "looks bundling font files require a license" })
  })

  it("a washed-out translucent bar refuses a shipped look and only warns an installed or user one", () => {
    const text = `${MINIMAL}\n[opacity]\nbar = 0.3\n`
    expect(checkLookText(text, "shipped").map((e) => e.path)).toContain("foreground/bar over any wallpaper")
    expect(checkLookText(text, "installed")).toEqual([])
    expect(checkLookText(text, "user")).toEqual([])
    const look = importLook(text).look!
    const warn = wallpaperPairs(look, resolveLook(look), "installed").find((p) => p.name === "foreground/bar over any wallpaper")!
    expect(warn.refuses).toBe(false)
    expect(warn.fix).toMatch(/^raise \[opacity\] bar to at least 0\.\d+$/)
  })

  it("reads the bar opacity a look draws through the base it extends", () => {
    const base = importLook(`${MINIMAL}\n[apps.scootbar]\n"bar.opacity" = 0.4\n`).look!
    const child = { ...importLook(MINIMAL).look!, name: "child", extends: base.name, apps: {} }
    const catalog = (name: string) => (name === base.name ? base : undefined)
    expect(effectiveBarOpacity(child, resolveLook(child), catalog)).toBe(0.4)
  })

  it("contrast refuses shipped looks only", () => {
    const text = MINIMAL.replace('foreground = "#f0f0f0"', 'foreground = "#303030"')
    expect(checkLookText(text, "user")).toEqual([])
    expect(checkLookText(text, "shipped")[0]?.path).toBe("foreground/background")
  })
})

describe("export", () => {
  it("keeps full float precision", () => {
    const { look } = importLook(MINIMAL)
    look!.opacity.bar = 0.123456789
    look!.fonts.size = 10.25
    look!.effects["motion-bounce"] = 1 / 3
    const text = exportLook(look!)
    expect(text).toMatch(/^bar = 0\.123456789$/m)
    const again = importLook(text).look!
    expect(again.opacity.bar).toBe(0.123456789)
    expect(again.effects["motion-bounce"]).toBe(1 / 3)
  })
})

describe("token paths", () => {
  it("never walk into a prototype", () => {
    const look = emptyLook("x")
    expect(getLeaf(look, "palette.constructor")).toBeUndefined()
    expect(getLeaf(look, "__proto__.polluted")).toBeUndefined()
    expect(() => setLeaf(look, "__proto__.polluted", 1)).toThrow()
    expect(() => setLeaf(look, "palette.constructor.prototype.x", 1)).toThrow()
    expect(({} as Record<string, unknown>).polluted).toBeUndefined()
  })

  it("validateLook keeps the shipped/user switch", () => {
    const { look } = importLook(MINIMAL.replace('license = "MIT"\n', ""))
    expect(validateLook(look!, false)).toEqual([])
    expect(validateLook(look!)).toContainEqual({ path: "license", message: "shipped and installed looks require a license" })
  })
})
