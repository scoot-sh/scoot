// scootbar's built-in default (crates/scootbar/default-bar.toml): the bar a
// user gets with no bar.toml. Read from the file the binary embeds, so the
// lab cannot drift from it. A look layer's keys win over it natively (a
// look's colors, radius, opacity and font size), so those are left unset
// here and `builtIn` marks the rest as under the look.

import { desktopFromExamples, type DesktopConfig } from "./desktop"

const files = import.meta.glob("../../../crates/scootbar/default-bar.toml", { query: "?raw", import: "default", eager: true }) as Record<string, string>

/** The file's text, as scootbar embeds it. */
export const DEFAULT_BAR_SOURCE: string = Object.values(files)[0] ?? ""
const DEFAULT_BAR = DEFAULT_BAR_SOURCE

/** The built-in default bar, as the lab's desktop bar config. */
export function builtInBar(): DesktopConfig["bar"] {
  const bar = desktopFromExamples({ bar: DEFAULT_BAR }).bar
  return {
    ...bar,
    radius: undefined,
    popupRadius: undefined,
    opacity: undefined,
    fontSize: undefined,
    colors: undefined,
    builtIn: true,
  }
}
