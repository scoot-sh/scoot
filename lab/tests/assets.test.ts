// The asset intake (scripts/asset-intake.mjs), the provenance gate
// (scripts/check-assets.mjs) and the loader hook (src/assets/index.ts),
// end to end on in-test fixtures (tests/asset-fixtures.ts).

import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync, unlinkSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { NodeIO } from "@gltf-transform/core"
import { KHRMeshQuantization } from "@gltf-transform/extensions"
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { intake, processDocument } from "../scripts/asset-intake.mjs"
import { ALLOWED_LICENSES, ASSET_BYTES_MAX, ENTRY_KEYS, SOURCES, TOTAL_BYTES_MAX, TRIS_MAX, assetRefs, entryErrors, inspectGlb, manifestErrors, type AssetEntry } from "../scripts/assets-rules.mjs"
import { checkAssets, sceneFiles } from "../scripts/check-assets.mjs"
import { assetIndex, assetById, assetRefId } from "../src/assets/index.ts"
import { fixtureGlb } from "./asset-fixtures.ts"

const sha = (b: Uint8Array) => createHash("sha256").update(b).digest("hex")
const tmp: string[] = []
const scratch = () => {
  const d = mkdtempSync(join(tmpdir(), "scoot-assets-"))
  tmp.push(d)
  return d
}
afterAll(() => {
  for (const d of tmp) rmSync(d, { recursive: true, force: true })
})

const readDoc = (b: Uint8Array) => new NodeIO().registerExtensions([KHRMeshQuantization]).readBinary(b)

/** World-space triangles of a processed asset, decoded. */
async function decode(glb: Uint8Array) {
  const doc = await readDoc(glb)
  const node = doc.getRoot().listNodes()[0]!
  const prim = node.getMesh()!.listPrimitives()[0]!
  const pos = prim.getAttribute("POSITION")!
  const t = node.getTranslation(), s = node.getScale()
  const p = [0, 0, 0]
  const verts: number[][] = []
  for (let i = 0; i < pos.getCount(); i++) {
    pos.getElement(i, p)
    verts.push([p[0]! * s[0] + t[0], p[1]! * s[1] + t[1], p[2]! * s[2] + t[2]])
  }
  const ix = prim.getIndices()!
  let volume = 0
  for (let i = 0; i < ix.getCount(); i += 3) {
    const [a, b, c] = [verts[ix.getScalar(i)]!, verts[ix.getScalar(i + 1)]!, verts[ix.getScalar(i + 2)]!]
    volume += (a[0]! * (b[1]! * c[2]! - b[2]! * c[1]!) - a[1]! * (b[0]! * c[2]! - b[2]! * c[0]!) + a[2]! * (b[0]! * c[1]! - b[1]! * c[0]!)) / 6
  }
  const lo = [0, 1, 2].map((k) => Math.min(...verts.map((v) => v[k]!)))
  const hi = [0, 1, 2].map((k) => Math.max(...verts.map((v) => v[k]!)))
  return { doc, prim, verts, lo, hi, volume }
}

let src = ""
let srcAo = ""
let srcMirror = ""
const kenney = { source: "kenney", url: "https://kenney.nl/assets/nature-kit", retrieved: "2026-12-01" }

beforeAll(async () => {
  const d = scratch()
  src = join(d, "rock.glb")
  srcAo = join(d, "rock-ao.glb")
  srcMirror = join(d, "rock-mirror.glb")
  writeFileSync(src, await fixtureGlb())
  writeFileSync(srcAo, await fixtureGlb({ ao: true }))
  writeFileSync(srcMirror, await fixtureGlb({ mirrored: true }))
})

