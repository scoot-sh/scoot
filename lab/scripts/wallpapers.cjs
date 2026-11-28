#!/usr/bin/env node
// Procedural wallpapers for the lab-only looks (src/looks/<name>/).
//
// Every wallpaper is original: gradients, blurred blobs, geometric fields
// and grain, built here as SVG from a fixed seed, then rasterized once by
// headless Chromium into a 1920x1080 WebP next to the look.toml. The SVG is
// the master (this script); the WebP is what scoot would load
// (`wallpaper.image`), so a look validates and renders in native mode.
//
//   NODE_PATH=/path/to/node_modules node scripts/wallpapers.cjs [name ...]
//
// Needs `playwright` resolvable (NODE_PATH works). `--svg` also writes the
// SVG beside the WebP, for inspection.

const fs = require("node:fs")
const path = require("node:path")

const AFTERGLOW = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "src", "looks", "afterglow", "gradient.json"), "utf8"))

/** Light columns for the signature wallpapers: [x, width, opacity]. */
const COLUMNS = [
  [1010, 120, 0.22, 420],
  [1150, 180, 0.34, 300],
  [1350, 240, 0.46, 200],
  [1610, 160, 0.32, 340],
  [1790, 100, 0.2, 480],
]

const W = 1920
const H = 1080
const QUALITY = 0.9

/** mulberry32: a small seeded PRNG, so a wallpaper is the same every run. */
function rng(seed) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const f = (n) => Number(n.toFixed(1))

/**
 * SVG skeleton: defs and a body. `grain` is film grain added after
 * rasterizing, as monochrome triangular noise of that many 8-bit levels
 * (it doubles as the dither that stops the soft gradients banding).
 */
function svg({ defs = "", body, grain = 0 }) {
  return {
    grain,
    text: `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}"><defs><filter id="soft" filterUnits="userSpaceOnUse" x="-${W}" y="-${H}" width="${3 * W}" height="${3 * H}"><feGaussianBlur stdDeviation="160"/></filter><filter id="softer" filterUnits="userSpaceOnUse" x="-${W}" y="-${H}" width="${3 * W}" height="${3 * H}"><feGaussianBlur stdDeviation="260"/></filter><filter id="mist" x="-20%" y="-50%" width="140%" height="200%"><feGaussianBlur stdDeviation="18"/></filter>${defs}</defs>${body}</svg>`,
  }
}

const linear = (id, stops, x2 = 0, y2 = 1) =>
  `<linearGradient id="${id}" x1="0" y1="0" x2="${x2}" y2="${y2}">${stops.map(([o, c]) => `<stop offset="${o}" stop-color="${c}"/>`).join("")}</linearGradient>`

/** A blurred ellipse: the building block of the mesh-like fields. */
const blob = (cx, cy, rx, ry, color, opacity, filter = "soft") =>
  `<ellipse cx="${cx}" cy="${cy}" rx="${rx}" ry="${ry}" fill="${color}" opacity="${opacity}" filter="url(#${filter})"/>`

/** A ridgeline from summed sines plus seeded jitter, closed to the bottom. */
function ridge(seed, base, amp, color, opacity, filter) {
  const r = rng(seed)
  const phases = [r() * 6.28, r() * 6.28, r() * 6.28, r() * 6.28]
  const pts = []
  for (let x = -20; x <= W + 20; x += 12) {
    const y =
      base -
      amp *
        (0.55 * Math.sin(x / 310 + phases[0]) +
          0.3 * Math.sin(x / 137 + phases[1]) +
          0.12 * Math.sin(x / 71 + phases[2]) +
          0.03 * Math.sin(x / 29 + phases[3])) -
      (r() - 0.5) * amp * 0.015
    pts.push(`${x},${f(y)}`)
  }
  return `<polygon points="${pts.join(" ")} ${W + 20},${H + 20} -20,${H + 20}" fill="${color}" opacity="${opacity}"${filter ? ` filter="url(#${filter})"` : ""}/>`
}

