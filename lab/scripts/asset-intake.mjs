#!/usr/bin/env node
// Bring one CC0 or MIT mesh into the lab as lab/assets/<id>.glb and record
// its provenance in lab/assets/manifest.json. See lab/README.md, "Assets".
//
//   node lab/scripts/asset-intake.mjs --id kenney-rock-03 --source kenney \
//     --file ~/Downloads/nature-kit/Models/GLTF/rock_largeA.glb \
//     --url https://kenney.nl/assets/nature-kit
//   node lab/scripts/asset-intake.mjs --id ph-boulder --source polyhaven --fetch rock_moss_set_01 --node rock_moss_set_01_a
//
// Options: --tris N (triangle cap, default 1500, at most 5000), --ao (keep
// the occlusion texture as a per-vertex _AO byte; PNG maps only), --node NAME
// (take one node's subtree), --license SPDX, --author NAME,
// --retrieved YYYY-MM-DD (default today, UTC), --replace (overwrite an
// existing id), --assets-dir DIR (tests).
//
// What it does to the mesh, in order: bakes node transforms, drops
// materials, textures, normals, UVs and every other attribute, welds equal
// vertices, decimates to the cap with meshoptimizer, normalizes (longest
// side 1, centered on x and z, base at y 0), and quantizes positions to
// int16 (KHR_mesh_quantization). The same input always gives the same bytes.

