import type { GapEffect } from "../types"

export default {
  id: "auth-access-settings",
  title: "Auth: reduced motion, high contrast, text scale",
  description:
    "Reduced motion (the setting, prefers-reduced-motion, or the lab switch): opacity and color only within 120 ms, no lift, dot scale, shake or spinner. High contrast: 3 px rings, 30 % hairlines, no glow, dim as foreground. Text scale 1.0 to 2.0 multiplies every size and falls back to the centered layout past 1.5. Native scootui's password field, message line, clock, buttons, icon buttons and ring take all three as inputs (reduced_motion, high_contrast, and the text scale folded into their scale). scootgreet reads text-scale (1 to 2) and high-contrast from greet.toml, and steps the text scale down where the card would not fit; the lab draws the native login screen at 1 and without high contrast. Still lab-only: those two settings on the lock screen, a reduced-motion setting apart from the look's motion on the login screen (scootlock follows scoot's [accessibility] reduce-motion; before a session there is no scoot config to follow), the 120 ms opacity fades reduced motion keeps on the buttons and icon buttons (native switches them at once; the password field's FieldClock and the MessageLine keep their fades within 120 ms), and the centered-layout fallback past 1.5 (the screens' layout is lab-only).",
  cost: "free",
  tokens: [],
  surfaces: ["lock", "greeter"],
  rendered: true,
} satisfies GapEffect
