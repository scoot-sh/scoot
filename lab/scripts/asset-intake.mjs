#!/usr/bin/env node
// Bring one CC0 or MIT mesh into the lab as lab/assets/<id>.glb and record
// its provenance in lab/assets/manifest.json. See lab/README.md, "Assets".
//
//   node lab/scripts/asset-intake.mjs --id kenney-rock-03 --source kenney \
//     --file ~/Downloads/nature-kit/Models/GLTF/rock_largeA.glb \
//     --url https://kenney.nl/assets/nature-kit
//   node lab/scripts/asset-intake.mjs --id ph-boulder --source polyhaven --fetch rock_moss_set_01 --node rock_moss_set_01_rock02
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
import fs from "node:fs"
import { dirname, extname, isAbsolute, join, resolve, sep } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import { Document, GLB_BUFFER, Logger, NodeIO } from "@gltf-transform/core"
import { ALL_EXTENSIONS, KHRMeshQuantization } from "@gltf-transform/extensions"
import { MeshoptSimplifier } from "meshoptimizer"
import { ALLOWED_LICENSES, ASSET_BYTES_MAX, ENTRY_KEYS, ID_MAX, ID_RE, MANIFEST_FILE, SOURCES, TRIS_DEFAULT, TRIS_MAX, entryErrors, glbJson, manifestErrors } from "./assets-rules.mjs"
import { readPng } from "./png.mjs"

const LAB = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const USER_AGENT = "scoot-lab-asset-intake"
/** The most source bytes one intake reads or downloads, all files together (64 MiB). */
export const SOURCE_BYTES_MAX = 64 * 1024 * 1024
/** The most buffers a source glTF may have. */
const BUFFERS_MAX = 16
/**
 * The most bytes all accessors together may declare (64 MiB): glTF-Transform
 * copies each accessor into its own array, so accessors sharing one buffer
 * view, or view-less and sparse ones, cost memory the file size does not
 * show.
 */
const ACCESSOR_BYTES_MAX = 64 * 1024 * 1024
/** Compressed geometry needs a decoder; the intake reads plain glTF only. */
const REFUSED_EXTENSIONS = ["KHR_draco_mesh_compression", "EXT_meshopt_compression", "KHR_meshopt_compression"]
/** The most triangles the intake collects from a source, over every node that instances a mesh. */
export const SOURCE_TRIS_MAX = 2_000_000
/**
 * The most triangles one edge may share. A real mesh shares an edge between
 * two faces (a few more where parts touch); a fan of many triangles on one
 * edge makes meshoptimizer's simplifier superlinear.
 */
export const EDGE_SHARE_MAX = 16
/** Decimation error bounds tried in turn, relative to the mesh's extent. */
const ERRORS = [0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1]

const quiet = new Logger(Logger.Verbosity.ERROR)

/** A byte budget shared by every file one intake reads. */
export function budget(max = SOURCE_BYTES_MAX) {
  let left = max
  return {
    max,
    take(n, what) {
      if (n > left) throw new Error(`${what}: over the ${max}-byte source limit (all files together)`)
      left -= n
    },
  }
}

const COMPONENT_BYTES = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 }
const TYPE_SIZE = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT2: 4, MAT3: 9, MAT4: 16 }
const isIndex = (i, list) => Number.isInteger(i) && i >= 0 && Array.isArray(list) && i < list.length
const isSize = (n) => Number.isInteger(n) && n >= 0

/**
 * Check a glTF's JSON against its loaded buffers before glTF-Transform
 * allocates anything: every buffer view inside its buffer, every accessor
 * inside its view with a stride no smaller than its element, sparse
 * indices inside their accessor, and all accessors together bounded by
 * ACCESSOR_BYTES_MAX. Throws a plain message on the first problem.
 */