import { createHash } from "node:crypto"
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs"
import { dirname, extname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import { Document, Logger, NodeIO } from "@gltf-transform/core"
import { ALL_EXTENSIONS, KHRMeshQuantization } from "@gltf-transform/extensions"
import { MeshoptDecoder, MeshoptSimplifier } from "meshoptimizer"
import { ALLOWED_LICENSES, ASSET_BYTES_MAX, ENTRY_KEYS, ID_MAX, ID_RE, MANIFEST_FILE, SOURCES, TRIS_DEFAULT, TRIS_MAX, entryErrors, manifestErrors } from "./assets-rules.mjs"
import { readPng } from "./png.mjs"

const LAB = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const USER_AGENT = "scoot-lab-asset-intake"
/** The largest file the intake downloads or reads (64 MiB). */
const SOURCE_BYTES_MAX = 64 * 1024 * 1024
/** Decimation error bounds tried in turn, relative to the mesh's extent. */
const ERRORS = [0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1]

const quiet = new Logger(Logger.Verbosity.ERROR)

function readerIO() {
  return new NodeIO().setLogger(quiet).registerExtensions(ALL_EXTENSIONS).registerDependencies({ "meshopt.decoder": MeshoptDecoder })
}

/** Read a local .glb or .gltf (with its buffers beside it). */
export async function readFile(path) {
  const size = statSync(path).size
  if (size > SOURCE_BYTES_MAX) throw new Error(`${path}: ${size} bytes is over the ${SOURCE_BYTES_MAX}-byte source limit`)
  const ext = extname(path).toLowerCase()
  if (ext !== ".glb" && ext !== ".gltf") throw new Error(`${path}: want a .glb or .gltf file (unzip a kit first)`)
  try {
    return await readerIO().read(path)
  } catch (err) {
    throw new Error(`${path}: cannot read as glTF: ${err instanceof Error ? err.message : err}`)
  }
}

// --- geometry ---------------------------------------------------------------

/** One triangle list from a primitive's index order and draw mode. */
function triangles(prim, count) {
  const ix = prim.getIndices()
  const at = ix ? (i) => ix.getScalar(i) : (i) => i
  const n = ix ? ix.getCount() : count
  const out = []
  const mode = prim.getMode()
  if (mode === 4) for (let i = 0; i + 2 < n; i += 3) out.push(at(i), at(i + 1), at(i + 2))
  else if (mode === 5) for (let i = 0; i + 2 < n; i++) out.push(...(i % 2 === 0 ? [at(i), at(i + 1), at(i + 2)] : [at(i + 1), at(i), at(i + 2)]))
  else if (mode === 6) for (let i = 1; i + 1 < n; i++) out.push(at(0), at(i), at(i + 1))
  else throw new Error(`primitive mode ${mode} (points or lines) has no surface; pick a node without it (--node)`)
  for (const v of out) if (!Number.isInteger(v) || v < 0 || v >= count) throw new Error(`index ${v} is outside the primitive's ${count} vertices`)
  return out
}

/** Per-vertex occlusion bytes (255 = open) sampled from a PNG occlusion map. */
function sampleAo(prim, count, pngs) {
  const mat = prim.getMaterial()
  const tex = mat?.getOcclusionTexture()
  const info = mat?.getOcclusionTextureInfo()
  if (!mat || !tex || !info) return null
  if (tex.getMimeType() !== "image/png") throw new Error(`--ao: the occlusion map is ${tex.getMimeType() || "not an image"}; the intake reads PNG only`)
  let png = pngs.get(tex)
  if (!png) {
    const img = tex.getImage()
    if (!img) throw new Error("--ao: the occlusion texture has no image")
    png = readPng(Buffer.from(img))
    pngs.set(tex, png)
  }
  const uv = prim.getAttribute(`TEXCOORD_${info.getTexCoord()}`)
  if (!uv) throw new Error(`--ao: the primitive has no TEXCOORD_${info.getTexCoord()} for its occlusion map`)
  const strength = mat.getOcclusionStrength()
  const out = new Uint8Array(count)
  const t = [0, 0]
  for (let i = 0; i < count; i++) {
    uv.getElement(i, t)
    const fu = t[0] - Math.floor(t[0])
    const fv = t[1] - Math.floor(t[1])
    const x = Math.min(png.width - 1, Math.floor(fu * png.width))
    const y = Math.min(png.height - 1, Math.floor(fv * png.height))
    const r = png.data[(y * png.width + x) * 4] / 255
    const ao = 1 + strength * (r - 1)
    out[i] = Math.max(0, Math.min(255, Math.round(ao * 255)))
  }
  return out
}

/**
 * Collect the scene's triangles in world space: positions (and AO bytes
 * when asked), welded on exact position (and AO) equality, with
 * degenerate triangles dropped.
 */
function collect(doc, { ao, node }) {
  const root = doc.getRoot()
  const scene = root.getDefaultScene() ?? root.listScenes()[0]
  if (!scene) throw new Error("the file has no scene")
  let roots = scene.listChildren()
  if (node !== null) {
    const hits = []
    scene.traverse((n) => {
      if (n.getName() === node) hits.push(n)
    })
    if (hits.length !== 1) throw new Error(`--node ${node}: ${hits.length === 0 ? "no node has that name" : `${hits.length} nodes have that name`}`)
    roots = hits
  }
  const weld = new Map()
  const pos = []
  const occ = []
  const idx = []
  const pngs = new Map()
  let sourceVerts = 0
  let sawAo = false
  const p = [0, 0, 0]
  for (const r of roots) {
    r.traverse((n) => {
      const mesh = n.getMesh()
      if (!mesh) return
      const m = n.getWorldMatrix()
      const det = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9]) + m[8] * (m[1] * m[6] - m[2] * m[5])
      for (const prim of mesh.listPrimitives()) {
        const acc = prim.getAttribute("POSITION")
        if (!acc) continue
        const count = acc.getCount()
        const tri = triangles(prim, count)
        sourceVerts += count
        const aoBytes = ao ? sampleAo(prim, count, pngs) : null
        if (aoBytes) sawAo = true
        const remap = new Int32Array(count).fill(-1)
        const vertex = (i) => {
          if (remap[i] >= 0) return remap[i]
          acc.getElement(i, p)
          const x = Math.fround(m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12])
          const y = Math.fround(m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13])
          const z = Math.fround(m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14])
          if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) throw new Error("a vertex position is not finite")
          const a = aoBytes ? aoBytes[i] : 255
          const key = ao ? `${x},${y},${z},${a}` : `${x},${y},${z}`
          let v = weld.get(key)
          if (v === undefined) {
            v = pos.length / 3
            weld.set(key, v)
            pos.push(x, y, z)
            occ.push(a)
          }
          remap[i] = v
          return v
        }
        for (let t = 0; t < tri.length; t += 3) {
          const a = vertex(tri[t])
          let b = vertex(tri[t + 1])
          let c = vertex(tri[t + 2])
          if (det < 0) [b, c] = [c, b]
          if (a !== b && b !== c && a !== c) idx.push(a, b, c)
        }
      }
    })
  }
  if (ao && !sawAo) throw new Error("--ao: no primitive has an occlusion texture")
  if (idx.length === 0) throw new Error("the mesh has no triangles")
  return { pos, occ, idx, sourceVerts }
}

