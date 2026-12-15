// The music player's album art: real photographs of records by named
// people, checked in small beside a credits.json that names each one's
// source, photographer and licence. No generated cover motif is left.
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { COVER_LICENSES, coverCredits, coverNotice, FREE_WALLPAPER_LICENSES } from "../scripts/check-bundle.mjs"

const CLIENTS = fileURLToPath(new URL("../src/scene/clients/", import.meta.url))
const COVERS = join(CLIENTS, "covers")
const music = readFileSync(join(CLIENTS, "Music.vue"), "utf8")
const credits = JSON.parse(readFileSync(join(COVERS, "credits.json"), "utf8")) as {
  photos: { file: string; title: string; photographer: string; profile: string; taken: string; page: string; original: string; evidence: string[]; license: string; licenseUrl: string; sha256: string; bytes: number; transforms: string[] }[]
}

/** A WebP's pixel size from its header (VP8, VP8L or VP8X). */
function webpSize(b: Buffer): { w: number; h: number } {
  expect(b.toString("ascii", 0, 4)).toBe("RIFF")
  expect(b.toString("ascii", 8, 12)).toBe("WEBP")
  const chunk = b.toString("ascii", 12, 16)
  if (chunk === "VP8 ") return { w: b.readUInt16LE(26) & 0x3fff, h: b.readUInt16LE(28) & 0x3fff }
  if (chunk === "VP8L") {
    const v = b.readUInt32LE(21)
    return { w: (v & 0x3fff) + 1, h: ((v >> 14) & 0x3fff) + 1 }
  }
  if (chunk === "VP8X") return { w: b.readUIntLE(24, 3) + 1, h: b.readUIntLE(27, 3) + 1 }
  throw new Error(`unknown WebP chunk ${chunk}`)
}

