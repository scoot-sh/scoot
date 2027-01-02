// What is in a window: the mocked app, for the window itself and for its small
// picture on the switcher's cards.

import type { Component } from "vue"
import type { WindowModel } from "../state"
import { mix, rgba } from "../tokens/color"
import type { Theme } from "./theme"
import Browser from "./clients/Browser.vue"
import Btop from "./clients/Btop.vue"
import Chat from "./clients/Chat.vue"
import Editor from "./clients/Editor.vue"
import Files from "./clients/Files.vue"
import Music from "./clients/Music.vue"
import Settings from "./clients/Settings.vue"
import Terminal from "./clients/Terminal.vue"

/** The app that window shows. */
export function clientOf(kind: WindowModel["kind"]): Component {
  switch (kind) {
    case "editor":
      return Editor
    case "browser":
      return Browser
    case "btop":
      return Btop
    case "files":
      return Files
    case "music":
      return Music
    case "chat":
      return Chat
    case "settings":
      return Settings
    default:
      return Terminal
  }
}

/** App panels (GTK headerbars, sidebars, content) as the client paints them: opaque natively, translucent (`glass`, their alpha) under window glass. */
export function appVars(th: Theme, glass: number | null): Record<string, string> {
  const p = th.r.palette
  const panel = mix(p.surface, p.foreground, th.r.polarity === "light" ? 8 : 10)
  return {
    "--app-bg": rgba(p.background, glass ?? 1),
    "--app-panel": rgba(panel, glass === null ? 1 : Math.max(0.3, glass - 0.08)),
  }
}
