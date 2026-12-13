#!/usr/bin/env node
// The provenance gate for lab/assets/ (CI runs it in the lab job):
//
//   node lab/scripts/check-assets.mjs
//
// - the manifest parses and every entry meets assets-rules.mjs (allowed
//   license and source, evidence, caps, sorted unique ids);
// - every file in lab/assets/ is in the manifest, and every entry's file
//   exists;
// - each file's size and sha256 match its entry, and it is an intake-shaped
//   glb (no materials or textures, triangles only, `tris` matches);
// - every `asset:<id>` a scene names (lab/tests/fixtures/scenes/library/*.scene.json,
//   looks/*/wallpaper.scene.json) is in the manifest.
//
// Prints every problem and exits 1 on any; never stops at the first.
// No dependencies beyond node:.

import { createHash } from "node:crypto"
import { lstatSync, readdirSync, readFileSync, statSync } from "node:fs"
import { join, relative, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { ID_RE, MANIFEST_FILE, SCHEMA_FILE, assetRefs, inspectGlb, manifestErrors } from "./assets-rules.mjs"

const here = fileURLToPath(new URL(".", import.meta.url))
export const LAB = resolve(here, "..")
export const REPO = resolve(LAB, "..")

/** The scene files whose `asset:` ids must resolve. */
export function sceneFiles(repo = REPO) {
  const out = []
  const scenes = join(repo, "lab/tests/fixtures/scenes/library")
  for (const f of safeList(scenes).sort()) if (f.endsWith(".scene.json")) out.push(join(scenes, f))
  const looks = join(repo, "looks")
  for (const d of safeList(looks).sort()) {
    const f = join(looks, d, "wallpaper.scene.json")
    if (isFile(f)) out.push(f)
  }
  return out
}

function safeList(dir) {
  try {
    return readdirSync(dir)
  } catch {
    return []
  }
}

/** A regular file, not a symlink or anything else. */
function isRegular(p) {
  try {
    return lstatSync(p).isFile()
  } catch {
    return false
  }
}

function isFile(p) {
  try {
    return statSync(p).isFile()
  } catch {
    return false
  }
}

/**
 * Check `assetsDir` and the given scene files. Returns every problem found
 * (empty when clean) and the manifest's asset count. Never throws.
 */
export function checkAssets({ assetsDir = join(LAB, "assets"), scenes = sceneFiles(), root = REPO } = {}) {
  const errors = []
  const rel = (p) => relative(root, p) || p
  let manifest
  const mfile = join(assetsDir, MANIFEST_FILE)
  if (!isRegular(mfile) && safeList(assetsDir).includes(MANIFEST_FILE)) return { errors: [`${rel(mfile)}: not a regular file (a symlink?)`], assets: 0 }
  try {
    manifest = JSON.parse(readFileSync(join(assetsDir, MANIFEST_FILE), "utf8"))
  } catch (err) {
    return { errors: [`${rel(join(assetsDir, MANIFEST_FILE))}: ${err instanceof Error ? err.message : err}`], assets: 0 }
  }
  errors.push(...manifestErrors(manifest))
  const entries = Array.isArray(manifest?.assets) ? manifest.assets.filter((e) => e && typeof e.id === "string") : []
  const ids = new Set(entries.map((e) => e.id))

  for (const f of safeList(assetsDir).sort()) {
    if (!isRegular(join(assetsDir, f))) {
      errors.push(`${rel(join(assetsDir, f))}: not a regular file (a symlink or directory; lab/assets/ holds plain files only)`)
      continue
    }
    if (f === MANIFEST_FILE || f === SCHEMA_FILE) continue
    const id = f.endsWith(".glb") ? f.slice(0, -4) : null
    if (id === null || !ids.has(id)) errors.push(`${rel(join(assetsDir, f))}: not in the manifest (every file in lab/assets/ is a listed <id>.glb)`)
  }

  for (const e of entries) {
    const file = join(assetsDir, `${e.id}.glb`)
    let bytes
    if (!isRegular(file) && safeList(assetsDir).includes(`${e.id}.glb`)) continue // reported above
    try {
      bytes = readFileSync(file)
    } catch {
      errors.push(`${e.id}: listed, but ${rel(file)} is missing`)
      continue
    }
    if (bytes.length !== e.bytes) errors.push(`${e.id}: file is ${bytes.length} bytes, the manifest says ${e.bytes}`)
    const sha = createHash("sha256").update(bytes).digest("hex")
    if (sha !== e.sha256) errors.push(`${e.id}: sha256 ${sha} does not match the manifest's ${e.sha256}`)
    const glb = inspectGlb(bytes)
    for (const msg of glb.errors) errors.push(`${e.id}: ${msg}`)
    if (glb.errors.length === 0 && glb.tris !== e.tris) errors.push(`${e.id}: has ${glb.tris} triangles, the manifest says ${e.tris}`)
  }

  for (const f of scenes) {
    let scene
    try {
      scene = JSON.parse(readFileSync(f, "utf8"))
    } catch (err) {
      errors.push(`${rel(f)}: ${err instanceof Error ? err.message : err}`)
      continue
    }
    for (const id of assetRefs(scene)) {
      if (!ID_RE.test(id)) errors.push(`${rel(f)}: "asset:${id}" is not a valid asset id`)
      else if (!ids.has(id)) errors.push(`${rel(f)}: "asset:${id}" is not in lab/assets/manifest.json`)
    }
  }
  return { errors, assets: entries.length }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const scenes = sceneFiles()
  const { errors, assets } = checkAssets({ scenes })
  for (const e of errors) console.error(`check-assets: ${e}`)
  if (errors.length > 0) {
    console.error(`check-assets: ${errors.length} problem(s); see lab/README.md, "Assets"`)
    process.exit(1)
  }
  console.log(`check-assets: ${assets} asset(s), ${scenes.length} scene file(s): ok`)
}
