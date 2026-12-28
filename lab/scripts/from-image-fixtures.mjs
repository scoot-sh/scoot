#!/usr/bin/env node
// Write the `--from-image` parity fixtures: for each case, the generation
// `scoot-look from-pixels` prints for a pixel map, as JSON beside it in
// tests/fixtures/from-image/. tests/from-image.test.ts checks the lab's port
// against these; tests/parity.test.ts re-runs the binary over the same pixel
// maps in CI, so a fixture that drifts from the program fails there.
//
//   nix build ..#scoot-look-blood
//   SCOOT_LOOK_BIN=$PWD/result/bin/scoot-look node scripts/from-image-fixtures.mjs
//
// The synthetic pixel maps are written here too (deterministic); the real
// ones (the wallpapers of three looks retired in 0.8, and afterglow's) come
// from `scootbg sample-image` and are checked in as they are:
//
//   git show v0.7.24:looks/moonrise/wallpaper.png > /tmp/moonrise.png
//   scootbg sample-image /tmp/moonrise.png > tests/fixtures/from-image/moonrise.ppm

import { spawnSync } from "node:child_process"
import { existsSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { CASES, SYNTHETIC } from "../tests/from-image-cases.ts"

const DIR = fileURLToPath(new URL("../tests/fixtures/from-image/", import.meta.url))
const BIN = process.env.SCOOT_LOOK_BIN
if (!BIN || !existsSync(BIN)) {
  console.error("set SCOOT_LOOK_BIN to a built scoot-look (nix build .#scoot-look-blood)")
  process.exit(2)
}

for (const [name, make] of Object.entries(SYNTHETIC)) writeFileSync(join(DIR, `${name}.ppm`), make())

for (const c of CASES) {
  const args = ["from-pixels", join(DIR, c.pixels)]
  if (c.polarity) args.push(`--${c.polarity}`)
  const r = spawnSync(BIN, args, { encoding: "utf8" })
  if (r.status !== 0) {
    console.error(`${c.name}: ${r.stderr}`)
    process.exit(1)
  }
  writeFileSync(join(DIR, `${c.name}.json`), JSON.stringify(JSON.parse(r.stdout), null, 2) + "\n")
  console.log(`wrote ${c.name}.json`)
}