export function checkLayout(json, resources) {
  for (const k of ["extensionsUsed", "extensionsRequired"])
    if (json[k] !== undefined && (!Array.isArray(json[k]) || !json[k].every((x) => typeof x === "string"))) throw new Error(`${k} is not a list of names`)
  for (const x of [...(json.extensionsUsed ?? []), ...(json.extensionsRequired ?? [])])
    if (REFUSED_EXTENSIONS.includes(x)) throw new Error(`uses ${x} (compressed geometry); export it uncompressed`)
  const buffers = json.buffers ?? []
  if (!Array.isArray(buffers) || buffers.length > BUFFERS_MAX) throw new Error(`has more than ${BUFFERS_MAX} buffers`)
  const data = buffers.map((b, i) => {
    const d = resources[b?.uri ?? GLB_BUFFER]
    if (!(d instanceof Uint8Array)) throw new Error(`buffer ${i} has no data`)
    if (!isSize(b.byteLength) || b.byteLength > d.length) throw new Error(`buffer ${i} declares ${b.byteLength} bytes but has ${d.length}`)
    return d
  })
  const views = json.bufferViews ?? []
  if (!Array.isArray(views)) throw new Error("bufferViews is not a list")
  for (const [i, v] of views.entries()) {
    if (!isIndex(v?.buffer, buffers)) throw new Error(`buffer view ${i} names no buffer`)
    const off = v.byteOffset ?? 0
    if (!isSize(off) || !isSize(v.byteLength) || off + v.byteLength > data[v.buffer].length) throw new Error(`buffer view ${i} runs past its buffer`)
    if (v.byteStride !== undefined && (!Number.isInteger(v.byteStride) || v.byteStride < 4 || v.byteStride > 252 || v.byteStride % 4 !== 0))
      throw new Error(`buffer view ${i} has a bad byteStride`)
    const ext = v.extensions
    if (ext && typeof ext === "object") for (const x of REFUSED_EXTENSIONS) if (Object.hasOwn(ext, x)) throw new Error(`buffer view ${i} uses ${x} (compressed geometry); export it uncompressed`)
  }
  const fits = (view, off, stride, elem, count, what) => {
    if (!isIndex(view, views)) throw new Error(`${what} names no buffer view`)
    if (!isSize(off)) throw new Error(`${what} has a bad byteOffset`)
    if (stride < elem) throw new Error(`${what}: its buffer view's byteStride ${stride} is smaller than its ${elem}-byte element`)
    if (count > 0 && off + stride * (count - 1) + elem > views[view].byteLength) throw new Error(`${what} runs past its buffer view`)
  }
  const accessors = json.accessors ?? []
  if (!Array.isArray(accessors)) throw new Error("accessors is not a list")
  let declared = 0
  const declare = (n, what) => {
    declared += n
    if (declared > ACCESSOR_BYTES_MAX) throw new Error(`${what}: accessors declare over ${ACCESSOR_BYTES_MAX} bytes together`)
  }
  for (const [i, a] of accessors.entries()) {
    const cb = COMPONENT_BYTES[a?.componentType]
    const n = TYPE_SIZE[a?.type]
    if (!cb || !n || !isSize(a.count)) throw new Error(`accessor ${i} has a bad type, component type or count`)
    const elem = cb * n
    declare(a.count * elem, `accessor ${i}`)
    if (a.bufferView !== undefined) fits(a.bufferView, a.byteOffset ?? 0, views[a.bufferView]?.byteStride ?? elem, elem, a.count, `accessor ${i}`)
    if (a.sparse !== undefined) {
      const sp = a.sparse
      if (!isSize(sp?.count) || sp.count > a.count) throw new Error(`accessor ${i}'s sparse count is bad`)
      // glTF-Transform reads sparse indices and values with the accessor's byteOffset when they omit their own.
      if ((a.byteOffset ?? 0) !== 0 && (sp.indices?.byteOffset === undefined || sp.values?.byteOffset === undefined))
        throw new Error(`accessor ${i} sets a byteOffset but its sparse indices or values do not; give them their own`)
      const ct = sp.indices?.componentType
      if (ct !== 5121 && ct !== 5123 && ct !== 5125) throw new Error(`accessor ${i}'s sparse indices have a bad component type`)
      const ib = COMPONENT_BYTES[ct]
      declare(sp.count * (ib + elem), `accessor ${i}'s sparse values`)
      fits(sp.indices.bufferView, sp.indices.byteOffset ?? 0, ib, ib, sp.count, `accessor ${i}'s sparse indices`)
      fits(sp.values?.bufferView, sp.values?.byteOffset ?? 0, elem, elem, sp.count, `accessor ${i}'s sparse values`)
      const v = views[sp.indices.bufferView]
      const buf = data[v.buffer]
      const dv = new DataView(buf.buffer, buf.byteOffset + (v.byteOffset ?? 0) + (sp.indices.byteOffset ?? 0), sp.count * ib)
      for (let k = 0; k < sp.count; k++) {
        const ix = ib === 1 ? dv.getUint8(k) : ib === 2 ? dv.getUint16(k * 2, true) : dv.getUint32(k * 4, true)
        if (ix >= a.count) throw new Error(`accessor ${i}'s sparse index ${ix} is past its ${a.count} elements`)
      }
    }
  }
  for (const [i, img] of (Array.isArray(json.images) ? json.images : []).entries()) {
    if (img?.bufferView !== undefined && !isIndex(img.bufferView, views)) throw new Error(`image ${i} names no buffer view`)
    if (img?.bufferView === undefined && !(resources[img?.uri] instanceof Uint8Array)) throw new Error(`image ${i} has no data`)
  }
}

