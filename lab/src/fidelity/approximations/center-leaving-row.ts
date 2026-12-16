import type { LabApproximation } from "../types"

export default {
  id: "center-leaving-row",
  what: "A dismissed center row fades natively by mixing its inks toward the block's color (no layer to composite) and its block drops the tile's halo while it leaves; the lab fades the row with CSS opacity. Over a washed block the native ink lands a few levels off the lab's mid-flight; at rest the two match.",
} satisfies LabApproximation
