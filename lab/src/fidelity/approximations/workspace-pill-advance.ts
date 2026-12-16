import type { LabApproximation } from "../types"

export default {
  id: "workspace-pill-advance",
  what: "The workspaces row is each number at 1ch (the font's 0 advance, which tabular digits share), item-gap that many spaces of the bar font, and the active pill the number's advance plus [bar] padding, as scootbar measures them (workspaces/mod.rs pill_geometry). scootbar walks each glyph's own advance, so a font without tabular digits can place a number a pixel apart from the lab.",
} satisfies LabApproximation
