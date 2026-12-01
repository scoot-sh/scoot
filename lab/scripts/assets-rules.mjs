// The rules every lab asset (lab/assets/<id>.glb) must meet, shared by
// the intake script (asset-intake.mjs) and the CI check
// (check-assets.mjs). No dependencies beyond node:, so the check runs on a
// bare node without `pnpm install`. lab/assets/manifest.schema.json states
// the same entry shape for editors; tests/assets.test.ts holds the two
// together.

/** Licenses an asset may carry (SPDX ids). Anything else is refused. */
export const ALLOWED_LICENSES = Object.freeze(["CC0-1.0", "MIT"])

/** Largest .glb a single asset may be, in bytes (200 KiB). */
export const ASSET_BYTES_MAX = 200 * 1024

/** Largest all assets together may be, in bytes (4 MiB). */
export const TOTAL_BYTES_MAX = 4 * 1024 * 1024

/** Most triangles an asset may have, and the intake's default cap. */
export const TRIS_MAX = 5000
export const TRIS_DEFAULT = 1500

/** Asset ids: lowercase words joined by single hyphens, at most 64 characters. */
export const ID_RE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/
export const ID_MAX = 64

/** Files in lab/assets/ that are not assets. */
export const MANIFEST_FILE = "manifest.json"
export const SCHEMA_FILE = "manifest.schema.json"

/**
 * Where an asset may come from. A third-party source is CC0 by the site's
 * own policy, recorded as `evidence`; `hosts` bounds the asset `url`.
 * `scoot` is original work under this repository's MIT license. Adding a
 * source is a reviewed edit here, never a flag.
 */
export const SOURCES = Object.freeze({
  kenney: { licenses: ["CC0-1.0"], evidence: "https://kenney.nl/support", hosts: ["kenney.nl"], author: "Kenney" },
  polyhaven: { licenses: ["CC0-1.0"], evidence: "https://polyhaven.com/license", hosts: ["polyhaven.com"], author: "" },
  ambientcg: { licenses: ["CC0-1.0"], evidence: "https://docs.ambientcg.com/license/", hosts: ["ambientcg.com"], author: "ambientCG" },
  scoot: { licenses: ["MIT"], evidence: "LICENSE", hosts: ["github.com"], author: "" },
})

/** The manifest entry's keys, in the order the intake writes them. */
export const ENTRY_KEYS = Object.freeze(["id", "source", "url", "author", "license", "evidence", "sha256", "retrieved", "tris", "bytes", "transforms"])

/** glTF extensions an asset may require: only the quantization the intake writes. */
export const ALLOWED_EXTENSIONS = Object.freeze(["KHR_mesh_quantization"])

const isObj = (v) => typeof v === "object" && v !== null && !Array.isArray(v)

function isDate(s) {
  if (typeof s !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(s)) return false
  const d = new Date(`${s}T00:00:00Z`)
  return !Number.isNaN(d.getTime()) && d.toISOString().slice(0, 10) === s
}

function hostOf(url) {
  try {
    const u = new URL(url)
    return u.protocol === "https:" ? u.hostname : null
  } catch {
    return null
  }
}

/** True when `host` is one of `hosts` or a subdomain of one. */
const hostMatches = (host, hosts) => hosts.some((h) => host === h || host.endsWith(`.${h}`))

/** Problems with one manifest entry's own fields (no file access). Never throws. */
export function entryErrors(e) {
  if (!isObj(e)) return ["entry is not an object"]
  const at = typeof e.id === "string" ? e.id : "?"
  const out = []
  const bad = (msg) => out.push(`${at}: ${msg}`)
  for (const k of Object.keys(e)) if (!ENTRY_KEYS.includes(k)) bad(`unknown key "${k}"`)
  for (const k of ENTRY_KEYS) if (!(k in e)) bad(`missing "${k}"`)
  if (typeof e.id !== "string" || !ID_RE.test(e.id) || e.id.length > ID_MAX) bad(`id must match ${ID_RE} and be at most ${ID_MAX} characters`)
  const src = typeof e.source === "string" && Object.hasOwn(SOURCES, e.source) ? SOURCES[e.source] : null
  if (!src) bad(`source must be one of ${Object.keys(SOURCES).join(", ")}`)
  if (typeof e.license !== "string" || !ALLOWED_LICENSES.includes(e.license)) bad(`license ${JSON.stringify(e.license)} is not on the allow-list (${ALLOWED_LICENSES.join(", ")})`)
  else if (src && !src.licenses.includes(e.license)) bad(`source ${e.source} only takes ${src.licenses.join(", ")}`)
  if (src && e.evidence !== src.evidence) bad(`evidence for ${e.source} must be ${src.evidence}`)
  const host = typeof e.url === "string" ? hostOf(e.url) : null
  if (!host) bad("url must be an https URL")
  else if (src && !hostMatches(host, src.hosts)) bad(`url host ${host} is not ${src.hosts.join(" or ")}`)
  if (typeof e.author !== "string" || e.author.trim() === "" || e.author.length > 200) bad("author must be a non-empty string of at most 200 characters")
  if (typeof e.sha256 !== "string" || !/^[0-9a-f]{64}$/.test(e.sha256)) bad("sha256 must be 64 lowercase hex digits")
  if (!isDate(e.retrieved)) bad("retrieved must be a YYYY-MM-DD date")
  if (!Number.isInteger(e.tris) || e.tris < 1 || e.tris > TRIS_MAX) bad(`tris must be an integer in 1..${TRIS_MAX}`)
  if (!Number.isInteger(e.bytes) || e.bytes < 1) bad("bytes must be a positive integer")
  else if (e.bytes > ASSET_BYTES_MAX) bad(`${e.bytes} bytes is over the ${ASSET_BYTES_MAX}-byte cap`)
  if (!Array.isArray(e.transforms) || e.transforms.length === 0 || !e.transforms.every((t) => typeof t === "string" && t.length > 0 && t.length <= 200))
    bad("transforms must be a non-empty list of strings")
  return out
}

