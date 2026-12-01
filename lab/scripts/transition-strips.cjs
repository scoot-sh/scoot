#!/usr/bin/env node
// Filmstrips of the wallpaper transitions (lab.transition, scootbg's field
// math): for each kind and look pair, with the incoming look's own position,
// glow and feather, full-size 1920x1080 frames of slot A's desktop at a
// few eased progresses, plus one 2x2 contact sheet per strip. Not run in CI.
//
//   pnpm --dir lab exec vite --port 5431 &
//   NODE_PATH=<dir with playwright> node lab/scripts/transition-strips.cjs OUT_DIR [URL] [--photos DIR]
//
// URL defaults to http://localhost:5431/. --photos DIR serves the photo
// test set (lab/photos.json) from DIR/<id>.jpg instead of the network.
// STRIPS=bloom,dawn limits the kinds. BARE=1 hides the windows and the bar,
// for wallpaper-only frames to set beside scootbg's own (`scoot msg
// screenshot` mid-transition).

const fs = require("node:fs")
const path = require("node:path")
const { chromium } = (() => {
  try {
    return require("playwright")
  } catch {
    return require("playwright-core")
  }
})()

const args = process.argv.slice(2)
const photoDirAt = args.indexOf("--photos")
const photoDir = photoDirAt >= 0 ? args.splice(photoDirAt, 2)[1] : null
const OUT = args[0]
const URL_ = args[1] ?? "http://localhost:5431/"
if (!OUT) {
  console.error("usage: transition-strips.cjs OUT_DIR [URL] [--photos DIR]")
  process.exit(2)
}
fs.mkdirSync(OUT, { recursive: true })

const TS = [0.15, 0.35, 0.55, 0.8]
// Where the pointer rests for grow: on the bar's right, as after picking a look from its menu.
const POINTER = { x: 1640, y: 22 }
const PAIRS = [
  ["afterglow", "linen"],
  ["linen", "afterglow"],
]
const STRIPS = [
  { name: "bloom", kind: "bloom" },
  { name: "dawn", kind: "dawn", only: ["afterglow", "linen"] },
  { name: "dusk", kind: "dusk", only: ["linen", "afterglow"] },
  { name: "curtain", kind: "curtain" },
  { name: "grow-pointer", kind: "grow", origin: POINTER },
  { name: "wipe-feathered", kind: "wipe", only: ["afterglow", "linen"] },
  { name: "fade", kind: "fade", only: ["afterglow", "linen"] },
]
const PHOTO_STRIPS = [
  { name: "photo-bloom", kind: "bloom", from: "afterglow", to: "afterglow", photo: "bright" },
  { name: "photo-dawn", kind: "dawn", from: "afterglow", to: "afterglow", photo: "bright" },
  { name: "photo-bloom-busy", kind: "bloom", from: "linen", to: "afterglow", photo: "busy" },
  { name: "photo-dusk-dark", kind: "dusk", from: "linen", to: "afterglow", photo: "dark" },
]
const pick = process.env.STRIPS ? new Set(process.env.STRIPS.split(",")) : null

// The full-size output of slot A, pinned to the viewport's top-left.
const CSS = `[data-side="a"] .frame{position:fixed!important;left:0!important;top:0!important;width:1920px!important;height:1080px!important;z-index:99999!important;border-radius:0!important;box-shadow:none!important}
[data-side="a"] .output{transform:none!important}`

