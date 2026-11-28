// The shipped looks' app files (looks/*/apps/ and the Nix example files in
// docs/examples/) are what lab/scripts/look-leaves.py derives from each
// look.toml: a hand edit, or a palette change without a re-run, fails here.

import { spawnSync } from "node:child_process"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"

describe("the shipped looks' app files", () => {
  it("match lab/scripts/look-leaves.py", () => {
    const script = fileURLToPath(new URL("../scripts/look-leaves.py", import.meta.url))
    const r = spawnSync("python3", [script, "--check"], { encoding: "utf8", timeout: 60_000 })
    if (r.error) throw r.error
    expect(r.status, `${r.stdout}${r.stderr}`).toBe(0)
  })
})