/** Drop what role materials replace, so it is never read (or fetched). */
function dropLooks(json, keepMaterials) {
  if (keepMaterials) return
  for (const k of ["images", "textures", "samplers", "materials"]) delete json[k]
  for (const mesh of json.meshes ?? []) for (const p of mesh?.primitives ?? []) if (p) delete p.material
}

/** Check the layout, then build the document from JSON and loaded resources only. */
async function fromJSON(json, resources) {
  checkLayout(json, resources)
  return new NodeIO().setLogger(quiet).registerExtensions(ALL_EXTENSIONS).readJSON({ json, resources })
}

/**
 * Load one URI a local glTF names, relative to its directory: a data: URI,
 * or a plain relative path to a regular file (never absolute, never `..`,
 * never a symlink, never another scheme).
 */
function loadUri(dir, uri, bytes, what) {
  if (typeof uri !== "string" || uri === "") throw new Error(`${what} has no uri`)
  if (uri.startsWith("data:")) {
    const comma = uri.indexOf(",")
    if (comma < 0 || !uri.slice(0, comma).endsWith(";base64")) throw new Error(`${what}: only base64 data: URIs are read`)
    bytes.take(Math.ceil(((uri.length - comma - 1) * 3) / 4), what)
    return new Uint8Array(Buffer.from(uri.slice(comma + 1), "base64"))
  }
  let rel
  try {
    rel = decodeURIComponent(uri)
  } catch {
    throw new Error(`${what}: ${uri} is not a valid URI`)
  }
  if (/^[a-z][a-z0-9+.-]*:/i.test(rel) || isAbsolute(rel) || rel.startsWith("\\") || rel.split(/[\\/]/).includes("..") || rel.includes("\0"))
    throw new Error(`${what}: ${uri} is not a plain relative path beside the file`)
  const path = join(dir, rel)
  let st
  try {
    st = fs.lstatSync(path)
  } catch {
    throw new Error(`${what}: ${uri} is missing`)
  }
  if (!st.isFile()) throw new Error(`${what}: ${uri} is not a regular file`)
  if (!fs.realpathSync(path).startsWith(fs.realpathSync(dir) + sep)) throw new Error(`${what}: ${uri} leaves the file's directory`)
  bytes.take(st.size, what)
  return new Uint8Array(fs.readFileSync(path))
}

/**
 * Read a local .glb or .gltf. Materials, textures and images are dropped
 * unless `ao` (then images are loaded too, under the same rules as
 * buffers); external files must sit beside it (see loadUri).
 */
