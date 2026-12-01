// A bake manifest: what one baked WebP is, and what made it, written beside
// it (looks/<name>/wallpaper.bake.json for a shipped wallpaper,
// <scene>-<look>.bake.json beside a library bake) by wallpapers.cjs and
// checked by verify-bakes.cjs. Plain data; no browser.
//
// What a re-bake is held to depends on which part of the toolchain moved:
// - the environment (Chromium build, WebGL renderer, bake flags, the CPU
//   features that pick SwiftShader's, Skia's and libwebp's code paths): the
//   same environment must give the same bytes; another one is compared by
//   eye (src/wallpaper/perceptual.ts), since its bytes may differ without
//   anyone changing the picture;
// - the source (the scene, the look's palette, and, for a scene with a GL
//   layer, three.js and src/wallpaper/gl/): a change there is a new picture,
//   so the shipped file is stale whatever it looks like: re-bake it.

const fs = require("node:fs")

const MANIFEST_VERSION = 1

/** The environment fields, in the order a difference is reported. */
const ENVIRONMENT = ["chromium", "webgl", "renderer", "vendor", "maxSamples", "args", "cpu.relevant"]

const at = (o, dotted) => dotted.split(".").reduce((v, k) => (v == null ? v : v[k]), o)
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

/**
 * A manifest for a bake. `toolchain` is null for a WebP no recorded toolchain
 * reproduces (a file baked before manifests, adopted by verify-bakes.cjs
 * --write against its perceptual gates: `adopted` holds that comparison).
 */
function buildManifest({ scene, specHash, look, palette, size, webp, glLayers, toolchain, bakeMs, adopted }) {
  const m = {
    version: MANIFEST_VERSION,
    scene,
    specHash,
    look,
    palette,
    size,
    webp,
    gl: glLayers.map(({ kind, key, rgba }) => ({ kind, key, rgba })),
    toolchain,
    bakeMs,
  }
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
  // three.js and the GL renderer draw only GL layers: a scene without one does not depend on them.
  if (now.glLayers.length && manifest.toolchain) {
    if (manifest.toolchain.three !== now.toolchain.three) stale.push(`three.js changed (${manifest.toolchain.three} → ${now.toolchain.three})`)
    if (manifest.toolchain.glSource !== now.toolchain.glSource) stale.push(`src/wallpaper/gl/ changed (${manifest.toolchain.glSource} → ${now.toolchain.glSource})`)
  }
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

/**
 * Write a manifest, unless the file already says the same thing apart from
 * the bake's wall time (a re-bake that changed nothing leaves no diff).
 * Returns whether it wrote.
 */
function writeManifest(file, manifest) {
  const old = readManifest(file)
  if (old && same({ ...old, bakeMs: 0 }, { ...manifest, bakeMs: 0 })) return false
  fs.writeFileSync(file, JSON.stringify(manifest, null, 2) + "\n")
  return true
}

module.exports = { ENVIRONMENT, MANIFEST_VERSION, buildManifest, bytesDiff, environmentDiff, readManifest, sourceDiff, writeManifest }