describe("asset intake", () => {
  it("is deterministic: the same input gives the same bytes, in-process and from the CLI", async () => {
    const a = scratch(), b = scratch(), c = scratch()
    const ea = await intake({ id: "rock", file: src, assetsDir: a, ...kenney })
    const eb = await intake({ id: "rock", file: src, assetsDir: b, ...kenney })
    const script = fileURLToPath(new URL("../scripts/asset-intake.mjs", import.meta.url))
    execFileSync(process.execPath, [script, "--id", "rock", "--source", "kenney", "--file", src, "--url", kenney.url, "--retrieved", kenney.retrieved, "--assets-dir", c])
    const ga = readFileSync(join(a, "rock.glb")), gb = readFileSync(join(b, "rock.glb")), gc = readFileSync(join(c, "rock.glb"))
    expect(gb.equals(ga)).toBe(true)
    expect(gc.equals(ga)).toBe(true)
    expect(ea).toEqual(eb)
    expect(ea.sha256).toBe(sha(ga))
    expect(readFileSync(join(c, "manifest.json"), "utf8")).toBe(readFileSync(join(a, "manifest.json"), "utf8"))
  })

  it("strips materials, textures and every attribute but position, and quantizes", async () => {
    const d = scratch()
    const e = await intake({ id: "rock", file: src, assetsDir: d, ...kenney })
    const glb = readFileSync(join(d, "rock.glb"))
    const { doc, prim, lo, hi } = await decode(glb)
    expect(doc.getRoot().listMaterials()).toHaveLength(0)
    expect(doc.getRoot().listTextures()).toHaveLength(0)
    expect(prim.listSemantics()).toEqual(["POSITION"])
    expect(prim.getAttribute("POSITION")!.getArray()).toBeInstanceOf(Int16Array)
    expect(prim.getIndices()!.getArray()).toBeInstanceOf(Uint16Array)
    expect(doc.getRoot().listExtensionsRequired().map((x) => x.extensionName)).toEqual(["KHR_mesh_quantization"])
    // normalized: longest side 1, centered on x/z, base at y 0 (to int16 precision)
    expect(Math.max(hi[0]! - lo[0]!, hi[1]! - lo[1]!, hi[2]! - lo[2]!)).toBeCloseTo(1, 3)
    expect(lo[1]).toBeCloseTo(0, 3)
    expect((lo[0]! + hi[0]!) / 2).toBeCloseTo(0, 3)
    expect((lo[2]! + hi[2]!) / 2).toBeCloseTo(0, 3)
    expect(e).toMatchObject({ id: "rock", license: "CC0-1.0", author: "Kenney", evidence: "https://kenney.nl/support", bytes: glb.length })
    expect(e.tris).toBeLessThanOrEqual(1500)
    expect(e.tris).toBeGreaterThan(1000)
    expect(Object.keys(e)).toEqual(ENTRY_KEYS)
    expect(e.transforms.some((t) => t.startsWith("simplify 5120->"))).toBe(true)
    expect(inspectGlb(glb)).toEqual({ tris: e.tris, errors: [] })
  })

  it("honors --tris and leaves a mesh under the cap undecimated", async () => {
    const small = await processDocument(await new NodeIO().read(src), { tris: 200 })
    expect(small.tris).toBeLessThanOrEqual(200)
    const under = await new NodeIO().readBinary(await fixtureGlb({ subdiv: 3 }))
    const whole = await processDocument(under, { tris: 1500 })
    expect(whole.tris).toBe(1280)
    expect(whole.transforms.some((t) => t.startsWith("simplify"))).toBe(false)
  })

  it("keeps winding outward under a mirrored transform", async () => {
    const a = await decode((await processDocument(await new NodeIO().read(src), { tris: 5000 })).glb)
    const m = await decode((await processDocument(await new NodeIO().read(srcMirror), { tris: 5000 })).glb)
    expect(Math.sign(a.volume)).not.toBe(0)
    expect(Math.sign(m.volume)).toBe(Math.sign(a.volume))
  })

  it("keeps the occlusion map as a per-vertex _AO byte with --ao", async () => {
    const out = await processDocument(await new NodeIO().read(srcAo), { ao: true })
    const { prim } = await decode(out.glb)
    const ao = prim.getAttribute("_AO")!
    expect(ao.getArray()).toBeInstanceOf(Uint8Array)
    expect(ao.getNormalized()).toBe(true)
    const vals = new Set(Array.from(ao.getArray()!))
    expect(vals.has(40)).toBe(true)
    expect(vals.has(255)).toBe(true)
    await expect(processDocument(await new NodeIO().read(src), { ao: true })).rejects.toThrow(/no primitive has an occlusion texture/)
  })

  it("takes one node's subtree with --node", async () => {
    const out = await processDocument(await new NodeIO().read(src), { node: "rock" })
    expect(out.transforms[0]).toMatch(/take node rock/)
    await expect(processDocument(await new NodeIO().read(src), { node: "boat" })).rejects.toThrow(/no node has that name/)
  })

  it("refuses licenses off the allow-list, unknown sources and a license a source does not grant", async () => {
    const d = scratch()
    for (const license of ["GPL-3.0-only", "CC-BY-4.0", "CC-BY-SA-4.0"])
      await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, license })).rejects.toThrow(/is refused: the lab takes CC0-1.0 or MIT only/)
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, license: "MIT" })).rejects.toThrow(/kenney assets are CC0-1.0/)
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, source: "sketchfab" })).rejects.toThrow(/--source must be one of/)
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, url: "https://example.com/rock" })).rejects.toThrow(/url host example.com is not kenney.nl/)
    await expect(intake({ id: "rock", fetch: "rock_01", assetsDir: d, ...kenney })).rejects.toThrow(/--fetch works for polyhaven only/)
    await expect(intake({ id: "rock", fetch: "rock_01", assetsDir: d, ...kenney, source: "polyhaven", ao: true })).rejects.toThrow(/--ao needs the occlusion map/)
    await expect(intake({ id: "Rock_1", file: src, assetsDir: d, ...kenney })).rejects.toThrow(/--id must match/)
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, tris: 0 })).rejects.toThrow(/--tris/)
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, tris: TRIS_MAX + 1 })).rejects.toThrow(/--tris/)
    // nothing was written by any refusal
    expect(readdirSync(d)).toEqual([])
  })

  it("refuses an existing id unless --replace, and keeps the manifest sorted", async () => {
    const d = scratch()
    await intake({ id: "rock-b", file: src, assetsDir: d, ...kenney })
    await intake({ id: "rock-a", file: src, assetsDir: d, ...kenney, tris: 300 })
    await expect(intake({ id: "rock-b", file: src, assetsDir: d, ...kenney })).rejects.toThrow(/already in the manifest/)
    await intake({ id: "rock-b", file: src, assetsDir: d, ...kenney, tris: 100, replace: true })
    const m = JSON.parse(readFileSync(join(d, "manifest.json"), "utf8")) as { assets: AssetEntry[] }
    expect(m.assets.map((e) => e.id)).toEqual(["rock-a", "rock-b"])
    expect(m.assets[1]!.tris).toBeLessThanOrEqual(100)
    expect(checkAssets({ assetsDir: d, scenes: [] }).errors).toEqual([])
  })

  it("refuses a file that is not glTF", async () => {
    const d = scratch()
    const junk = join(d, "junk.glb")
    writeFileSync(junk, "not a model")
    await expect(intake({ id: "junk", file: junk, assetsDir: d, ...kenney })).rejects.toThrow(/cannot read as glTF/)
    await expect(intake({ id: "junk", file: join(d, "x.zip"), assetsDir: d, ...kenney })).rejects.toThrow()
  })
})