describe("the music player's album art", () => {
  it("draws no generated cover motif: no wallpaper generator, no procedural art builder", () => {
    expect(music).not.toMatch(/from "\.\/art"|useArt\(|wallpaper\/render|renderSpec|svgDataUrl/)
    expect(existsSync(join(CLIENTS, "art.ts")), "the procedural cover builder is gone").toBe(false)
  })

  it("shows only checked-in record photos, the now-playing cover and every queue thumbnail", () => {
    const imports = [...music.matchAll(/^import (\w+) from "\.\/covers\/([\w-]+\.webp)"$/gm)].map((m) => ({ name: m[1]!, file: m[2]! }))
    expect(imports.length).toBeGreaterThan(0)
    for (const i of imports) expect(credits.photos.map((p) => p.file), i.file).toContain(i.file)
    // Every <img> draws one of those imports, directly or as its queue row's art.
    const names = new Set(imports.map((i) => i.name))
    const srcs = [...music.matchAll(/<img[^>]*:src="([^"]+)"/g)].map((m) => m[1]!)
    expect(srcs.length).toBeGreaterThanOrEqual(2)
    for (const s of srcs) expect(names.has(s) || s === "q.art", `<img :src="${s}">`).toBe(true)
    const rows = music.match(/\{ n: "[^"]+"/g)!.length
    const arts = [...music.matchAll(/\bart: (\w+)/g)].map((m) => m[1]!)
    expect(arts).toHaveLength(rows)
    for (const a of arts) expect(names.has(a), `queue art ${a}`).toBe(true)
    expect(music).not.toMatch(/data:image|\.svg"/)
  })

  it("the now-playing cover is the large photo, never a queue row's thumbnail", () => {
    const src = music.match(/<img class="cover" :src="(\w+)"/)?.[1]
    expect(src, "the now-playing <img> binds an imported photo by name").toBeDefined()
    const file = music.match(new RegExp(`^import ${src} from "\\./covers/([\\w-]+\\.webp)"$`, "m"))?.[1]
    expect(file, `${src} is an imported cover`).toBeDefined()
    const { w } = webpSize(readFileSync(join(COVERS, file!)))
    const drawn = Number(music.match(/\.cover \{[^}]*?width: (\d+)px/)![1])
    expect(w, `${file} is drawn at ${drawn} px`).toBe(2 * drawn)
  })

  it("every cover file is credited, and every credit names its source, photographer and an allowed licence", () => {
    const files = readdirSync(COVERS).filter((f) => f !== "credits.json")
    expect(files.length).toBeGreaterThan(0)
    expect(credits.photos.map((p) => p.file).sort()).toEqual(files.sort())
    for (const p of credits.photos) {
      expect(p.title, p.file).not.toBe("")
      expect(p.photographer, p.file).not.toBe("")
      expect(p.page, p.file).toMatch(/^https:\/\//)
      expect(p.original, p.file).toMatch(/^https:\/\//)
      // The licence evidence: the Commons page, and the pre-June-2017 Wayback snapshots it links.
      expect(p.evidence, p.file).toContain(p.page)
      expect(p.evidence.filter((u) => /^https:\/\/web\.archive\.org\/web\/2017(0[1-5]|060[1-4])/.test(u)).length, `${p.file} has pre-June-2017 snapshots`).toBeGreaterThanOrEqual(2)
      expect(p.licenseUrl, p.file).toMatch(/^https?:\/\//)
      expect(COVER_LICENSES, p.file).toContain(p.license)
      // Taken before 2022 by a named photographer: not AI.
      expect(p.taken < "2022-01-01", `${p.file} taken ${p.taken}`).toBe(true)
      expect(p.transforms.length, p.file).toBeGreaterThan(0)
    }
    expect(coverCredits(COVERS).errors).toEqual([])
  })

  it("the files are small WebPs, at most twice the size they are drawn at", () => {
    // The now-playing cover is drawn at 168 px, a queue thumbnail at 34 px.
    const drawn = Number(music.match(/\.cover \{[^}]*?width: (\d+)px/)![1])
    const thumb = Number(music.match(/\.thumb \{[^}]*?width: (\d+)px/)![1])
    for (const p of credits.photos) {
      const b = readFileSync(join(COVERS, p.file))
      expect(p.file).toMatch(/\.webp$/)
      expect(b.byteLength, p.file).toBe(p.bytes)
      expect(b.byteLength, p.file).toBeLessThanOrEqual(32 * 1024)
      const { w, h } = webpSize(b)
      expect(w, p.file).toBe(h)
      expect(w, p.file).toBeLessThanOrEqual(2 * Math.max(drawn, thumb))
      expect(w, p.file).toBeGreaterThanOrEqual(2 * Math.min(drawn, thumb))
    }
  })

  it("a credits entry with a licence outside the allowed set, a wrong hash or a missing file is refused", () => {
    const tmp = { photos: credits.photos.map((p) => ({ ...p })) }
    tmp.photos[0]!.license = "CC-BY-SA-3.0"
    tmp.photos[1]!.sha256 = "0".repeat(64)
    tmp.photos.push({ ...tmp.photos[2]!, file: "record-missing.webp" })
    const { errors, hashes } = coverCredits(COVERS, tmp)
    expect(errors).toEqual([expect.stringContaining("CC-BY-SA-3.0"), expect.stringContaining("sha256"), expect.stringContaining("record-missing.webp")])
    // Only the entry that passes every check is trusted by the bundle gate.
    expect(hashes.size).toBe(credits.photos.length - 2)
  })

  it("a credits entry with no licence evidence, http-only evidence or no transforms is refused", () => {
    const tmp = { photos: credits.photos.map((p) => ({ ...p })) as Record<string, unknown>[] }
    tmp.photos[0]!.evidence = (credits.photos[0]!.evidence).map((u) => u.replace(/^https:/, "http:"))
    delete tmp.photos[1]!.evidence
    delete tmp.photos[2]!.transforms
    tmp.photos.push({ ...credits.photos[2]! })
    const { errors, hashes } = coverCredits(COVERS, tmp as unknown as typeof credits)
    expect(errors).toEqual([expect.stringContaining("evidence must list"), expect.stringContaining("evidence must list"), expect.stringContaining("transforms must say")])
    expect(errors[0]).toContain(credits.photos[0]!.file)
    expect(errors[1]).toContain(credits.photos[1]!.file)
    expect(errors[2]).toContain(credits.photos[2]!.file)
    // Only the intact copy is trusted by the bundle gate.
    expect(hashes).toEqual(new Set([credits.photos[2]!.sha256]))
  })

  it("a credits entry with empty evidence, empty transforms or a blank transform is refused", () => {
    const tmp = { photos: credits.photos.map((p) => ({ ...p })) }
    tmp.photos[0]!.evidence = []
    tmp.photos[1]!.transforms = []
    tmp.photos[2]!.transforms = [...credits.photos[2]!.transforms, ""]
    tmp.photos.push({ ...credits.photos[2]!, transforms: ["  "] })
    tmp.photos.push({ ...credits.photos[1]! })
    const { errors, hashes } = coverCredits(COVERS, tmp)
    expect(errors).toEqual([expect.stringContaining("evidence must list"), expect.stringContaining("transforms must say"), expect.stringContaining("transforms must say"), expect.stringContaining("transforms must say")])
    expect(errors[0]).toContain(credits.photos[0]!.file)
    expect(errors[1]).toContain(credits.photos[1]!.file)
    expect(errors[2]).toContain(credits.photos[2]!.file)
    expect(errors[3]).toContain(credits.photos[2]!.file)
    // Only the intact copy is trusted by the bundle gate.
    expect(hashes).toEqual(new Set([credits.photos[1]!.sha256]))
  })

  it("the credits it checked come back with the verdict, so the notices need no second read", () => {
    const read = coverCredits(COVERS)
    expect(read.credits).toEqual(credits)
    const given = { photos: credits.photos.map((p) => ({ ...p })) }
    expect(coverCredits(COVERS, given).credits).toBe(given)
    const missing = coverCredits(join(COVERS, "no-such-dir"))
    expect(missing.credits).toBeNull()
    expect(missing.errors).toEqual([expect.stringContaining("cannot read")])
    // vite-licenses.ts builds the notice from that one read.
    const plugin = readFileSync(fileURLToPath(new URL("../vite-licenses.ts", import.meta.url)), "utf8")
    expect(plugin).toContain("coverNotice(credited.credits")
    expect(plugin).not.toMatch(/readFileSync\(join\(COVERS_DIR/)
  })

  it("a cover may carry only a licence nixpkgs calls free, the ones the lab's and the docs site's packages declare", () => {
    // nix/lib/look-wallpaper-licenses.nix: CC BY 4.0 and CC0 beside MIT. The
    // Unsplash License is unfree (redistributable), so it never qualifies.
    expect([...COVER_LICENSES].sort()).toEqual([...FREE_WALLPAPER_LICENSES].sort())
    expect(COVER_LICENSES).not.toContain("Unsplash")
    for (const p of credits.photos) expect(FREE_WALLPAPER_LICENSES, p.file).toContain(p.license)
  })

  it("a cover credited under the Unsplash License is refused, so its bytes never reach the bundle", () => {
    const tmp = { photos: credits.photos.map((p) => ({ ...p })) }
    tmp.photos[0]!.license = "Unsplash"
    tmp.photos[0]!.licenseUrl = "https://unsplash.com/license"
    const { errors, hashes } = coverCredits(COVERS, tmp)
    expect(errors).toEqual([expect.stringContaining('licence "Unsplash" is not one of')])
    expect(errors[0]).toContain(credits.photos[0]!.file)
    expect(hashes.has(credits.photos[0]!.sha256)).toBe(false)
    expect(hashes.size).toBe(credits.photos.length - 1)
  })

  it("the bundle's notices credit each photo: title, photographer, source and licence", () => {
    const text = coverNotice(credits)
    for (const p of credits.photos) {
      expect(text).toContain(p.title)
      expect(text).toContain(p.photographer)
      expect(text).toContain(p.page)
      expect(text).toContain(p.license)
      expect(text).toContain(`Modified: cropped and resized (${p.transforms.join("; ")})`)
    }
  })
})
