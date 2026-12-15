// A look's `credits` and `license` describe its picture (afterglow's credit
// ESO's photo, under CC BY 4.0). Whatever replaces that picture in the lab
// (a composed scene, the Scene tab, a kept Generate variant, generateLook,
// an uploaded photo, a look made from an image) drops both, as resolved.rs
// does for a child look that sets [wallpaper] without stating its own, so
// an exported look never credits a picture it no longer holds. What keeps
// the picture (a repaint from seeds, a redraw of the slot's own scene with
// its subject in the same third) keeps both, whole.
import { nextTick } from "vue"
import { beforeAll, beforeEach, describe, expect, it } from "vitest"
import { addSceneLook, SCENE_LOOK } from "./scene-look"
import { presetByName } from "../src/tokens/presets"
import { resolveLook } from "../src/tokens/resolve"
import { validateLook } from "../src/tokens/validate"
import { lookFromPixels } from "../src/look-from-image"
import type { Look, PaletteRole } from "../src/tokens/schema"

// A localStorage the store can save to (node has none).
const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}

let d: typeof import("../src/design")
let st: typeof import("../src/state")
let g: typeof import("../src/generate")
let lab: typeof import("../src/agent").lab

beforeAll(async () => {
  const w = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
  w.window ??= globalThis
  w.document ??= {}
  w.document.modelContext ??= { registerTool: async () => {} }
  st = await import("../src/state")
  d = await import("../src/design")
  g = await import("../src/generate")
  lab = (await import("../src/agent")).lab
  addSceneLook()
})

const scene = (composition?: "left" | "center" | "right") => ({
  version: 1,
  seed: 4,
  ...(composition ? { composition } : {}),
  layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.45, r: 90 }],
})
const seeds = { base: "#14161c", accent: "#e0a458", contrast: 65 }
const PHOTO_LOOKS = ["afterglow", "linen"] as const

const shipped = (name: string) => presetByName(name)!.look
const creditsOf = (look: Look) => ({ credits: look.credits, license: look.license })
const none = { credits: undefined, license: undefined }
const tomlOf = (slot: "a" | "b" = "a") => (d.exportBundle(slot) as { toml: string }).toml
/** The exported look.toml has neither a credits nor a license line. */
const exportsNoCredits = (toml: string) => {
  expect(toml).not.toMatch(/^credits\s*=/m)
  expect(toml).not.toMatch(/^license\s*=/m)
  expect(toml).not.toMatch(/ESO|Kornmesser|Kutsaiev|CC-BY|CC0/)
}

/** A scene look whose own scene carries a credit of its own (a hand-drawn scene, say). */
function creditedSceneLook() {
  st.applyPreset(SCENE_LOOK, "a", { fresh: true })
  st.state.look.credits = ["Scene: drawn by Ada Stone"]
  st.state.look.license = "MIT"
}

beforeEach(async () => {
  st.state.drafts = {}
  st.state.photo = null
  st.state.output = "1920x1080"
  st.state.compare = null
  st.applyPreset("afterglow", "a", { fresh: true })
  await nextTick()
})

