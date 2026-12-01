// The greeter's glyphs on the 24 by 24 viewbox, fill only (scootui's path
// rasterizer draws fills). Power, restart, sleep and lock are the Material
// Design Icons paths the bar already uses (../mdi.ts, Apache-2.0); the rest
// are drawn here.
import { MDI } from "../mdi"

const mdi = (cp: string) => MDI[cp]?.d ?? ""

export const PATH = {
  power: mdi("F0425"),
  restart: mdi("F0709"),
  sleep: mdi("F0904"),
  lock: mdi("F0341"),
  /** A right arrow: submit. */
  arrow: "M4 11h12.2l-5.6-5.6L12 4l8 8-8 8-1.4-1.4 5.6-5.6H4z",
  /** A check: a finished prompt. */
  check: "M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z",
  /** Up arrow on a key: Caps Lock. */
  caps: "M12 5 4 13h5v5h6v-5h5zM9 20h6v2H9z",
  /** A circled i: a PAM info message. */
  info: "M11 7h2v2h-2zm0 4h2v6h-2zm1-9a10 10 0 1 0 0 20 10 10 0 0 0 0-20m0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16",
  /** A circled !: an error. */
  alert: "M11 15h2v2h-2zm0-8h2v6h-2zm1-5a10 10 0 1 0 0 20 10 10 0 0 0 0-20m0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16",
  /** A chevron down: a picker. */
  chevron: "M7.4 8.6 12 13.2l4.6-4.6L18 10l-6 6-6-6z",
  /** A keyboard: the layout chip. */
  keyboard:
    "M20 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2m-9 3h2v2h-2zm0 3h2v2h-2zM8 8h2v2H8zm0 3h2v2H8zm-1 2H5v-2h2zm0-3H5V8h2zm9 7H8v-2h8zm0-4h-2v-2h2zm0-3h-2V8h2zm3 3h-2v-2h2zm0-3h-2V8h2z",
  /** A monitor: the session chip. */
  session: "M21 16H3V4h18m0-2H3a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h7v2H8v2h8v-2h-2v-2h7a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2",
} as const
