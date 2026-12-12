// Screenshots and measured legibility for the look picker
// (src/scene/picker/, the twin of scootlaunch --looks). Needs the lab served
// (pnpm dev) and Playwright:
//
//   NODE_PATH=<dir with playwright> node scripts/picker-shots.mjs URL OUTDIR [--looks a,b] [--layout wallpaper-forward|classic] [--measure]
//
// Writes OUTDIR/lab-picker-<look>.png (the full default desktop: the first
// workspace's windows in the layout preset, default wallpaper-forward, the
// look-review desktop; scootbar's built-in bar, no user config, at device
// scale 2, the picker open on the look) and lab-picker-moved-<look>.png
// (two looks right, one wallpaper down: what scripts/default-desktop-shot.sh
// PICKER=1 shoots natively), for each look (default: afterglow and linen),
// plus lab-picker-filter-<look>.png and the 1280x800 output.
// --measure also prints, for every shipped look, the
// lowest WCAG contrast of any picker text against the pixels actually
// behind it (the text hidden, the page captured, the 2nd-percentile pixel
// under each text box, faded text blended at its effective opacity).

import { createRequire } from "node:module"
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { readPng } from "./png.mjs"

const require = createRequire(import.meta.url)
const { chromium } = require("playwright")

const [url, outDir, ...rest] = process.argv.slice(2)
if (!url || !outDir) {
  console.error("usage: picker-shots.mjs URL OUTDIR [--looks a,b] [--layout wallpaper-forward|classic] [--measure]")
  process.exit(2)
}
const flag = (n) => rest.includes(n)
const looksArg = rest[rest.indexOf("--looks") + 1]
const LOOKS = rest.includes("--looks") && looksArg ? looksArg.split(",") : ["afterglow", "linen"]
const LAYOUT = rest.includes("--layout") ? rest[rest.indexOf("--layout") + 1] : "wallpaper-forward"
const VARIANTS = ["columns"]
mkdirSync(outDir, { recursive: true })

const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] })

async function page(scale) {
  const ctx = await browser.newContext({ viewport: { width: 2372, height: 1500 }, deviceScaleFactor: scale })
  const p = await ctx.newPage()
  p.on("pageerror", (e) => console.error("page error:", e.message))
  await p.goto(url, { waitUntil: "networkidle" })
  await p.waitForFunction(() => !!window.lab)
  // Hide the editor and everything around the stage so the output draws at 1:1.
  await p.addStyleTag({ content: ".editor, header.top, .gapline { display: none !important }" })
  await p.evaluate(() => {
    const b = [...document.querySelectorAll("button")].find((x) => /Hide editor/.test(x.textContent ?? ""))
    b?.click()
  })
  return p
}

async function setup(p, look, output = "1920x1080") {
  await p.evaluate(
    ([look, output, layout]) => {
      const l = window.lab
      l.setPicker({ open: false })
      l.applyLook(look, "a", { fresh: true })
      const set = l.setLayoutPreset(layout)
      if (!set.ok) throw new Error(set.error)
      l.setOutput(output)
      l.setBarLayout("default")
      l.setFidelity("native")
      l.setBadges(false)
      l.setPhoto(null)
      l.scene("workspace", 0)
    },
    [look, output, LAYOUT],
  )
}

async function settle(p) {
  await p.waitForTimeout(700)
  await p.evaluate(async () => {
    const imgs = [...document.querySelectorAll(".output *")]
      .map((e) => getComputedStyle(e).backgroundImage)
      .flatMap((b) => [...b.matchAll(/url\("?(.*?)"?\)/g)].map((m) => m[1]))
    await Promise.all([...new Set(imgs)].map((src) => new Promise((r) => { const i = new Image(); i.onload = i.onerror = r; i.src = src })))
  })
  await p.waitForTimeout(300)
}

async function shot(p, file) {
  const frame = p.locator('.stage-box[data-side="a"] > .frame')
  const box = await frame.boundingBox()
  await frame.screenshot({ path: file })
  return box
}

const p2 = await page(2)
const shots = []
const open = async (p, look, output, steps) => {
  await setup(p, look, output)
  await p.evaluate((steps) => {
    window.lab.setPicker({ open: true })
    for (const s of steps) {
      if (typeof s === "string") window.lab.pickerAction(s)
      else window.lab.setPicker(s)
    }
  }, steps)
  await settle(p)
}
for (const look of LOOKS) {
  for (const [name, steps] of [
    ["picker", []],
    ["picker-moved", ["right", "right", "down"]],
    ["picker-filter", [{ query: "n" }]],
  ]) {
    await open(p2, look, "1920x1080", steps)
    const f = join(outDir, `lab-${name}-${look}.png`)
    await shot(p2, f)
    shots.push(f)
  }
}
await open(p2, LOOKS[0], "1280x800", [])
shots.push(join(outDir, `lab-picker-${LOOKS[0]}-1280x800.png`))
await shot(p2, shots.at(-1))
const state = await p2.evaluate(() => { window.lab.setPicker({ open: true }); return window.lab.picker() })
writeFileSync(join(outDir, "lab-picker-state.json"), JSON.stringify(state, null, 2))
console.log(shots.join("\n"))

