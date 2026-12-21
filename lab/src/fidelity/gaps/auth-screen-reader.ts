import type { GapEffect } from "../types"

export default {
  id: "auth-screen-reader",
  title: "Auth: screen-reader names",
  description:
    "The lab's auth widgets carry the names and roles a screen reader says: the region \"Login\", the user row a combobox named for the person (\"User Alice Liddell\") with its listbox \"Users\", the session chip \"Session scoot\" with its listbox \"Sessions\", each power button by its action and its confirm by its question, and the field by its prompt, so a browser's screen reader tells where focus is and what each control does. scootgreet tells a screen reader the same over AT-SPI (scoot_dbus::atspi, fed by crates/scootgreet/src/screen/a11y.rs): the same names, focus where the chain has it, the message row's lines and Caps Lock spoken as announcements, the username field's text as typed and the password field's only as one ● per character (its length, as GTK's password field and a browser's password input tell it), with each key handed to the screen reader so it echoes it, the password's as a ●. What differs: (1) scootlock exposes nothing yet, so on the lock screen a screen reader says nothing and only the drawn focus ring shows where focus is; (2) natively the power buttons sit straight under the window, with no \"Power\" group around them, and the confirm is an AT-SPI dialog, not an alertdialog; (3) natively the card's title is a heading and the message row a status bar, where the lab's are plain text and role=alert; (4) Super+Alt+S, which starts and stops the screen reader at the login screen, does nothing in the lab, whose screen reader is the browser's. The keyboard itself matches (the same stops, in the same order, the same keys).",
  cost: "cheap",
  cheaperPath: "The names change only on a focus move or a pick: natively the table is rebuilt after a turn only while the registry says a screen reader listens for events (and for the one turn after anything asks with none listening, to answer it), a turn that changed nothing says nothing, and with no screen reader running a turn costs one check.",
  tokens: [],
  surfaces: ["lock", "greeter"],
  rendered: true,
} satisfies GapEffect