describe("the shipped looks credit their photos (the premise)", () => {
  for (const name of PHOTO_LOOKS)
    it(`${name} carries credits and a license, and exports them`, () => {
      st.applyPreset(name, "a", { fresh: true })
      expect(st.state.look.credits?.length).toBeGreaterThan(0)
      expect(st.state.look.license).toBe(shipped(name).license)
      expect(tomlOf()).toMatch(/^credits = \[/m)
      expect(tomlOf()).toMatch(/^license = /m)
    })
})

describe("a scene composed over a photo look drops the photo's credits and license", () => {
  for (const name of PHOTO_LOOKS)
    it(`over ${name} (lab.composeWallpaper), and the exported look.toml has neither`, async () => {
      st.applyPreset(name, "a", { fresh: true })
      const r = await d.composeWallpaper(scene())
      expect(r.ok).toBe(true)
      expect(creditsOf(st.state.look)).toEqual(none)
      exportsNoCredits(tomlOf())
    })

  it("says what it dropped, and says nothing when there was nothing to drop", async () => {
    const r = (await d.composeWallpaper(scene())) as { ok: true; credits?: unknown }
    expect(r.credits).toEqual({ dropped: shipped("afterglow").credits, license: shipped("afterglow").license })
    const again = (await d.composeWallpaper(scene("left"))) as typeof r
    expect(again.ok).toBe(true)
    expect(again.credits).toBeUndefined()
  })

  it("through the Scene tab's call (lab.composeWallpaper with a slot and no variant)", async () => {
    const r = await lab.composeWallpaper(scene("left"), "a")
    expect(r.ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual(none)
    exportsNoCredits(tomlOf())
  })

  it("through a kept Generate-tab variant (a restyle) over a photo look", async () => {
    const spec = g.generateScene({ spec: scene(), style: "duotone", seed: 77 })
    expect("spec" in spec).toBe(true)
    const r = await g.keepVariant((spec as { spec: unknown }).spec, "a", seeds)
    expect(r.ok, JSON.stringify(r)).toBe(true)
    expect(creditsOf(st.state.look)).toEqual(none)
    exportsNoCredits(tomlOf())
  })

  it("leaves a look with no credits valid as a user's look, and exports it", async () => {
    expect((await d.composeWallpaper(scene())).ok).toBe(true)
    expect(validateLook(st.state.look, "user")).toEqual([])
    const b = d.exportBundle("a") as { ok: boolean; scene: string | null }
    expect(b.ok).toBe(true)
    expect(b.scene).not.toBeNull()
  })

  it("a refused compose leaves the credits and license as they were", async () => {
    const heavy = { version: 1, layers: [{ type: "halftone", step: 6 }, ...Array.from({ length: 12 }, () => ({ type: "water" }))] }
    expect((await d.composeWallpaper(heavy)).ok).toBe(false)
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })

  it("composing into slot B leaves slot A's credits alone", async () => {
    st.applyPreset("linen", "b", { fresh: true })
    expect((await d.composeWallpaper(scene(), "b")).ok).toBe(true)
    expect(creditsOf(st.state.compare!.look)).toEqual(none)
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
    exportsNoCredits(tomlOf("b"))
  })
})

describe("generateLook over a photo look", () => {
  for (const name of PHOTO_LOOKS) {
    it(`from ${name} with a scene: neither the base's credits nor its license`, () => {
      const r = d.generateLook({ seeds, name: "harbor", from: name, wallpaperSpec: scene() })
      expect(r.ok, JSON.stringify(r)).toBe(true)
      expect(creditsOf(st.state.look)).toEqual(none)
      exportsNoCredits(tomlOf())
    })

    it(`from ${name} with no scene (a solid color replaces the photo): neither`, () => {
      const r = d.generateLook({ seeds, name: "harbor", from: name })
      expect(r.ok, JSON.stringify(r)).toBe(true)
      expect(st.state.look.wallpaper?.color).toBeDefined()
      expect(st.state.look.wallpaper?.image).toBeUndefined()
      expect(creditsOf(st.state.look)).toEqual(none)
      exportsNoCredits(tomlOf())
    })
  }

  it("a clean start keeps the seeded look's own MIT license (it never had a photo)", () => {
    const r = d.generateLook({ seeds, name: "harbor", from: null })
    expect(r.ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual({ credits: undefined, license: "MIT" })
  })

  it("a refused generateLook leaves the slot's credits as they were", () => {
    const r = d.generateLook({ seeds, name: "harbor", from: "linen", wallpaperSpec: { version: 1, layers: [{ type: "nope" }] } })
    expect(r.ok).toBe(false)
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })
})

describe("a photo the user uploads as the wallpaper", () => {
  it("replaces the picture and drops the base's credits and license", () => {
    const r = d.uploadWallpaper("my photo.jpg", "blob:fake-photo", "a")
    expect(r).toEqual({ ok: true, file: "my-photo.jpg" })
    expect(st.state.look.wallpaper?.image).toBe("my-photo.jpg")
    expect(st.state.uploads["my-photo.jpg"]).toBe("blob:fake-photo")
    expect(creditsOf(st.state.look)).toEqual(none)
    exportsNoCredits(tomlOf())
  })

  it("into slot B leaves slot A's credits alone", () => {
    st.applyPreset("linen", "b", { fresh: true })
    expect(d.uploadWallpaper("p.png", "blob:p", "b").ok).toBe(true)
    expect(creditsOf(st.state.compare!.look)).toEqual(none)
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })

  it("into slot B with compare off changes nothing", () => {
    expect(d.uploadWallpaper("p.png", "blob:p", "b")).toMatchObject({ ok: false })
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })

  it("a look made from an image over a photo look carries neither (as `--from-image --base` writes it)", () => {
    const base = shipped("afterglow")
    const px = { width: 8, height: 8, rgb: Array.from({ length: 64 }, (_, i) => [40 + i, 30, 90 + i]).flat() }
    const { look } = lookFromPixels(px, { name: "mine", file: "mine.jpg", source: "mine.jpg" }, { look: base, palette: resolveLook(base).palette as Record<PaletteRole, string> })
    expect(creditsOf(look)).toEqual(none)
  })
})

describe("the Look tab's wallpaper fields (setLookToken) and lab.setToken(s)", () => {
  it("a wallpaper color replacing the photo drops its credits and license", () => {
    expect(d.setLookToken("wallpaper.color", "#223344", "a")).toBeNull()
    expect(st.state.look.wallpaper).toMatchObject({ color: "#223344" })
    expect(st.state.look.wallpaper?.image).toBeUndefined()
    expect(creditsOf(st.state.look)).toEqual(none)
    exportsNoCredits(tomlOf())
  })

  it("a typed image name replacing the photo drops them", () => {
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
    exportsNoCredits(tomlOf())
  })

  it("clearing the image drops them", () => {
    expect(d.setLookToken("wallpaper.image", undefined, "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("the same image set again keeps them", () => {
    expect(d.setLookToken("wallpaper.image", shipped("afterglow").wallpaper!.image, "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })

  it("a color changed under no image keeps the look's own license", () => {
    st.state.look.wallpaper = { color: "#101010" }
    st.state.look.license = "MIT"
    delete st.state.look.credits
    expect(d.setLookToken("wallpaper.color", "#202020", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual({ credits: undefined, license: "MIT" })
  })

  it("a token that is not the picture keeps them", () => {
    expect(d.setLookToken("palette.accent", "#ff8800", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.mode", "fit", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })

  it("a refused value changes nothing", () => {
    expect(d.setLookToken("wallpaper.color", "not a color", "a")).not.toBeNull()
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })

  it("a color then a Seeds repaint never leaves the photo's credit beside another license", async () => {
    expect(d.setLookToken("wallpaper.color", "#223344", "a")).toBeNull()
    expect((await d.reseedLook(seeds, "a")).ok).toBe(true)
    expect(st.state.look.credits).toBeUndefined()
  })

  it("a repaint keeps a credited look's license even under no image (never a credit beside the seeds' MIT)", () => {
    st.state.look.wallpaper = { color: "#101010" }
    st.state.look.credits = ["Wallpaper: someone"]
    st.state.look.license = "CC-BY-4.0"
    expect(d.seedLook(seeds, "a").ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual({ credits: ["Wallpaper: someone"], license: "CC-BY-4.0" })
  })

  it("lab.setToken drops them for a new image", () => {
    expect(lab.setToken("wallpaper.image", "mine.jpg", "a").ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("lab.setTokens keeps a license given with the new picture, before or after it", () => {
    expect(lab.setTokens({ license: "CC0-1.0", "wallpaper.image": "mine.jpg" }, "a").ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual({ credits: undefined, license: "CC0-1.0" })
    st.applyPreset("afterglow", "a", { fresh: true })
    expect(lab.setTokens({ "wallpaper.image": "mine.jpg", license: "CC0-1.0" }, "a").ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual({ credits: undefined, license: "CC0-1.0" })
  })
})

// A license the user types in the Look tab, then a new picture: the license
// they just stated is the new picture's, so it stays; the old picture's
// credits still go. One typed before the last picture change described that
// picture, so the next change drops it as usual.
describe("a license typed in the Look tab before a picture change", () => {
  const typed = { credits: undefined, license: "CC0-1.0" }

  it("is kept when the image then changes, and the old picture's credits go", () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(typed)
    const toml = tomlOf()
    expect(toml).toMatch(/^license\s*=\s*"CC0-1.0"/m)
    expect(toml).not.toMatch(/^credits\s*=/m)
  })

  it("is kept when a wallpaper color then replaces the image", () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.color", "#223344", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(typed)
  })

  it("is kept when the image is then cleared", () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", undefined, "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(typed)
  })

  it("is kept when a photo is then uploaded", () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.uploadWallpaper("my photo.jpg", "blob:fake-photo", "a").ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual(typed)
  })

  it("is kept across edits that leave the picture alone", () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.setLookToken("palette.accent", "#ff8800", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", shipped("afterglow").wallpaper!.image, "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(typed)
  })

  it("covers one picture only: the next picture change drops it", () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "other.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("a cleared license stays cleared through the picture change", () => {
    expect(d.setLookToken("license", undefined, "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("a refused license does not count as typed: the old license still goes", () => {
    expect(d.setLookToken("license", "x".repeat(500), "a")).not.toBeNull()
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("one typed in slot A does not keep slot B's license", () => {
    st.applyPreset("linen", "b", { fresh: true })
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "b")).toBeNull()
    expect(creditsOf(st.state.compare!.look)).toEqual(none)
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(typed)
  })

  it("one typed before another look is loaded does not carry over", () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    st.applyPreset("linen", "a", { fresh: true })
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("one typed before a composed scene goes with the scene, and does not return", async () => {
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect((await d.composeWallpaper(scene("left"), "a")).ok).toBe(true)
    expect(st.state.look.license).toBeUndefined()
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("lab.setToken calls in that order keep it too", () => {
    expect(lab.setToken("license", "CC0-1.0", "a").ok).toBe(true)
    expect(lab.setToken("wallpaper.image", "mine.jpg", "a").ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual(typed)
  })

  for (const order of ["image first", "license first"] as const)
    it(`a license given with a picture in one lab.setTokens call (${order}) is that picture's: a later image-only call drops it`, () => {
      const batch: Record<string, unknown> =
        order === "image first" ? { "wallpaper.image": "a.jpg", license: "CC-BY-4.0" } : { license: "CC-BY-4.0", "wallpaper.image": "a.jpg" }
      expect(lab.setTokens(batch, "a").ok).toBe(true)
      expect(creditsOf(st.state.look)).toEqual({ credits: undefined, license: "CC-BY-4.0" })
      expect(lab.setTokens({ "wallpaper.image": "b.jpg" }, "a").ok).toBe(true)
      expect(creditsOf(st.state.look)).toEqual(none)
      // Nothing was carried: the batch stated the license with its picture.
      expect(d.keptLicenseNote("a")).toBeNull()
    })

  it("one typed under a solid color goes with a composed scene: the next image drops it", async () => {
    expect(d.setLookToken("wallpaper.image", undefined, "a")).toBeNull()
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect((await d.composeWallpaper(scene(), "a")).ok).toBe(true)
    expect(d.setLookToken("wallpaper.image", "mine.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })
})

// Carrying a typed license onto a new picture is never silent: the Look tab
// says so, so the user can change it if it was the old picture's.
describe("the Look tab's note when a typed license is carried onto a new picture", () => {
  const note = /^Kept license CC-BY-4\.0 for the new wallpaper: change it if it does not apply\.$/

  it("says so when a license typed for image A is carried onto image B", () => {
    expect(d.setLookToken("wallpaper.image", "a.jpg", "a")).toBeNull()
    expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
    expect(d.keptLicenseNote("a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "b.jpg", "a")).toBeNull()
    expect(st.state.look.license).toBe("CC-BY-4.0")
    expect(d.keptLicenseNote("a")).toMatch(note)
  })

  it("says so for an upload too", () => {
    expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
    expect(d.uploadWallpaper("p.png", "blob:p", "a").ok).toBe(true)
    expect(d.keptLicenseNote("a")).toMatch(note)
  })

  it("says nothing when no typed license was carried", () => {
    expect(d.setLookToken("wallpaper.image", "a.jpg", "a")).toBeNull()
    expect(d.keptLicenseNote("a")).toBeNull()
  })

  it("goes once the user edits the license, or the next picture change drops it", () => {
    expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "a.jpg", "a")).toBeNull()
    expect(d.setLookToken("license", "CC0-1.0", "a")).toBeNull()
    expect(d.keptLicenseNote("a")).toBeNull()
    expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "b.jpg", "a")).toBeNull()
    expect(d.keptLicenseNote("a")).toMatch(note)
    expect(d.setLookToken("wallpaper.image", "c.jpg", "a")).toBeNull()
    expect(d.keptLicenseNote("a")).toBeNull()
  })

  // The note fits whatever replaced the picture: an image, a solid color, nothing.
  for (const [what, change] of [
    ["another image", () => d.setLookToken("wallpaper.image", "b.jpg", "a")],
    ["a solid wallpaper color", () => d.setLookToken("wallpaper.color", "#223344", "a")],
    ["nothing", () => d.setLookToken("wallpaper.image", undefined, "a")],
  ] as const)
    it(`names the new wallpaper, not a picture, when ${what} replaces the image`, () => {
      expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
      expect(change()).toBeNull()
      expect(d.keptLicenseNote("a")).toMatch(note)
      expect(d.keptLicenseNote("a")).not.toMatch(/picture/)
    })

  it("belongs to its slot and its look", () => {
    st.applyPreset("linen", "b", { fresh: true })
    expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "a.jpg", "a")).toBeNull()
    expect(d.keptLicenseNote("b")).toBeNull()
    st.applyPreset("linen", "a", { fresh: true })
    expect(d.keptLicenseNote("a")).toBeNull()
  })
})

// lab.setTokens stops at the first refusal and keeps the tokens before it.
// A license it took with a wallpaper change is that wallpaper's all the
// same: the refusal must not leave it marked as typed, nor a note up.
describe("a lab.setTokens batch refused partway", () => {
  const refused = { "palette.accent": "not a color" }
  const note = /^Kept license CC-BY-4\.0 for the new wallpaper/

  for (const order of ["image first", "license first"] as const)
    it(`with a license and a new image (${order}) leaves no note, and the next wallpaper change drops the license`, () => {
      const batch: Record<string, unknown> =
        order === "image first"
          ? { "wallpaper.image": "a.jpg", license: "CC-BY-4.0", ...refused }
          : { license: "CC-BY-4.0", "wallpaper.image": "a.jpg", ...refused }
      expect(lab.setTokens(batch, "a").ok).toBe(false)
      expect(creditsOf(st.state.look)).toEqual({ credits: undefined, license: "CC-BY-4.0" })
      expect(d.keptLicenseNote("a")).toBeNull()
      expect(d.setLookToken("wallpaper.image", "b.jpg", "a")).toBeNull()
      expect(creditsOf(st.state.look)).toEqual(none)
      expect(d.keptLicenseNote("a")).toBeNull()
    })

  it("with a license and a solid color replacing the image leaves no note either", () => {
    expect(lab.setTokens({ license: "CC-BY-4.0", "wallpaper.color": "#223344", ...refused }, "a").ok).toBe(false)
    expect(d.keptLicenseNote("a")).toBeNull()
    expect(d.setLookToken("wallpaper.image", "b.jpg", "a")).toBeNull()
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("without a license keeps the note for a license typed earlier, which it carried", () => {
    expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
    expect(lab.setTokens({ "wallpaper.image": "a.jpg", ...refused }, "a").ok).toBe(false)
    expect(st.state.look.license).toBe("CC-BY-4.0")
    expect(d.keptLicenseNote("a")).toMatch(note)
  })

  it("at the license itself states none: a license typed earlier, carried by its image, keeps its note", () => {
    expect(d.setLookToken("license", "CC-BY-4.0", "a")).toBeNull()
    expect(lab.setTokens({ "wallpaper.image": "a.jpg", license: "x".repeat(500) }, "a").ok).toBe(false)
    expect(st.state.look.license).toBe("CC-BY-4.0")
    expect(d.keptLicenseNote("a")).toMatch(note)
  })

  it("with a license and no wallpaper change keeps it stated, as lab.setToken does", () => {
    expect(lab.setTokens({ license: "CC-BY-4.0", ...refused }, "a").ok).toBe(false)
    expect(d.setLookToken("wallpaper.image", "b.jpg", "a")).toBeNull()
    expect(st.state.look.license).toBe("CC-BY-4.0")
    expect(d.keptLicenseNote("a")).toMatch(note)
  })
})

describe("a scene over no picture keeps the look's own license", () => {
  it("a clean-start generateLook with a scene keeps the seeds' MIT and validates clean", () => {
    const r = d.generateLook({ seeds, name: "harbor", from: null, wallpaperSpec: scene() }) as { ok: boolean; validation: unknown[] }
    expect(r.ok, JSON.stringify(r)).toBe(true)
    expect(creditsOf(st.state.look)).toEqual({ credits: undefined, license: "MIT" })
    expect(r.validation).toEqual([])
  })

  it("a scene composed over a solid-color look keeps its license and says nothing dropped", async () => {
    expect(d.setLookToken("wallpaper.color", "#223344", "a")).toBeNull()
    st.state.look.license = "MIT"
    const r = (await d.composeWallpaper(scene())) as { ok: true; credits?: unknown }
    expect(r.ok).toBe(true)
    expect(r.credits).toBeUndefined()
    expect(st.state.look.license).toBe("MIT")
  })
})

describe("what keeps the picture keeps its credits and license, whole", () => {
  for (const name of PHOTO_LOOKS)
    it(`a repaint of ${name} from seeds keeps its photo, so its credits and its whole license (not MIT alone)`, async () => {
      st.applyPreset(name, "a", { fresh: true })
      const r = await d.reseedLook(seeds, "a")
      expect(r.ok).toBe(true)
      expect(st.state.look.wallpaper?.image).toBe(shipped(name).wallpaper?.image)
      expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped(name)))
      const toml = tomlOf()
      expect(toml).toContain(`license = ${JSON.stringify(shipped(name).license)}`)
      expect(toml).toMatch(/^credits = \[/m)
    })

  it("the Seeds tab's repaint (lab.generateFromSeeds) keeps them too", async () => {
    const r = await lab.generateFromSeeds(seeds, "a")
    expect(r.ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual(creditsOf(shipped("afterglow")))
  })

  it("a reseed redraws the slot's own scene and keeps that scene's credits", async () => {
    creditedSceneLook()
    const r = await d.reseedLook(seeds, "a")
    expect(r.ok).toBe(true)
    expect((r as { wallpaper: { ok: boolean } | null }).wallpaper?.ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual({ credits: ["Scene: drawn by Ada Stone"], license: "MIT" })
  })

  it("one of the scene's own variants keeps them (the same picture at another time)", async () => {
    creditedSceneLook()
    const r = await lab.composeWallpaper(st.state.look.lab!["wallpaper-scene"], "a", "night")
    expect(r.ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual({ credits: ["Scene: drawn by Ada Stone"], license: "MIT" })
  })

  it("a scene with its subject in another third is another picture: they go", async () => {
    creditedSceneLook()
    const r = (await d.composeWallpaper(scene("left"))) as { ok: true; credits?: unknown }
    expect(r.ok).toBe(true)
    expect(r.credits).toEqual({ dropped: ["Scene: drawn by Ada Stone"], license: "MIT" })
    expect(creditsOf(st.state.look)).toEqual(none)
  })

  it("a scene composed over an uploaded photo (even on a scene look) drops the photo's", async () => {
    creditedSceneLook()
    expect(d.uploadWallpaper("p.jpg", "blob:p", "a").ok).toBe(true)
    st.state.look.credits = ["Photo: mine"]
    expect((await d.composeWallpaper(scene("right"))).ok).toBe(true)
    expect(creditsOf(st.state.look)).toEqual(none)
  })
})
