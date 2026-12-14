#!/usr/bin/env node
// The auth kit's password field in a real Chromium: does the placeholder
// fade, and do the ⇪ glyph's and the spinner's strokes grow with the text
// scale? Neither shows in vitest (no layout, no CSS transitions, no
// pixels), so this measures the built lab.
//
//     pnpm --dir lab build
//     CHROME=$chromium/bin/chromium node lab/scripts/auth-field-check.cjs [DIST]
//
// DIST defaults to lab/dist. CHROME names a Chromium (CI: the flake's
// nixpkgs#chromium); unset, a `playwright` with its own browser is used.
// It opens the auth kit's lock view (`lab.setAuthKit`) in a 1920x1080
// page with motion not reduced, and checks:
//
//   The placeholder's fade. Sampled every animation frame: the first key
//   fades it from its rest alpha to nothing through values between, then
//   it is gone; the last erase fades it back in from nothing to its rest
//   alpha. A rule or inline style that stops the transition leaves no
//   value between, and fails.
//   The strokes under text scale. The glyph's and the spinner's ink (the
//   summed difference between a screenshot with the element shown and
//   one with it hidden) at text scales 1.5 and 2 against 1. Size and
//   stroke both scale, so the ink grows by about the scale squared; a
//   stroke left at its scale-1 width grows it only by about the scale.
//   `.output` is drawn unscaled at the page's corner for this, and the
//   spinner is held still.
//
// Prints one JSON line and exits 1 on the first failed check.

"use strict"
const fs = require("fs")
const http = require("http")
const path = require("path")

const DIST = path.resolve(process.argv[2] ?? path.join(__dirname, "..", "dist"))
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".webp": "image/webp", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".woff2": "font/woff2", ".woff": "font/woff", ".txt": "text/plain" }
/** The reveal the placeholder fades over (tokens/auth REVEAL_MS), and how late a frame may land after it. */
const REVEAL_MS = 200
const SLACK_MS = 250
/** The text scales measured against 1, and how far the ink's growth may stray from the scale squared. */
const SCALES = [1.5, 2]
const TOLERANCE = 0.15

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
  if (!cond) throw new Error(`auth-field-check: FAIL: ${what}${detail === undefined ? "" : `: ${JSON.stringify(detail).slice(0, 800)}`}`)
}

const KIT = "[data-side='a'] [data-surface='authkit']"

async function setKit(page, opts) {
  const r = await page.evaluate((o) => window.lab.setAuthKit(o), opts)
  check(r.ok, "lab.setAuthKit", r)
}

/**
 * Press `key` in the focused field and sample the placeholder's computed
 * opacity (null once it is gone) every animation frame from just before
 * the key to 700 ms after: `[ms since the key, opacity]`.
 */
