import type { LabApproximation } from "../types"

export default {
  id: "generate-in-the-lab",
  what: "The Generate tab (and lab.generateScene, lab.sweep's palette) is lab-only: scoot has no generator, and generating natively from a spec is https://linear.app/yackey-labs/issue/YAC-429. Nothing it offers is lab-only in the result: a kept variant ships as the look's baked WebP plus its scene JSON (and seeds as the look's palette), and scootbg shows that file as the lab rendered it. Its variant thumbnails are the preview-desktop-model pictures, without the bake's grain. Seeds (the Seeds tab, lab.generateFromSeeds) redraw a scene wallpaper in the new colors and ship that bake; a wallpaper that is an image (a photo) or a solid color has no scene to redraw: the image keeps its own colors, a solid color takes the new background, and the Seeds note says which.",
} satisfies LabApproximation
