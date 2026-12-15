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
//                                          looks/ and the lab's own proposals,
//                                          lab/src/looks/. A look with no
//                                          credits.json is the project's own
//                                          work (MIT, as NOTICE says); a look
//                                          with one wears a third-party image,
//                                          and each of its wallpaper files
//                                          passes only when credits.json
//                                          credits it under a free licence
//                                          (FREE_WALLPAPER_LICENSES: the lab's
//                                          package is free in nixpkgs' sense,
//                                          so an Unsplash License photo stays
//                                          out) with a matching sha256 and size
//   assets/record-*-*.{webp,jpg}           a photo the music player draws as
//                                          album art, and only if its bytes
//                                          equal a file that
//                                          src/scene/clients/covers/credits.json
//                                          credits under a free licence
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
 * The licences a look's wallpaper may carry into the public bundle: the
 * free ones (public-domain dedications and attribution-only licences), the
 * ones nix/lib/look-wallpaper-licenses.nix lists beside the lab's MIT. The
 * Unsplash License is not among them: nixpkgs counts it unfree
 * (redistributable), so a look wearing such a photo is an add-on
 * (../addons/looks/) whose wallpaper never enters the bundle. (The docs
 * site declares it for its screenshots of add-on looks; the lab never.)
 */
export const FREE_WALLPAPER_LICENSES = ["CC0-1.0", "PDM-1.0", "CC-BY-2.0", "CC-BY-3.0", "CC-BY-4.0"]

/**
 * The licences a bundled cover photo may carry: the free ones, as for a
 * shipped look's wallpaper (credited in THIRD-PARTY-LICENSES.txt). Every
 * cover enters the public bundle, so the Unsplash License never qualifies.
 */
export const COVER_LICENSES = FREE_WALLPAPER_LICENSES

/**
 * The licences a look's credits.json may name: the free ones, and the
 * Unsplash License for an add-on look (evergreen), whose wallpaper
 * shippedWallpapersChecked keeps out of the bundle.
 */
export const CREDIT_LICENSES = [...FREE_WALLPAPER_LICENSES, "Unsplash"]

const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex")

const text = (v) => typeof v === "string" && v.trim() !== ""
const https = (v) => typeof v === "string" && /^https:\/\/[^\s]+$/.test(v)

/**
 * The covers' credits checked against their files in `dir`: the sha256 of
 * every entry that checks out (the only cover bytes the bundle may carry),
 * one error per entry that does not, and the credits it checked (null when
 * unreadable), so the notices are built from the same read. `credits`
 * defaults to `dir`/credits.json; a missing or unreadable file is an error,
 * not a throw.
 */