/** Scale to a longest side of 1, centered on x and z, with its base at y = 0. */
function normalize(pos) {
  const lo = [Infinity, Infinity, Infinity]
  const hi = [-Infinity, -Infinity, -Infinity]
  for (let i = 0; i < pos.length; i++) {
    const k = i % 3
    lo[k] = Math.min(lo[k], pos[i])
    hi[k] = Math.max(hi[k], pos[i])
  }
  const ext = Math.max(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2])
  if (!(ext > 0) || !Number.isFinite(ext)) throw new Error("the mesh has no extent")
  const origin = [(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2]
  const out = new Float32Array(pos.length)
  for (let i = 0; i < pos.length; i++) out[i] = (pos[i] - origin[i % 3]) / ext
  return out
}

/** Decimate to at most `cap` triangles. Returns the new index list and the error bound used. */
async function decimate(pos, occ, idx, cap, ao) {
  const tris = idx.length / 3
  if (tris <= cap) return { idx: Uint32Array.from(idx), error: 0, how: null }
  await MeshoptSimplifier.ready
  const ix = Uint32Array.from(idx)
  const attr = ao ? Float32Array.from(occ, (a) => a / 255) : null
  for (const bound of ERRORS) {
    const [out, err] = attr
      ? MeshoptSimplifier.simplifyWithAttributes(ix, pos, 3, attr, 1, [0.5], null, cap * 3, bound)
      : MeshoptSimplifier.simplify(ix, pos, 3, cap * 3, bound)
    if (out.length > 0 && out.length / 3 <= cap) return { idx: out, error: err, how: `simplify ${tris}->${out.length / 3} tris (error ${err.toPrecision(3)})` }
  }
  const [out, err] = MeshoptSimplifier.simplifySloppy(ix, pos, 3, null, cap * 3, 1)
  if (out.length > 0 && out.length / 3 <= cap) return { idx: out, error: err, how: `simplify-sloppy ${tris}->${out.length / 3} tris (error ${err.toPrecision(3)})` }
  throw new Error(`cannot decimate ${tris} triangles to ${cap}`)
}

/**
 * Turn a glTF document into the lab's asset shape. Returns the glb bytes,
 * its triangle count and the transforms applied, in order.
 */
