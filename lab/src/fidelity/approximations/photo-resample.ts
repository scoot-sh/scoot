import type { LabApproximation } from "../types"

export default {
  id: "photo-resample",
  what: "A dropped-in photo is scaled by the browser (CSS background-size: cover, the browser's own filter); scootbg fills the output with lanczos3. Edges and fine detail can differ by a few levels, never the colors a surface's text is measured over by more than that. The window glass mock keeps showing the look's own wallpaper under a photo.",
} satisfies LabApproximation
