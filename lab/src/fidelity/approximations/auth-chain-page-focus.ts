import type { LabApproximation } from "../types"

export default {
  id: "auth-chain-page-focus",
  what: "The auth kit's focus chain (scene/auth/chain.ts) is scootui's AuthChain over the DOM, and parks alike: when the focused button goes off, focus is held for it, every key but Tab goes nowhere, and it comes back to the button if the button does. The lab's screens sit in a page, so focus can leave them (a click outside); that forgets the park and puts the screen back as it was, so focus comes back only where the user clicks or tabs. The browser window losing focus (another app, DevTools) is not focus leaving the screen, and the park stays. Natively the lock and greeter hold the keyboard and a park lasts until the button comes back, a Tab or the pointer. While parked, the lab's screen is a group named for the button (\"Restart, unavailable\") for screen readers; scootui has no accessibility tree. A printable key the field cannot take (the field off, or the greeter before a user is chosen) goes nowhere on both sides; in the lab it never reaches the lab's own shortcuts.",
} satisfies LabApproximation
