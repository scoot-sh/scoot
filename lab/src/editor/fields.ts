// Field descriptors for the editor: a leaf's kind as a TokenField kind, and
// what an unset leaf resolves to.
import type { FieldKind } from "./TokenField.vue"
import type { LeafKind } from "../tokens/schema"
import type { LabLeaf } from "../tokens/lab-ext"

export function fieldKind(kind: LeafKind): FieldKind {
  switch (kind.type) {
    case "color":
      return { type: "color" }
    case "int":
      return { type: "number", min: kind.min, max: kind.max, step: 1, int: true }
    case "float":
      return { type: "number", min: kind.min, max: kind.max, step: kind.step ?? (kind.max <= 1 ? 0.01 : 0.5) }
    case "enum":
      return { type: "enum", options: kind.options }
    case "bool":
      return { type: "bool" }
    default:
      return { type: "text" }
  }
}

export function labFieldKind(leaf: LabLeaf): FieldKind {
  switch (leaf.kind) {
    case "color":
      return { type: "color" }
    case "alpha":
    case "float":
      return { type: "number", min: leaf.min ?? 0, max: leaf.max ?? 1, step: leaf.step ?? 0.01 }
    case "int":
      return { type: "number", min: leaf.min ?? 0, max: leaf.max ?? 100, step: leaf.step ?? 1, int: true }
    case "enum":
      return { type: "enum", options: leaf.options ?? [] }
    case "bool":
      return { type: "bool" }
    default:
      return { type: "text" }
  }
}