const WALLPAPERS = {
  // Warm graphite, the Claude-app spirit: near-black with a low ember
  // warmth rising from the bottom edge. Quiet enough that it never fights
  // a window.
  hearth: () =>
    svg({
      defs:
        linear("g", [[0, "#1b1a18"], [1, "#131211"]]) +
        linear("shaft", [[0, "#e0864f"], [0.5, "#c8653a"], [1, "#e8915a"]], 0, 1).replace('<stop offset="0" stop-color="#e0864f"/>', '<stop offset="0" stop-color="#e0864f" stop-opacity="0"/>') +
        `<filter id="shaftblur" filterUnits="userSpaceOnUse" x="-200" y="-200" width="${W + 400}" height="${H + 400}"><feGaussianBlur stdDeviation="16"/></filter>`,
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(1380, 1180, 900, 380, "#b4532f", 0.5, "softer"),
        // scoot's motif: columns of warm light rising from the floor, at the
        // strip's own proportions (1/3, 1/2, 2/3 of a column unit).
        `<g filter="url(#shaftblur)">${COLUMNS.map(([x, w, o, y]) => `<rect x="${x}" y="${y}" width="${w}" height="${H}" rx="${w / 2}" fill="url(#shaft)" opacity="${o}"/>`).join("")}</g>`,
      ].join(""),
      grain: 0.05,
    }),

  // Light flagship: a luminous linen field with dawn color pooled in two
  // corners, like light through a window.
  linen: () =>
    svg({
      defs:
        linear("g", [[0, "#f6f2ec"], [1, "#eee7de"]]) +
        `<linearGradient id="lshaft" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0"/><stop offset="0.45" stop-color="#ffffff" stop-opacity="0.9"/><stop offset="1" stop-color="#fff6ea"/></linearGradient>` +
        `<filter id="shaftblur" filterUnits="userSpaceOnUse" x="-200" y="-200" width="${W + 400}" height="${H + 400}"><feGaussianBlur stdDeviation="16"/></filter>`,
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(1560, 140, 760, 420, "#f7c6a6", 0.85, "softer"),
        blob(1750, 420, 380, 260, "#f3a98a", 0.35),
        blob(220, 980, 820, 420, "#c9dcf0", 0.9, "softer"),
        blob(820, 720, 520, 300, "#f2e3bf", 0.55, "softer"),
        // The same columns of light as Hearth, as daylight.
        `<g filter="url(#shaftblur)">${COLUMNS.map(([x, w, o, y]) => `<rect x="${x}" y="${y}" width="${w}" height="${H}" rx="${w / 2}" fill="url(#lshaft)" opacity="${Math.min(1, o * 1.6)}"/>`).join("")}</g>`,
      ].join(""),
      grain: 0.035,
    }),

  // Superlogical-style: the wallpaper owns one gradient, lavender to coral
  // to amber, with film grain. The look's accent is sampled from it.
  afterglow: () =>
    svg({
      defs: linear("g", AFTERGLOW.stops, AFTERGLOW.angle, 1),
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(1600, 520, 700, 260, "#ff7a50", 0.35, "softer"),
        blob(300, 180, 700, 240, "#b9a6ff", 0.45, "softer"),
        blob(700, 1080, 900, 220, "#c99a3e", 0.35, "softer"),
      ].join(""),
      grain: 0.11,
    }),

  // Linear-grade neutral: near-black, an indigo bloom, a faint dot grid
  // that fades out toward the edges.
  graphite: () => {
    const dots = []
    for (let y = 14; y < H; y += 28) for (let x = 14; x < W; x += 28) dots.push(`M${x} ${y}h1.4v1.4h-1.4z`)
    return svg({
      defs:
        `<radialGradient id="fade" cx="0.5" cy="0.35" r="0.65"><stop offset="0" stop-color="#fff" stop-opacity="1"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>` +
        `<mask id="m"><rect width="${W}" height="${H}" fill="url(#fade)"/></mask>`,
      body: [
        `<rect width="${W}" height="${H}" fill="#08090a"/>`,
        blob(260, 1120, 900, 520, "#2f2e86", 0.6, "softer"),
        blob(1700, -60, 600, 280, "#1c1d33", 0.7, "softer"),
        `<path d="${dots.join("")}" fill="#ffffff" opacity="0.09" mask="url(#m)"/>`,
      ].join(""),
      grain: 0.04,
    })
  },

  // Cursor-warm dark paper with a low sun of hot orange.
  "ember-paper": () =>
    svg({
      defs: linear("g", [[0, "#16140d"], [1, "#110f09"]]),
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(1420, 1250, 820, 420, "#f54e00", 0.5, "softer"),
        blob(1420, 1140, 360, 160, "#ff8a3d", 0.35),
        blob(240, 1180, 600, 260, "#6b2a0a", 0.5, "softer"),
      ].join(""),
      grain: 0.07,
    }),

  // The light twin: warm paper, the same sun as a peach wash.
  "ember-paper-light": () =>
    svg({
      defs: linear("g", [[0, "#f8f8f5"], [1, "#f2f1ec"]]),
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(1420, 1220, 860, 420, "#ffb48c", 0.6, "softer"),
        blob(1420, 1120, 360, 160, "#ff9a66", 0.28),
        blob(220, 120, 700, 300, "#ece4d6", 0.8, "softer"),
      ].join(""),
      grain: 0.04,
    }),

  // Nuxt-docs fresh: slate, a green aurora at the top, a fading line grid.
  "mint-slate": () => {
    const lines = []
    for (let x = 0; x <= W; x += 64) lines.push(`M${x} 0V${H}`)
    for (let y = 0; y <= H; y += 64) lines.push(`M0 ${y}H${W}`)
    return svg({
      defs:
        linear("g", [[0, "#0b1224"], [1, "#020618"]]) +
        `<radialGradient id="fade" cx="0.5" cy="0" r="0.8"><stop offset="0" stop-color="#fff" stop-opacity="1"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>` +
        `<mask id="m"><rect width="${W}" height="${H}" fill="url(#fade)"/></mask>`,
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(960, -120, 900, 360, "#00dc82", 0.32, "softer"),
        blob(1240, 40, 380, 140, "#2fe6a6", 0.22),
        blob(1760, 1000, 600, 300, "#2a5cc4", 0.25, "softer"),
        `<path d="${lines.join("")}" stroke="#90a1b9" stroke-width="1" opacity="0.08" mask="url(#m)"/>`,
      ].join(""),
      grain: 0.04,
    })
  },

  // One slab: a darker field and a tall, faintly lit monolith.
  monolith: () =>
    svg({
      defs:
        linear("g", [[0, "#1a1a1a"], [1, "#121212"]]) +
        linear("slab", [[0, "#242424"], [0.5, "#1c1c1c"], [1, "#171717"]], 1, 0),
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(1250, 1100, 500, 160, "#000000", 0.6),
        `<rect x="1110" y="190" width="260" height="900" fill="url(#slab)"/>`,
        `<rect x="1110" y="190" width="1" height="900" fill="#3a3a3a"/>`,
        `<rect x="1110" y="190" width="260" height="1" fill="#2e2e2e"/>`,
      ].join(""),
      grain: 0.04,
    }),

  // Dusk for frosted glass: navy to violet to rose, soft light pooled low.
  frostline: () =>
    svg({
      defs: linear("g", [[0, "#1e2a4a"], [0.55, "#5b4a7a"], [1, "#e9a6a6"]]),
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        blob(960, 1150, 1000, 300, "#f5c2a8", 0.6, "softer"),
        blob(1700, 120, 520, 260, "#3d5ea8", 0.55, "softer"),
        blob(240, 520, 520, 300, "#6e4f8f", 0.45, "softer"),
      ].join(""),
      grain: 0.05,
    }),

  // Stealth: a halftone field of grey dots growing toward one corner.
  "matte-ink": () => {
    // A halftone sun: amber dots that grow toward one corner, the only hue.
    const dots = []
    const step = 22
    for (let y = step / 2; y < H; y += step)
      for (let x = step / 2; x < W; x += step) {
        const d = Math.hypot(x - 1640, y - 820) / 1500
        const r = 9.2 * Math.max(0, 1 - d) ** 1.8
        if (r > 0.7) dots.push(`<circle cx="${x}" cy="${y}" r="${f(r)}"/>`)
      }
    return svg({
      body: [`<rect width="${W}" height="${H}" fill="#0a0a0a"/>`, `<g fill="#4d320a">${dots.join("")}</g>`].join(""),
      grain: 0.03,
    })
  },

  // Ink wash: misty ridgelines receding into fog, a hanko-red sun.
  sumi: () =>
    svg({
      defs:
        linear("g", [[0, "#34344a"], [0.45, "#2a2a3a"], [1, "#16161d"]]) +
        `<radialGradient id="sun" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#e05a52"/><stop offset="1" stop-color="#c34043"/></radialGradient>`,
      body: [
        `<rect width="${W}" height="${H}" fill="url(#g)"/>`,
        // A low sun over the far ridge, in the part of the screen a strip of
        // columns usually leaves open (right third, below the notifications).
        blob(1620, 640, 300, 200, "#c34043", 0.25),
        `<circle cx="1620" cy="600" r="96" fill="url(#sun)" opacity="0.92"/>`,
        // Far to near: each ridge darker, each with a band of mist above it.
        ridge(3, 560, 110, "#4a4a62", 0.9, "mist"),
        blob(1100, 600, 1300, 70, "#5a5a72", 0.45),
        ridge(11, 660, 140, "#3a3a50", 0.95, "mist"),
        blob(900, 700, 1300, 60, "#4a4a60", 0.4),
        ridge(29, 760, 150, "#2c2c3c", 1),
        blob(1000, 820, 1400, 50, "#3c3c50", 0.35),
        ridge(47, 860, 120, "#212130", 1),
        ridge(61, 980, 80, "#16161d", 1),
      ].join(""),
      grain: 0.06,
    }),

  // Print on paper: Flexoki ink and ochre as large quiet shapes.
  daylight: () =>
    svg({
      body: [
        `<rect width="${W}" height="${H}" fill="#fffcf0"/>`,
        `<circle cx="1480" cy="300" r="430" fill="#205ea6" opacity="0.07"/>`,
        `<circle cx="1480" cy="300" r="300" fill="none" stroke="#205ea6" stroke-width="1.5" opacity="0.18"/>`,
        `<circle cx="380" cy="860" r="250" fill="#d0a215" opacity="0.12"/>`,
        `<rect x="760" y="760" width="520" height="2" fill="#d14d41" opacity="0.35"/>`,
        `<circle cx="1820" cy="980" r="90" fill="none" stroke="#100f0f" stroke-width="1.5" opacity="0.12"/>`,
      ].join(""),
      grain: 0.03,
    }),
}

