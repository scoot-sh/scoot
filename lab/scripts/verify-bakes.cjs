#!/usr/bin/env node
// Re-bake every shipped look's wallpaper, each of its variants
// (wallpaper.<variant>.webp) and each other aspect its scene lists in
// outputs.aspects (wallpaper.21x9.webp, wallpaper.<variant>.21x9.webp, at
// src/wallpaper/aspects.ts bakeSize), and hold it to its manifest
// (looks/<name>/wallpaper.bake.json, wallpaper.<variant>.bake.json,
// wallpaper.21x9.bake.json; scripts/manifest.cjs):
//
// 1. The manifest must still describe the source: the scene's spec hash, the
//    look's palette and the size, and for a scene with a GL layer, three.js
//    and src/wallpaper/gl/. Any change there is a new picture: re-bake.
// 2. The committed WebP must be the one the manifest names (SHA-256, size).
// 3. Same environment as the manifest (Chromium build, WebGL renderer, bake
//    flags, the CPU features that pick code paths): the re-bake's bytes must
//    match exactly, the WebP and each GL layer's raw RGBA.
// 4. Another environment: the re-bake must look the same as the committed
//    WebP (src/wallpaper/perceptual.ts: max ΔE00 <= 2, at most 0.1% of pixels
//    over 1 ΔE00, the bar band's luminance mean and stdev within 0.5%).
//
// Run by CI's GL determinism job with the pinned Chromium; run it after
// touching src/wallpaper/ or a look's scene or palette.
//
//   chromium=$(nix build --inputs-from . nixpkgs#chromium --no-link --print-out-paths) &&
//     CHROME=$chromium/bin/chromium node lab/scripts/verify-bakes.cjs [look ...] [--write]
//
// --write  record a manifest for each committed WebP instead of checking it:
//          a full one where this toolchain reproduces the file byte for
//          byte; otherwise (a file baked before manifests, by a toolchain
//          nobody recorded) one with `toolchain: null` and the perceptual
//          comparison it passed in `adopted`, so it is always checked by eye.
//          A file that fails the perceptual gates is refused: re-bake it
//          (wallpapers.cjs). Never changes a WebP.
//
// --max-ms N, --max-mb N  bound each look's re-bake as wallpapers.cjs does
//          (a job past N ms kills the browser and ends the run).
//
// Exits 1 on any failure, listing each.

const fs = require("node:fs")
const path = require("node:path")
const { BakeTimeout, SHIP, bakeJob, bakeLimits, closeBrowser, decodeRgba, open, paletteOf, sha256, sourceOf, withDeadline } = require("./bake.cjs")
const { buildManifest, bytesDiff, environmentDiff, readManifest, sourceDiff, writeManifest } = require("./manifest.cjs")

const LOOKS = path.join(__dirname, "..", "..", "looks")