describe("check-assets", () => {
  let good = ""
  beforeAll(async () => {
    good = scratch()
    await intake({ id: "rock", file: src, assetsDir: good, ...kenney })
  })
  const copy = () => {
    const d = scratch()
    cpSync(good, d, { recursive: true })
    return d
  }
  const manifestOf = (d: string) => JSON.parse(readFileSync(join(d, "manifest.json"), "utf8")) as { assets: Record<string, unknown>[] }
  const rewrite = (d: string, f: (e: Record<string, unknown>) => void) => {
    const m = manifestOf(d)
    f(m.assets[0]!)
    writeFileSync(join(d, "manifest.json"), JSON.stringify(m))
  }
  const errs = (d: string, scenes: string[] = []) => checkAssets({ assetsDir: d, scenes, root: d }).errors

  it("passes a clean intake", () => {
    expect(errs(good)).toEqual([])
  })

  it("passes the repository's own assets and scenes", () => {
    const r = checkAssets()
    expect(r.errors).toEqual([])
    expect(sceneFiles().length).toBeGreaterThan(10)
  })

  it("catches a hash mismatch", () => {
    const d = copy()
    const f = join(d, "rock.glb")
    const b = readFileSync(f)
    b[b.length - 1] = b[b.length - 1]! ^ 0xff
    writeFileSync(f, b)
    expect(errs(d)).toEqual([expect.stringMatching(/^rock: sha256 [0-9a-f]{64} does not match the manifest's/)])
  })

  it("catches an unlisted file and a listed file that is missing", () => {
    const d = copy()
    writeFileSync(join(d, "boat.glb"), readFileSync(join(d, "rock.glb")))
    writeFileSync(join(d, "notes.txt"), "hi")
    expect(errs(d)).toEqual(["boat.glb: not in the manifest (every file in lab/assets/ is a listed <id>.glb)", "notes.txt: not in the manifest (every file in lab/assets/ is a listed <id>.glb)"])
    const e = copy()
    unlinkSync(join(e, "rock.glb"))
    expect(errs(e)).toEqual(["rock: listed, but rock.glb is missing"])
  })

  it("refuses GPL and CC-BY licenses", () => {
    for (const license of ["GPL-3.0-only", "CC-BY-4.0"]) {
      const d = copy()
      rewrite(d, (e) => (e.license = license))
      expect(errs(d)).toEqual([`rock: license "${license}" is not on the allow-list (CC0-1.0, MIT)`])
    }
  })

  it("enforces the per-asset and total size caps", () => {
    const d = copy()
    const big = Buffer.alloc(ASSET_BYTES_MAX + 1, 7)
    writeFileSync(join(d, "rock.glb"), big)
    rewrite(d, (e) => {
      e.bytes = big.length
      e.sha256 = sha(big)
    })
    const out = errs(d)
    expect(out).toContain(`rock: ${ASSET_BYTES_MAX + 1} bytes is over the ${ASSET_BYTES_MAX}-byte cap`)
    expect(out).toContain("rock: not a glb (bad magic)")
    const base = manifestOf(good).assets[0]!
    const many = Array.from({ length: Math.ceil(TOTAL_BYTES_MAX / ASSET_BYTES_MAX) + 1 }, (_, i) => ({ ...base, id: `rock-${String(i).padStart(2, "0")}`, bytes: ASSET_BYTES_MAX }))
    expect(manifestErrors({ assets: many })).toEqual([expect.stringMatching(/^manifest: assets total \d+ bytes, over the 4194304-byte cap$/)])
  })

  it("catches an unknown or malformed asset id in a scene", () => {
    const d = copy()
    const scene = join(scratch(), "x.scene.json")
    writeFileSync(scene, JSON.stringify({ layers: [{ prop: "asset:rock" }, { props: [{ prop: "asset:nope" }] }, { prop: "asset:Bad_Id" }], label: "asset" }))
    const at = (d2: string, scenes: string[]) => checkAssets({ assetsDir: d2, scenes, root: join(scene, "..") }).errors
    expect(at(d, [scene])).toEqual(['x.scene.json: "asset:nope" is not in lab/assets/manifest.json', 'x.scene.json: "asset:Bad_Id" is not a valid asset id'])
    writeFileSync(scene, "{ not json")
    expect(at(d, [scene])).toEqual([expect.stringMatching(/^x\.scene\.json: /)])
  })

  it("catches a tris mismatch, a glb carrying materials and a mangled manifest, without throwing", async () => {
    const d = copy()
    rewrite(d, (e) => (e.tris = 7))
    expect(errs(d)).toEqual([expect.stringMatching(/^rock: has \d+ triangles, the manifest says 7$/)])
    const raw = Buffer.from(await fixtureGlb({ subdiv: 1 }))
    writeFileSync(join(d, "rock.glb"), raw)
    rewrite(d, (e) => Object.assign(e, { bytes: raw.length, sha256: sha(raw), tris: 80 }))
    expect(errs(d)).toEqual(["rock: carries materials (the intake strips them)", "rock: carries textures (the intake strips them)", "rock: carries images (the intake strips them)", "rock: carries samplers (the intake strips them)"])
    writeFileSync(join(d, "manifest.json"), "[1,")
    expect(errs(d)).toHaveLength(1)
    for (const m of [null, [], { assets: "x" }, { assets: [null, 3] }, { assets: [], extra: 1 }]) {
      writeFileSync(join(d, "manifest.json"), JSON.stringify(m))
      expect(errs(d).length).toBeGreaterThan(0)
    }
  })

  it("checks each entry's fields: keys, sort order, duplicates, dates, source and host", () => {
    const base = manifestOf(good).assets[0]!
    expect(entryErrors(base)).toEqual([])
    expect(entryErrors({ ...base, extra: 1 })).toEqual(['rock: unknown key "extra"'])
    expect(entryErrors({ ...base, retrieved: "2026-02-30" })).toEqual(["rock: retrieved must be a YYYY-MM-DD date"])
    expect(entryErrors({ ...base, source: "scoot" })).toEqual(["rock: source scoot only takes MIT", "rock: evidence for scoot must be LICENSE", "rock: url host kenney.nl is not github.com"])
    expect(entryErrors({ ...base, url: "http://kenney.nl/x" })).toEqual(["rock: url must be an https URL"])
    expect(entryErrors({ ...base, transforms: [] })).toEqual(["rock: transforms must be a non-empty list of strings"])
    expect(manifestErrors({ assets: [{ ...base, id: "b" }, { ...base, id: "a" }] })).toEqual(["a: manifest must be sorted by id (after b)"])
    expect(manifestErrors({ assets: [base, base] })).toEqual(["rock: duplicate id"])
  })

  it("finds asset references anywhere in a scene", () => {
    expect(assetRefs({ a: ["asset:x", { b: "asset:y" }], c: "assets", d: 3, e: null })).toEqual(["x", "y"])
  })
})

describe("the manifest schema", () => {
  const schema = JSON.parse(readFileSync(fileURLToPath(new URL("../assets/manifest.schema.json", import.meta.url)), "utf8"))
  const entry = schema.$defs.entry
  it("states the same entry shape and limits as assets-rules.mjs", () => {
    expect(entry.required).toEqual(ENTRY_KEYS)
    expect(Object.keys(entry.properties)).toEqual(ENTRY_KEYS)
    expect(entry.properties.license.enum).toEqual(ALLOWED_LICENSES)
    expect(entry.properties.source.enum).toEqual(Object.keys(SOURCES))
    expect(entry.properties.evidence.enum).toEqual(Object.values(SOURCES).map((s) => s.evidence))
    expect(entry.properties.tris.maximum).toBe(TRIS_MAX)
    expect(entry.properties.bytes.maximum).toBe(ASSET_BYTES_MAX)
  })
})

describe("assetById", () => {
  const bytes = new Uint8Array([1, 2, 3, 4])
  const entry: AssetEntry = { id: "pebble", source: "scoot", url: "https://github.com/scoot-sh/scoot", author: "scoot", license: "MIT", evidence: "LICENSE", sha256: sha(bytes), retrieved: "2026-12-01", tris: 1, bytes: 4, transforms: ["t"] }

  it("refuses an id the manifest does not list", () => {
    expect(assetById("nope")).toEqual({ ok: false, error: "asset:nope is not in lab/assets/manifest.json" })
    expect(assetRefId("asset:pebble")).toBe("pebble")
    expect(assetRefId("pebble")).toBeNull()
  })

  it("loads bytes that match the manifest and refuses any that do not", async () => {
    const ok = assetIndex([entry], async () => bytes)("pebble")
    expect(ok.ok).toBe(true)
    if (!ok.ok) return
    expect(await ok.load()).toEqual({ ok: true, entry, bytes })
    const tampered = assetIndex([entry], async () => new Uint8Array([1, 2, 3, 5]))("pebble")
    if (!tampered.ok) throw new Error("unexpected")
    expect(await tampered.load()).toEqual({ ok: false, error: expect.stringMatching(/^asset:pebble: sha256 [0-9a-f]{64} does not match the manifest$/) })
    const short = assetIndex([entry], async () => new Uint8Array([1, 2]).buffer)("pebble")
    if (!short.ok) throw new Error("unexpected")
    expect(await short.load()).toEqual({ ok: false, error: "asset:pebble: 2 bytes, the manifest says 4" })
    const gone = assetIndex([entry], async () => {
      throw new Error("404")
    })("pebble")
    if (!gone.ok) throw new Error("unexpected")
    expect(await gone.load()).toEqual({ ok: false, error: "asset:pebble: cannot read pebble.glb (404)" })
  })

  it("refuses a manifest entry whose file is not bundled", async () => {
    const r = assetIndex([entry])("pebble")
    if (!r.ok) throw new Error("unexpected")
    expect(await r.load()).toEqual({ ok: false, error: "asset:pebble: cannot read pebble.glb (not bundled)" })
  })
})
