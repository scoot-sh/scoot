import type { LabApproximation } from "../types"

export default {
  id: "lock-field-motion",
  what: "The lock's password field is the auth kit's on both sides (lab PasswordField, scootlock scootui::entry's FieldPainter, FieldClock and MessagePainter), moving alike: the lift and fill on the look's curve (spring with its motion-bounce, else ease-out), the dot scale-in, the spinner after 300 ms, the failure shake. Reduced motion comes from the look on both sides (motion unset or \"none\"); the lab also honours its Reduced motion switch and the page's prefers-reduced-motion, which scootlock cannot see until scoot has a global reduced-motion setting. The lab tweens with CSS transitions every display frame; scootlock draws a moving field at most every 16 ms, the spinner at its 30 steps a second, and a frame the compositor holds back is drawn at the next frame callback, so a tween can land a frame later. scootlock shows no first-focus layout hint (it knows the layout's short name only). With no font at all scootlock draws a plain, settled field (its capsule, ring and dots, no text); the lab always has its web font.",
} satisfies LabApproximation
