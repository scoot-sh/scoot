#!/usr/bin/env node
// The must-not-be-public gate for the lab's static bundle (the docs site's
// /lab/, built by nix/design-lab.nix). The lab is published, so nothing may
// ride into the bundle that the repository does not license for the web:
// internal notes, research, reference screenshots of other products, a
// third-party photo. This fails on any file outside an allowlist:
//
//   index.html, THIRD-PARTY-LICENSES.txt   the page and its notices
//   assets/*.js, assets/*.css              the code and styles
//   assets/*.woff, assets/*.woff2          the fontsource fonts (OFL, noticed)
//   assets/wallpaper[.WxH]-*.{webp,...}   a look's wallpaper, and only if
//                                          its bytes equal a wallpaper.* (or
//                                          an aspect file, wallpaper.21x9.*) in
//                                          one of the LOOKS_DIRs: the shipped
//                                          looks/ (NOTICE licenses those under
//                                          MIT) and the lab's own proposals,
//                                          lab/src/looks/ (the project's own
//                                          work, MIT)
//   assets/record-*-*.{webp,jpg}           a photo the music player draws as
//                                          album art, and only if its bytes
//                                          equal a file that
//                                          src/scene/clients/covers/credits.json
//                                          credits under an allowed licence
//                                          (COVER_LICENSES) with a matching
//                                          sha256 and size
//
// and, before the allowlist, names a reason for the usual suspects (a `.md`,
// a source map, a dotfile, a reference/research/notes/screenshots directory).
//
// index.html may carry `<meta http-equiv="origin-trial">` tokens, and only
// the ones origin-trial.mjs records: each must decode, for its trial's
// feature and origin, with the expiry recorded there. A token near or past
// its expiry is a warning on stderr, not a failure.
//
// vite.config.ts inlines fonts only, so an image imported as a URL is a file
// this gate sees. An image imported with `?inline` still lands inside the JS
// or CSS as a base64 data: URL, so index.html, the JS and the CSS must not
// contain `data:image/<any type>;base64,` followed by 16 or more base64
// characters: any raster type (png, bmp, x-icon, jxl, apng, ...) and a
// base64 SVG (which can wrap a raster). What passes: the hand-written inline
// SVGs (URL-encoded or utf8, not base64), inlined fonts (`data:font/`), and
// a data: URL built at run time, whose payload in the code is an expression
// (`data:image/bmp;base64,${btoa(s)}` in wallpaper/filters.ts).
//
//     node scripts/check-bundle.mjs DIST LOOKS_DIR...
//
// The command line reads the covers' credits from COVERS_DIR itself, and
// fails on a credits entry that does not check out.
//
// A LOOKS_DIR that does not exist holds no wallpapers (lab/src/looks/ is
// absent until there is a proposal). Exits 1 with one line per offending
// file. tests/bundle.test.ts pins both directions (a clean tree passes, each
// kind of planted file fails).

import { createHash } from "node:crypto"
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import { join, relative, sep } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { checkOriginTrials, ORIGIN_TRIALS } from "../origin-trial.mjs"

const DENY = [
  [/(^|\/)\./, "a dotfile"],
  [/\.md$/i, "Markdown (notes and docs are not part of the lab)"],
  [/\.map$/i, "a source map"],
  [/(^|\/)(reference|references|research|notes?|screenshots?|private|internal)(\/|$)/i, "a reference/research/notes directory"],
]

const ALLOW = [/^index\.html$/, /^THIRD-PARTY-LICENSES\.txt$/, /^assets\/[A-Za-z0-9_.-]+\.(js|css|woff2?)$/]
const WALLPAPER = /^assets\/wallpaper(\.[1-9][0-9]{0,2}x[1-9][0-9]{0,2})?-[A-Za-z0-9_-]+\.(webp|png|jpe?g)$/
const WALLPAPER_SOURCE = /^wallpaper(\.[1-9][0-9]{0,2}x[1-9][0-9]{0,2})?\.(webp|png|jpe?g)$/
// An image inlined as a base64 data: URL with a real payload. The escaped
// `data:image\/(png|…)` in photo.ts's URL check is a regex in the code, not
// an image, and does not match.
const INLINE_IMAGE = /data:image\/[a-z0-9.+-]+;base64,[A-Za-z0-9+/]{16}/i