if (flag("--measure")) {
  const p1 = await page(1)
  const all = await p1.evaluate(() => window.lab.listLooks().presets.map((x) => x.name))
  const lum = ([r, g, b]) => {
    const f = (c) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
  }
  const ratio = (a, b) => {
    const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m)
    return (x + 0.05) / (y + 0.05)
  }
  const rows = []
  for (const v of VARIANTS) {
    for (const look of all) {
      await setup(p1, look)
      await p1.evaluate(() => window.lab.setPicker({ open: true }))
      await settle(p1)
      const texts = await p1.evaluate(() => {
        const out = []
        for (const el of document.querySelectorAll('.stage-box[data-side="a"] .picker *')) {
          const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())
          if (!own) continue
          const cs = getComputedStyle(el)
          if (cs.visibility === "hidden" || cs.display === "none") continue
          let a = 1
          for (let e = el; e && !e.classList?.contains("output"); e = e.parentElement) a *= Number(getComputedStyle(e).opacity)
          if (a < 0.05) continue
          // Only the part of the box its clipping ancestors leave in view.
          const b = el.getBoundingClientRect()
          let r = { x: b.left, y: b.top, right: b.right, bottom: b.bottom }
          for (let e = el.parentElement; e && !e.classList.contains("output"); e = e.parentElement) {
            if (getComputedStyle(e).overflow === "visible") continue
            const c = e.getBoundingClientRect()
            r = { x: Math.max(r.x, c.left), y: Math.max(r.y, c.top), right: Math.min(r.right, c.right), bottom: Math.min(r.bottom, c.bottom) }
          }
          r.width = r.right - r.x
          r.height = r.bottom - r.y
          if (r.width < 2 || r.height < 2) continue
          const m = cs.color.match(/[\d.]+/g).map(Number)
          out.push({ text: el.textContent.trim().slice(0, 40), cls: el.className, x: r.x, y: r.y, w: r.width, h: r.height, color: m.slice(0, 3), alpha: (m[3] ?? 1) * a, size: parseFloat(cs.fontSize), weight: Number(cs.fontWeight) })
        }
        return out
      })
      const style = await p1.addStyleTag({ content: '.picker, .picker * { color: transparent !important; -webkit-text-fill-color: transparent !important; caret-color: transparent !important } .picker .current::before, .picker .caret { visibility: hidden }' })
      const png = readPng(await p1.screenshot({ fullPage: false }))
      await style.evaluate((n) => n.remove())
      let worst = null
      for (const t of texts) {
        const vals = []
        for (let y = Math.max(0, Math.floor(t.y)); y < Math.min(png.height, Math.ceil(t.y + t.h)); y++)
          for (let x = Math.max(0, Math.floor(t.x)); x < Math.min(png.width, Math.ceil(t.x + t.w)); x++) {
            const i = (y * png.width + x) * 4
            const bg = [png.data[i], png.data[i + 1], png.data[i + 2]]
            const fg = t.color.map((c, k) => c * t.alpha + bg[k] * (1 - t.alpha))
            vals.push(ratio(fg, bg))
          }
        if (!vals.length) continue
        vals.sort((a, b) => a - b)
        const r = vals[Math.floor(vals.length * 0.02)]
        const large = t.size >= 24 || (t.size >= 18.66 && t.weight >= 700)
        const need = large ? 3 : 4.5
        const row = { variant: v, look, text: t.text, ratio: +r.toFixed(2), need }
        if (!worst || r / need < worst.ratio / worst.need) worst = row
        if (r < need) rows.push({ ...row, fail: true })
      }
      console.log(`${v.padEnd(9)} ${look.padEnd(10)} worst ${worst ? `${worst.ratio}:1 (needs ${worst.need}) "${worst.text}"` : "n/a"}`)
    }
  }
  const fails = rows.filter((r) => r.fail)
  console.log(fails.length ? `FAIL ${fails.length} text boxes:\n${fails.map((f) => `  ${f.variant} ${f.look} ${f.ratio}:1 < ${f.need} "${f.text}"`).join("\n")}` : "every picker text box passes")
}
await browser.close()
