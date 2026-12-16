import type { GapEffect } from "../types"

export default {
  id: "auth-picker-motion",
  title: "Auth: the pickers' motion and the avatar row",
  description:
    "scootui's UserPicker and SessionPicker hold the state (typed or menu, the chosen user, type-ahead, Other… last, the session cycle and its popup, one popup open at a time, routed by AuthChain) and UserPickerPainter and SessionPickerPainter draw them: the user row with its avatar, cut name (over the revealed login line when it looks like another user's, as its menu row; whole where it fits, else the cut line that keeps where it differs from the other flagged logins; a list whose rows would still draw the same line is held back, and the picker shows the typed name) and chevron, the frosted menu of five rows with its 24 px fade masks and check, the session chip (hidden for one session, \"No sessions installed\" for none) and its popup up or down. Still lab-only: a popup's 160 ms open with its 4 px rise and its 100 ms close fade, and the chevron's 160 ms turn (native shows the end state at once); the avatar-row alternative for five or fewer users (native draws the row and menu only); and the menu's own backdrop blur (native relies on the greeter's baked backdrop under it). Left: names draw without the lab's -0.01 em letter spacing; whether a login line fits whole, and so whether two lines draw alike and the list falls back to the typed name, is measured with the browser's text metrics in the lab and scootui's glyph advances natively (UserPicker::prepare_login_lines), so near the edge one can draw whole where the other draws the cut line, or list where the other falls back (the lines and the fallbacks at one em a character are pinned by tests/fixtures/user-rows.json); natively a line is fitted to the narrowest room it draws in at the output's scale, which at fractional scales is the chosen menu row's (each of its pads, avatar, gaps and check rounds to device pixels on its own, so it can be a pixel or two under the closed row's), where the lab's logical CSS pixels give both rows the same room; the typed name natively is the password field's echo under a \"Username\" label, where the lab draws its own input; at most 32 sessions are kept natively.",
  cost: "cheap",
  cheaperPath: "The open and close are a few repaints of the popup's damage rect (UserPickerPainter::menu_damage, SessionPickerPainter::popup_damage) over 160 ms; nothing while idle.",
  tokens: [],
  surfaces: ["greeter"],
  rendered: true,
} satisfies GapEffect
