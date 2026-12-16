// The scene schema is the scene format's reference (lab/README.md points
// here): every property it names says what it does in its `description`.
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"

/**
 * The JSON-pointer-like path of every property in a JSON Schema whose
 * definition has no non-empty `description`. Properties under an `if`
 * (a condition, not a definition) and properties set to `false` (forbidden
 * there) are not definitions and are skipped.
 */
function undescribedProperties(schema: unknown): string[] {
  const out: string[] = []
  const walk = (node: unknown, path: string) => {
    if (!node || typeof node !== "object") return
    if (Array.isArray(node)) {
      node.forEach((n, i) => walk(n, `${path}/${i}`))
      return
    }
    for (const [key, value] of Object.entries(node)) {
      if (key === "if") continue
      if (key === "properties" && value && typeof value === "object" && !Array.isArray(value)) {
        for (const [name, def] of Object.entries(value)) {
          if (def === false) continue
          const at = `${path}/properties/${name}`
          const d = (def as { description?: unknown } | null)?.description
          if (typeof d !== "string" || !d.trim()) out.push(at)
          walk(def, at)
        }
      } else walk(value, `${path}/${key}`)
    }
  }
  walk(schema, "")
  return out
}

describe("scene schema descriptions", () => {
  it("finds a property with no description, however deep, and skips if-conditions and forbidden keys", () => {
    const planted = {
      type: "object",
      properties: {
        ok: { type: "number", description: "fine" },
        blank: { type: "number", description: "  " },
        nested: {
          description: "a list",
          items: { anyOf: [{ type: "object", properties: { at: { type: "string" } } }] },
        },
      },
      allOf: [{ if: { properties: { ok: { enum: [1] } } }, else: { properties: { blank: false } } }],
    }
    expect(undescribedProperties(planted)).toEqual(["/properties/blank", "/properties/nested/items/anyOf/0/properties/at"])
  })

  it("gives every property of scene.schema.json a description", () => {
    const schema = JSON.parse(readFileSync(resolve(__dirname, "../src/wallpaper/scene.schema.json"), "utf8"))
    expect(undescribedProperties(schema)).toEqual([])
  })
})
