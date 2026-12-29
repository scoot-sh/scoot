import type { GapEffect } from "../types"

export default {
  id: "auth-power-actions",
  title: "Auth: the power row's cross-fade",
  description:
    "The row and its inline confirm are native: scootui's PowerActions holds the state (Suspend, Restart and Shut down each arm the confirm with Cancel focused, ignore the action for 400 ms, revert after 10 s with no input, close on Cancel, Escape, a Tab out or the action withdrawn, never act on their own, and leave focus on the button that opened it) and PowerPainter draws it (the three icon buttons 12 px apart from the corner, the lead slot before them, the capsule with the question, a bare Cancel and the danger action, the ring on the confirm's focused button). The greeter's refused-call line under the row is native too (scootgreet's screen/power/row.rs: 13 px, right-aligned, at most 400 px and two lines); natively its line box is the font's ascent to descent where the lab's is the browser's normal line height, so while a refusal shows the native row stands about 3 px lower. Where the wallpaper hides that line it stands on a plate of the look's background, as strong as the words need, and controls that need it are more solid (in the look's background where its surface is not enough), in both; the lab judges a fixed part of the corner, natively each its own place, so a step of 13/255 can differ. Still lab-only: the 150 ms cross-fade between the row and the confirm (native swaps at once); a key that would type, pressed on the row or the confirm while the field takes no typing (PAM checking, a finger waited for, a lockout, greetd gone): natively it takes focus back to the closed field and closes an open confirm, dropping the text, where the lab's off field cannot hold focus and the key goes nowhere; and where a Tab past either end of the confirm lands: natively on the power button after or before the one that armed it (the chain's next stop, the row back in place), in the lab on the next control after or before the power group; and on an output narrower than the refusal line's 400 px and the two insets, natively the line is no wider than the output leaves (the row's surface must not reach past the window), where the lab keeps 400 px.",
  cost: "free",
  cheaperPath: "The swap is one damage rect (PowerPainter::damage); a cross-fade would be a few repaints of it over 150 ms.",
  tokens: [],
  surfaces: ["greeter"],
  rendered: true,
} satisfies GapEffect
