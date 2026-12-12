// The published bundle's two guards: scripts/check-bundle.mjs (nothing
// outside the allowlist ships) and vite-licenses.ts (every bundled package's
// notice ships). Both directions: a clean tree passes, each planted file fails.

import { createHash } from "node:crypto"
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { COVERS_DIR, checkBundle, coverCredits, shippedWallpapers } from "../scripts/check-bundle.mjs"
import { packageDir } from "../vite-licenses"

let root: string
let dist: string
let looks: string
let proposals: string

const put = (path: string, data: string | Uint8Array = "x") => {
  mkdirSync(join(path, ".."), { recursive: true })
  writeFileSync(path, data)
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "lab-bundle-"))
  dist = join(root, "dist")
  looks = join(root, "looks")
  proposals = join(root, "src-looks")
  put(join(looks, "afterglow", "wallpaper.webp"), "afterglow pixels")
  put(join(looks, "afterglow", "look.toml"), "name = 'afterglow'")
  put(join(dist, "index.html"), "<!doctype html>")
  put(join(dist, "THIRD-PARTY-LICENSES.txt"), "notices")
  put(join(dist, "assets", "index-BuJoaGmp.js"), "code")
  put(join(dist, "assets", "index-Bnqo_ViP.css"), "styles")
  put(join(dist, "assets", "inter-latin-400-normal-CyCys3Eg.woff2"), "font")
  put(join(dist, "assets", "inter-latin-400-normal-CyCys3Eg.woff"), "font")
  put(join(dist, "assets", "wallpaper-B3wdMMHF.webp"), "afterglow pixels")
})

afterEach(() => rmSync(root, { recursive: true, force: true }))

// No trials: the fixture page carries no token (tests/origin-trial.test.ts
// checks the trials against a page).
const check = () => checkBundle(dist, shippedWallpapers(looks, proposals), { trials: [] })

