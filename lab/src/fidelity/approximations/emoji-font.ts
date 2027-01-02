import type { LabApproximation } from "../types"

export default {
  id: "emoji-font",
  what: "An emoji is drawn by the machine's own color font in both, but the browser picks it by fontconfig's rules and scootui takes the first font called after emoji in the usual folders (src/scootui/spare.blood), so with two installed they can differ. Each shrinks the font's pictures in its own way, which moves an edge by less than a pixel.",
} satisfies LabApproximation
