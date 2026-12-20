import type { GapEffect } from "../types"

export default {
  id: "auth-screen-reader",
  title: "Auth: screen-reader names",
  description:
    "The lab's auth widgets carry the names and roles a screen reader says: the user row is a combobox named for the person (\"User Alice Liddell\") with its listbox \"Users\", the session chip \"Session scoot\" with its listbox \"Sessions\", each power button by its action and its confirm by its question, and the field by its prompt, so a browser's screen reader tells where focus is and what each control does. Natively neither scootgreet nor scootlock exposes an accessibility tree: Wayland has no standard protocol for one and scoot runs no AT-SPI bridge, so on the login and lock screens a screen reader says nothing, and only the drawn focus ring shows where focus is. The keyboard itself matches (the same stops, in the same order, the same keys). Natively this needs an AT-SPI provider (an AccessKit adapter, or a small D-Bus service of the screen's own) fed the names the kit already knows (each AuthChain stop and its kind, the pickers' current entries, PowerActions' confirm), on a bus a screen reader can reach before anyone has logged in.",
  cost: "cheap",
  cheaperPath: "The names change only on a focus move or a pick: an accessibility tree would be updated then, never per frame.",
  tokens: [],
  surfaces: ["lock", "greeter"],
  rendered: true,
} satisfies GapEffect
