#!/usr/bin/env node
// Check the style chain's G-buffer (src/wallpaper/chain/idmap.ts, gbuffer.ts,
// run.ts) in the bake's browser (headless Chromium, WebGL on SwiftShader, the
// 2D canvas on the CPU): the ID raster as drawn, a stage that decodes it, a
// layer scope, terrain3d's depth, thin layers, determinism, speed and memory.
// Not run in CI (it needs a browser); run it after touching
// src/wallpaper/chain/ or a primitive's markup.
//
//   NODE_PATH=/path/to/node_modules node scripts/gbuffer-check.cjs [--no-bench] [--views DIR]
//
// For every library scene and every look's own scene (under afterglow, at
// 960x540), with the test-only fixture stages (tests/chain/fixture-stages.ts)
// bundled into the page, it checks:
//
// - the raw ID raster (the ID-mode SVG drawn, before resolveIds): how many
//   covered pixels hold no ID of the scene (a blend at an edge); it must be 0
//   (shape-rendering crispEdges and pixelated images: no anti-aliasing),
//   except at a clip path's edge, which Chromium anti-aliases anyway; after
//   resolveIds every covered pixel must be an ID of the scene, and no pixel
//   may be left that has no 8-neighbor of its ID and lies between two other
//   layers' IDs (a clip-edge blend whose bytes name a valid ID; checked
//   independently of resolveIds, with the raw raster's count reported), and
//   again at 1920x1080, 1366x768 and 1001x563 for a scene that draws a clip;
// - `idprobe` (the G-buffer as the color, through gId, gDepth and gSub)
//   returns the resolved ID raster's R, G and B exactly;
// - `invert` scoped to one solid layer inverts exactly the pixels whose ID
//   is that layer's and leaves every other pixel's bytes;
// - terrain3d's ID pixels: its R, and G inside its depth step, spread over it;
// - scene3d: its ID wherever its color bitmap is opaque and none where it is
//   clear (the window's glass keeps the sky and sun), an invert scoped to the
//   sky that never touches the room, one scoped to the room that inverts
//   exactly its pixels, and its view depth spread over its step; for the
//   library's scene3d scenes (over the budget for a chain), the ID map alone
//   at four sizes: no crack in the room's mesh shows another ID;
// - thin layers (sub-pixel ridge bands, tiny trees and buildings at 320x180):
//   no covered pixel without a valid ID, raw or resolved;
// - determinism: every resolved ID raster and probe output hashed twice in
//   one browser and once in a fresh one.
//
// Unless --no-bench: per scene, at 1920x1080 and 3840x2160, the ID raster's
// draw, readback and resolve (idPixels), and styleCanvas for an invert with
// and without a `layers: "solid"` scope (the difference is the G-buffer's
// whole cost to a chain); terrain3d's ID draw against its color draw (mesh
// kept and rebuilt); the browser's peak memory at 4K for a scoped chain, once
// and ten times. --views DIR writes each scene's false-color ID view
// (gbuffer.ts idView) and an `idedge` outline over its raster as PNGs.
//
// CHROME names a Chromium binary if Playwright's own is not installed.
// Exits 1 on any failure.

const fs = require("node:fs")
const path = require("node:path")
const { parse } = require("smol-toml")
const { glBundle, launch, paletteOf } = require("./bake.cjs")

const FIXTURE_PAGE = path.join(__dirname, "..", "tests", "chain", "fixture-page.ts")
const LOOKS = path.join(__dirname, "..", "..", "looks")
const SCENES = path.join(__dirname, "..", "tests", "fixtures", "scenes", "library")

