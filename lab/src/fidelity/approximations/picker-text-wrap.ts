import type { LabApproximation } from "../types"

export default {
  id: "picker-text-wrap",
  what: "A picker description wraps by the browser's text measure; scootlaunch measures with scootui's rasterizer, whose Inter advances run slightly wider, so a line can break one word earlier and a second line end in an ellipsis where the lab's fits (afterglow's at 1920 px). Both cap the description at two lines and use the same font, size and inks.",
} satisfies LabApproximation
