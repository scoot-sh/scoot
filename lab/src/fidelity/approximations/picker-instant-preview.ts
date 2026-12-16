import type { LabApproximation } from "../types"

export default {
  id: "picker-instant-preview",
  what: "The lab's look and wallpaper picker (src/scene/picker/control.ts) switches the previewed look and wallpaper at once: a new look or picture ends any lab transition. Natively each preview is a look apply, so scootbg plays the applied look's own wallpaper transition, at its own duration, feather and glow; a borrowed wallpaper's bloom or grow opens from the lending look's position (its picture's subject); with none, a bloom opens from the picture's brightest region and a grow from the center. At rest the two match.",
} satisfies LabApproximation
