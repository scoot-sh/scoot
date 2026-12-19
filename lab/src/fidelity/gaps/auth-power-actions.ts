import type { GapEffect } from "../types"

export default {
  id: "auth-power-actions",
  title: "Auth: the power row's cross-fade",
  description:
    "The row and its inline confirm are native: scootui's PowerActions holds the state (Suspend at once; Restart and Shut down arm the confirm with Cancel focused, ignore the action for 400 ms, revert after 10 s with no input, close on Cancel, Escape, a Tab out or the action withdrawn, never act on their own, and leave focus on the button that opened it) and PowerPainter draws it (the three icon buttons 12 px apart from the corner, the lead slot before them, the capsule with the question, a bare Cancel and the danger action, the ring on the confirm's focused button). The greeter's refused-call line under the row is native too (scootgreet's screen/power/row.rs: 13 px, right-aligned, at most 360 px and two lines); natively its line box is the font's ascent to descent where the lab's is the browser's normal line height, so while a refusal shows the native row stands about 3 px lower. Still lab-only: the 150 ms cross-fade between the row and the confirm (native swaps at once); and where a Tab past either end of the confirm lands: natively on the power button after or before the one that armed it (the chain's next stop, the row back in place), in the lab on the next control after or before the power group.",
  cost: "free",
  cheaperPath: "The swap is one damage rect (PowerPainter::damage); a cross-fade would be a few repaints of it over 150 ms.",
  tokens: [],
  surfaces: ["greeter"],
  rendered: true,
} satisfies GapEffect
