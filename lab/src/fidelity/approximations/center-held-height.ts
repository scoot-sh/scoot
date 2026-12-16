import type { LabApproximation } from "../types"

export default {
  id: "center-held-height",
  what: "While rows close a dismissal's gap, scootnotify holds the panel's height and shrinks it in one step once they land (a resize per frame would repaint the shadow every frame); the lab's panel follows its content as the rows move.",
} satisfies LabApproximation
