import type { GapEffect } from "../types"

export default {
  id: "greeter",
  title: "Login greeter: lists, power and the other directions",
  description:
    "scootgreet's login screen ships as the lock screen's card (crates/scootgreet/src/screen/): the date, the clock, and one field that asks for the username and then whatever PAM asks, over the wallpaper in /etc/scoot/greet.toml blurred and scrimmed as the lock's. Scoot-native mode draws exactly that (src/scene/greet/login.ts through scene/lock/LockScreen.vue). Lab mode draws the fuller design, and this entry names what of it does not ship: (1) the user list, the picked user's avatar and full name, and Other…: the username is always typed, so the avatar is the typed name's initial; (2) the session chip and its menu: the session is greet.toml's `session`; (3) the power row with its inline confirm; (4) two fields at once: the typed name stays in a closed field above the password in the lab, where natively the one field is asked again and the name moves to the card's title; (5) the finished steps of a conversation (a checked \"Password\" row before a one-time code); (6) the hero direction by choice, and the card and column directions (natively hero draws only where the wallpaper's subject is centered or the output is narrow); (7) the sharp wallpaper under a lighter scrim: natively it is the lock's blurred picture, scrimmed until the text reads; (8) the form's place: the lab centers the column, the native one starts at 46 % of the height as the lock's. The widgets' own differences have their own entries (gap:auth-password-field, gap:auth-focus-ring, gap:auth-button-tweens, gap:auth-avatar, gap:auth-picker-motion, gap:auth-power-actions, gap:auth-backdrop, gap:auth-access-settings). Both screens share the rest: scootgreet's own uniform wait after every refusal, worded the same whatever the cause and ending in \"You can try again now.\"; PAM's text through the kit's one sanitizer (scene/auth/text.ts boundText, the twin of scootui::bound_text), at most the newest 4 messages; no password drawn but as dots, and none while it is checked.",
  cost: "cheap",
  cheaperPath: "The lists and the power row are scootui's existing painters; what is missing is their place in the card and greetd's side of each. The backdrop is already baked once per output size.",
  tokens: [],
  surfaces: ["greeter"],
  rendered: true,
} satisfies GapEffect
