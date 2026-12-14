// The asset intake (scripts/asset-intake.mjs), the provenance gate
// (scripts/check-assets.mjs) and the loader hook (src/assets/index.ts),
// end to end on in-test fixtures (tests/asset-fixtures.ts).

import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import fs, { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs"
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { Document, Format, NodeIO } from "@gltf-transform/core"
import { KHRMeshQuantization } from "@gltf-transform/extensions"
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest"
import { EDGE_SHARE_MAX, POLYHAVEN, SOURCE_TRIS_MAX, budget, fetchPolyHaven, intake, processDocument, readFile, type Endpoints } from "../scripts/asset-intake.mjs"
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
    const junk = join(scratch(), "junk.glb")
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
    // Only looks' own scenes: afterglow and linen wear photos, so today none.
    for (const f of sceneFiles()) expect(f).toMatch(/\/looks\/[^/]+\/wallpaper\.scene\.json$/)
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

describe("security: local files (--file)", () => {
  /** Write the fixture as a .gltf with external files; `edit` may change its JSON first. */
  async function gltfDir(edit: (json: Record<string, any>) => void = () => {}, opts: { ao?: boolean } = {}) {
    const d = scratch()
    const doc = await new NodeIO().readBinary(await fixtureGlb({ subdiv: 2, ao: opts.ao }))
    const { json, resources } = await new NodeIO().writeJSON(doc, { format: Format.GLTF, basename: "rock" })
    for (const [name, bytes] of Object.entries(resources)) writeFileSync(join(d, name), bytes)
    edit(json as Record<string, any>)
    const file = join(d, "rock.gltf")
    writeFileSync(file, JSON.stringify(json))
    return { d, file }
  }

  it("reads a plain .gltf with its buffer beside it, without touching dropped textures", async () => {
    const { d, file } = await gltfDir()
    for (const f of readdirSync(d)) if (f.endsWith(".png")) unlinkSync(join(d, f))
    const out = await processDocument(await readFile(file), { tris: 5000 })
    expect(out.tris).toBe(320)
  })

  it("reads a base64 data: buffer", async () => {
    const { file } = await gltfDir((j) => {
      const bin = readFileSync(join(dirname(file0), j.buffers[0].uri))
      j.buffers[0].uri = `data:application/octet-stream;base64,${bin.toString("base64")}`
    })
    expect((await processDocument(await readFile(file), { tris: 5000 })).tris).toBe(320)
  })
  let file0 = ""
  beforeAll(async () => {
    file0 = (await gltfDir()).file
  })

  it("refuses buffer URIs outside the file's directory, other schemes and non-regular files", async () => {
    const outside = join(scratch(), "secret.bin")
    writeFileSync(outside, Buffer.alloc(4096))
    for (const uri of ["../secret.bin", "sub/../../secret.bin", "%2E%2E/secret.bin", outside, "file:///etc/passwd", "http://example.com/x.bin", "\\\\server\\share\\x.bin"]) {
      const { file } = await gltfDir((j) => (j.buffers[0].uri = uri))
      await expect(readFile(file), uri).rejects.toThrow(/is not a plain relative path beside the file/)
    }
    const { d, file } = await gltfDir((j) => (j.buffers[0].uri = "link.bin"))
    symlinkSync(outside, join(d, "link.bin"))
    await expect(readFile(file)).rejects.toThrow(/link.bin is not a regular file/)
    const { d: d2, file: f2 } = await gltfDir((j) => (j.buffers[0].uri = "sub/rock.bin"))
    symlinkSync(dirname(outside), join(d2, "sub"))
    writeFileSync(join(dirname(outside), "rock.bin"), readFileSync(join(d2, "rock.bin")))
    await expect(readFile(f2)).rejects.toThrow(/leaves the file's directory/)
  })

  it("caps the bytes read across the file and its buffers", async () => {
    const { file } = await gltfDir()
    const size = statSync(file).size
    await expect(readFile(file, { bytes: budget(size + 100) })).rejects.toThrow(/buffer 0: over the \d+-byte source limit/)
    await expect(readFile(file, { bytes: budget(size - 1) })).rejects.toThrow(/over the \d+-byte source limit/)
  })

  it("refuses a sparse or view-less accessor that declares more than the file could hold", async () => {
    const { file } = await gltfDir((j) => {
      j.accessors.push({ type: "VEC4", componentType: 5126, count: 50_000_000 })
    })
    await expect(readFile(file)).rejects.toThrow(/accessors declare over \d+ bytes together/)
    const { file: f2 } = await gltfDir((j) => {
      j.accessors.push({ type: "VEC3", componentType: 5126, count: 100_000_000, sparse: { count: 1, indices: { bufferView: 0, componentType: 5125 }, values: { bufferView: 0 } } })
    })
    await expect(readFile(f2)).rejects.toThrow(/accessors declare over \d+ bytes together/)
    const { file: f3 } = await gltfDir((j) => {
      j.accessors[0].count = 100_000
    })
    await expect(readFile(f3)).rejects.toThrow(/accessor 0 runs past its buffer view/)
    const { file: f4 } = await gltfDir((j) => {
      j.bufferViews[0].byteLength = 1 << 30
    })
    await expect(readFile(f4)).rejects.toThrow(/buffer view 0 runs past its buffer/)
  })

  /** Add an external buffer file of `bytes` and a view over it; returns the view's index. */
  function addView(d: string, j: Record<string, any>, name: string, bytes: Uint8Array, view: Record<string, unknown> = {}) {
    writeFileSync(join(d, name), bytes)
    j.buffers.push({ uri: name, byteLength: bytes.length })
    j.bufferViews.push({ buffer: j.buffers.length - 1, byteLength: bytes.length, ...view })
    return j.bufferViews.length - 1
  }

  it("bounds accessors that share one buffer view (glTF-Transform copies each)", async () => {
    const { d, file } = await gltfDir()
    const j = JSON.parse(readFileSync(file, "utf8"))
    const big = 3 * 1024 * 1024
    const v = addView(d, j, "big.bin", new Uint8Array(big))
    for (let i = 0; i < 30; i++) j.accessors.push({ bufferView: v, type: "SCALAR", componentType: 5126, count: big / 4 })
    writeFileSync(file, JSON.stringify(j))
    await expect(readFile(file)).rejects.toThrow(/accessor \d+: accessors declare over 67108864 bytes together/)
  })

  it("refuses a byteStride smaller than the accessor's element", async () => {
    const { d, file } = await gltfDir()
    const j = JSON.parse(readFileSync(file, "utf8"))
    const v = addView(d, j, "narrow.bin", new Uint8Array(4096), { byteStride: 4 })
    j.accessors.push({ bufferView: v, type: "MAT4", componentType: 5126, count: 1000 })
    writeFileSync(file, JSON.stringify(j))
    await expect(readFile(file)).rejects.toThrow(/byteStride 4 is smaller than its 64-byte element/)
    const { file: f2 } = await gltfDir((jj) => (jj.bufferViews[0].byteStride = 6))
    await expect(readFile(f2)).rejects.toThrow(/buffer view 0 has a bad byteStride/)
  })

  it("refuses sparse indices or values that would inherit the accessor's byteOffset", async () => {
    const { d, file } = await gltfDir()
    const j = JSON.parse(readFileSync(file, "utf8"))
    const iv = addView(d, j, "sparse-ix.bin", new Uint8Array(new Uint16Array([1, 0]).buffer))
    const vv = addView(d, j, "sparse-val.bin", new Uint8Array(64))
    const base = addView(d, j, "base.bin", new Uint8Array(64))
    j.accessors.push({ bufferView: base, byteOffset: 8, type: "SCALAR", componentType: 5126, count: 10, sparse: { count: 1, indices: { bufferView: iv, componentType: 5123 }, values: { bufferView: vv, byteOffset: 0 } } })
    writeFileSync(file, JSON.stringify(j))
    await expect(readFile(file)).rejects.toThrow(/sets a byteOffset but its sparse indices or values do not/)
  })

  it("refuses sparse indices past the accessor's end", async () => {
    const { d, file } = await gltfDir()
    const j = JSON.parse(readFileSync(file, "utf8"))
    const ix = new Uint8Array(new Uint16Array([9999, 0]).buffer)
    const iv = addView(d, j, "sparse-ix.bin", ix)
    const vv = addView(d, j, "sparse-val.bin", new Uint8Array(4))
    j.accessors.push({ type: "SCALAR", componentType: 5126, count: 10, sparse: { count: 1, indices: { bufferView: iv, componentType: 5123 }, values: { bufferView: vv } } })
    writeFileSync(file, JSON.stringify(j))
    await expect(readFile(file)).rejects.toThrow(/sparse index 9999 is past its 10 elements/)
  })

  it("refuses malformed extension lists and a meshopt buffer view not listed in extensionsUsed", async () => {
    const { file } = await gltfDir((j) => (j.extensionsUsed = "EXT_meshopt_compression"))
    await expect(readFile(file)).rejects.toThrow(/extensionsUsed is not a list of names/)
    const { file: f2 } = await gltfDir((j) => (j.extensionsRequired = { a: 1 }))
    await expect(readFile(f2)).rejects.toThrow(/extensionsRequired is not a list of names/)
    const { file: f3 } = await gltfDir((j) => (j.bufferViews[0].extensions = { EXT_meshopt_compression: { buffer: 0, byteLength: 4, byteStride: 4, count: 1, mode: "ATTRIBUTES" } }))
    await expect(readFile(f3)).rejects.toThrow(/buffer view 0 uses EXT_meshopt_compression/)
  })

  it("refuses compressed geometry and too many buffers", async () => {
    const { file } = await gltfDir((j) => (j.extensionsUsed = ["EXT_meshopt_compression"]))
    await expect(readFile(file)).rejects.toThrow(/EXT_meshopt_compression \(compressed geometry\)/)
    const { file: f2 } = await gltfDir((j) => (j.extensionsRequired = ["KHR_draco_mesh_compression"]))
    await expect(readFile(f2)).rejects.toThrow(/KHR_draco_mesh_compression/)
    const { file: f3 } = await gltfDir((j) => {
      for (let i = 0; i < 16; i++) j.buffers.push({ ...j.buffers[0] })
    })
    await expect(readFile(f3)).rejects.toThrow(/more than 16 buffers/)
  })
})

describe("security: triangle counts", () => {
  /** One mesh of `indices` over a 4-vertex quad, instanced by `nodes` nodes. */
  function quadDoc(indices: number[], nodes = 1) {
    const d = new Document()
    const buf = d.createBuffer()
    const prim = d
      .createPrimitive()
      .setAttribute("POSITION", d.createAccessor().setType("VEC3").setArray(new Float32Array([0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 1])).setBuffer(buf))
      .setIndices(d.createAccessor().setType("SCALAR").setArray(new Uint32Array(indices)).setBuffer(buf))
    const mesh = d.createMesh().addPrimitive(prim)
    const scene = d.createScene()
    for (let i = 0; i < nodes; i++) scene.addChild(d.createNode(`n${i}`).setMesh(mesh))
    d.getRoot().setDefaultScene(scene)
    return d
  }

  it("drops exact duplicate triangles, rotations included, and keeps the opposite winding", async () => {
    const tri = [0, 1, 2, 1, 2, 0, 2, 0, 1]
    const many = Array.from({ length: 1000 }, () => tri).flat()
    const out = await processDocument(quadDoc([...many, 0, 2, 1, 0, 2, 3]), { tris: 5000 })
    expect(out.tris).toBe(3)
  })

  it("refuses an edge shared by more than 16 triangles (a fan), and accepts a closed mesh", async () => {
    expect(EDGE_SHARE_MAX).toBe(16)
    /** `n` triangles (0, 1, k) fanned around the edge 0-1. */
    const fan = (n: number) => {
      const d = new Document()
      const buf = d.createBuffer()
      const pos = [0, 0, 0, 1, 0, 0]
      const ix: number[] = []
      for (let k = 0; k < n; k++) {
        const t = (k / n) * 2 * Math.PI
        pos.push(0.5, Math.cos(t), Math.sin(t))
        ix.push(0, 1, k + 2)
      }
      const prim = d
        .createPrimitive()
        .setAttribute("POSITION", d.createAccessor().setType("VEC3").setArray(new Float32Array(pos)).setBuffer(buf))
        .setIndices(d.createAccessor().setType("SCALAR").setArray(new Uint32Array(ix)).setBuffer(buf))
      d.getRoot().setDefaultScene(d.createScene().addChild(d.createNode().setMesh(d.createMesh().addPrimitive(prim))))
      return d
    }
    await expect(processDocument(fan(100))).rejects.toThrow(/an edge is shared by more than 16 triangles/)
    await expect(processDocument(fan(16), { tris: 5000 })).resolves.toMatchObject({ tris: 16 })
    // the welded icosphere: every edge shared by exactly two triangles
    await expect(processDocument(await new NodeIO().read(src))).resolves.toMatchObject({ tris: 1500 })
  })

  it("refuses a source over the triangle cap, before reading its indices and across instancing nodes", async () => {
    expect(SOURCE_TRIS_MAX).toBe(2_000_000)
    const dup = Array.from({ length: 3001 }, () => [0, 1, 2]).flat()
    await expect(processDocument(quadDoc(dup), { sourceTrisMax: 3000 })).rejects.toThrow(/the source has over 3000 triangles/)
    const hundred = Array.from({ length: 100 }, (_, i) => (i % 2 ? [0, 1, 2] : [0, 2, 3])).flat()
    await expect(processDocument(quadDoc(hundred, 40), { sourceTrisMax: 3000 })).rejects.toThrow(/the source has over 3000 triangles \(counting every node that instances a mesh\)/)
    await expect(processDocument(quadDoc(hundred, 30), { sourceTrisMax: 3000 })).resolves.toMatchObject({ tris: 2 })
  })
})

describe("security: fetching (--fetch)", () => {
  type Route = (req: IncomingMessage, res: ServerResponse) => void
  const routes = new Map<string, Route>()
  let server: Server
  let base = ""
  let endpoints: Endpoints
  let aborted = false
  const md5 = (b: Uint8Array) => createHash("md5").update(b).digest("hex")
  const send = (body: Uint8Array | string, type = "application/octet-stream"): Route => (_q, r) => {
    r.writeHead(200, { "content-type": type, "content-length": Buffer.byteLength(body) })
    r.end(body)
  }
  let gltf = new Uint8Array(), bin = new Uint8Array()

  beforeAll(async () => {
    server = createServer((req, res) => {
      const r = routes.get(req.url ?? "")
      if (r) r(req, res)
      else {
        res.writeHead(404)
        res.end()
      }
    })
    await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok))
    const port = (server.address() as AddressInfo).port
    base = `http://127.0.0.1:${port}`
    endpoints = { api: base, downloadHosts: [`127.0.0.1:${port}`], protocols: ["http:"] }
    const doc = await new NodeIO().readBinary(await fixtureGlb({ subdiv: 2 }))
    const { json, resources } = await new NodeIO().writeJSON(doc, { format: Format.GLTF, basename: "rock" })
    gltf = new TextEncoder().encode(JSON.stringify(json))
    bin = resources["rock.bin"]!
    routes.set("/info/rock_01", send(JSON.stringify({ type: 2, authors: { "Ada Stone": "All" } }), "application/json"))
    routes.set("/dl/rock.gltf", send(gltf))
    routes.set("/dl/rock.bin", send(bin))
    routes.set("/dl/moved.bin", (_q, r) => {
      r.writeHead(302, { location: "/dl/rock.bin" })
      r.end()
    })
    routes.set("/dl/elsewhere.bin", (_q, r) => {
      r.writeHead(302, { location: `http://localhost:${port}/dl/rock.bin` })
      r.end()
    })
    routes.set("/dl/endless.gltf", (req, r) => {
      r.writeHead(200, { "content-type": "application/octet-stream" }) // chunked: no content-length
      const chunk = Buffer.alloc(16 * 1024, 32)
      const t = setInterval(() => r.write(chunk), 1)
      req.on("close", () => {
        clearInterval(t)
        aborted = true
      })
    })
  })
  afterAll(() => {
    server.closeAllConnections()
    server.close()
  })

  /** Serve a files listing whose glTF and buffer entries take `over`. */
  function listing(over: { gltf?: Record<string, unknown>; bin?: Record<string, unknown> } = {}) {
    const files = {
      gltf: {
        "1k": {
          gltf: {
            url: `${base}/dl/rock.gltf`,
            md5: md5(gltf),
            include: { "rock.bin": { url: `${base}/dl/rock.bin`, md5: md5(bin), ...over.bin }, "textures/x.jpg": { url: "https://evil.example/x.jpg" } },
            ...over.gltf,
          },
        },
      },
    }
    routes.set("/files/rock_01", send(JSON.stringify(files), "application/json"))
  }

  it("fetches one model from the allowed hosts and checks md5", async () => {
    listing()
    const got = await fetchPolyHaven("rock_01", { endpoints })
    expect(got.author).toBe("Ada Stone")
    expect(got.url).toBe("https://polyhaven.com/a/rock_01")
    expect((await processDocument(got.doc, { tris: 5000 })).tris).toBe(320)
    const d = scratch()
    const e = await intake({ id: "ph-rock", source: "polyhaven", fetch: "rock_01", assetsDir: d, retrieved: "2026-12-01", endpoints })
    expect(e).toMatchObject({ author: "Ada Stone", evidence: "https://polyhaven.com/license" })
    expect(checkAssets({ assetsDir: d, scenes: [] }).errors).toEqual([])
  })

  it("follows a redirect on the same host and refuses one to another host", async () => {
    listing({ bin: { url: `${base}/dl/moved.bin` } })
    await expect(fetchPolyHaven("rock_01", { endpoints })).resolves.toMatchObject({ author: "Ada Stone" })
    listing({ bin: { url: `${base}/dl/elsewhere.bin` } })
    await expect(fetchPolyHaven("rock_01", { endpoints })).rejects.toThrow(/localhost:\d+ is not an allowed host/)
  })

  it("refuses a download URL off the allow-list, or not https by default", async () => {
    listing({ gltf: { url: "https://evil.example/rock.gltf" } })
    await expect(fetchPolyHaven("rock_01", { endpoints })).rejects.toThrow(/evil.example is not an allowed host/)
    listing({ bin: { url: base.replace("127.0.0.1", "localhost") + "/dl/rock.bin" } })
    await expect(fetchPolyHaven("rock_01", { endpoints })).rejects.toThrow(/is not an allowed host/)
    await expect(fetchPolyHaven("rock_01", { endpoints: { ...endpoints, protocols: ["https:"] } })).rejects.toThrow(/is not https:/)
    expect(POLYHAVEN).toEqual({ api: "https://api.polyhaven.com", downloadHosts: ["dl.polyhaven.org"], protocols: ["https:"] })
  })

  it("requires the API's md5 and refuses a mismatch", async () => {
    listing({ bin: { md5: undefined } })
    await expect(fetchPolyHaven("rock_01", { endpoints })).rejects.toThrow(/gives no md5 for buffer rock.bin/)
    listing({ gltf: { md5: "0".repeat(32) } })
    await expect(fetchPolyHaven("rock_01", { endpoints })).rejects.toThrow(/glTF's md5 does not match/)
  })

  it("stops reading at the byte cap with no content-length, and caps buffers across files", async () => {
    listing({ gltf: { url: `${base}/dl/endless.gltf` } })
    await expect(fetchPolyHaven("rock_01", { endpoints, bytes: budget(256 * 1024) })).rejects.toThrow(/over the 262144-byte limit/)
    await expect.poll(() => aborted).toBe(true)
    listing()
    await expect(fetchPolyHaven("rock_01", { endpoints, bytes: budget(gltf.length + 10) })).rejects.toThrow(/buffer rock.bin: .*over the \d+-byte/)
  })
})

describe("security: scenes, symlinks and writes", () => {
  it("walks a scene nested far deeper than the call stack without throwing", () => {
    let deep: unknown = "asset:deep"
    for (let i = 0; i < 200_000; i++) deep = i % 2 ? [deep] : { x: deep }
    expect(assetRefs({ a: deep, b: "asset:top" })).toEqual(["deep", "top"])
  })

  it("check-assets refuses symlinks and directories in lab/assets/", async () => {
    const d = scratch()
    await intake({ id: "rock", file: src, assetsDir: d, ...kenney })
    const elsewhere = join(scratch(), "x.glb")
    writeFileSync(elsewhere, readFileSync(join(d, "rock.glb")))
    symlinkSync(elsewhere, join(d, "boat.glb"))
    mkdirSync(join(d, "sub"))
    expect(checkAssets({ assetsDir: d, scenes: [], root: d }).errors).toEqual([
      "boat.glb: not a regular file (a symlink or directory; lab/assets/ holds plain files only)",
      "sub: not a regular file (a symlink or directory; lab/assets/ holds plain files only)",
    ])
    // a listed asset that is a symlink
    unlinkSync(join(d, "boat.glb"))
    rmSync(join(d, "sub"), { recursive: true })
    renameSync(join(d, "rock.glb"), elsewhere)
    symlinkSync(elsewhere, join(d, "rock.glb"))
    expect(checkAssets({ assetsDir: d, scenes: [], root: d }).errors).toEqual(["rock.glb: not a regular file (a symlink or directory; lab/assets/ holds plain files only)"])
  })

  it("the intake refuses to write through a symlinked glb or manifest", async () => {
    const d = scratch()
    const victim = join(scratch(), "victim")
    writeFileSync(victim, "keep me")
    symlinkSync(victim, join(d, "rock.glb"))
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, replace: true })).rejects.toThrow(/rock.glb is not a regular file/)
    unlinkSync(join(d, "rock.glb"))
    writeFileSync(victim, JSON.stringify({ assets: [] }))
    symlinkSync(victim, join(d, "manifest.json"))
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney })).rejects.toThrow(/manifest.json is not a regular file/)
    expect(readFileSync(victim, "utf8")).toBe(JSON.stringify({ assets: [] }))
  })

  it("refuses to overwrite an unlisted <id>.glb without --replace", async () => {
    const d = scratch()
    writeFileSync(join(d, "rock.glb"), "someone's file")
    await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney })).rejects.toThrow(/rock.glb exists but is not in the manifest/)
    expect(readFileSync(join(d, "rock.glb"), "utf8")).toBe("someone's file")
    await intake({ id: "rock", file: src, assetsDir: d, ...kenney, replace: true })
    expect(checkAssets({ assetsDir: d, scenes: [] }).errors).toEqual([])
  })

  it("when the restore fails too, the error says where the old glb is", async () => {
    const d = scratch()
    await intake({ id: "rock", file: src, assetsDir: d, ...kenney })
    const before = readFileSync(join(d, "rock.glb"))
    const real = fs.renameSync
    const spy = vi.spyOn(fs, "renameSync").mockImplementation((from, to) => {
      if (String(to).endsWith("manifest.json")) throw new Error("disk full")
      if (String(from).endsWith(".bak")) throw new Error("still full")
      real(from, to)
    })
    let msg = ""
    try {
      await intake({ id: "rock", file: src, assetsDir: d, ...kenney, tris: 100, replace: true }).catch((e: Error) => (msg = e.message))
    } finally {
      spy.mockRestore()
    }
    expect(msg).toMatch(/writing the manifest failed \(disk full\), and so did putting the old glb back \(still full\): the old rock.glb is at .*\.rock\.glb\.\d+\.bak; move it to .*rock\.glb by hand/)
    const bak = readdirSync(d).find((f) => f.endsWith(".bak"))!
    expect(readFileSync(join(d, bak)).equals(before)).toBe(true)
    expect(readdirSync(d).filter((f) => f.endsWith(".tmp"))).toEqual([])
  })

  it("a failed manifest write leaves the old glb and manifest in step, and no temp files", async () => {
    const d = scratch()
    await intake({ id: "rock", file: src, assetsDir: d, ...kenney })
    const before = { glb: readFileSync(join(d, "rock.glb")), manifest: readFileSync(join(d, "manifest.json"), "utf8") }
    const real = fs.renameSync
    const spy = vi.spyOn(fs, "renameSync").mockImplementation((from, to) => {
      if (String(to).endsWith("manifest.json")) throw new Error("disk full")
      real(from, to)
    })
    try {
      await expect(intake({ id: "rock", file: src, assetsDir: d, ...kenney, tris: 100, replace: true })).rejects.toThrow(/disk full/)
      await expect(intake({ id: "pebble", file: src, assetsDir: d, ...kenney })).rejects.toThrow(/disk full/)
    } finally {
      spy.mockRestore()
    }
    expect(readFileSync(join(d, "rock.glb")).equals(before.glb)).toBe(true)
    expect(readFileSync(join(d, "manifest.json"), "utf8")).toBe(before.manifest)
    expect(readdirSync(d).sort()).toEqual(["manifest.json", "rock.glb"])
    expect(checkAssets({ assetsDir: d, scenes: [] }).errors).toEqual([])
  })
})
