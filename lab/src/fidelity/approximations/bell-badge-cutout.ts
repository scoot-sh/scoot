import type { LabApproximation } from "../types"

export default {
  id: "bell-badge-cutout",
  what: "The bell badge's cutout is a CSS mask on the icon: an ellipse through the outside of a max(1, height/8) ring around the badge pill, so the bar's fill or a chip shows through it as natively (scootbar fills the ring's pill from the pixels under the badge). For one digit the badge is round and the hole is the native ring; for two digits the ellipse runs a little thinner than the native pill's ring at the badge's flat sides.",
} satisfies LabApproximation