describe("check-bundle: what the published lab may carry", () => {
  it("passes a clean bundle", () => {
    expect(check()).toEqual([])
  })

  it("passes the real build when one is there (pnpm build first)", () => {
    const real = join(__dirname, "..", "dist")
    let has = false
    try {
      has = readdirSync(real).includes("index.html")
    } catch {
      has = false
    }
    if (!has) return
    expect(checkBundle(real, shippedWallpapers(join(__dirname, "..", "..", "looks"), join(__dirname, "..", "src", "looks")), { covers: coverCredits(COVERS_DIR).hashes })).toEqual([])
  })

  it.each([
    ["notes.md", "Markdown"],
    ["assets/LOOKS.md", "Markdown"],
    ["assets/index-x.js.map", "source map"],
    [".DS_Store", "dotfile"],
    ["assets/.env", "dotfile"],
    ["reference/hokum.png", "reference/research/notes directory"],
    ["research/omarchy.webp", "reference/research/notes directory"],
    ["assets/screenshots/x.js", "reference/research/notes directory"],
    ["assets/hokum-Bx1.png", "not an allowed file"],
    ["assets/logo-Bx1.svg", "not an allowed file"],
    ["assets/photo-Bx1.jpg", "not an allowed file"],
    ["photos.json", "not an allowed file"],
    ["assets/sub/index-x.js", "not an allowed file"],
    ["look.toml", "not an allowed file"],
  ])("fails a planted %s (%s)", (path, reason) => {
    put(join(dist, path))
    const failures = check()
    expect(failures).toHaveLength(1)
    expect(failures[0]).toContain(path)
    expect(failures[0]).toContain(reason)
  })

  it("fails an image named like a wallpaper that is no look's", () => {
    put(join(dist, "assets", "wallpaper-Zz9.jpg"), "an Unsplash photo")
    expect(check()).toEqual([expect.stringContaining("no look's wallpaper")])
  })

  it("passes a look's aspect file (wallpaper.21x9.webp) only with a look's bytes", () => {
    put(join(dist, "assets", "wallpaper.21x9-Ab1.webp"), "afterglow ultrawide pixels")
    expect(check()).toEqual([expect.stringContaining("no look's wallpaper")])
    put(join(looks, "afterglow", "wallpaper.21x9.webp"), "afterglow ultrawide pixels")
    expect(check()).toEqual([])
  })

  it("passes a lab proposal's own wallpaper (lab/src/looks/<name>/), absent until there is one", () => {
    put(join(dist, "assets", "wallpaper-Pr0.png"), "a proposal's pixels")
    expect(check()).toEqual([expect.stringContaining("no look's wallpaper")])
    put(join(proposals, "dusk", "wallpaper.png"), "a proposal's pixels")
    expect(check()).toEqual([])
  })

  // A real payload: 16+ base64 characters, as an `?inline` import writes.
  const B64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB"
  it.each([
    ["png", `data:image/png;base64,${B64}`],
    ["jpeg", `data:image/jpeg;base64,${B64}`],
    ["webp", `data:image/webp;base64,${B64}`],
    ["gif", `data:image/gif;base64,${B64}`],
    ["avif", `data:image/avif;base64,${B64}`],
    ["bmp", `data:image/bmp;base64,${B64}`],
    ["x-icon", `data:image/x-icon;base64,${B64}`],
    ["vnd.microsoft.icon", `data:image/vnd.microsoft.icon;base64,${B64}`],
    ["jxl", `data:image/jxl;base64,${B64}`],
    ["apng", `data:image/apng;base64,${B64}`],
    ["base64 svg (can wrap a raster)", "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciPjxpbWFnZSBocmVmPSJkYXRhOmltYWdlL3BuZzsi"],
  ])("fails an image inlined as base64 into the JS, CSS or page: %s", (_, data) => {
    put(join(dist, "assets", "index-BuJoaGmp.js"), `const a=\`${data}\``)
    put(join(dist, "assets", "index-Bnqo_ViP.css"), `.x{background:url(${data})}`)
    put(join(dist, "index.html"), `<!doctype html><link rel="icon" href="${data}">`)
    const failures = check()
    expect(failures).toHaveLength(3)
    for (const f of failures) expect(f).toContain("inlines an image as base64")
  })

  it("passes the hand-written inline SVGs, inlined fonts, a run-time data: URL and photo.ts's escaped URL check", () => {
    put(
      join(dist, "assets", "index-BuJoaGmp.js"),
      [
        // Wallpaper.vue's grain (utf8) and NotifyStack.vue's icon (URL-encoded)
        "const g=`url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise'/></filter></svg>\")`",
        "const i=`url(\"data:image/svg+xml,%3Csvg%20xmlns%3D'http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg'%20viewBox%3D'0%200%2036%2036'%3E%3C%2Fsvg%3E\")`",
        // wallpaper/render.ts and wallpaper/filters.ts build theirs at run time
        "function e2(e){return`data:image/svg+xml;charset=utf-8,${encodeURIComponent(e)}`}",
        "function b(l){return`data:image/bmp;base64,${btoa(l)}`}",
        // photo.ts's check, minified
        "const r=/^data:image\\/(png|jpeg|gif|webp);/i",
      ].join(";"),
    )
    put(join(dist, "assets", "index-Bnqo_ViP.css"), "@font-face{src:url(data:font/woff2;base64,d09GMgABAAAAAA6kABAAAAAAHUAAAA6)}")
    put(join(dist, "index.html"), '<!doctype html><link rel="icon" href="data:,">')
    expect(check()).toEqual([])
  })

  it("passes a music-player record photo only when its bytes match a credits.json entry", () => {
    const covers = new Set([createHash("sha256").update("a credited record photo").digest("hex")])
    put(join(dist, "assets", "record-turntable-Ab1_x9.webp"), "a credited record photo")
    expect(checkBundle(dist, shippedWallpapers(looks, proposals), { trials: [], covers })).toEqual([])
    put(join(dist, "assets", "record-sleeve-Zz9.webp"), "an uncredited photo")
    expect(checkBundle(dist, shippedWallpapers(looks, proposals), { trials: [], covers })).toEqual([expect.stringContaining("no credited music-player cover")])
  })

  it("fails a record photo when no credits are given, and a credited cover's bytes named as a wallpaper", () => {
    put(join(dist, "assets", "record-turntable-Ab1.webp"), "a credited record photo")
    expect(check()).toEqual([expect.stringContaining("no credited music-player cover")])
    rmSync(join(dist, "assets", "record-turntable-Ab1.webp"))
    const covers = new Set([createHash("sha256").update("a credited record photo").digest("hex")])
    put(join(dist, "assets", "wallpaper-Cv1.webp"), "a credited record photo")
    expect(checkBundle(dist, shippedWallpapers(looks, proposals), { trials: [], covers })).toEqual([expect.stringContaining("no look's wallpaper")])
  })

  it("the command line reads the lab's real credits.json and trusts its covers", () => {
    const real = coverCredits(COVERS_DIR)
    expect(real.errors).toEqual([])
    expect(real.hashes.size).toBeGreaterThan(0)
  })

  it("fails a tree without its page, and a missing tree", () => {
    rmSync(join(dist, "index.html"))
    expect(check()).toEqual(["index.html: missing"])
    expect(checkBundle(join(root, "nope"), new Set())).toEqual([expect.stringContaining("no bundle directory")])
  })
})

describe("vite-licenses: the package a bundled module comes from", () => {
  it.each([
    ["/b/lab/node_modules/.pnpm/three@0.187.0/node_modules/three/build/three.module.js", "/b/lab/node_modules/.pnpm/three@0.187.0/node_modules/three"],
    ["/b/lab/node_modules/.pnpm/x/node_modules/@fontsource/inter/latin-400.css?inline", "/b/lab/node_modules/.pnpm/x/node_modules/@fontsource/inter"],
    ["C:\\b\\node_modules\\vue\\dist\\vue.js", "C:/b/node_modules/vue"],
  ])("%s is %s", (id, dir) => {
    expect(packageDir(id)).toBe(dir)
  })

  it.each([["/b/lab/src/main.ts"], ["\0vite/preload-helper.js"], ["/b/node_modules/@scope"], ["/b/node_modules/"]])("%s is the lab's own (or no package)", (id) => {
    expect(packageDir(id)).toBeNull()
  })
})
