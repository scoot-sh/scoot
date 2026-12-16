import type { LabApproximation } from "../types"

export default {
  id: "bar-shape-text-metrics",
  what: "Capsule and chip widths follow the browser's text metrics; scootbar measures with ab_glyph at whole device pixels, so a capsule or a chip can be a pixel or two wider or narrower, and one island's centering can sit a pixel off. Insets, gaps, radii and colors match.",
} satisfies LabApproximation
