#!/usr/bin/env node
// Lab renders of generated bars: each golden seed's design under afterglow
// and linen, the whole 1920x1080 output (native fidelity), so the bar is
// judged on the full default desktop.
//
//   cd lab && npx vite --port 5287 --strictPort &
//   NODE_PATH=/path/to/node_modules node ../dev/benches/scootbar/bar-generator/shots.cjs http://localhost:5287/ OUTDIR
//
// Needs `playwright` resolvable; CHROME names a Chromium binary if
// Playwright's own is not installed.

const path = require("node:path")
const { chromium } = require("playwright")

const SHOTS = [
  [1, "calm", "afterglow"],
  [2, "dense", "afterglow"],
  [3, "floating", "afterglow"],
  [4, "flush", "linen"],
  [5, "floating", "linen"],
]
const LOOKS = ["afterglow", "linen"]

async function main() {
  const [url, out] = process.argv.slice(2)
  if (!url || !out) throw new Error("usage: shots.cjs URL OUTDIR")
  const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined })
  // Find the device scale that renders the 1920 px output near 1:1 by
  // measuring and correcting. The shots still come out 1940x1090 (about 1%
  // over); the cause was not chased, it does not change what they compare.
  let scale = 1
  for (let i = 0; i < 3; i++) {
    const probe = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: scale })
    await probe.goto(url)
    await probe.waitForFunction(() => window.lab && document.querySelector(".output"))
    await probe.waitForTimeout(1000)
    const w = await probe.evaluate(() => document.querySelector(".output").getBoundingClientRect().width)
    await probe.close()
    scale *= 1920 / (w * scale)
  }
  for (const [seed, mood, judged] of SHOTS)
    for (const look of LOOKS) {
      const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: scale })
      await page.goto(url)
      await page.waitForFunction(() => window.lab && document.querySelector(".output"))
      const r = await page.evaluate(
        ({ seed, mood, judged, look }) => {
          window.lab.applyLook(look, "a", { fresh: true })
          window.lab.setFidelity("native")
          return window.lab.generateBar({ seed, mood, look: judged })
        },
        { seed, mood, judged, look },
      )
      if (!r.ok) throw new Error(`${seed} ${mood}: ${r.error}`)
      await page.waitForTimeout(600)
      const file = path.join(out, `lab-seed-${seed}-${mood}-${look}.png`)
      // Clip to the output's own box (an element shot also takes what overflows it).
      const clip = await page.evaluate(() => {
        const r = document.querySelector(".output").getBoundingClientRect()
        return { x: r.x, y: r.y, width: r.width, height: r.height }
      })
      await page.screenshot({ path: file, clip })
      console.log(file, JSON.stringify({ shape: r.design.shape, chrome: r.design.chrome, margin: r.design.margin, radius: r.design.radius, ws: r.design.workspaces, score: r.critique.score }))
      await page.close()
    }
  await browser.close()
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
