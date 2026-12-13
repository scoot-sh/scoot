#!/usr/bin/env node
// The built lab in a real Chromium: what Seeds and the Generate tab do to a
// slot's wallpaper, where a unit test cannot reach (a real raster, the
// mounted editor).
//
//     pnpm --dir lab build
//     CHROME=$chromium/bin/chromium node lab/scripts/generate-check.cjs [DIST]
//
// DIST defaults to lab/dist; CHROME names a Chromium, as for
// webmcp-check.cjs (whose server and launcher this shares). The checks:
//   1. An image on a scene look (afterglow wearing a small scene of its
//      own, sky, sun and ridges, with a pinned color, then wallpaper.image set): Seeds keep the
//      image, say so, and the export ships the image, never the scene
//      rendered under the image's name. The shipped looks wear photos, so
//      each check composes that scene into the slot first.
//   2. A solid-color wallpaper on a scene look: it stays a solid color.
//   3. Seeds applied to slots a and b at once: both redraw their scene, and
//      neither exports the composed file or its pinned color.
//   4. Untouched seed fields show the slot's look's colors, and follow it
//      when another look is applied.
//   5. With no scene to start from, the Generate tab says so and Generate
//      is off; with one composed, its variants survive a tab switch (Look and back),
//      and the slot control is disabled while a sweep is held in flight.
// Prints one JSON line and exits 1 on the first failed check.

"use strict"
const fs = require("fs")
const http = require("http")
const path = require("path")

const DIST = path.resolve(process.argv[2] ?? path.join(__dirname, "..", "dist"))
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".webp": "image/webp", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".woff2": "font/woff2", ".woff": "font/woff", ".txt": "text/plain" }

function chromium() {
  if (process.env.CHROME) {
    fs.accessSync(process.env.CHROME, fs.constants.X_OK)
    return { launcher: require("playwright-core").chromium, executablePath: process.env.CHROME }
  }
  try {
    return { launcher: require("playwright").chromium, executablePath: undefined }
  } catch {
    return { launcher: require("playwright-core").chromium, executablePath: undefined }
  }
}

function serve(root) {
  const server = http.createServer((req, res) => {
    const rel = decodeURIComponent(new URL(req.url, "http://x").pathname)
    let file = path.join(root, rel.endsWith("/") ? `${rel}index.html` : rel)
    if (!file.startsWith(root + path.sep) && file !== root) file = ""
    fs.readFile(file, (err, body) => {
      if (err) {
        res.statusCode = 404
        return res.end()
      }
      res.setHeader("content-type", TYPES[path.extname(file)] ?? "application/octet-stream")
      res.end(body)
    })
  })
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)))
}

function check(cond, what, detail) {
  if (!cond) throw new Error(`generate-check: FAIL: ${what}${detail === undefined ? "" : `: ${JSON.stringify(detail).slice(0, 600)}`}`)
}

/** The scene the checks compose: sky, sun and ridges (no WebGL), in roles. */
const SCENE = { version: 1, seed: 3, layers: [{ type: "sky" }, { type: "sun" }, { type: "ridges" }] }