const COVER = /^assets\/record-[a-z0-9-]+-[A-Za-z0-9_-]+\.(webp|jpe?g)$/
const COVER_FILE = /^record-[a-z0-9]+(-[a-z0-9]+)*\.(webp|jpe?g)$/

/** Where the music player's credited record photos live (Music.vue imports them). */
export const COVERS_DIR = fileURLToPath(new URL("../src/scene/clients/covers/", import.meta.url))

/**
 * The licences a bundled cover photo may carry: public-domain dedications
 * and attribution-only licences (credited in THIRD-PARTY-LICENSES.txt), and
 * the Unsplash License. Never share-alike, non-commercial or no-derivatives.
 */
export const COVER_LICENSES = ["CC0-1.0", "PDM-1.0", "CC-BY-2.0", "CC-BY-3.0", "CC-BY-4.0", "Unsplash"]

const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex")

const text = (v) => typeof v === "string" && v.trim() !== ""
const https = (v) => typeof v === "string" && /^https:\/\/[^\s]+$/.test(v)

/**
 * The covers' credits checked against their files in `dir`: the sha256 of
 * every entry that checks out (the only cover bytes the bundle may carry),
 * and one error per entry that does not. `credits` defaults to
 * `dir`/credits.json; a missing or unreadable file is an error, not a throw.
 */
export function coverCredits(dir = COVERS_DIR, credits) {
  const hashes = new Set()
  const errors = []
  if (credits === undefined) {
    try {
      credits = JSON.parse(readFileSync(join(dir, "credits.json"), "utf8"))
    } catch (err) {
      return { hashes, errors: [`${join(dir, "credits.json")}: cannot read (${err instanceof Error ? err.message : String(err)})`] }
    }
  }
  const photos = Array.isArray(credits?.photos) ? credits.photos : null
  if (!photos) return { hashes, errors: ["credits.json: no photos list"] }
  for (const [i, p] of photos.entries()) {
    const at = `credits.json photos[${i}] ${typeof p?.file === "string" ? p.file : "?"}`
    const bad = []
    if (typeof p?.file !== "string" || !COVER_FILE.test(p.file)) bad.push("file must be record-<name>.webp or .jpg")
    for (const k of ["title", "photographer", "taken"]) if (!text(p?.[k])) bad.push(`no ${k}`)
    for (const k of ["page", "original", "licenseUrl"]) if (!https(p?.[k])) bad.push(`${k} must be an https URL`)
    if (!Array.isArray(p?.evidence) || !p.evidence.length || !p.evidence.every(https)) bad.push("evidence must list the https pages that show the licence")
    if (!Array.isArray(p?.transforms) || !p.transforms.length || !p.transforms.every(text)) bad.push("transforms must say what was done to the original")
    if (!COVER_LICENSES.includes(p?.license)) bad.push(`licence ${JSON.stringify(p?.license)} is not one of ${COVER_LICENSES.join(", ")}`)
    if (bad.length) {
      errors.push(`${at}: ${bad.join("; ")}`)
      continue
    }
    const path = join(dir, p.file)
    if (!existsSync(path) || !statSync(path).isFile()) {
      errors.push(`${at}: the file ${p.file} is missing`)
      continue
    }
    const sum = sha256(path)
    if (sum !== p.sha256) {
      errors.push(`${at}: sha256 ${sum} does not match the entry's ${p.sha256}`)
      continue
    }
    if (statSync(path).size !== p.bytes) {
      errors.push(`${at}: ${statSync(path).size} bytes, the entry says ${p.bytes}`)
      continue
    }
    hashes.add(sum)
  }
  return { hashes, errors }
}

/**
 * The THIRD-PARTY-LICENSES.txt section that credits the covers' photographs,
 * each with what was changed (CC BY 4.0 section 3(a)(1)(B) asks for that;
 * every entry gets it).
 */
