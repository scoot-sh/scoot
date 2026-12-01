#!/usr/bin/env node
// Draw terrain3d's golden and blue hours at the params' extremes and check
// that the land is drawn: no layer may come out mostly near-black (a NaN in
// the lit shader, as an overflowing height-fog term once drew every land
// pixel of low land under a high camera, renders black). Each case is drawn
// under afterglow and linen, on SwiftShader as the bake draws it.
// Every case runs under every shape (mountains, dunes, mesas, snowfield),
// and each shape adds its own extremes.
// Not run in CI (it needs a browser); run it after touching the lit
// terrain shader or the shapes (src/wallpaper/gl/draw.ts, fog.ts, light.ts,
// shapes.ts, terrain.ts).
//
//   NODE_PATH=/path/to/node_modules node scripts/terrain-light-check.cjs [--size 960x540] [--shapes dunes,mesas]
//
// Prints each case's opaque (land) pixels and the share of them that are
// near-black (r + g + b under 6), and exits 1 when a case draws no land or
// more than 5% of it is near-black.
// CHROME names a Chromium binary if Playwright's own is not installed.

const fs = require("node:fs")
const path = require("node:path")
const { glBundle, launch, paletteOf } = require("./bake.cjs")

const LOOKS = path.join(__dirname, "..", "..", "looks")
// Drawn land measured at most 0.4% near-black; the overflow drew 52-100%.
const MAX_BLACK = 0.05

// Each runs under both lit hours, framed so the land is on screen (a camera
// 20 high over flat land needs a high horizon to see it, day included).
// Before the height fog's overflow fix (PR #1031's cdb3f365), flat, low,
// low_h6, low_h20_hz02, far_high, wire and facets_contour failed under
// both hours and both looks: 28 of 48, 52-100% of their land near-black.
const CASES = {
  flat: { amp: 0 },
  low: { amp: 0.05 },
  low_h6: { amp: 0.3, height: 6 },
  low_h20_hz02: { amp: 1, height: 20, horizon: 0.2 },
  steep: { amp: 40, scale: 80, height: 0.1 },
  far_high: { amp: 0.05, height: 20, depth: 200, fov: 20, horizon: 0.2 },
  near_wide: { amp: 9, height: 0.1, depth: 10, fov: 100, horizon: 1.5 },
  fog_full: { fogHeight: 1, fogSun: 1, fog: 1 },
  sun_low: { elevation: 0, keyLine: 0.95, penumbra: 1, keyStrength: 6 },
  sun_overhead: { elevation: 90, shadows: 0, keyStrength: 0 },
  wire: { style: "wireframe", amp: 0.05, height: 20, horizon: 0.2 },
  facets_contour: { style: "contour", facets: true, amp: 0.3, height: 6 },
}

// Each shape's own extremes, on top of CASES.
const SHAPE_CASES = {
  mountains: {},
  dunes: {
    dunes_low: { amp: 2.5 },
    dunes_sharp: { amp: 6, wavelength: 2, crest: 1, wind: -180 },
    dunes_broad: { amp: 3, wavelength: 40, crest: 0, wind: 90 },
  },
  mesas: {
    mesas_steep: { terraces: 12, ledge: 0.05, cap: 0.1, strata: 24 },
    mesas_one: { terraces: 1, ledge: 1, cap: 1, strata: 0 },
    mesas_scene: { amp: 5, scale: 10, octaves: 4, ridged: 0, terraces: 3, cap: 0.3, plains: 0.95, valley: 0.9, height: 2 },
  },
  snowfield: {
    snow_low: { amp: 3, snow: "paper", low: "blue" },
    snow_wind: { amp: 5, wind: -90, snow: "none" },
  },
}

async function main() {
  const args = process.argv.slice(2)
  const i = args.indexOf("--size")
  const [w, h] = (i >= 0 ? args[i + 1] : "960x540").split("x").map(Number)
  const si = args.indexOf("--shapes")
  const shapes = si >= 0 ? args[si + 1].split(",") : Object.keys(SHAPE_CASES)
  const { parse } = require("smol-toml")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const browser = await launch()
  let bad = 0
  try {
    const page = await browser.newPage()
    await page.addScriptTag({ content: await glBundle() })
    for (const look of ["afterglow", "linen"]) {
      const pal = paletteOf(derivePalette, parse(fs.readFileSync(path.join(LOOKS, look, "look.toml"), "utf8")))
      for (const shape of shapes)
      for (const hour of ["golden", "blue"])
        for (const [name, params] of Object.entries({ ...CASES, ...SHAPE_CASES[shape] })) {
          const v = validateSpec({ version: 1, seed: 21, layers: [{ type: "terrain3d", shape, hour, detail: 120, ...params }] })
          // A case the raster budget refuses for a shape (dunes price
          // steepness by wavelength, mesas by their caps) cannot reach the
          // bake: listed, not drawn. Any other refusal is a failure.
          if (!v.spec && shape !== "mountains" && v.errors.length === 1 && v.errors[0].includes("too slow to rasterize")) {
            console.log(`skip  ${look.padEnd(9)} ${shape.padEnd(9)} ${hour.padEnd(6)} ${name.padEnd(15)} refused: raster ${v.raster}`)
            continue
          }
          if (!v.spec) throw new Error(`${shape} ${name}: ${v.errors.join("; ")}`)
          const job = renderSpec(v.spec, pal, defaultGeometry(1920, 1080), { w, h }).gl.jobs[0]
          const r = await page.evaluate((j) => {
            const px = window.scootGl.jobPixels(j)
            let land = 0
            let black = 0
            for (let k = 0; k < px.length; k += 4)
              if (px[k + 3] > 0) {
                land++
                if (px[k] + px[k + 1] + px[k + 2] < 6) black++
              }
            return { land, black }
          }, job)
          const share = r.land ? r.black / r.land : 0
          const ok = r.land > 0 && share <= MAX_BLACK
          if (!ok) bad++
          console.log(`${ok ? "ok  " : "FAIL"}  ${look.padEnd(9)} ${shape.padEnd(9)} ${hour.padEnd(6)} ${name.padEnd(15)} land ${String(r.land).padStart(7)} px, near-black ${(share * 100).toFixed(1)}%`)
        }
    }
  } finally {
    await browser.close()
  }
  console.log(bad ? `\nFAIL: ${bad} cases drew no land or near-black land` : "\nok: every lit case drew its land")
  process.exit(bad ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
