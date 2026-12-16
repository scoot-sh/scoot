import type { LabApproximation } from "../types"

export default {
  id: "scene-variants",
  what: "A scene's variants (variants) are drawn in the lab only: the lab picks one when asked (the Scene tab's variant, lab_compose_wallpaper's and lab_sweep's variant). The lab's export bakes the base file alone, with no wallpaper.<variant>.webp, so scootbg shows the base at every time of day. A look.toml's [wallpaper.variant.*] that names files of its own still works natively: scootbg follows the clock (dawn 06:00, day 08:00, dusk 18:00, night 20:00, or [wallpaper.times]) and switches through the look's transition. Also lab-only: a season variant (when.season), since scootbg knows no season, and the time palette (a scene's time, the sky darkened or warmed by the sun's elevation), which reaches scoot only as the file the export baked, never live.",
} satisfies LabApproximation