export async function processDocument(doc, { tris = TRIS_DEFAULT, ao = false, node = null } = {}) {
  if (!Number.isInteger(tris) || tris < 1 || tris > TRIS_MAX) throw new Error(`--tris must be an integer in 1..${TRIS_MAX}`)
  const { pos: world, occ, idx, sourceVerts } = collect(doc, { ao, node })
  const transforms = [node === null ? "bake node transforms" : `take node ${node}; bake node transforms`, "strip materials, textures, normals, UVs and other attributes"]
  if (ao) transforms.push("keep occlusion map as per-vertex _AO (u8)")
  transforms.push(`weld vertices (${sourceVerts} -> ${world.length / 3})`)
  // meshoptimizer's error bound is relative to the mesh's extent, so
  // decimating before normalizing changes nothing but the units.
  const dec = await decimate(Float32Array.from(world), occ, idx, tris, ao)
  if (dec.how) transforms.push(dec.how)

  // Compact to the vertices still used, in first-use order.
  const map = new Int32Array(world.length / 3).fill(-1)
  const order = []
  const out = new Uint16Array(dec.idx.length)
  for (let i = 0; i < dec.idx.length; i++) {
    const v = dec.idx[i]
    if (map[v] < 0) {
      map[v] = order.length
      order.push(v)
    }
    out[i] = map[v]
  }
  if (order.length > 65535) throw new Error(`${order.length} vertices do not fit 16-bit indices`)
  const used = new Float64Array(order.length * 3)
  for (let i = 0; i < order.length; i++) for (let k = 0; k < 3; k++) used[i * 3 + k] = world[order[i] * 3 + k]
  const pos = normalize(used)
  transforms.push("normalize: longest side 1, centered x/z, base y 0")

  // Quantize to int16 inside the box; the node's TRS restores the units.
  const lo = [Infinity, Infinity, Infinity]
  const hi = [-Infinity, -Infinity, -Infinity]
  for (let i = 0; i < pos.length; i++) {
    lo[i % 3] = Math.min(lo[i % 3], pos[i])
    hi[i % 3] = Math.max(hi[i % 3], pos[i])
  }
  const center = [0, 1, 2].map((k) => Math.fround((lo[k] + hi[k]) / 2))
  const half = [0, 1, 2].map((k) => Math.fround((hi[k] - lo[k]) / 2) || 1)
  const q = new Int16Array(pos.length)
  for (let i = 0; i < pos.length; i++) q[i] = Math.max(-32767, Math.min(32767, Math.round(((pos[i] - center[i % 3]) / half[i % 3]) * 32767)))
  transforms.push("quantize positions to int16 (KHR_mesh_quantization)")

  const d = new Document().setLogger(quiet)
  d.getRoot().getAsset().generator = "scoot lab asset-intake"
  d.createExtension(KHRMeshQuantization).setRequired(true)
  const buf = d.createBuffer()
  const prim = d
    .createPrimitive()
    .setAttribute("POSITION", d.createAccessor().setType("VEC3").setArray(q).setNormalized(true).setBuffer(buf))
    .setIndices(d.createAccessor().setType("SCALAR").setArray(out).setBuffer(buf))
  if (ao) prim.setAttribute("_AO", d.createAccessor().setType("SCALAR").setArray(Uint8Array.from(order, (v) => occ[v])).setNormalized(true).setBuffer(buf))
  const node0 = d.createNode("asset").setMesh(d.createMesh().addPrimitive(prim)).setTranslation(center).setScale(half)
  d.getRoot().setDefaultScene(d.createScene().addChild(node0))
  const glb = await new NodeIO().setLogger(quiet).registerExtensions([KHRMeshQuantization]).writeBinary(d)
  return { glb, tris: out.length / 3, transforms }
}

// --- sources ----------------------------------------------------------------

async function get(url, what) {
  let res
  try {
    res = await fetch(url, { headers: { "user-agent": USER_AGENT }, redirect: "follow" })
  } catch (err) {
    throw new Error(`${what}: cannot reach ${url} (${err?.cause?.code ?? err?.message ?? err}); download it by hand and pass --file`)
  }
  if (!res.ok) throw new Error(`${what}: ${url} answered ${res.status}`)
  const len = Number(res.headers.get("content-length") ?? 0)
  if (len > SOURCE_BYTES_MAX) throw new Error(`${what}: ${len} bytes is over the ${SOURCE_BYTES_MAX}-byte source limit`)
  const bytes = new Uint8Array(await res.arrayBuffer())
  if (bytes.length > SOURCE_BYTES_MAX) throw new Error(`${what}: over the ${SOURCE_BYTES_MAX}-byte source limit`)
  return bytes
}

const md5 = (b) => createHash("md5").update(b).digest("hex")

/**
 * One Poly Haven model by explicit id, through its public API (one asset,
 * named by hand: never a crawl of the catalog). The API states no license
 * field; Poly Haven's assets are CC0 by site policy (the manifest's
 * evidence). Fetches the glTF and its buffers, not the textures, and
 * checks each against the API's md5.
 */
