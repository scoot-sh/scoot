import type { LabApproximation } from "../types"

export default {
  id: "judging-desktop-mirror",
  what: "The judging desktop (the wallpaper-forward layout preset) is mirrored when the look's wallpaper subject sits in the left third: its column flush with the usable area's right edge, the terminal floating one gap left of it. scoot's strip always starts at the output's left edge, and its view never scrolls past the first column, so one column alone on the right is a lab-only arrangement; natively the same picture needs the browser and music player floated. The windows, rings and terminal are drawn exactly as native draws them; only where they sit differs. Its floating terminal, held one gap past the column and smaller on a usable area under 1576 px, is a point and size native can hold (a start-aligned anchor in px; scoot-core world/tree.rs Floating).",
} satisfies LabApproximation