async function wallpapers(page) {
  const r = await page.evaluate(async (scene) => {
    const L = window.lab
    const SEEDS = { base: "#1b2a2f", accent: "#e8b04a", contrast: 60 }
    const out = {}
    // A scene look in a slot: afterglow wearing a scene that pins a color.
    const sceneLook = async (slot) => {
      if (slot === "a") L.applyLook("afterglow", "a", { fresh: true })
      else L.compare("afterglow")
      const r = await L.composeWallpaper({ ...scene, pin: { "sky-top": "#4a3b6e" } }, slot)
      if (!r.ok) throw new Error(`compose the scene into ${slot}: ${r.error}`)
      return L.exportLook(slot).wallpaper
    }
    // 1. an image on a scene look
    out.composed = await sceneLook("a")
    out.setImage = L.setTokens({ "wallpaper.image": "beach.jpg" }).ok
    const g1 = await L.generateFromSeeds(SEEDS)
    const e1 = L.exportLook("a")
    out.image = { ok: g1.ok, wallpaper: g1.wallpaper, note: g1.wallpaperNote, exported: e1.wallpaper, file: e1.wallpaperFile, scene: !!L.snapshot && true }
    // 2. a solid color on a scene look
    await sceneLook("a")
    out.setColor = L.setTokens({ "wallpaper.color": "#336699" }).ok
    const g2 = await L.generateFromSeeds(SEEDS)
    const e2 = L.exportLook("a")
    out.color = { ok: g2.ok, wallpaper: g2.wallpaper, note: g2.wallpaperNote, toml: (e2.toml.match(/\[wallpaper\][^[]*/) ?? [""])[0], file: e2.wallpaperFile }
    // 3. slots a and b at once
    await sceneLook("a")
    await sceneLook("b")
    const [a, b] = await Promise.all([L.generateFromSeeds(SEEDS, "a"), L.generateFromSeeds({ base: "#2a1b2f", accent: "#4ae8b0" }, "b")])
    const ea = L.exportLook("a")
    const eb = L.exportLook("b")
    out.race = {
      a: [a.ok, a.wallpaper && a.wallpaper.ok, a.wallpaperNote ?? null, ea.wallpaper, JSON.parse(ea.scene).pin ?? {}],
      b: [b.ok, b.wallpaper && b.wallpaper.ok, b.wallpaperNote ?? null, eb.wallpaper, JSON.parse(eb.scene).pin ?? {}],
    }
    L.compare(null)
    L.applyLook("afterglow", "a", { fresh: true })
    return out
  }, SCENE)
  check(r.setImage && r.image.ok, "Seeds apply over an image", r.image)
  check(r.image.wallpaper === null && /beach\.jpg is an image, not a scene, so it is kept/.test(r.image.note ?? ""), "an image on a scene look is kept and the note says so", r.image)
  check(r.image.exported === "beach.jpg" && r.image.file === null, "the export ships the image, not the scene under its name", r.image)
  check(r.setColor && r.color.ok && r.color.wallpaper === null && /solid color/.test(r.color.note ?? ""), "a solid color is kept and the note says so", r.color)
  check(/color = "#1b2a2f"/.test(r.color.toml) && !/image =/.test(r.color.toml) && r.color.file === null, "the solid color takes the new background and no image", r.color)
  for (const s of ["a", "b"]) {
    const [ok, redrawn, note, image, pin] = r.race[s]
    check(ok && redrawn === true, `slot ${s} redraws when both slots reseed at once`, r.race)
    check(image !== r.composed && Object.keys(pin).length === 0, `slot ${s} exports its redrawn scene, unpinned`, { note, image, pin, composed: r.composed })
  }
  return { image: r.image.note, color: r.color.note, race: { a: r.race.a[3], b: r.race.b[3] } }
}

async function persistence(page) {
  const tiles = () => page.locator('[aria-label="Generated variants"] article').count()
  await page.evaluate(() => window.lab.applyLook("afterglow", "a", { fresh: true }))
  await page.getByRole("tab", { name: "Generate" }).click()
  // The shipped looks wear photos and the lab ships no scene library: with
  // nothing to start from, the tab says so and Generate stays off.
  const empty = await page.getByText("No scene to start from").count()
  const offWhenEmpty = await page.getByRole("button", { name: "Generate variants" }).isDisabled()
  check(empty === 1 && offWhenEmpty, "with no scene to start from, the tab says so and Generate is off", { empty, offWhenEmpty })
  // A scene composed into the slot is then its own scene to start from.
  const composed = await page.evaluate((scene) => window.lab.composeWallpaper(scene, "a").then((r) => r.ok), SCENE)
  check(composed, "the scene composes into slot A")
  await page.locator('[aria-label="Generate start scene"]').waitFor({ timeout: 10_000 })
  // Hold the sweep open: lab.sweep (the panel calls it through the same
  // object) waits for a gate, so the slot control is read while the sweep is
  // provably in flight, never after it ended.
  await page.evaluate(() => {
    const L = window.lab
    const sweep = L.sweep
    window.__sweepHeld = 0
    L.sweep = (...args) =>
      new Promise((resolve) => {
        window.__sweepHeld++
        window.__releaseSweep = () => {
          L.sweep = sweep
          resolve(sweep.apply(L, args))
        }
      })
  })
  await page.getByRole("button", { name: "Generate variants" }).click()
  await page.waitForFunction(() => window.__sweepHeld === 1, null, { timeout: 10_000 })
  const slotRadio = page.getByRole("radio", { name: "Generate in slot B" })
  await page.waitForFunction(() => document.querySelector('[aria-label="Generate in slot B"]')?.matches(":disabled, [aria-disabled=true], [data-disabled]"), null, { timeout: 5_000 }).catch(() => {})
  const slotDisabled = await slotRadio.isDisabled()
  const stillHeld = await page.evaluate(() => typeof window.__releaseSweep === "function" && window.__sweepHeld === 1)
  await page.evaluate(() => window.__releaseSweep())
  await page.getByText("critique:").first().waitFor({ timeout: 60_000 })
  const before = await tiles()
  await page.getByRole("tab", { name: "Look", exact: true }).click()
  await page.locator('[aria-label="Generate start scene"]').waitFor({ state: "detached", timeout: 5_000 }).catch(() => {})
  const hidden = await page.locator('[aria-label="Generate start scene"]').count()
  await page.getByRole("tab", { name: "Generate", exact: true }).click()
  await page.locator('[aria-label="Generated variants"]').waitFor({ timeout: 5_000 }).catch(() => {})
  const after = await tiles()
  check(before === 4, "a sweep shows 4 variants", before)
  check(hidden === 0, "the Generate panel is not mounted while another tab shows", hidden)
  check(after === before, "the variants are still there after Look and back", { before, after })
  check(stillHeld && slotDisabled === true, "the slot control is disabled while a sweep is in flight", { stillHeld, slotDisabled })
  await page.getByRole("button", { name: "Keep variant 2" }).click()
  await page.getByText("as A's wallpaper").waitFor({ timeout: 60_000 })
  return { variants: after, slotDisabledMidSweep: slotDisabled }
}

/** Untouched seed fields show the slot's look's colors, after another look is applied too. */
async function seedFields(page) {
  await page.getByRole("tab", { name: "Generate", exact: true }).click()
  await page.getByRole("radio", { name: "Palette from seeds" }).click()
  const field = () => page.getByRole("textbox", { name: "Generate seed base" }).inputValue()
  const read = (name) => page.evaluate((n) => window.lab.exportLook("a").toml.match(new RegExp(`^${n} = "(#[0-9a-f]{6})"`, "m"))?.[1], name)
  const first = await field()
  const firstBg = await read("background")
  await page.evaluate(() => window.lab.applyLook("linen", "a", { fresh: true }))
  await page.waitForFunction((bg) => document.querySelector('[aria-label="Generate seed base"]')?.value !== bg, first, { timeout: 5_000 }).catch(() => {})
  const second = await field()
  const secondBg = await read("background")
  await page.getByRole("radio", { name: "Palette from the look" }).click()
  await page.evaluate(() => window.lab.applyLook("afterglow", "a", { fresh: true }))
  check(first === firstBg && second === secondBg && first !== second, "untouched seed fields follow the slot's look", { first, firstBg, second, secondBg })
  return { seedFields: [first, second] }
}

async function main() {
  check(fs.existsSync(path.join(DIST, "index.html")), `a built lab at ${DIST} (pnpm --dir lab build)`)
  const server = await serve(DIST)
  const url = `http://127.0.0.1:${server.address().port}/`
  const { launcher, executablePath } = chromium()
  const browser = await launcher.launch({ executablePath })
  try {
    const page = await browser.newPage({ viewport: { width: 2000, height: 1300 } })
    const errors = []
    page.on("pageerror", (e) => errors.push(e.message))
    await page.goto(url)
    await page.waitForFunction(() => window.lab, null, { timeout: 60_000 })
    const w = await wallpapers(page)
    const f = await seedFields(page)
    const p = await persistence(page)
    check(errors.length === 0, "page errors", errors)
    console.log(JSON.stringify({ chromium: browser.version(), ...w, ...f, ...p }))
  } finally {
    await browser.close()
    server.close()
  }
  console.log("generate-check: ok")
}

main().catch((e) => {
  console.error(e.message ?? e)
  process.exit(1)
})
