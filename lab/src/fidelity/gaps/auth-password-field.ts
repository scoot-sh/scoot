import type { GapEffect } from "../types"

export default {
  id: "auth-password-field",
  title: "Auth: secure password field",
  description:
    "scootui's FieldPainter draws the capsule, the rest and active fills, the hairline, the crisp ring (accent, urgent on a failure, dim while checking) with its halo, the contact shadow, circle dots with the overflow fade, the solid caret at the entry's caret, the spinner (stepped at 30 fps, static past 10 s), the shake, the lock, failure and ⇪ glyphs, the semibold layout chip, an echoed visible prompt, the prompt label above the field and the row under it (\"Caps Lock is on\" and the 4 s first-focus layout hint), with the tweens between states (the 200 ms reveal on the look's curve, the 150 ms return, the ring's fade and color, the placeholder's fade, the 90 ms dot scale-in, ⇪'s 120 ms fade-out, the disabled dim) on the caller's clock through FieldClock. Left: ⇪ gives way at once when another glyph takes the slot (the lab fades it out beside the new glyph for 120 ms); a row line wider than the field ends in an ellipsis (the lab wraps it onto a second line); a tween reversed mid-way runs its full length from where it was (CSS shortens it); an echo longer than 256 bytes shows its newest end natively (the lab cuts it to its start with an ellipsis); the placeholder and the row draw without the lab's -0.005 em and -0.003 em letter spacing; and the spinner's 3 px stroke (times the text scale, as the glyphs' strokes are in both) rounds to whole device pixels natively. Both, not a difference: an echo wider than the field keeps its newest end in view, so a caret moved into the start that scrolled out is not shown (neither scrolls to it).",
  cost: "cheap",
  cheaperPath:
    "FieldClock::observe returns each frame's damage from what changed: the end dot and the caret's two places for one key, the interior for a paste, Ctrl+U, a selection or an echo edit, the newest dots while they scale, the trailing slot for a spinner step or ⇪'s fade, the row or the label when only they change, and the field with its ring, shadow, lift, shake, label and row for a state change or a frame of the reveal. It wakes the caller only while something moves (the spinner's next step, the hint's end); nothing at idle. Each paint still redraws the whole field, ~0.25 ms at 1x and ~0.9 ms at 2x.",
  tokens: [],
  surfaces: ["lock", "greeter"],
  rendered: true,
} satisfies GapEffect