async function main() {
  const { maxMs, maxMb, rest: args } = bakeLimits(process.argv.slice(2))
  const write = args.includes("--write")
  const names = args.filter((a) => !a.startsWith("--"))
  const { parse } = require("smol-toml")
  const { specHash, validateSpec, variantSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const { sceneHash } = await import("../src/wallpaper/grain.ts")
  const { jobKey } = await import("../src/wallpaper/gl/jobs.ts")
  const { comparePerceptual } = await import("../src/wallpaper/perceptual.ts")
  const { aspectTag, aspectText, bakeSize, parseAspects } = await import("../src/wallpaper/aspects.ts")

  const all = fs.readdirSync(LOOKS).filter((d) => fs.existsSync(path.join(LOOKS, d, "wallpaper.scene.json")))
  for (const n of names) if (!all.includes(n)) throw new Error(`${n}: no looks/${n}/wallpaper.scene.json`)
  const todo = names.length ? names : all

  const { browser, page, toolchain } = await open()
  console.log(`toolchain: Chromium ${toolchain.chromium}, ${toolchain.renderer}, CPU ${toolchain.cpu ? toolchain.cpu.relevant.join(" ") : "unknown"} (all flags ${toolchain.cpu ? toolchain.cpu.all : "unknown"})`)
  const ctx = { browser, page, renderSpec, defaultGeometry, jobKey, glLoaded: false, maxMs, maxMb }
  const failures = []
  const fail = (name, why) => {
    failures.push(`${name}: ${why}`)
    console.log(`FAIL  ${name}: ${why}`)
  }
  try {
    for (const look of todo) {
      const dir = path.join(LOOKS, look)
      const text = fs.readFileSync(path.join(dir, "wallpaper.scene.json"), "utf8")
      const base = validateSpec(text)
      // The base, then each variant scootbg can show (a season variant is
      // the lab's alone, never baked): wallpaper.<variant>.webp beside it.
      const jobs = [{ name: look, stem: "wallpaper", scene: `looks/${look}/wallpaper.scene.json`, v: base, size: SHIP }]
      for (const variant of base.spec?.variants ?? []) {
        if (variant.when.season !== undefined) continue
        jobs.push({ name: `${look} (${variant.name})`, stem: `wallpaper.${variant.name}`, scene: `looks/${look}/wallpaper.scene.json#${variant.name}`, v: variantSpec(text, variant.name), size: SHIP })
      }
      // Then each of those at every other aspect the scene lists:
      // wallpaper.21x9.webp, wallpaper.<variant>.21x9.webp.
      const listed = base.spec?.outputs ? parseAspects(base.spec.outputs.aspects.join(","), 1) : { aspects: [] }
      if ("error" in listed) fail(look, `outputs.aspects: ${listed.error}`)
      for (const aspect of "error" in listed ? [] : listed.aspects.slice(1))
        for (const job of jobs.filter((j) => j.size === SHIP))
          jobs.push({ ...job, name: `${job.name} at ${aspectText(aspect)}`, stem: `${job.stem}.${aspectTag(aspect)}`, scene: `${job.scene}@${aspectText(aspect)}`, size: bakeSize(aspect) })
      for (const { name, stem, scene, v, size } of jobs) {
      const file = path.join(dir, `${stem}.bake.json`)
      if (!v.spec) {
        fail(name, `the scene does not validate: ${v.errors.join("; ")}`)
        continue
      }
      const palette = paletteOf(derivePalette, parse(fs.readFileSync(path.join(dir, "look.toml"), "utf8")))
      if (!fs.existsSync(path.join(dir, `${stem}.webp`))) {
        fail(name, `no ${stem}.webp: bake it (node lab/scripts/wallpapers.cjs ${look})`)
        continue
      }
      const shipped = fs.readFileSync(path.join(dir, `${stem}.webp`))
      const shippedWebp = { sha256: sha256(shipped), bytes: shipped.length }
      const manifest = readManifest(file)
      // Always the job's size (the shipped 2560x1440, or the aspect's bake
      // size): a manifest that says otherwise is stale (sourceDiff).
      const [w, h] = size

      const t0 = Date.now()
      let job
      try {
        job = await bakeJob(ctx, name, v.spec, palette, { w, h })
      } catch (e) {
        // A kill took the browser with it: nothing more can be checked.
        if (e instanceof BakeTimeout) throw e
        fail(name, `the scene failed to bake: ${e.message.replace(`${name}: `, "")}`)
        continue
      }
      const { r, buf, memory } = job
      const bakeMs = Date.now() - t0
      const webp = { sha256: sha256(buf), bytes: buf.length }
      const source = await sourceOf(ctx, v.spec, palette, { w, h })
      const now = { specHash: specHash(v.spec), palette: sceneHash(palette), size: [w, h], source }
      const record = { scene, specHash: now.specHash, look: name, palette: now.palette, size: [w, h], source, glLayers: r.glLayers }
      const perceptual = async () => {
        // The decodes run in the page too: bounded like the bake.
        const [a, b] = await withDeadline(browser, `${name} (decoding for the perceptual check)`, maxMs, async () => [await decodeRgba(page, shipped), await decodeRgba(page, buf)])
        if (a.w !== w || a.h !== h) return { pass: false, failures: [`the shipped WebP is ${a.w}x${a.h}, not ${w}x${h}`] }
        return comparePerceptual(a.rgba, b.rgba, w, h, defaultGeometry(w, h).barBottom)
      }
      const summary = (p) =>
        `max ΔE00 ${p.maxDeltaE.toFixed(3)}, ${p.differing} px differ, ${(p.overOneShare * 100).toFixed(4)}% over 1 ΔE00, bar band mean ${(p.bar.a.mean * 100).toFixed(2)}% vs ${(p.bar.b.mean * 100).toFixed(2)}% (Δ ${p.bar.dMean.toFixed(3)}), stdev ${(p.bar.a.stdev * 100).toFixed(2)}% vs ${(p.bar.b.stdev * 100).toFixed(2)}% (Δ ${p.bar.dStdev.toFixed(3)})`

      if (write) {
        if (webp.sha256 === shippedWebp.sha256) {
          const wrote = writeManifest(file, buildManifest({ ...record, webp, toolchain, bakeMs, memory }))
          console.log(`${wrote ? "wrote" : "same "} ${name}: this toolchain reproduces the shipped WebP byte for byte (${bakeMs} ms)`)
          continue
        }
        const recorded = manifest && manifest.webp && manifest.webp.sha256 === shippedWebp.sha256
        if (recorded && !sourceDiff(manifest, now).length) {
          console.log(`kept  ${name}: the manifest still describes the shipped WebP (another toolchain made it)`)
          continue
        }
        // Adopting here would let a changed picture through on a machine that
        // cannot tell: only a file with no manifest, or one whose source the
        // manifest still describes, is adopted.
        if (recorded && sourceDiff(manifest, now).length) {
          fail(name, `the source changed since the bake (${sourceDiff(manifest, now).join("; ")}) and this toolchain does not reproduce the shipped WebP, so nothing here can tell whether the picture moved: re-bake it (node lab/scripts/wallpapers.cjs ${look})`)
          continue
        }
        const p = await perceptual()
        if (!p.pass) {
          fail(name, `this toolchain does not reproduce the shipped WebP, and it fails the perceptual gates (${p.failures.join("; ")}): re-bake it (node lab/scripts/wallpapers.cjs ${look})`)
          continue
        }
        const adopted = { chromium: toolchain.chromium, maxDeltaE: Number(p.maxDeltaE.toFixed(4)), differing: p.differing, overOneShare: Number(p.overOneShare.toFixed(6)), barMeanDelta: Number(p.bar.dMean.toFixed(4)), barStdevDelta: Number(p.bar.dStdev.toFixed(4)) }
        writeManifest(file, buildManifest({ ...record, webp: shippedWebp, glLayers: [], toolchain: null, bakeMs: null, adopted }))
        console.log(`adopt ${name}: no recorded toolchain reproduces the shipped WebP; passes the perceptual gates against this one (${summary(p)})`)
        continue
      }

      if (!manifest) {
        fail(name, "no ${stem}.bake.json, or not JSON: bake it (node lab/scripts/wallpapers.cjs) or record one (verify-bakes.cjs --write)")
        continue
      }
      if (!manifest.webp || typeof manifest.webp.sha256 !== "string" || !Array.isArray(manifest.gl) || !Array.isArray(manifest.size)) {
        fail(name, "${stem}.bake.json is not a bake manifest (no webp, gl or size): bake it again (node lab/scripts/wallpapers.cjs)")
        continue
      }
      const stale = sourceDiff(manifest, now)
      if (stale.length) {
        fail(
          name,
          `the shipped WebP is stale: ${stale.join("; ")}. Re-bake it (node lab/scripts/wallpapers.cjs ${look}) and commit the WebP and its manifest; if the pixels did not move, verify-bakes.cjs --write on a machine that reproduces the WebP byte for byte records the new source`,
        )
        continue
      }
      if (manifest.webp.sha256 !== shippedWebp.sha256 || manifest.webp.bytes !== shippedWebp.bytes) {
        fail(name, `the committed ${stem}.webp (${shippedWebp.sha256.slice(0, 16)}, ${shippedWebp.bytes} B) is not the one its manifest names (${manifest.webp.sha256.slice(0, 16)}, ${manifest.webp.bytes} B): bake with wallpapers.cjs, which writes both`)
        continue
      }
      const env = environmentDiff(manifest.toolchain, toolchain)
      if (!env.length) {
        const diff = bytesDiff(manifest, webp, r.glLayers)
        if (diff.length) fail(name, `same toolchain, other bytes: ${diff.join("; ")}. The picture changed (re-bake and commit it if that is intended) or the bake is not deterministic (run gl-determinism.cjs)`)
        else console.log(`exact ${name}: byte-identical WebP${r.glLayers.length ? " and GL layers" : ""} (${bakeMs} ms)`)
        continue
      }
      const cpuWas = (manifest.toolchain && manifest.toolchain.cpu && manifest.toolchain.cpu.relevant) || []
      const cpuIs = (toolchain.cpu && toolchain.cpu.relevant) || []
      const cpuDiff = [...cpuWas.filter((f) => !cpuIs.includes(f)).map((f) => `-${f}`), ...cpuIs.filter((f) => !cpuWas.includes(f)).map((f) => `+${f}`)]
      const other = `another toolchain (${env.join(", ")}${manifest.toolchain && cpuDiff.length ? `: CPU ${cpuDiff.join(" ")}` : ""})`
      if (webp.sha256 === shippedWebp.sha256) {
        console.log(`same  ${name}: ${other}, yet byte-identical (${bakeMs} ms)`)
        continue
      }
      const p = await perceptual()
      if (!p.pass) fail(name, `${other} and it fails the perceptual gates: ${p.failures.join("; ")}`)
      else console.log(`same  ${name}: ${other}, perceptually equal: ${summary(p)} (${bakeMs} ms)`)
      }
    }
  } finally {
    await closeBrowser(browser)
  }
  console.log(failures.length ? `\nFAIL: ${failures.length} of ${todo.length}` : `\nok: ${todo.length} shipped looks' wallpapers ${write ? "recorded" : "verified"}`)
  process.exit(failures.length ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