export function coverNotice(credits) {
  const photos = Array.isArray(credits?.photos) ? credits.photos : []
  const lines = photos.map((p) => `"${p.title}" by ${p.photographer} (${p.taken.slice(0, 4)}), ${p.license} (${p.licenseUrl})\n  ${p.page}\n  ${p.original}\n  Modified: cropped and resized (${p.transforms.join("; ")})`)
  return `The music player's album art crops these photographs.\n\n${lines.join("\n\n")}`
}

function walk(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name)
    return e.isDirectory() ? walk(path) : [path]
  })
}

/** The sha256 of every <dir>/<name>/wallpaper.<ext> across the look directories: the only images the bundle may carry. */
export function shippedWallpapers(...looksDirs) {
  const hashes = new Set()
  for (const looksDir of looksDirs) {
    if (!existsSync(looksDir)) continue
    for (const look of readdirSync(looksDir, { withFileTypes: true })) {
      if (!look.isDirectory()) continue
      for (const f of readdirSync(join(looksDir, look.name))) if (WALLPAPER_SOURCE.test(f)) hashes.add(sha256(join(looksDir, look.name, f)))
    }
  }
  return hashes
}

/**
 * Every reason the bundle at `dist` must not be published, one string per
 * file; empty when clean. Origin-trial warnings (a token to renew) go into
 * `warnings` when given.
 */
export function checkBundle(dist, wallpapers, { covers = new Set(), trials = ORIGIN_TRIALS, now = new Date(), warnings = [] } = {}) {
  if (!existsSync(dist) || !statSync(dist).isDirectory()) return [`${dist}: no bundle directory`]
  const failures = []
  const files = walk(dist)
  if (!files.some((f) => relative(dist, f) === "index.html")) failures.push("index.html: missing")
  else {
    const trial = checkOriginTrials(readFileSync(join(dist, "index.html"), "utf8"), trials, now)
    failures.push(...trial.failures)
    warnings.push(...trial.warnings)
  }
  for (const file of files) {
    const rel = relative(dist, file).split(sep).join("/")
    const denied = DENY.find(([re]) => re.test(rel))
    if (denied) {
      failures.push(`${rel}: ${denied[1]}`)
      continue
    }
    if (WALLPAPER.test(rel)) {
      if (!wallpapers.has(sha256(file))) failures.push(`${rel}: an image that is no look's wallpaper (looks/*/wallpaper.*, lab/src/looks/*/wallpaper.*); ship it as one or do not bundle it`)
      continue
    }
    if (COVER.test(rel)) {
      if (!covers.has(sha256(file))) failures.push(`${rel}: an image that is no credited music-player cover (src/scene/clients/covers/credits.json); credit it there or do not bundle it`)
      continue
    }
    if (!ALLOW.some((re) => re.test(rel))) {
      failures.push(`${rel}: not an allowed file (the page, its notices, code, styles, fonts, look wallpapers, credited covers)`)
      continue
    }
    if (/\.(js|css|html)$/.test(rel)) {
      const inline = readFileSync(file, "utf8").match(INLINE_IMAGE)
      if (inline) failures.push(`${rel}: inlines an image as base64 (${inline[0].slice(0, inline[0].indexOf(",") + 1)}…); import images as files, not with ?inline`)
    }
  }
  return failures
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [dist, ...looks] = process.argv.slice(2)
  if (!dist || !looks.length) {
    console.error("usage: check-bundle.mjs DIST LOOKS_DIR...")
    process.exit(2)
  }
  const warnings = []
  const credited = coverCredits(COVERS_DIR)
  const failures = [...credited.errors, ...checkBundle(dist, shippedWallpapers(...looks), { covers: credited.hashes, warnings })]
  for (const w of warnings) console.error(`check-bundle: warning: ${w}`)
  if (failures.length) {
    console.error(`check-bundle: FAIL (${failures.length})\n${failures.map((f) => `  - ${f}`).join("\n")}`)
    process.exit(1)
  }
  console.log(`check-bundle: ok (${walk(dist).length} files, all allowed)`)
}