export async function fetchPolyHaven(slug) {
  if (!/^[a-z0-9_]{1,100}$/.test(slug)) throw new Error(`--fetch ${slug}: not a Poly Haven id`)
  const api = "https://api.polyhaven.com"
  const info = JSON.parse(new TextDecoder().decode(await get(`${api}/info/${slug}`, "Poly Haven info")))
  if (info?.type !== 2) throw new Error(`--fetch ${slug}: not a Poly Haven model (type ${info?.type})`)
  const authors = info.authors && typeof info.authors === "object" ? Object.keys(info.authors).sort() : []
  if (authors.length === 0) throw new Error(`--fetch ${slug}: the API names no author`)
  const files = JSON.parse(new TextDecoder().decode(await get(`${api}/files/${slug}`, "Poly Haven files")))
  const res = files?.gltf?.["1k"]?.gltf ?? Object.values(files?.gltf ?? {})[0]?.gltf
  if (!res?.url) throw new Error(`--fetch ${slug}: the API lists no glTF file`)
  const gltfBytes = await get(res.url, "Poly Haven glTF")
  if (res.md5 && md5(gltfBytes) !== res.md5) throw new Error(`--fetch ${slug}: the glTF's md5 does not match the API`)
  const json = JSON.parse(new TextDecoder().decode(gltfBytes))
  // Role materials replace textures: drop them before reading, so they need not be fetched.
  for (const k of ["images", "textures", "samplers", "materials"]) delete json[k]
  for (const mesh of json.meshes ?? []) for (const p of mesh.primitives ?? []) delete p.material
  const resources = {}
  for (const b of json.buffers ?? []) {
    const inc = res.include?.[b.uri]
    if (!inc?.url) throw new Error(`--fetch ${slug}: the API lists no file for buffer ${b.uri}`)
    const bytes = await get(inc.url, `Poly Haven buffer ${b.uri}`)
    if (inc.md5 && md5(bytes) !== inc.md5) throw new Error(`--fetch ${slug}: buffer ${b.uri}'s md5 does not match the API`)
    resources[b.uri] = bytes
  }
  const doc = await readerIO().readJSON({ json, resources })
  return { doc, author: authors.join(", "), url: `https://polyhaven.com/a/${slug}` }
}

// --- manifest ---------------------------------------------------------------

const today = () => new Date().toISOString().slice(0, 10)

function readManifest(dir) {
  const f = join(dir, MANIFEST_FILE)
  if (!existsSync(f)) return { $schema: "./manifest.schema.json", assets: [] }
  const m = JSON.parse(readFileSync(f, "utf8"))
  const errs = manifestErrors(m)
  if (errs.length > 0) throw new Error(`${f} is already invalid; fix it first:\n  ${errs.join("\n  ")}`)
  return m
}

/**
 * The whole intake: read (or fetch) the source, check its license, process
 * it, write <id>.glb and the manifest entry. Returns the entry.
 */