export function coverCredits(dir = COVERS_DIR, credits) {
  const hashes = new Set()
  const errors = []
  if (credits === undefined) {
    try {
      credits = JSON.parse(readFileSync(join(dir, "credits.json"), "utf8"))
    } catch (err) {
      return { hashes, credits: null, errors: [`${join(dir, "credits.json")}: cannot read (${err instanceof Error ? err.message : String(err)})`] }
    }
  }
  const photos = Array.isArray(credits?.photos) ? credits.photos : null
  if (!photos) return { hashes, credits, errors: ["credits.json: no photos list"] }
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
  return { hashes, credits, errors }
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

/** The file in a look directory that credits a third-party wallpaper. */
export const WALLPAPER_CREDITS = "credits.json"

/**
 * One look's wallpaper credits checked against its files in `dir`: the
 * sha256 of every listed file that checks out, the licence the credits name
 * (`license`, null when unreadable), and one error per problem.
 * Every wallpaper file in the directory must be listed: a credited look's
 * unlisted file could be anyone's. `credits` defaults to
 * `dir`/credits.json; a missing or unreadable file is an error, not a throw.
 */
export function lookCredits(dir, credits) {
  const hashes = new Set()
  const errors = []
  const at = join(dir, WALLPAPER_CREDITS)
  if (credits === undefined) {
    try {
      credits = JSON.parse(readFileSync(at, "utf8"))
    } catch (err) {
      return { hashes, errors: [`${at}: cannot read (${err instanceof Error ? err.message : String(err)})`], license: null }
    }
  }
  const license = typeof credits?.license === "string" ? credits.license : null
  const bad = []
  for (const k of ["title", "author", "credit", "published"]) if (!text(credits?.[k])) bad.push(`no ${k}`)
  for (const k of ["page", "original", "licenseUrl"]) if (!https(credits?.[k])) bad.push(`${k} must be an https URL`)
  if (!Array.isArray(credits?.evidence) || !credits.evidence.length || !credits.evidence.every(https)) bad.push("evidence must list the https pages that show the licence")
  if (!Array.isArray(credits?.transforms) || !credits.transforms.length || !credits.transforms.every(text)) bad.push("transforms must say what was done to the original")
  if (!CREDIT_LICENSES.includes(credits?.license)) bad.push(`licence ${JSON.stringify(credits?.license)} is not one of ${CREDIT_LICENSES.join(", ")}`)
  const files = Array.isArray(credits?.files) ? credits.files : null
  if (!files || !files.length) bad.push("files must list each wallpaper file")
  if (bad.length) return { hashes, errors: [`${at}: ${bad.join("; ")}`], license }
  const listed = new Set()
  for (const [i, f] of files.entries()) {
    const where = `${at} files[${i}] ${typeof f?.file === "string" ? f.file : "?"}`
    if (typeof f?.file !== "string" || !WALLPAPER_SOURCE.test(f.file)) {
      errors.push(`${where}: file must be wallpaper[.WxH].webp, .png or .jpg`)
      continue
    }
    listed.add(f.file)
    const path = join(dir, f.file)
    if (!existsSync(path) || !statSync(path).isFile()) {
      errors.push(`${where}: the file is missing`)
      continue
    }
    const sum = sha256(path)
    if (sum !== f.sha256) {
      errors.push(`${where}: sha256 ${sum} does not match the entry's ${f.sha256}`)
      continue
    }
    if (statSync(path).size !== f.bytes) {
      errors.push(`${where}: ${statSync(path).size} bytes, the entry says ${f.bytes}`)
      continue
    }
    hashes.add(sum)
  }
  for (const f of readdirSync(dir)) if (WALLPAPER_SOURCE.test(f) && !listed.has(f)) errors.push(`${at}: ${f} is a wallpaper file of this look that credits.json does not list`)
  return { hashes, errors, license }
}

/** The look directories (`<looksDir>/<name>`) across `looksDirs`, skipping a looks directory that does not exist. */
function lookDirs(looksDirs) {
  return looksDirs.flatMap((looksDir) =>
    existsSync(looksDir)
      ? readdirSync(looksDir, { withFileTypes: true })
          .filter((d) => d.isDirectory())
          .map((d) => join(looksDir, d.name))
      : [],
  )
}

/**
 * The sha256 of every <dir>/<name>/wallpaper.<ext> across the look
 * directories that the bundle may carry: all of a look's own (no
 * credits.json), and of a credited look only the files its credits.json
 * checks out for, under a free licence (FREE_WALLPAPER_LICENSES);
 * shippedWallpapersChecked also returns the problems, a credited look
 * under any other licence among them.
 */
export function shippedWallpapers(...looksDirs) {
  return shippedWallpapersChecked(looksDirs).hashes
}

/** shippedWallpapers with its credits problems: `{ hashes, errors }`. */
export function shippedWallpapersChecked(looksDirs) {
  const hashes = new Set()
  const errors = []
  for (const dir of lookDirs(looksDirs)) {
    if (existsSync(join(dir, WALLPAPER_CREDITS))) {
      const r = lookCredits(dir)
      errors.push(...r.errors)
      if (r.license !== null && !FREE_WALLPAPER_LICENSES.includes(r.license)) {
        errors.push(`${join(dir, WALLPAPER_CREDITS)}: licence ${JSON.stringify(r.license)} is not free (${FREE_WALLPAPER_LICENSES.join(", ")}): a look wearing it is an add-on (addons/looks/), and its wallpaper stays out of the public bundle`)
        continue
      }
      for (const h of r.hashes) hashes.add(h)
      continue
    }
    for (const f of readdirSync(dir)) if (WALLPAPER_SOURCE.test(f)) hashes.add(sha256(join(dir, f)))
  }
  return { hashes, errors }
}

/** Every credited look across `looksDirs`, by directory name, with its parsed credits.json, sorted by name. */
export function creditedLooks(...looksDirs) {
  return lookDirs(looksDirs)
    .filter((dir) => existsSync(join(dir, WALLPAPER_CREDITS)))
    .map((dir) => ({ look: dir.split(sep).pop(), credits: JSON.parse(readFileSync(join(dir, WALLPAPER_CREDITS), "utf8")) }))
    .sort((a, b) => (a.look < b.look ? -1 : a.look > b.look ? 1 : 0))
}

/**
 * The THIRD-PARTY-LICENSES.txt section that credits the looks' third-party
 * wallpapers, each with what was changed (CC BY 4.0 section 3(a)(1)(B)).
 */
export function wallpaperNotice(looks) {
  const lines = looks.map(({ look, credits: c }) => `${look}: "${c.title}" by ${c.author} (${c.published.slice(0, 4)}), credit "${c.credit}", ${c.license} (${c.licenseUrl})\n  ${c.page}\n  Modified: ${c.transforms.join("; ")}`)
  return `These looks wear a third-party image as their wallpaper.\n\n${lines.join("\n\n")}`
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
      if (!wallpapers.has(sha256(file))) failures.push(`${rel}: an image that is no look's wallpaper (looks/*/wallpaper.*, lab/src/looks/*/wallpaper.*), or a third-party one its look's credits.json does not credit; ship it as one or do not bundle it`)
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
  const walls = shippedWallpapersChecked(looks)
  const failures = [...credited.errors, ...walls.errors, ...checkBundle(dist, walls.hashes, { covers: credited.hashes, warnings })]
  for (const w of warnings) console.error(`check-bundle: warning: ${w}`)
  if (failures.length) {
    console.error(`check-bundle: FAIL (${failures.length})\n${failures.map((f) => `  - ${f}`).join("\n")}`)
    process.exit(1)
  }
  console.log(`check-bundle: ok (${walk(dist).length} files, all allowed)`)
}