async function main() {
  const args = process.argv.slice(2)
  const bench = !args.includes("--no-bench")
  const viewsAt = args.includes("--views") ? args[args.indexOf("--views") + 1] : null
  const { registerFixtureStages } = await import("../tests/chain/fixture-stages.ts")
  registerFixtureStages()
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const { jobKey } = await import("../src/wallpaper/gl/jobs.ts")
  const bundle = await glBundle(FIXTURE_PAGE)
  const lookPalette = (look) => paletteOf(derivePalette, parse(fs.readFileSync(path.join(LOOKS, look, "look.toml"), "utf8")))
  const afterglow = lookPalette("afterglow")

  const scenes = [
    ...fs
      .readdirSync(SCENES)
      .filter((f) => f.endsWith(".scene.json"))
      .map((f) => ({ name: f.replace(/\.scene\.json$/, ""), raw: JSON.parse(fs.readFileSync(path.join(SCENES, f), "utf8")) })),
    ...fs
      .readdirSync(LOOKS)
      .filter((l) => fs.existsSync(path.join(LOOKS, l, "wallpaper.scene.json")))
      .map((l) => ({ name: `look:${l}`, raw: JSON.parse(fs.readFileSync(path.join(LOOKS, l, "wallpaper.scene.json"), "utf8")) })),
    // The library's terrain3d scenes leave no room for the G-buffer in the budget: a lighter one, and one behind a ridge.
    { name: "terrain", raw: { version: 1, seed: 9, layers: [{ type: "sky" }, { type: "sun" }, { type: "terrain3d", detail: 160, amp: 10, ridged: 0.7 }] } },
    { name: "terrain+ridges", raw: { version: 1, seed: 3, layers: [{ type: "sky" }, { type: "terrain3d", detail: 120, style: "wireframe" }, { type: "ridges", count: 2, top: 0.85, bottom: 0.95 }, { type: "tree", x: 0.1 }] } },
    // The library's scene3d scenes (side-b, night-desk) leave no room for the G-buffer in the budget either: a
    // room with a window (the sun seen through its glass) and one prop, framed as Side B is.
    {
      name: "room",
      raw: {
        version: 1,
        seed: 7,
        layers: [
          { type: "sky" },
          { type: "sun", x: "set:window", y: "set:window", r: 60 },
          {
            type: "scene3d",
            camera: { kind: "perspective", fov: 38, eye: [0.6, 1.3, 1.55], look: [-0.2, 0.88, -0.3] },
            set: { desk: { w: 1.6, d: 0.8, y: 0.75, z: -0.05, x: -0.3 }, wall: { z: -0.8 }, window: { x: -0.5, y: 1.24, w: 1.5, h: 0.8 } },
            nodes: [{ kind: "records", at: [0, 0, -0.12], yaw: 12, params: { mode: "stack", count: 2 } }],
            light: { ao: 0 },
          },
        ],
      },
    },
    // A lit hour and a shape: the golden hour's baked shadow and the mesas' land in the ID draw.
    { name: "terrain golden mesas", raw: { version: 1, seed: 5, layers: [{ type: "sky" }, { type: "sun" }, { type: "terrain3d", detail: 140, shape: "mesas", hour: "golden", amp: 6, scale: 14, azimuth: 55, elevation: 9 }] } },
  ]
  /** A scene with a chain, validated; the budget check is the validator's (a scene over it is reported, not run). */
  const withChain = (raw, style) => validateSpec({ ...raw, grain: 0, style })

  /** Render with every GL bitmap drawn in the page (color and ID ones): the render, and each GL draw's ms. */
  const renderIn = async (page, spec, palette, size) => {
    const geo = defaultGeometry(1920, 1080)
    let r = renderSpec(spec, palette, geo, size)
    if (r.gl.jobs.length) {
      const bitmaps = new Map()
      for (const job of r.gl.jobs) bitmaps.set(jobKey(job), await page.evaluate(async (j) => (await window.scootGl.drawJob(j)).url, job))
      r = renderSpec(spec, palette, geo, size, undefined, (job) => bitmaps.get(jobKey(job)) ?? null)
    }
    if (r.errors.length || r.gl.pending.length) throw new Error(r.errors.join("; ") || "pending GL layers")
    return r
  }

  const setup = async (page) => {
    await page.addScriptTag({ content: bundle })
    await page.evaluate(() => {
      window.hash = (px) => {
        const u = new Uint32Array(px.buffer, px.byteOffset, px.byteLength >> 2)
        let a = 0x811c9dc5
        let b = 0x01000193
        for (let i = 0; i < u.length; i++) {
          a = Math.imul(a ^ u[i], 0x01000193) >>> 0
          b = Math.imul(b ^ u[i] ^ i, 0x5bd1e995) >>> 0
        }
        return a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0")
      }
      const decode = async (svg) => {
        const img = new Image()
        img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg)
        await img.decode()
        return img
      }
      /**
       * A GL layer's color bitmap against the resolved ID raster: where the
       * bitmap is opaque, and so are its 8 neighbors (no anti-aliased edge),
       * the ID must be the layer's (`r`); where it is clear, and so are its
       * neighbors (a window's glass), it must not be. With `scoped` (the
       * chain's output for an invert scoped away from the layer) and `scene`
       * drawn the same way, also counts the layer's opaque pixels the stage
       * changed.
       */
      window.coverage = async (svg, job, colorJob, w, h, r) => {
        const raw = window.scootGl.jobPixels(colorJob)
        // GL rows run bottom-up.
        const a = new Uint8Array(w * h)
        for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) a[y * w + x] = raw[((h - 1 - y) * w + x) * 4 + 3]
        const ids = await window.scootGl.idImage(job)
        const px = window.scootGl.idPixels(ids, w, h, job)
        const c = document.createElement("canvas")
        c.width = w
        c.height = h
        const ctx = c.getContext("2d")
        const img = new Image()
        img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg)
        await img.decode()
        ctx.drawImage(img, 0, 0, w, h)
        const scene = new Uint8Array(ctx.getImageData(0, 0, w, h).data.buffer)
        const out = scene.slice()
        if (job.stages.length) window.scootGl.runChain(out, w, h, job, px)
        const all = (x, y, v) => {
          for (let dy = -1; dy <= 1; dy++)
            for (let dx = -1; dx <= 1; dx++) {
              const nx = Math.min(w - 1, Math.max(0, x + dx))
              const ny = Math.min(h - 1, Math.max(0, y + dy))
              if (a[ny * w + nx] !== v) return false
            }
          return true
        }
        let opaque = 0
        let opaqueWrong = 0
        let clear = 0
        let clearWrong = 0
        let touched = 0
        let clearTouched = 0
        for (let y = 0; y < h; y++)
          for (let x = 0; x < w; x++) {
            const i = (y * w + x) * 4
            const changed = out[i] !== scene[i] || out[i + 1] !== scene[i + 1] || out[i + 2] !== scene[i + 2]
            if (all(x, y, 255)) {
              opaque++
              if (px[i] !== r || px[i + 3] !== 255) opaqueWrong++
              if (changed) touched++
            } else if (all(x, y, 0)) {
              clear++
              if (px[i] === r && px[i + 3]) clearWrong++
              if (changed) clearTouched++
            }
          }
        return { opaque, opaqueWrong, clear, clearWrong, touched, clearTouched }
      }
      /**
       * Draw the scene (no grain) and its ID raster, raw and resolved, run the
       * job's chain over the scene, and summarize in the page (rasters stay
       * here): pixels resolveIds replaced, partly covered pixels, per ID its
       * pixel count, its distinct depths, its G range and its sub-indices past
       * its count; the chain's channel values that differ from the resolved
       * ID raster (`probe`), or from the scene inverted where ID `scope` is on
       * top and unchanged elsewhere (`scope`); and hashes.
       */
      window.probe = async (svg, job, w, h, { scope = -1 } = {}) => {
        const c = document.createElement("canvas")
        c.width = w
        c.height = h
        const ctx = c.getContext("2d")
        ctx.drawImage(await decode(svg), 0, 0, w, h)
        const scene = new Uint8Array(ctx.getImageData(0, 0, w, h).data.buffer)
        const ids = await window.scootGl.idImage(job)
        const rc = document.createElement("canvas")
        rc.width = w
        rc.height = h
        const rctx = rc.getContext("2d", { willReadFrequently: true })
        rctx.imageSmoothingEnabled = false
        rctx.drawImage(ids, 0, 0, w, h)
        const raw = new Uint8Array(rctx.getImageData(0, 0, w, h).data.buffer)
        const resolved = raw.slice()
        const fixed = window.scootGl.resolveIds(resolved, w, h, job.gbuffer.ids)
        const out = scene.slice()
        window.scootGl.runChain(out, w, h, job, window.scootGl.idPixels(ids, w, h, job))
        const subs = new Map(job.gbuffer.ids.map((e) => [e.r, e.subs]))
        const per = {}
        let partial = 0
        let covered = 0
        let invalid = 0
        let probeOff = 0
        let scopeWrong = 0
        let scopeIn = 0
        for (let i = 0; i < raw.length; i += 4) {
          if (raw[i + 3] > 0 && raw[i + 3] < 255) partial++
          const R = resolved[i]
          if (resolved[i + 3]) {
            covered++
            const e = (per[R] ??= { n: 0, gs: {}, gMin: 255, gMax: 0, badSub: 0 })
            e.n++
            e.gs[resolved[i + 1]] = 1
            e.gMin = Math.min(e.gMin, resolved[i + 1])
            e.gMax = Math.max(e.gMax, resolved[i + 1])
            if (!(subs.get(R) > resolved[i + 2])) (e.badSub++, invalid++)
          }
          for (let k = 0; k < 3; k++) if (out[i + k] !== resolved[i + k]) probeOff++
          if (scope >= 0) {
            const on = R === scope && resolved[i + 3] > 0
            if (on) scopeIn++
            for (let k = 0; k < 3; k++) if (out[i + k] !== (on ? 255 - scene[i + k] : scene[i + k])) scopeWrong++
          }
        }
        for (const e of Object.values(per)) e.depths = Object.keys(e.gs).length
        // Aliasing, checked independently of resolveIds: a covered pixel with no 8-neighbor of its ID whose
        // bytes lie (each channel within 1) on the segment between two 8-neighbors of two layers, in a
        // scene that draws a clip path (the only anti-aliased edges), is a clip-edge blend, even when it
        // names a valid ID.
        // `collided`: such pixels in the raw raster that are valid IDs (the ones a validity check alone
        // misses); `aliased`: such pixels whose resolved ID is not a raw non-blend neighbor's.
        const byR = new Map(job.gbuffer.ids.map((e) => [e.r, e]))
        const isId = (px, i) => {
          const e = byR.get(px[i])
          return !!e && px[i + 2] < e.subs && px[i + 1] >= Math.min(...e.depth) && px[i + 1] <= Math.max(...e.depth)
        }
        // Only a clip path's edge is anti-aliased: read off the ID-mode SVG, not the job's own flags.
        const clipped = job.gbuffer.svg.includes("clip-path=")
        const blendAt = (px, x, y) => {
          const i = (y * w + x) * 4
          if (!px[i + 3]) return false
          const nb = []
          for (let dy = -1; dy <= 1; dy++)
            for (let dx = -1; dx <= 1; dx++) {
              const nx = x + dx
              const ny = y + dy
              if ((!dx && !dy) || nx < 0 || ny < 0 || nx >= w || ny >= h) continue
              const j = (ny * w + nx) * 4
              if (!px[j + 3]) continue
              if (px[j] === px[i] && px[j + 1] === px[i + 1] && px[j + 2] === px[i + 2]) return false
              nb.push(j)
            }
          for (let a = 0; a < nb.length; a++)
            for (let b = a + 1; b < nb.length; b++) {
              const A = nb[a]
              const B = nb[b]
              if (px[A] === px[B]) continue
              const t = (px[i + 1] - px[A + 1]) / (px[B + 1] - px[A + 1] || 1e-9)
              if (!(t > 0 && t < 1)) continue
              let on = true
              for (let k = 0; k < 3 && on; k++) on = Math.abs(px[A + k] + t * (px[B + k] - px[A + k]) - px[i + k]) <= 1
              if (on) return true
            }
          return false
        }
        // Read on the raw raster: after resolving, a blend kept as is can have been copied into a
        // neighbor (an invalid one resolved to it), and would no longer look lone.
        const rawBlend = new Uint8Array(w * h)
        if (clipped) for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (blendAt(raw, x, y)) rawBlend[y * w + x] = 1
        let collided = 0
        let aliased = 0
        for (let y = 0; y < h; y++)
          for (let x = 0; x < w; x++) {
            if (!rawBlend[y * w + x]) continue
            const i = (y * w + x) * 4
            if (isId(raw, i)) collided++
            // Resolved, it must hold the ID of a raw 8-neighbor that is no blend itself.
            let took = false
            for (let dy = -1; dy <= 1 && !took; dy++)
              for (let dx = -1; dx <= 1 && !took; dx++) {
                const nx = x + dx
                const ny = y + dy
                if ((!dx && !dy) || nx < 0 || ny < 0 || nx >= w || ny >= h || rawBlend[ny * w + nx]) continue
                const j = (ny * w + nx) * 4
                took = raw[j + 3] > 0 && resolved[i] === raw[j] && resolved[i + 1] === raw[j + 1] && resolved[i + 2] === raw[j + 2]
              }
            if (!took) aliased++
          }
        return { fixed, partial, covered, invalid, per, probeOff, scopeWrong, scopeIn, collided, aliased, idsHash: window.hash(resolved), outHash: window.hash(out) }
      }
    })
  }

  const browser = await launch()
  const page = await browser.newPage()
  await setup(page)
  const renderer = await page.evaluate(() => {
    const gl = document.createElement("canvas").getContext("webgl2")
    const d = gl && gl.getExtension("WEBGL_debug_renderer_info")
    return gl ? gl.getParameter(d ? d.UNMASKED_RENDERER_WEBGL : gl.RENDERER) : "none"
  })
  console.log(`webgl: ${renderer}`)

  let failures = 0
  const check = (name, ok, detail = "") => {
    if (!ok) failures++
    console.log(`${ok ? "ok  " : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`)
  }

  const W = 960
  const H = 540
  const hashes = {}
  const cases = []
  for (const { name, raw } of scenes) {
    const v = withChain(raw, [{ type: "idprobe" }])
    if (!v.spec) {
      console.log(`skip  ${name}: ${v.errors[0]}`)
      continue
    }
    cases.push({ name, raw })
    const r = await renderIn(page, v.spec, afterglow, { w: W, h: H })
    const p = await page.evaluate(({ svg, job, w, h }) => window.probe(svg, job, w, h), { svg: r.svg, job: r.style, w: W, h: H })
    const ids = r.style.gbuffer.ids
    const byR = new Map(ids.map((e) => [e.r, e]))
    const shares = Object.entries(p.per)
      .map(([R, e]) => `${byR.get(Number(R))?.type ?? "?"}#${R} ${((100 * e.n) / (W * H)).toFixed(1)}%`)
      .join(", ")
    // Chromium anti-aliases a clip path's edge whatever shape-rendering says: only a scene with one may need resolving.
    const clipped = r.style.gbuffer.svg.includes("clip-path=")
    check(`${name}: the ID raster holds only IDs of the scene (raw${clipped ? ", but for clip-path edges" : ""}, and resolved)`, (clipped || p.fixed === 0) && p.invalid === 0, `${p.fixed} px resolved, ${p.partial} partly covered, ${p.covered} covered of ${W * H}; ${shares}`)
    check(`${name}: every clip-edge blend (no identical neighbor, on the segment between two layers' IDs, in a scene with a clip path) resolves to a neighbor's ID, even one that names a valid ID`, p.aliased === 0, `${p.aliased} not resolved; ${p.collided} in the raw raster were valid IDs`)
    check(`${name}: idprobe returns the resolved ID raster's R, G, B exactly`, p.probeOff === 0, `${p.probeOff} channel values differ`)
    hashes[`${name} ids`] = p.idsHash
    hashes[`${name} probe`] = p.outHash

    // terrain3d: its ID, and a depth spread inside its step.
    for (const e of ids.filter((e) => e.type === "terrain3d")) {
      const t = p.per[e.r]
      check(`${name}: terrain3d's ID pixels carry its view depth inside its step [${e.depth}]`, !!t && t.gMin >= e.depth[0] && t.gMax <= e.depth[1] && t.depths >= 16, t ? `${t.depths} distinct depths, ${t.gMin}..${t.gMax}` : "no pixels")
    }

    // scene3d: its ID covers exactly its room (no leak of the layers under it), its window keeps them, and a
    // stage scoped to the sky never touches the room.
    for (let i = 0; i < raw.layers.length; i++) {
      if (raw.layers[i].type !== "scene3d") continue
      const sv = withChain(raw, [{ type: "invert", layers: ["sky"] }])
      if (!sv.spec) {
        check(`${name}: layers[${i}] (scene3d) can be styled with a scope`, false, sv.errors[0])
        continue
      }
      const sr = await renderIn(page, sv.spec, afterglow, { w: W, h: H })
      const colorJob = sr.gl.jobs.find((j) => j.kind === "scene3d" && !j.id)
      const q = await page.evaluate(({ svg, job, colorJob, w, h, r }) => window.coverage(svg, job, colorJob, w, h, r), { svg: sr.svg, job: sr.style, colorJob, w: W, h: H, r: i + 1 })
      check(`${name}: layers[${i}] (scene3d) writes its own ID wherever its bitmap is opaque`, q.opaque > 0 && q.opaqueWrong === 0, `${q.opaqueWrong} of ${q.opaque} opaque px hold another ID`)
      check(`${name}: layers[${i}] (scene3d) writes no ID where its bitmap is clear (the window keeps the layers under it)`, q.clearWrong === 0, `${q.clearWrong} of ${q.clear} clear px hold its ID`)
      check(`${name}: invert scoped to the sky never touches layers[${i}]'s (scene3d) room, and still reaches the sky where the room is clear`, q.touched === 0 && (q.clear === 0 || q.clearTouched > 0), `${q.touched} of ${q.opaque} opaque px changed; ${q.clearTouched} of ${q.clear} clear px changed`)
      const e = ids.find((x) => x.layer === i)
      const t = e && p.per[e.r]
      // Scoped to the room itself: exactly its pixels.
      const own = withChain(raw, [{ type: "invert", layers: [i] }])
      if (own.spec) {
        const or = await renderIn(page, own.spec, afterglow, { w: W, h: H })
        const o = await page.evaluate(({ svg, job, w, h, scope }) => window.probe(svg, job, w, h, { scope }), { svg: or.svg, job: or.style, w: W, h: H, scope: i + 1 })
        check(`${name}: invert scoped to layers[${i}] (scene3d) inverts exactly its pixels`, o.scopeWrong === 0 && o.scopeIn > 0, `${o.scopeIn} px inside, ${o.scopeWrong} channel values wrong`)
      } else check(`${name}: invert scoped to layers[${i}] (scene3d) is accepted`, false, own.errors[0])
      check(`${name}: layers[${i}]'s (scene3d) ID pixels carry its view depth inside its step${e ? ` [${e.depth}]` : ""}`, !!t && t.gMin >= e.depth[0] && t.gMax <= e.depth[1] && t.depths >= 16, t ? `${t.depths} distinct depths, ${t.gMin}..${t.gMax}` : "no ID entry or no pixels")
    }

    // A scope: invert only where the first non-sky solid layer is on top.
    const target = ids.find((e) => e.type !== "sky")
    if (target) {
      const sv = withChain(raw, [{ type: "invert", layers: [target.layer] }])
      if (sv.spec) {
        const sr = await renderIn(page, sv.spec, afterglow, { w: W, h: H })
        const q = await page.evaluate(({ svg, job, w, h, scope }) => window.probe(svg, job, w, h, { scope }), { svg: sr.svg, job: sr.style, w: W, h: H, scope: target.r })
        check(`${name}: invert scoped to layers[${target.layer}] (${target.type}) inverts exactly its pixels`, q.scopeWrong === 0 && q.scopeIn > 0, `${q.scopeIn} px inside, ${q.scopeWrong} channel values wrong`)
        hashes[`${name} scoped`] = q.outHash
      }
    }
  }

  // The library's scene3d scenes are over the budget for a chain, but the ID map (lab.wallpaperIdMap) draws
  // for any scene: at several sizes, their room's ID covers exactly its opaque pixels (no crack in the
  // mesh shows the sky's ID through the room) and none of its clear ones (the window's glass).
  for (const { name, raw } of scenes) {
    const at = raw.layers.findIndex((l) => l.type === "scene3d")
    if (at < 0) continue
    const v = validateSpec({ ...raw, grain: 0 })
    for (const [w, h] of [
      [960, 540],
      [1920, 1080],
      [1366, 768],
      [320, 180],
    ]) {
      const geo = defaultGeometry(1920, 1080)
      let r = renderSpec(v.spec, afterglow, geo, { w, h }, undefined, undefined, { idMap: true })
      const bitmaps = new Map()
      for (const job of r.gl.jobs) bitmaps.set(jobKey(job), await page.evaluate(async (j) => (await window.scootGl.drawJob(j)).url, job))
      r = renderSpec(v.spec, afterglow, geo, { w, h }, undefined, (job) => bitmaps.get(jobKey(job)) ?? null, { idMap: true })
      const colorJob = r.gl.jobs.find((j) => j.kind === "scene3d" && !j.id)
      const job = { w, h, W: r.comp.W, H: r.comp.H, bar: 0, stages: [], gbuffer: r.ids }
      const q = await page.evaluate(({ svg, job, colorJob, w, h, r }) => window.coverage(svg, job, colorJob, w, h, r), { svg: r.svg, job, colorJob, w, h, r: at + 1 })
      check(`${name} at ${w}x${h}: its ID map gives layers[${at}] (scene3d) every opaque pixel of its room and no clear one`, r.errors.length === 0 && q.opaque > 0 && q.opaqueWrong === 0 && q.clearWrong === 0, `${r.errors.join("; ")}${q.opaqueWrong} of ${q.opaque} opaque px hold another ID, ${q.clearWrong} of ${q.clear} clear px hold its ID`)
    }
  }

  // Clip-path edges at more sizes: each size anti-aliases them at other mixes, so other blends can name a valid ID.
  for (const { name, raw } of cases) {
    const v = withChain(raw, [{ type: "idprobe" }])
    const first = await renderIn(page, v.spec, afterglow, { w: 320, h: 180 })
    if (!first.style.gbuffer.svg.includes("clip-path=")) continue
    for (const [w, h] of [
      [1920, 1080],
      [1366, 768],
      [1001, 563],
    ]) {
      const r = await renderIn(page, v.spec, afterglow, { w, h })
      const p = await page.evaluate(({ svg, job, w, h }) => window.probe(svg, job, w, h), { svg: r.svg, job: r.style, w, h })
      check(`${name} at ${w}x${h}: every clip-edge blend resolves to a neighbor's ID`, p.aliased === 0 && p.invalid === 0, `${p.aliased} not resolved, ${p.collided} raw blends were valid IDs, ${p.fixed} px resolved`)
    }
  }

  // Thin layers, at 320x180: bands and silhouettes under a pixel.
  {
    const thin = {
      version: 1,
      seed: 4,
      layers: [
        { type: "sky" },
        { type: "ridges", count: 8, top: 0.5, bottom: 0.53, amp: 3, mist: 0.5 },
        { type: "spires", count: 7, spread: 900, width: 16, height: 40, base: 0.6 },
        { type: "forest", min: 6, max: 9, density: 3, on: "y", y: 0.7 },
        { type: "cypresses", count: 9, height: 12, spread: 400, on: "y", y: 0.75 },
        { type: "building", kind: "house", size: 0.3, on: "y", y: 0.8 },
        { type: "tree", height: 40, on: "y", y: 0.9 },
        { type: "crescent", r: 6, y: 0.2 },
      ],
    }
    for (const [w, h] of [
      [320, 180],
      [97, 55],
    ]) {
      const v = withChain(thin, [{ type: "idprobe" }])
      const r = await renderIn(page, v.spec, afterglow, { w, h })
      const p = await page.evaluate(({ svg, job, w, h }) => window.probe(svg, job, w, h), { svg: r.svg, job: r.style, w, h })
      const seen = Object.entries(p.per).map(([R, e]) => `${r.style.gbuffer.ids.find((x) => x.r === Number(R))?.type}#${R} ${e.n}px`)
      check(`thin layers at ${w}x${h}: no blends drawn, every covered pixel a valid ID`, p.fixed === 0 && p.invalid === 0, `${p.fixed} raw px resolved, ${p.invalid} invalid after; ${seen.join(", ")}`)
      hashes[`thin ${w}x${h}`] = p.idsHash
    }
  }

  // Determinism: the same resolved rasters and outputs in a fresh browser.
  {
    const fresh = await launch()
    const p2 = await fresh.newPage()
    await setup(p2)
    const again = {}
    for (const { name, raw } of cases) {
      const r = await renderIn(p2, withChain(raw, [{ type: "idprobe" }]).spec, afterglow, { w: W, h: H })
      const p = await p2.evaluate(({ svg, job, w, h }) => window.probe(svg, job, w, h), { svg: r.svg, job: r.style, w: W, h: H })
      again[`${name} ids`] = p.idsHash
      again[`${name} probe`] = p.outHash
      const r1 = await renderIn(page, withChain(raw, [{ type: "idprobe" }]).spec, afterglow, { w: W, h: H })
      const p1 = await page.evaluate(({ svg, job, w, h }) => window.probe(svg, job, w, h), { svg: r1.svg, job: r1.style, w: W, h: H })
      if (p1.idsHash !== hashes[`${name} ids`] || p1.outHash !== hashes[`${name} probe`]) again[`${name} (same browser)`] = "differs"
    }
    await fresh.close()
    const keys = Object.keys(again)
    const diff = keys.filter((k) => again[k] !== hashes[k])
    check(`every ID raster and probe output is byte-identical (twice in one browser, once in a fresh one; ${keys.length} hashes)`, diff.length === 0, diff.length ? diff.map((k) => `${k} ${hashes[k]} vs ${again[k]}`).join(", ") : Object.entries(again).slice(0, 6).map(([k, v]) => `${k} ${v}`).join(", ") + ", ...")
  }

  if (viewsAt) {
    fs.mkdirSync(viewsAt, { recursive: true })
    for (const { name, raw } of cases)
      for (const look of ["afterglow", "linen"]) {
        const v = withChain(raw, [{ type: "idedge", width: 1.5, color: "ink" }])
        if (!v.spec) continue
        const r = await renderIn(page, v.spec, lookPalette(look), { w: 1920, h: 1080 })
        const urls = await page.evaluate(
          async ({ svg, job, w, h }) => {
            const decode = async (s) => {
              const img = new Image()
              img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(s)
              await img.decode()
              return img
            }
            const ids = await window.scootGl.idImage(job)
            const px = window.scootGl.idPixels(ids, w, h, job)
            const c = document.createElement("canvas")
            c.width = w
            c.height = h
            const ctx = c.getContext("2d")
            ctx.putImageData(new ImageData(window.scootGl.idView(px, w, h), w, h), 0, 0)
            const view = c.toDataURL("image/png")
            ctx.drawImage(await decode(svg), 0, 0, w, h)
            const plain = c.toDataURL("image/png")
            window.scootGl.styleCanvas(c, job, ids)
            return { view, plain, edge: c.toDataURL("image/png") }
          },
          { svg: r.svg, job: r.style, w: 1920, h: 1080 },
        )
        const safe = name.replace(/[^a-z0-9-]/gi, "_")
        for (const [k, u] of Object.entries(urls)) fs.writeFileSync(path.join(viewsAt, `${safe}-${look}-${k}.png`), Buffer.from(u.split(",")[1], "base64"))
      }
    console.log(`views written to ${viewsAt}`)
  }

  if (bench) {
    console.log("\nspeed (median of 5 after a warm-up; idPixels = the ID raster's draw, readback and resolve; scoped - plain = the G-buffer's whole cost to a chain):")
    for (const [w, h] of [
      [1920, 1080],
      [3840, 2160],
    ])
      for (const { name, raw } of cases) {
        const plain = withChain(raw, [{ type: "invert" }])
        const scoped = withChain(raw, [{ type: "invert", layers: "solid" }])
        if (!plain.spec || !scoped.spec) continue
        const rp = await renderIn(page, plain.spec, afterglow, { w, h })
        const rs = await renderIn(page, scoped.spec, afterglow, { w, h })
        const t = await page.evaluate(
          async ({ svg, plain, scoped, w, h }) => {
            const img = new Image()
            img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg)
            await img.decode()
            const c = document.createElement("canvas")
            c.width = w
            c.height = h
            c.getContext("2d").drawImage(img, 0, 0, w, h)
            const ids = await window.scootGl.idImage(scoped)
            window.scootGl.styleCanvas(c, plain)
            window.scootGl.styleCanvas(c, scoped, ids)
            const med = (xs) => xs.sort((a, b) => a - b)[2]
            const a = []
            const b = []
            const d = []
            for (let i = 0; i < 5; i++) {
              a.push(window.scootGl.styleCanvas(c, plain).ms)
              b.push(window.scootGl.styleCanvas(c, scoped, ids).ms)
              const t0 = performance.now()
              window.scootGl.idPixels(ids, w, h, scoped)
              d.push(performance.now() - t0)
            }
            return { plain: med(a), scoped: med(b), ids: med(d) }
          },
          { svg: rp.svg, plain: rp.style, scoped: rs.style, w, h },
        )
        console.log(`  ${w}x${h}  ${name.padEnd(22)} idPixels ${t.ids.toFixed(1)} ms; styleCanvas invert ${t.plain.toFixed(1)} ms, scoped ${t.scoped.toFixed(1)} ms (+${(t.scoped - t.plain).toFixed(1)})`)
      }
    // terrain3d and scene3d: the ID draw against the color draw, the mesh kept (as in a scene) and rebuilt
    // (a scene3d's ID draw always builds its geometry, without the AO bake).
    for (const { name, raw } of cases) {
      const v = withChain(raw, [{ type: "idprobe" }])
      const r = renderSpec(v.spec, afterglow, defaultGeometry(1920, 1080), { w: 1920, h: 1080 })
      const color = r.gl.jobs.filter((j) => (j.kind === "terrain3d" || j.kind === "scene3d") && !j.id)
      const idj = r.gl.jobs.filter((j) => (j.kind === "terrain3d" || j.kind === "scene3d") && j.id)
      for (let k = 0; k < color.length; k++) {
        const t = await page.evaluate(
          ({ c, i }) => {
            const med = (xs) => xs.sort((a, b) => a - b)[2]
            const col = []
            const kept = []
            const rebuilt = []
            for (let n = 0; n < 5; n++) {
              col.push(window.scootGl.drawJobSync(c).ms)
              kept.push(window.scootGl.drawIdJobSync(i).ms)
              // Another shape (a different seed) evicts nothing of the next pair but forces a new mesh here.
              rebuilt.push(window.scootGl.drawIdJobSync({ ...i, seed: i.seed + 1000 + n }).ms)
            }
            return { color: med(col), kept: med(kept), rebuilt: med(rebuilt) }
          },
          { c: color[k], i: idj[k] },
        )
        console.log(`  1920x1080  ${name.padEnd(22)} ${color[k].kind} draw ${t.color.toFixed(1)} ms; its ID draw ${t.kept.toFixed(1)} ms with the mesh kept, ${t.rebuilt.toFixed(1)} ms rebuilt`)
      }
    }

    // Memory at 4K: a scoped chain, once and ten times, against the page idle.
    const pids = () => {
      const root = process.pid
      const parent = new Map()
      for (const p of fs.readdirSync("/proc").filter((d) => /^\d+$/.test(d))) {
        try {
          const stat = fs.readFileSync(`/proc/${p}/stat`, "utf8")
          parent.set(Number(p), Number(stat.slice(stat.lastIndexOf(")") + 2).split(" ")[1]))
        } catch {
          /* gone */
        }
      }
      const out = new Set([root])
      let grew = true
      while (grew) {
        grew = false
        for (const [p, pp] of parent) if (out.has(pp) && !out.has(p)) (out.add(p), (grew = true))
      }
      out.delete(root)
      return [...out]
    }
    const rss = () => {
      let kb = 0
      for (const p of pids()) {
        try {
          const m = /VmRSS:\s+(\d+)/.exec(fs.readFileSync(`/proc/${p}/status`, "utf8"))
          if (m) kb += Number(m[1])
        } catch {
          /* gone */
        }
      }
      return kb / 1024
    }
    await browser.close()
    const memScene = cases.find((c) => c.name === "look:afterglow") ?? cases[0]
    for (const [label, style] of [
      ["invert (no G-buffer)", [{ type: "invert" }]],
      ['invert scoped to "solid" (G-buffer)', [{ type: "invert", layers: "solid" }]],
    ]) {
      const b = await launch()
      const p = await b.newPage()
      await setup(p)
      const r = await renderIn(p, withChain(memScene.raw, style).spec, afterglow, { w: 3840, h: 2160 })
      await p.evaluate(
        async ({ svg, job }) => {
          const img = new Image()
          img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg)
          await img.decode()
          const c = document.createElement("canvas")
          c.width = 3840
          c.height = 2160
          c.getContext("2d").drawImage(img, 0, 0, 3840, 2160)
          window.c4k = c
          window.job4k = job
          window.ids4k = await window.scootGl.idImage(job)
          window.scootGl.glAvailable()
        },
        { svg: r.svg, job: r.style },
      )
      await new Promise((res) => setTimeout(res, 500))
      const idle = rss()
      let peak = idle
      const timer = setInterval(() => (peak = Math.max(peak, rss())), 10)
      const once = () => p.evaluate(() => window.scootGl.styleCanvas(window.c4k, window.job4k, window.ids4k))
      await once()
      const first = Math.max(peak, rss())
      for (let i = 0; i < 9; i++) await once()
      clearInterval(timer)
      peak = Math.max(peak, rss())
      console.log(`  memory at 3840x2160, ${memScene.name}, ${label}: idle ${idle.toFixed(0)} MB, peak after 1 run +${(first - idle).toFixed(0)} MB, after 10 runs +${(peak - idle).toFixed(0)} MB`)
      await b.close()
    }
  } else await browser.close()

  console.log(failures ? `\nFAIL: ${failures} check(s)` : "\nok: every check passed")
  process.exit(failures ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