export async function readFile(path, { ao = false, bytes = budget() } = {}) {
  const ext = extname(path).toLowerCase()
  if (ext !== ".glb" && ext !== ".gltf") throw new Error(`${path}: want a .glb or .gltf file (unzip a kit first)`)
  const st = fs.statSync(path)
  if (!st.isFile()) throw new Error(`${path}: not a regular file`)
  bytes.take(st.size, path)
  const raw = new Uint8Array(fs.readFileSync(path))
  const resources = {}
  let json
  try {
    if (ext === ".glb") {
      json = glbJson(raw)
      const v = new DataView(raw.buffer, raw.byteOffset, raw.byteLength)
      const at = 20 + v.getUint32(12, true)
      if (at + 8 <= raw.length && v.getUint32(at + 4, true) === 0x004e4942) {
        const len = v.getUint32(at, true)
        if (at + 8 + len > raw.length) throw new Error("glb BIN chunk runs past the file")
        resources[GLB_BUFFER] = raw.subarray(at + 8, at + 8 + len)
      }
    } else json = JSON.parse(new TextDecoder().decode(raw))
    if (typeof json !== "object" || json === null || Array.isArray(json)) throw new Error("not a glTF object")
  } catch (err) {
    throw new Error(`${path}: cannot read as glTF: ${err instanceof Error ? err.message : err}`)
  }
  dropLooks(json, ao)
  const dir = dirname(path)
  for (const [i, b] of (Array.isArray(json.buffers) ? json.buffers : []).entries())
    if (b?.uri !== undefined) resources[b.uri] = loadUri(dir, b.uri, bytes, `${path}: buffer ${i}`)
  for (const [i, img] of (Array.isArray(json.images) ? json.images : []).entries())
    if (img?.uri !== undefined) resources[img.uri] = loadUri(dir, img.uri, bytes, `${path}: image ${i}`)
  try {
    return await fromJSON(json, resources)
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
function collect(doc, { ao, node, sourceTrisMax = SOURCE_TRIS_MAX }) {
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
  let sourceTris = 0
  const seen = new Set()
  // Triangles per undirected edge, keyed lo * 2^26 + hi: welded vertices
  // stay under 3 * SOURCE_TRIS_MAX < 2^26, so the key is an exact integer.
  const edges = new Map()
  const edge = (u, v) => {
    const key = u < v ? u * 67108864 + v : v * 67108864 + u
    const n = (edges.get(key) ?? 0) + 1
    if (n > EDGE_SHARE_MAX) throw new Error(`an edge is shared by more than ${EDGE_SHARE_MAX} triangles (a fan or non-manifold mesh); clean it up or pick another part with --node`)
    edges.set(key, n)
  }
  const tooMany = () => new Error(`the source has over ${sourceTrisMax} triangles (counting every node that instances a mesh); pick one part with --node`)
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
        const ix = prim.getIndices()
        const n = ix ? ix.getCount() : count
        if (sourceTris + (prim.getMode() === 4 ? Math.floor(n / 3) : Math.max(0, n - 2)) > sourceTrisMax) throw tooMany()
        const tri = triangles(prim, count)
        sourceTris += tri.length / 3
        if (sourceTris > sourceTrisMax) throw tooMany()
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
          if (a === b || b === c || a === c) continue
          // Drop exact duplicates: rotate the smallest index first, keeping the winding.
          const key = a < b && a < c ? `${a},${b},${c}` : b < c ? `${b},${c},${a}` : `${c},${a},${b}`
          if (seen.has(key)) continue
          seen.add(key)
          edge(a, b)
          edge(b, c)
          edge(c, a)
          idx.push(a, b, c)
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
export async function processDocument(doc, { tris = TRIS_DEFAULT, ao = false, node = null, sourceTrisMax = SOURCE_TRIS_MAX } = {}) {
  if (!Number.isInteger(tris) || tris < 1 || tris > TRIS_MAX) throw new Error(`--tris must be an integer in 1..${TRIS_MAX}`)
  const { pos: world, occ, idx, sourceVerts } = collect(doc, { ao, node, sourceTrisMax })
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

/** Where a Poly Haven fetch may go. Tests point it at a local server. */
export const POLYHAVEN = Object.freeze({ api: "https://api.polyhaven.com", downloadHosts: ["dl.polyhaven.org"], protocols: ["https:"] })
/** The most bytes an API answer (JSON) may be. */
const API_BYTES_MAX = 1024 * 1024
const REDIRECTS_MAX = 3

function allowed(url, hosts, protocols, what) {
  let u
  try {
    u = new URL(url)
  } catch {
    throw new Error(`${what}: ${url} is not a URL`)
  }
  if (!hosts.includes(u.host) && !hosts.includes(u.hostname)) throw new Error(`${what}: ${u.host} is not an allowed host (${hosts.join(", ")})`)
  if (!protocols.includes(u.protocol)) throw new Error(`${what}: ${url} is not ${protocols.join(" or ")}`)
  return u
}

/**
 * GET a URL on an allowed host, following at most a few redirects and only
 * to allowed hosts, and stop reading at `limit` bytes whatever the server
 * says its length is.
 */
async function get(url, what, { hosts, protocols, limit, bytes }) {
  let at = allowed(url, hosts, protocols, what)
  for (let hop = 0; ; hop++) {
    let res
    try {
      res = await fetch(at, { headers: { "user-agent": USER_AGENT }, redirect: "manual" })
    } catch (err) {
      throw new Error(`${what}: cannot reach ${at} (${err?.cause?.code ?? err?.message ?? err}); download it by hand and pass --file`)
    }
    if (res.status >= 300 && res.status < 400) {
      await res.body?.cancel()
      const loc = res.headers.get("location")
      if (!loc || hop >= REDIRECTS_MAX) throw new Error(`${what}: ${at} redirects ${loc ? "too often" : "nowhere"}`)
      at = allowed(new URL(loc, at).href, hosts, protocols, what)
      continue
    }
    if (!res.ok) {
      await res.body?.cancel()
      throw new Error(`${what}: ${at} answered ${res.status}`)
    }
    const len = Number(res.headers.get("content-length") ?? 0)
    if (len > limit) {
      await res.body?.cancel()
      throw new Error(`${what}: ${len} bytes is over the ${limit}-byte limit`)
    }
    const chunks = []
    let n = 0
    const reader = res.body.getReader()
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      n += value.length
      if (n > limit) {
        await reader.cancel()
        throw new Error(`${what}: over the ${limit}-byte limit`)
      }
      bytes?.take(value.length, what)
      chunks.push(value)
    }
    return new Uint8Array(Buffer.concat(chunks))
  }
}

const md5 = (b) => createHash("md5").update(b).digest("hex")

/**
 * One Poly Haven model by explicit id, through its public API (one asset,
 * named by hand: never a crawl of the catalog). The API states no license
 * field; Poly Haven's assets are CC0 by site policy (the manifest's
 * evidence). Fetches the glTF and its buffers, not the textures, only from
 * Poly Haven's download host, and requires the API's md5 for each file:
 * that guards against a truncated or corrupted transfer, not against the
 * API itself, which is trusted only as far as the host allow-list goes.
 */
export async function fetchPolyHaven(slug, { endpoints = POLYHAVEN, bytes = budget() } = {}) {
  if (typeof slug !== "string" || !/^[a-z0-9_]{1,100}$/.test(slug)) throw new Error(`--fetch ${slug}: not a Poly Haven id`)
  const apiHost = new URL(endpoints.api).host
  const api = { hosts: [apiHost], protocols: endpoints.protocols, limit: API_BYTES_MAX }
  const dl = { hosts: endpoints.downloadHosts, protocols: endpoints.protocols, limit: bytes.max, bytes }
  const getJSON = async (path, what) => {
    try {
      return JSON.parse(new TextDecoder().decode(await get(`${endpoints.api}${path}`, what, api)))
    } catch (err) {
      throw new Error(err instanceof SyntaxError ? `${what}: not JSON` : err instanceof Error ? err.message : String(err))
    }
  }
  const info = await getJSON(`/info/${slug}`, "Poly Haven info")
  if (info?.type !== 2) throw new Error(`--fetch ${slug}: not a Poly Haven model (type ${info?.type})`)
  const authors = info.authors && typeof info.authors === "object" ? Object.keys(info.authors).sort() : []
  if (authors.length === 0) throw new Error(`--fetch ${slug}: the API names no author`)
  const files = await getJSON(`/files/${slug}`, "Poly Haven files")
  const res = files?.gltf?.["1k"]?.gltf ?? Object.values(files?.gltf ?? {})[0]?.gltf
  if (typeof res?.url !== "string") throw new Error(`--fetch ${slug}: the API lists no glTF file`)
  const checked = async (file, what) => {
    if (typeof file?.md5 !== "string" || !/^[0-9a-f]{32}$/.test(file.md5)) throw new Error(`--fetch ${slug}: the API gives no md5 for ${what}`)
    const b = await get(file.url, `Poly Haven ${what}`, dl)
    if (md5(b) !== file.md5) throw new Error(`--fetch ${slug}: ${what}'s md5 does not match the API (a broken download)`)
    return b
  }
  let json
  try {
    json = JSON.parse(new TextDecoder().decode(await checked(res, "glTF")))
  } catch (err) {
    throw err instanceof SyntaxError ? new Error(`--fetch ${slug}: the glTF is not JSON`) : err
  }
  if (typeof json !== "object" || json === null || Array.isArray(json)) throw new Error(`--fetch ${slug}: the glTF is not an object`)
  // Role materials replace textures: drop them before reading, so they need not be fetched.
  dropLooks(json, false)
  const buffers = Array.isArray(json.buffers) ? json.buffers : []
  if (buffers.length > BUFFERS_MAX) throw new Error(`--fetch ${slug}: more than ${BUFFERS_MAX} buffers`)
  const resources = {}
  for (const b of buffers) {
    const inc = typeof b?.uri === "string" && Object.hasOwn(res.include ?? {}, b.uri) ? res.include[b.uri] : null
    if (typeof inc?.url !== "string") throw new Error(`--fetch ${slug}: the API lists no file for buffer ${b?.uri}`)
    resources[b.uri] = await checked(inc, `buffer ${b.uri}`)
  }
  let doc
  try {
    doc = await fromJSON(json, resources)
  } catch (err) {
    throw new Error(`--fetch ${slug}: cannot read the glTF: ${err instanceof Error ? err.message : err}`)
  }
  return { doc, author: authors.join(", "), url: `https://polyhaven.com/a/${slug}` }
}

// --- manifest ---------------------------------------------------------------

const today = () => new Date().toISOString().slice(0, 10)

/** lstat, or null when nothing is there. */
function lstatOrNull(p) {
  try {
    return fs.lstatSync(p)
  } catch (err) {
    if (err?.code === "ENOENT") return null
    throw err
  }
}

function readManifest(dir) {
  const f = join(dir, MANIFEST_FILE)
  const st = lstatOrNull(f)
  if (st === null) return { $schema: "./manifest.schema.json", assets: [] }
  if (!st.isFile()) throw new Error(`${f} is not a regular file (a symlink?); refusing to write through it`)
  const m = JSON.parse(fs.readFileSync(f, "utf8"))
  const errs = manifestErrors(m)
  if (errs.length > 0) throw new Error(`${f} is already invalid; fix it first:\n  ${errs.join("\n  ")}`)
  return m
}

/**
 * Write the glb and the manifest so that, whatever fails, the manifest on
 * disk always describes the glb on disk: both go to temp files first, a
 * replaced glb is kept aside until the manifest is in place, and each
 * lands with an atomic rename.
 */
function commit(assetsDir, id, glb, manifest) {
  const path = join(assetsDir, `${id}.glb`)
  const mpath = join(assetsDir, MANIFEST_FILE)
  const tmp = join(assetsDir, `.${id}.glb.${process.pid}.tmp`)
  const mtmp = join(assetsDir, `.${MANIFEST_FILE}.${process.pid}.tmp`)
  const bak = join(assetsDir, `.${id}.glb.${process.pid}.bak`)
  const clean = () => {
    fs.rmSync(tmp, { force: true })
    fs.rmSync(mtmp, { force: true })
  }
  try {
    fs.writeFileSync(tmp, glb, { flag: "wx" })
    fs.writeFileSync(mtmp, `${JSON.stringify(manifest, null, 2)}\n`, { flag: "wx" })
  } catch (err) {
    clean()
    throw err
  }
  const had = lstatOrNull(path) !== null
  try {
    if (had) fs.renameSync(path, bak)
  } catch (err) {
    clean()
    throw err
  }
  try {
    fs.renameSync(tmp, path)
    fs.renameSync(mtmp, mpath)
  } catch (err) {
    // Put the old glb back (or remove the new one): the old manifest still describes it.
    try {
      if (had) fs.renameSync(bak, path)
      else fs.rmSync(path, { force: true })
    } catch (undo) {
      clean()
      const why = (e) => (e instanceof Error ? e.message : String(e))
      throw new Error(
        had
          ? `writing the manifest failed (${why(err)}), and so did putting the old glb back (${why(undo)}): the old ${id}.glb is at ${bak}; move it to ${path} by hand`
          : `writing the manifest failed (${why(err)}), and so did removing the new ${path} (${why(undo)}); delete it by hand`,
      )
    }
    clean()
    throw err
  }
  if (had) fs.rmSync(bak, { force: true })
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
  const listed = m.assets.some((e) => e.id === id)
  if (!replace && listed) throw new Error(`${id} is already in the manifest (--replace to overwrite)`)
  const target = lstatOrNull(join(assetsDir, `${id}.glb`))
  if (target !== null && !target.isFile()) throw new Error(`${id}.glb is not a regular file (a symlink?); refusing to write through it`)
  if (target !== null && !listed && !replace) throw new Error(`${id}.glb exists but is not in the manifest; move it away or pass --replace`)

  let doc, author = opts.author ?? src.author, url = opts.url ?? null
  if (slug !== null) {
    const ph = await fetchPolyHaven(slug, opts.endpoints ? { endpoints: opts.endpoints } : {})
    doc = ph.doc
    author = opts.author ?? ph.author
    url = url ?? ph.url
  } else doc = await readFile(file, { ao })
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
  commit(assetsDir, id, glb, next)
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
