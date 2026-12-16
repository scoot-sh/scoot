import type { LabApproximation } from "../types"

export default {
  id: "picker-thumbnails",
  what: "A picker thumbnail's wallpaper is the browser's CSS cover scale of the full image; scootlaunch crops and scales a scootbg sample-image (at most 1024 px on a side) bilinearly. Fine detail and edges can differ by a few levels; the mini desktop over it is drawn with the same rectangles and colors.",
} satisfies LabApproximation