/**
 * Problems with a whole parsed manifest: its shape, each entry, unique
 * ids, sorted order and the total-size cap. Never throws.
 */
export function manifestErrors(m) {
  if (!isObj(m)) return ["manifest is not an object"]
  const out = []
  for (const k of Object.keys(m)) if (k !== "$schema" && k !== "assets") out.push(`manifest: unknown key "${k}"`)
  if (!Array.isArray(m.assets)) return [...out, "manifest: assets must be a list"]
  const seen = new Set()
  let total = 0
  let prev = ""
  for (const e of m.assets) {
    out.push(...entryErrors(e))
    if (!isObj(e) || typeof e.id !== "string") continue
    if (seen.has(e.id)) out.push(`${e.id}: duplicate id`)
    seen.add(e.id)
    if (e.id < prev) out.push(`${e.id}: manifest must be sorted by id (after ${prev})`)
    prev = e.id
    if (Number.isInteger(e.bytes) && e.bytes > 0) total += e.bytes
  }
  if (total > TOTAL_BYTES_MAX) out.push(`manifest: assets total ${total} bytes, over the ${TOTAL_BYTES_MAX}-byte cap`)
  return out
}

/** Read a .glb's JSON chunk. Throws a plain message on anything malformed. */
export function glbJson(bytes) {
  const b = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)
  if (b.length < 20) throw new Error("not a glb (too short)")
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength)
  if (v.getUint32(0, true) !== 0x46546c67) throw new Error("not a glb (bad magic)")
  if (v.getUint32(4, true) !== 2) throw new Error(`glb version ${v.getUint32(4, true)}, want 2`)
  if (v.getUint32(8, true) !== b.length) throw new Error("glb length field does not match the file")
  const len = v.getUint32(12, true)
  if (v.getUint32(16, true) !== 0x4e4f534a) throw new Error("glb first chunk is not JSON")
  if (20 + len > b.length) throw new Error("glb JSON chunk runs past the file")
  const json = JSON.parse(new TextDecoder().decode(b.subarray(20, 20 + len)))
  if (!isObj(json)) throw new Error("glb JSON is not an object")
  return json
}

/**
 * What a glb holds, for the check: its triangle count and anything an
 * intake-processed asset must not carry (materials, textures, images,
 * non-triangle primitives, unexpected required extensions). Never throws.
 */
export function inspectGlb(bytes) {
  let json
  try {
    json = glbJson(bytes)
  } catch (err) {
    return { tris: 0, errors: [String(err instanceof Error ? err.message : err)] }
  }
  const errors = []
  for (const k of ["materials", "textures", "images", "samplers"]) if (Array.isArray(json[k]) && json[k].length > 0) errors.push(`carries ${k} (the intake strips them)`)
  const req = Array.isArray(json.extensionsRequired) ? json.extensionsRequired : []
  for (const x of req) if (!ALLOWED_EXTENSIONS.includes(x)) errors.push(`requires extension ${x}`)
  const acc = Array.isArray(json.accessors) ? json.accessors : []
  const count = (i) => (Number.isInteger(i) && isObj(acc[i]) && Number.isInteger(acc[i].count) ? acc[i].count : -1)
  let tris = 0
  for (const mesh of Array.isArray(json.meshes) ? json.meshes : []) {
    for (const p of isObj(mesh) && Array.isArray(mesh.primitives) ? mesh.primitives : []) {
      if (!isObj(p)) continue
      if (p.mode !== undefined && p.mode !== 4) {
        errors.push(`primitive mode ${p.mode} is not triangles`)
        continue
      }
      const n = p.indices !== undefined ? count(p.indices) : count(isObj(p.attributes) ? p.attributes.POSITION : undefined)
      if (n < 0 || n % 3 !== 0) errors.push("primitive has no whole triangle list")
      else tris += n / 3
    }
  }
  if (tris === 0) errors.push("has no triangles")
  return { tris, errors }
}

/**
 * `asset:<id>` references in a parsed scene, in document order. Walks with
 * an explicit stack, so no nesting depth can overflow it. Never throws.
 */
export function assetRefs(value) {
  const out = []
  const stack = [value]
  while (stack.length > 0) {
    const v = stack.pop()
    if (typeof v === "string") {
      if (v.startsWith("asset:")) out.push(v.slice("asset:".length))
    } else if (Array.isArray(v)) {
      for (let i = v.length - 1; i >= 0; i--) stack.push(v[i])
    } else if (isObj(v)) {
      const vals = Object.values(v)
      for (let i = vals.length - 1; i >= 0; i--) stack.push(vals[i])
    }
  }
  return out
}