async function main() {
  const args = process.argv.slice(2)
  const writeSvg = args.includes("--svg")
  const names = args.filter((a) => !a.startsWith("--"))
  const todo = names.length ? names : Object.keys(WALLPAPERS)
  const { chromium } = require("playwright")
  const browser = await chromium.launch()
  const page = await browser.newPage({ viewport: { width: W, height: H } })
  for (const name of todo) {
    const make = WALLPAPERS[name]
    if (!make) throw new Error(`no wallpaper named ${name}`)
    const { text, grain } = make()
    const dir = path.join(__dirname, "..", "src", "looks", name)
    fs.mkdirSync(dir, { recursive: true })
    if (writeSvg) fs.writeFileSync(path.join(dir, "wallpaper.svg"), text)
    const dataUrl = await page.evaluate(
      async ({ text, W, H, q, amp }) => {
        const img = new Image()
        img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(text)
        await img.decode()
        const c = document.createElement("canvas")
        c.width = W
        c.height = H
        const ctx = c.getContext("2d")
        ctx.drawImage(img, 0, 0, W, H)
        if (amp > 0) {
          const im = ctx.getImageData(0, 0, W, H)
          const d = im.data
          let s = 0x9e3779b9
          const rnd = () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296)
          for (let i = 0; i < d.length; i += 4) {
            const n = (rnd() + rnd() - 1) * amp
            d[i] += n
            d[i + 1] += n
            d[i + 2] += n
          }
          ctx.putImageData(im, 0, 0)
        }
        return c.toDataURL("image/webp", q)
      },
      { text, W, H, q: QUALITY, amp: grain * 100 },
    )
    const buf = Buffer.from(dataUrl.split(",")[1], "base64")
    fs.writeFileSync(path.join(dir, "wallpaper.webp"), buf)
    console.log(`${name}: ${(buf.length / 1024).toFixed(0)} KiB`)
  }
  await browser.close()
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
