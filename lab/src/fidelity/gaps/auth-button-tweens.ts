import type { GapEffect } from "../types"

export default {
  id: "auth-button-tweens",
  title: "Auth: button tweens, the hover tooltip and group opacity",
  description:
    "scootui's ButtonPainter and IconButtonPainter draw the text and icon buttons (every kind and state, busy's bounded spinner, the keyboard-focus label under an icon button) and FocusRing the two-tone ring. Still lab-only: the 80 ms fill fade between rest, hover and pressed and the icon glyph's 80 ms scale to 96 % (native switches at once); the icon button's hover tooltip (the browser's title; the keyboard-focus label is native); and group opacity: a disabled control is 45 % as one layer in the lab, per layer natively (its label is foreground mixed 45 % over its own fill, and a disabled icon button's contact shadow stays full). A busy button's spinner line is rounded to whole device pixels natively, where the lab keeps its fraction (3.75 px against 4 px at 1x with text scale 1.25).",
  cost: "free",
  cheaperPath: "A tween is a few repaints of the control's damage rect (ButtonPainter::damage) over 80 ms; nothing while idle.",
  tokens: [],
  surfaces: ["lock", "greeter"],
  rendered: true,
} satisfies GapEffect
