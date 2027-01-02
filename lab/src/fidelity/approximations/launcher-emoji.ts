import type { LabApproximation } from "../types"

export default {
  id: "launcher-emoji",
  what: "After a colon the lab's launcher finds two dozen emoji in a fixed order, drawn by the browser's own emoji font; scootlaunch finds all of Unicode's, with one skin tone each, the best fit first, and draws them with the font that is installed. The lab does not mark the letters that were typed in an emoji's name. Return closes the lab's panel without copying.",
} satisfies LabApproximation
