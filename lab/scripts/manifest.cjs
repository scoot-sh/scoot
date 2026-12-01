// A bake manifest: what one baked WebP is, and what made it, written beside
// it (looks/<name>/wallpaper.bake.json for a shipped wallpaper,
// <scene>-<look>.bake.json beside a library bake) by wallpapers.cjs and
// checked by verify-bakes.cjs. Plain data; no browser.
//
// A bake's bytes depend on two things, recorded and judged separately:
// - the source: the scene, the look's palette, the size, and what our code
//   makes of them: a hash of the SVG the generator writes (with its grain and
//   any style chain's job), of the page code that rasterizes it, and for a
//   scene with a GL layer or a style chain, of the page bundle that draws
//   them (three.js inside); code hashed as
//   parsed and printed without comments (bake.cjs codeHash). All of it is
//   computed without a browser, so it is the same on every machine: a
//   difference is a new picture, and the shipped file is stale whatever it
//   looks like. Re-bake it.
// - the environment (Chromium build, WebGL renderer, bake flags, the CPU
//   features that pick SwiftShader's, Skia's and libwebp's code paths): the
//   same environment must give the same bytes; another one is compared by
//   eye (src/wallpaper/perceptual.ts), since its bytes may differ without
//   anyone changing the picture.

const fs = require("node:fs")

const MANIFEST_VERSION = 1

/** The environment fields, in the order a difference is reported. */
const ENVIRONMENT = ["chromium", "webgl", "renderer", "vendor", "maxSamples", "args", "cpu.relevant"]

const at = (o, dotted) => dotted.split(".").reduce((v, k) => (v == null ? v : v[k]), o)
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

/**
 * A manifest for a bake. `toolchain` is null for a WebP no recorded
 * environment reproduces (a file baked before manifests, adopted by
 * verify-bakes.cjs --write against its perceptual gates: `adopted` holds
 * that comparison); its `source` is still recorded and still checked.
 */
function buildManifest({ scene, specHash, look, palette, size, source, webp, glLayers, toolchain, bakeMs, memory, adopted }) {
  const m = {
    version: MANIFEST_VERSION,
    scene,
    specHash,
    look,
    palette,
    size,
    source,
    webp,
    gl: glLayers.map(({ kind, key, rgba }) => ({ kind, key, rgba })),
    toolchain,
    bakeMs,
  }
  // The bake's buffer estimate and the page's measured JS heap peak (bake.cjs
  // bakeJob): a record, like bakeMs, never checked against a re-bake.
  if (memory) m.memory = memory
  if (adopted) m.adopted = adopted
  return m
}

/** Which environment fields differ between two toolchains, as "<field> differs" (a missing toolchain differs in all of them). */
function environmentDiff(recorded, current) {
  if (!recorded || !current) return ["none recorded"]
  return ENVIRONMENT.filter((k) => !same(at(recorded, k), at(current, k))).map((k) => `${k} differs`)
}

/** Which source fields a manifest disagrees with now: each a reason the shipped file is stale. */
function sourceDiff(manifest, now) {
  const stale = []
  if (manifest.version !== MANIFEST_VERSION) stale.push(`manifest version ${manifest.version} (this script writes ${MANIFEST_VERSION})`)
  if (manifest.specHash !== now.specHash) stale.push(`the scene changed (spec hash ${manifest.specHash} → ${now.specHash})`)
  if (manifest.palette !== now.palette) stale.push(`the look's palette changed (${manifest.palette} → ${now.palette})`)
  if (!same(manifest.size, now.size)) stale.push(`the size changed (${manifest.size} → ${now.size})`)
  const was = manifest.source ?? {}
  const is = now.source
  if (was.svg !== is.svg) stale.push(`the generator draws this scene differently (SVG ${was.svg} → ${is.svg})`)
  if (was.raster !== is.raster) stale.push(`the bake's rasterize or grain code changed (${was.raster} → ${is.raster})`)
  if (was.gl !== is.gl) stale.push(`the GL renderer bundle changed (${was.gl} → ${is.gl}${was.three !== is.three ? `; three.js ${was.three} → ${is.three}` : ""})`)
  return stale
}

/** How a re-bake's bytes differ from a manifest's (empty when identical). */
function bytesDiff(manifest, webp, glLayers) {
  const out = []
  if (manifest.webp.sha256 !== webp.sha256 || manifest.webp.bytes !== webp.bytes)
    out.push(`WebP ${webp.sha256.slice(0, 16)} (${webp.bytes} B), the manifest has ${manifest.webp.sha256.slice(0, 16)} (${manifest.webp.bytes} B)`)
  const want = manifest.gl.map((l) => `${l.kind} ${l.rgba}`)
  const got = glLayers.map((l) => `${l.kind} ${l.rgba}`)
  if (!same(want, got)) out.push(`GL layers' RGBA ${got.join(", ") || "none"}, the manifest has ${want.join(", ") || "none"}`)
  return out
}

function readManifest(file) {
  try {
    return JSON.parse(fs.readFileSync(file, "utf8"))
  } catch {
    return null
  }
}

/** A manifest without its measurements (wall time, memory), which differ run to run. */
const unmeasured = (m) => ({ ...m, bakeMs: 0, memory: undefined })

/**
 * Write a manifest, unless the file already says the same thing apart from
 * the bake's measurements, its wall time and memory (a re-bake that changed
 * nothing leaves no diff, and a manifest written before `memory` existed is
 * not rewritten for it). Returns whether it wrote.
 */
function writeManifest(file, manifest) {
  const old = readManifest(file)
  if (old && same(unmeasured(old), unmeasured(manifest))) return false
  fs.writeFileSync(file, JSON.stringify(manifest, null, 2) + "\n")
  return true
}

module.exports = { ENVIRONMENT, MANIFEST_VERSION, buildManifest, bytesDiff, environmentDiff, readManifest, sourceDiff, writeManifest }