;(async () => {
  const browser = await chromium.launch({ args: ["--disable-accelerated-2d-canvas"] })
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 })
  if (photoDir) {
    const manifest = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "photos.json"), "utf8"))
    for (const p of manifest.photos)
      await page.route(p.image, (route) => route.fulfill({ path: path.join(photoDir, `${p.id}.jpg`), contentType: "image/jpeg", headers: { "access-control-allow-origin": "*" } }))
  }
  page.on("console", (m) => m.type() === "error" && console.error("page:", m.text()))
  await page.goto(URL_)
  await page.waitForFunction(() => !!window.lab)
  await page.evaluate((bare) => {
    lab.setFidelity("native")
    lab.setBadges(false)
    if (bare) for (const s of ["windows", "bar"]) lab.toggleSurface(s, false)
  }, process.env.BARE === "1")
  await page.addStyleTag({ content: CSS })
  const results = []
  const shoot = async (strip, from, to) => {
    const tag = `${strip.name}-${from}-to-${to}${strip.photo ? `-${strip.photo}` : ""}`
    const files = []
    for (const t of TS) {
      const r = await page.evaluate((o) => lab.transition(o), { kind: strip.kind, from, to, t, origin: strip.origin, photo: strip.photo })
      if (!r.ok) throw new Error(`${tag} t=${t}: ${r.error}`)
      // Two frames so Vue has re-rendered the chrome and the canvas painted.
      await page.evaluate(() => new Promise((res) => requestAnimationFrame(() => requestAnimationFrame(res))))
      await page.evaluate(() => document.fonts.ready)
      const file = path.join(OUT, `${tag}-t${String(t).replace(".", "")}.png`)
      await page.screenshot({ path: file, clip: { x: 0, y: 0, width: 1920, height: 1080 } })
      files.push({ t, file })
      results.push({ tag, t, fieldMs: r.fieldMs, frameMs: r.frameMs, band: r.band, origin: r.origin })
    }
    // A 2x2 contact sheet at half size (1920x1080 total), each frame labelled.
    const sheet = path.join(OUT, `${tag}-strip.png`)
    const imgs = files.map((f) => "data:image/png;base64," + fs.readFileSync(f.file).toString("base64"))
    const b64 = await page.evaluate(
      async ({ imgs, ts, title }) => {
        const c = document.createElement("canvas")
        c.width = 1920
        c.height = 1080 + 44
        const g = c.getContext("2d")
        g.fillStyle = "#111"
        g.fillRect(0, 0, c.width, c.height)
        g.fillStyle = "#eee"
        g.font = "600 24px Inter, sans-serif"
        g.fillText(title, 16, 31)
        for (let i = 0; i < imgs.length; i++) {
          const im = new Image()
          im.src = imgs[i]
          await im.decode()
          const x = (i % 2) * 960
          const y = 44 + Math.floor(i / 2) * 540
          g.drawImage(im, x, y, 960, 540)
          g.fillStyle = "rgb(0 0 0 / 0.55)"
          g.fillRect(x + 10, y + 10, 92, 30)
          g.fillStyle = "#fff"
          g.font = "600 18px Inter, sans-serif"
          g.fillText(`t = ${ts[i]}`, x + 18, y + 31)
        }
        g.strokeStyle = "#111"
        g.lineWidth = 4
        g.beginPath()
        g.moveTo(960, 44)
        g.lineTo(960, 1124)
        g.moveTo(0, 584)
        g.lineTo(1920, 584)
        g.stroke()
        return c.toDataURL("image/png").split(",")[1]
      },
      { imgs, ts: files.map((f) => f.t), title: tag },
    )
    fs.writeFileSync(sheet, Buffer.from(b64, "base64"))
    console.log(sheet)
  }
  for (const s of STRIPS) {
    if (pick && !pick.has(s.name)) continue
    for (const [from, to] of PAIRS) {
      if (s.only && (s.only[0] !== from || s.only[1] !== to)) continue
      await shoot(s, from, to)
    }
  }
  if (photoDir)
    for (const s of PHOTO_STRIPS) {
      if (pick && !pick.has(s.name)) continue
      await shoot(s, s.from, s.to)
    }
  await page.evaluate(() => lab.transition(null))
  fs.writeFileSync(path.join(OUT, "frames.json"), JSON.stringify(results, null, 1))
  await browser.close()
})().catch((e) => {
  console.error(e)
  process.exit(1)
})
