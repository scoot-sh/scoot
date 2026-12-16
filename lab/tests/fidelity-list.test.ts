// The fidelity list is gathered from one file per entry (src/fidelity/gaps/
// and src/fidelity/approximations/) so parallel PRs stop colliding in one
// file. These pin that the gathered lists are whole and well formed, and
// that every way a merge can break them fails here by name.
import { readdirSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { GAP_BY_ID, GAP_LIST, GAP_SURFACES, GAPS, LAB_APPROXIMATIONS, type GapId } from "../src/fidelity"
import { GAP_IDS } from "../src/fidelity/gap-ids"
import { gather } from "../src/fidelity/gather"

const dir = (path: string) => fileURLToPath(new URL(path, import.meta.url))
const read = (path: string) => readFileSync(dir(path), "utf8")
const shardNames = (sub: string) =>
  readdirSync(dir(`../src/fidelity/${sub}/`))
    .filter((f) => f.endsWith(".ts"))
    .map((f) => f.slice(0, -3))
const KEBAB = /^[a-z0-9]+(-[a-z0-9]+)*$/

describe("the gap list", () => {
  it("holds one gap per file in src/fidelity/gaps/, in gap-ids.ts's order", () => {
    expect(GAPS.map((g) => g.id)).toEqual([...GAP_IDS])
    expect([...shardNames("gaps")].sort()).toEqual([...GAP_IDS].sort())
    expect(GAP_LIST).toBe(GAPS)
    for (const g of GAPS) expect(GAP_BY_ID.get(g.id)).toBe(g)
  })

  it("lists each gap id once", () => {
    expect(new Set(GAP_IDS).size).toBe(GAP_IDS.length)
    // The file itself, as a union merge leaves it: no line twice.
    const lines = read("../src/fidelity/gap-ids.ts").split("\n").filter((l) => /^ {2}"/.test(l))
    expect(lines.length).toBe(GAP_IDS.length)
    expect(new Set(lines).size).toBe(lines.length)
  })

  it("gives every gap the entry shape", () => {
    for (const g of GAPS) {
      expect(g.id, g.id).toMatch(KEBAB)
      expect(g.title.trim(), g.id).not.toBe("")
      expect(g.description.trim(), g.id).not.toBe("")
      expect(["free", "cheap", "moderate", "expensive"], g.id).toContain(g.cost)
      if (g.cheaperPath !== undefined) expect(g.cheaperPath.trim(), g.id).not.toBe("")
      expect(Array.isArray(g.tokens), g.id).toBe(true)
      for (const t of g.tokens) expect(t, g.id).toMatch(/^lab\.[a-z0-9-]+$/)
      expect(g.surfaces.length, g.id).toBeGreaterThan(0)
      for (const s of g.surfaces) expect(GAP_SURFACES, g.id).toContain(s)
      expect(new Set(g.surfaces).size, g.id).toBe(g.surfaces.length)
      expect(typeof g.rendered, g.id).toBe("boolean")
      expect(Object.keys(g).filter((k) => !["id", "title", "description", "cost", "cheaperPath", "tokens", "surfaces", "rendered"].includes(k)), g.id).toEqual([])
    }
  })

  it("keeps GapId a closed union, so code naming an unknown gap fails the typecheck", () => {
    // vue-tsc checks this file: were GapId widened to string, the directive below would be unused and fail it.
    // @ts-expect-error -- not a gap id
    const unknown: GapId = "no-such-gap"
    expect(GAP_BY_ID.has(unknown)).toBe(false)
  })
})

describe("the lab approximations", () => {
  it("holds one entry per file in src/fidelity/approximations/, ordered by id", () => {
    const ids = LAB_APPROXIMATIONS.map((a) => a.id)
    expect(ids).toEqual([...shardNames("approximations")].sort())
    expect(ids).toEqual([...ids].sort())
    expect(new Set(ids).size).toBe(ids.length)
  })

  it("gives every approximation the entry shape", () => {
    for (const a of LAB_APPROXIMATIONS) {
      expect(a.id, a.id).toMatch(KEBAB)
      expect(a.what.trim(), a.id).not.toBe("")
      expect(Object.keys(a).sort(), a.id).toEqual(["id", "what"])
    }
  })
})

describe("gathering a list", () => {
  const shard = (id: string) => ({ id })
  const files = (...ids: string[]) => Object.fromEntries(ids.map((id) => [`./fidelity/gaps/${id}.ts`, shard(id)]))

  it("returns the shards in the listed order", () => {
    const r = gather("gap", files("b", "a", "c"), ["c", "a", "b"])
    expect(r.problems).toEqual([])
    expect(r.entries.map((e) => e.id)).toEqual(["c", "a", "b"])
  })

  it("returns unlisted shards ordered by id", () => {
    const r = gather("approximation", files("b", "c", "a"))
    expect(r.problems).toEqual([])
    expect(r.entries.map((e) => e.id)).toEqual(["a", "b", "c"])
  })

  it("names an id listed twice, as a union merge of the same new gap on two branches leaves it", () => {
    const r = gather("gap", files("a", "b"), ["a", "b", "a"])
    expect(r.problems).toEqual(['gap "a" is listed twice in the id list'])
    expect(r.entries.map((e) => e.id)).toEqual(["a", "b"])
  })

  it("names a listed id with no file, as a union merge brings back a gap one branch deleted", () => {
    expect(gather("gap", files("a"), ["a", "gone"]).problems).toEqual(['gap "gone" is listed but has no file gaps/gone.ts'])
  })

  it("names a file whose id is not listed", () => {
    expect(gather("gap", files("a", "new"), ["a"]).problems).toEqual(['gap "new" (gaps/new.ts) is not in the id list'])
  })

  it("names a file whose id differs from its file name", () => {
    const r = gather("gap", { "./fidelity/gaps/a.ts": shard("b") }, ["b"])
    expect(r.problems).toContain('gaps/a.ts holds gap "b": name the file after its id')
  })

  it("names two files holding the same id", () => {
    const r = gather("approximation", { "./fidelity/approximations/a.ts": shard("a"), "./fidelity/approximations/b.ts": shard("a") })
    expect(r.problems).toContain('approximations/b.ts holds approximation "a": name the file after its id')
    expect(r.problems).toContain('approximation "a" is in two files')
  })
})

describe("gap-ids.ts under a union merge", () => {
  it("is marked merge=union", () => {
    expect(read("../../.gitattributes")).toMatch(/^lab\/src\/fidelity\/gap-ids\.ts merge=union$/m)
  })

  it("keeps every line of the list a whole entry or a comment, so a union of two sides that edit only the list is valid TypeScript", () => {
    const body = read("../src/fidelity/gap-ids.ts").split("\n")
    const open = body.indexOf("export const GAP_IDS = [")
    const close = body.indexOf("] as const")
    expect(open).toBeGreaterThan(-1)
    expect(close).toBeGreaterThan(open)
    for (const l of body.slice(open + 1, close)) expect(l).toMatch(/^ {2}("[a-z0-9-]+",|\/\/.*)$/)
  })
})
