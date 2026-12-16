import type { LabApproximation } from "../types"

export default {
  id: "keyboard-focus",
  what: "The lab's desktop mock takes keyboard focus where the native surfaces do not: scootbar and scootnotify ask for no keyboard (KeyboardInteractivity::None), so in the lab the bar's workspace and module buttons and the controls on a bar popup, a notification card and the center draw a 2 px outline in their own ink (the volume knob's in the accent), focus inside a notification card lifts it as the pointer would and focus inside the deck fans it, and the look picker's strip is a listbox that holds focus while it is open. The picker's accessibility roles are lab-only. scootlaunch and scootgreet do take the keyboard: the launcher's focus is its own accent field ring, and the greeter's focus ring is part of its design (the greeter gap). Nothing draws until a key moves focus there, so the unfocused mock is unchanged.",
} satisfies LabApproximation