async function sampleFade(page, key) {
  await page.evaluate((kit) => {
    document.querySelector(`${kit} [data-field]`).focus()
    window.__fade = { key: null, samples: [] }
    addEventListener("keydown", () => (window.__fade.key = performance.now()), { capture: true, once: true })
    const start = performance.now()
    const tick = () => {
      const p = document.querySelector(`${kit} .placeholder`)
      window.__fade.samples.push([performance.now(), p ? Number(getComputedStyle(p).opacity) : null])
      if (performance.now() - start < 900) requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  }, KIT)
  await page.waitForTimeout(100)
  await page.keyboard.press(key)
  await page.waitForTimeout(900)
  return page.evaluate(() => {
    const { key, samples } = window.__fade
    return samples.filter(([t]) => t >= key - 30).map(([t, o]) => [Math.round(t - key), o])
  })
}

/** Strictly between nothing and the rest alpha, clear of both ends. */
const between = (o, rest) => o !== null && o > 0.05 * rest && o < 0.95 * rest

async function placeholderFade(page) {
  await setKit(page, { view: "lock", state: "idle", chars: 0, focused: true, caps: false, layout: null, message: null, textScale: 1, highContrast: false })
  await page.waitForTimeout(600)
  const rest = await page.evaluate((kit) => {
    const p = document.querySelector(`${kit} .placeholder`)
    return p ? Number(getComputedStyle(p).opacity) : null
  }, KIT)
  check(rest !== null && rest > 0.5, "the placeholder shows at rest", rest)

  const out = await sampleFade(page, "a")
  const kept = out.filter(([, o]) => o !== null)
  check(
    kept.every(([, o], i) => i === 0 || o <= kept[i - 1][1] + 1e-6),
    "the first key's fade only falls",
    out,
  )
  const midOut = out.filter(([, o]) => between(o, rest))
  check(midOut.length >= 3, "the first key fades the placeholder through values between its rest alpha and nothing", out)
  const gone = out.find(([, o]) => o === null)
  check(gone && gone[0] <= REVEAL_MS + SLACK_MS, `the placeholder is gone within ${REVEAL_MS + SLACK_MS} ms of the first key`, out)
  check(
    out.filter(([t]) => t > gone[0]).every(([, o]) => o === null),
    "the placeholder stays gone",
    out,
  )

  const back = await sampleFade(page, "Backspace")
  const shownBack = back.filter(([, o]) => o !== null)
  check(shownBack.length > 0 && shownBack[0][1] < 0.05 * rest + 1e-6, "the last erase brings the placeholder back from nothing", back)
  check(
    shownBack.every(([, o], i) => i === 0 || o >= shownBack[i - 1][1] - 1e-6),
    "the last erase's fade only rises",
    back,
  )
  const midBack = back.filter(([, o]) => between(o, rest))
  check(midBack.length >= 3, "the last erase fades the placeholder in through values between", back)
  const settled = back.find(([t, o]) => o !== null && Math.abs(o - rest) < 1e-3 && t > 0)
  check(settled && settled[0] <= REVEAL_MS + SLACK_MS, `the placeholder is back at its rest alpha within ${REVEAL_MS + SLACK_MS} ms`, back)
  return {
    rest,
    out: { firstMid: midOut[0], gone: gone[0] },
    in: { firstMid: midBack[0], settled: settled[0] },
  }
}

/** The summed difference (0-1 per channel, averaged over RGB) between two same-sized PNGs, decoded in `scratch`. */
function inkOf(scratch, shown, hidden) {
  return scratch.evaluate(
    async ([a, b]) => {
      const load = async (src) => {
        const img = new Image()
        img.src = src
        await img.decode()
        const c = new OffscreenCanvas(img.width, img.height)
        const ctx = c.getContext("2d")
        ctx.drawImage(img, 0, 0)
        return ctx.getImageData(0, 0, img.width, img.height).data
      }
      const [A, B] = await Promise.all([load(a), load(b)])
      let sum = 0
      for (let i = 0; i < A.length; i += 4) sum += Math.abs(A[i] - B[i]) + Math.abs(A[i + 1] - B[i + 1]) + Math.abs(A[i + 2] - B[i + 2])
      return sum / 3 / 255
    },
    [`data:image/png;base64,${shown.toString("base64")}`, `data:image/png;base64,${hidden.toString("base64")}`],
  )
}

/** `selector`'s ink: a screenshot of its box (and 3 px round) shown, then hidden. */
async function ink(page, scratch, selector) {
  const box = await page.evaluate((sel) => {
    const el = document.querySelector(sel)
    if (!el) return null
    const r = el.getBoundingClientRect()
    return { x: Math.floor(r.x) - 3, y: Math.floor(r.y) - 3, width: Math.ceil(r.width) + 6, height: Math.ceil(r.height) + 6 }
  }, selector)
  check(box !== null, `${selector} is drawn`)
  check(box.x >= 0 && box.y >= 0 && box.x + box.width <= 1920 && box.y + box.height <= 1080, `${selector} is inside the page`, box)
  const shown = await page.screenshot({ clip: box })
  await page.evaluate((sel) => (document.querySelector(sel).style.visibility = "hidden"), selector)
  const hidden = await page.screenshot({ clip: box })
  await page.evaluate((sel) => (document.querySelector(sel).style.visibility = ""), selector)
  return inkOf(scratch, shown, hidden)
}

async function strokes(page, scratch) {
  await page.addStyleTag({
    content: ".output { transform: none !important; position: fixed !important; left: 0 !important; top: 0 !important } .spinner { animation: none !important }",
  })
  const at = async (textScale) => {
    await setKit(page, { view: "lock", state: "typing", chars: 3, focused: true, caps: true, textScale, highContrast: false })
    await page.waitForTimeout(600)
    const caps = await ink(page, scratch, `${KIT} .caps svg`)
    // The spinner replaces the slot 300 ms after Enter (BUSY_DELAY_MS).
    await setKit(page, { view: "lock", state: "checking", chars: 3, focused: true, caps: false, textScale })
    await page.waitForTimeout(700)
    const spinner = await ink(page, scratch, `${KIT} svg.spinner`)
    return { caps, spinner }
  }
  const base = await at(1)
  check(base.caps > 1 && base.spinner > 1, "the glyph and the spinner leave ink at text scale 1", base)
  const growth = {}
  for (const k of SCALES) {
    const m = await at(k)
    growth[k] = { caps: m.caps / base.caps, spinner: m.spinner / base.spinner }
    for (const what of ["caps", "spinner"]) {
      const g = growth[k][what]
      check(
        Math.abs(g - k * k) <= TOLERANCE * k * k,
        `the ${what === "caps" ? "⇪ glyph's" : "spinner's"} ink grows by about ${k}² at text scale ${k} (its stroke scales with the text; about ${k} means it does not)`,
        { growth: g, base: base[what], scaled: m[what] },
      )
    }
  }
  return growth
}

async function main() {
  check(fs.existsSync(path.join(DIST, "index.html")), `a built lab at ${DIST} (pnpm --dir lab build)`)
  const server = await serve(DIST)
  const url = `http://127.0.0.1:${server.address().port}/`
  const { launcher, executablePath } = chromium()
  const browser = await launcher.launch({ executablePath })
  try {
    const context = await browser.newContext({ viewport: { width: 1920, height: 1080 }, reducedMotion: "no-preference" })
    const page = await context.newPage()
    const errors = []
    page.on("pageerror", (e) => errors.push(e.message))
    await page.goto(url)
    await page.waitForFunction(() => window.lab, null, { timeout: 60_000 })
    const fade = await placeholderFade(page)
    // Opened only now: a page in front of the lab would throttle its
    // animation frames, and the fade is sampled on them.
    const scratch = await context.newPage()
    await page.bringToFront()
    const growth = await strokes(page, scratch)
    check(errors.length === 0, "page errors", errors)
    console.log(JSON.stringify({ placeholderFade: fade, inkGrowth: growth }))
  } finally {
    await browser.close()
    server.close()
  }
}

main().catch((e) => {
  console.error(e.message ?? e)
  process.exit(1)
})