export async function intake(opts) {
  const { id, source, file = null, fetch: slug = null, ao = false, node = null, replace = false, assetsDir = join(LAB, "assets") } = opts
  const tris = opts.tris ?? TRIS_DEFAULT
  if (typeof id !== "string" || !ID_RE.test(id) || id.length > ID_MAX) throw new Error(`--id must match ${ID_RE} (at most ${ID_MAX} characters)`)
  if (!Number.isInteger(tris) || tris < 1 || tris > TRIS_MAX) throw new Error(`--tris must be an integer in 1..${TRIS_MAX}`)
  if (typeof source !== "string" || !Object.hasOwn(SOURCES, source)) throw new Error(`--source must be one of ${Object.keys(SOURCES).join(", ")}`)
  const src = SOURCES[source]
  const license = opts.license ?? src.licenses[0]
  if (!ALLOWED_LICENSES.includes(license)) throw new Error(`license ${license} is refused: the lab takes ${ALLOWED_LICENSES.join(" or ")} only`)
  if (!src.licenses.includes(license)) throw new Error(`license ${license} is refused: ${source} assets are ${src.licenses.join(", ")} (${src.evidence})`)
  if ((file === null) === (slug === null)) throw new Error("give exactly one of --file and --fetch")
  if (slug !== null && source !== "polyhaven") throw new Error(`--fetch works for polyhaven only; download the ${source} file by hand and pass --file`)
  if (slug !== null && ao) throw new Error("--ao needs the occlusion map, which --fetch does not download (Poly Haven's are JPEG; the intake reads PNG only)")

  const m = readManifest(assetsDir)
  if (!replace && m.assets.some((e) => e.id === id)) throw new Error(`${id} is already in the manifest (--replace to overwrite)`)

  let doc, author = opts.author ?? src.author, url = opts.url ?? null
  if (slug !== null) {
    const ph = await fetchPolyHaven(slug)
    doc = ph.doc
    author = opts.author ?? ph.author
    url = url ?? ph.url
  } else doc = await readFile(file)
  if (!author) throw new Error(`--author is required for ${source}`)
  if (!url) throw new Error(`--url is required for ${source} (the asset's page)`)

  const out = await processDocument(doc, { tris, ao, node })
  const glb = Buffer.from(out.glb)
  const values = {
    id,
    source,
    url,
    author,
    license,
    evidence: src.evidence,
    sha256: createHash("sha256").update(glb).digest("hex"),
    retrieved: opts.retrieved ?? today(),
    tris: out.tris,
    bytes: glb.length,
    transforms: out.transforms,
  }
  const entry = Object.fromEntries(ENTRY_KEYS.map((k) => [k, values[k]]))
  const errs = entryErrors(entry)
  if (errs.length > 0) throw new Error(`refused:\n  ${errs.join("\n  ")}`)
  if (glb.length > ASSET_BYTES_MAX) throw new Error(`${glb.length} bytes is over the ${ASSET_BYTES_MAX}-byte cap; lower --tris`)

  const next = { ...m, assets: [...m.assets.filter((e) => e.id !== id), entry].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)) }
  const total = manifestErrors(next)
  if (total.length > 0) throw new Error(`refused:\n  ${total.join("\n  ")}`)
  const path = join(assetsDir, `${id}.glb`)
  writeFileSync(path, glb)
  try {
    writeFileSync(join(assetsDir, MANIFEST_FILE), `${JSON.stringify(next, null, 2)}\n`)
  } catch (err) {
    rmSync(path, { force: true })
    throw err
  }
  return entry
}

const USAGE = "usage: asset-intake.mjs --id ID --source kenney|polyhaven|ambientcg|scoot (--file PATH | --fetch POLYHAVEN_ID) [--url URL] [--author NAME] [--license SPDX] [--tris N] [--ao] [--node NAME] [--retrieved YYYY-MM-DD] [--replace]"

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const { values: v } = parseArgs({
      options: {
        id: { type: "string" },
        source: { type: "string" },
        file: { type: "string" },
        fetch: { type: "string" },
        url: { type: "string" },
        author: { type: "string" },
        license: { type: "string" },
        tris: { type: "string" },
        ao: { type: "boolean", default: false },
        node: { type: "string" },
        retrieved: { type: "string" },
        replace: { type: "boolean", default: false },
        "assets-dir": { type: "string" },
      },
    })
    const tris = v.tris === undefined ? undefined : Number(v.tris)
    const entry = await intake({ ...v, tris, file: v.file ?? null, fetch: v.fetch ?? null, node: v.node ?? null, assetsDir: v["assets-dir"] ? resolve(v["assets-dir"]) : undefined })
    console.log(JSON.stringify(entry, null, 2))
  } catch (err) {
    console.error(`asset-intake: ${err instanceof Error ? err.message : err}`)
    if (err?.code === "ERR_PARSE_ARGS_UNKNOWN_OPTION" || err?.code === "ERR_PARSE_ARGS_INVALID_OPTION_VALUE") console.error(USAGE)
    process.exit(1)
  }
}
