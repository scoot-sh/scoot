// What each scootbar module shows, as data the bar view renders: icon,
// text, state class and whether it has a binding (so it takes the hover
// color). Values are fixed sample readings so screenshots compare; the
// clock follows `state.clock` (or the real time when that is null).

import type { PopupKind } from "../../state"
import type { BarLook } from "../../tokens/resolve"
import { DEFAULT_GLYPHS, volumeIcon } from "../icons"
import { appColor } from "../../tokens/app-color"
import type { Activity } from "../activities"

export type ModClass = "normal" | "warn" | "urgent" | "muted"

export interface ModView {
  id: string
  kind: "std" | "ws" | "tray" | "minimap" | "bell" | "agent" | "activities"
  /** The bell's badge: the unread count, absent at 0. */
  badge?: number
  /** The bell's badge class: urgent while a counted notification is critical. */
  badgeUrgent?: boolean
  icon?: string | null
  text?: string
  cls: ModClass
  binding: boolean
  popup?: PopupKind
  maxWidth?: number
  label: string
  /** The window title's app-color dot (scootbar's `app-dot`): its fill. */
  dot?: string
  /** What goes on, for the rings. */
  activities?: Activity[]
}

export const ALL_MODULES = {
  left: ["workspaces", "minimap", "window-title", "media"],
  center: ["clock", "activities"],
  right: ["agent", "tray", "notifications", "looks", "microphone", "volume", "brightness", "bluetooth", "network", "battery", "power"],
}

/** Pick a level glyph from a `|`-joined list (empty → full). */
function level(list: string | undefined, fallback: string[], pct: number): string {
  const glyphs = list ? list.split("|") : fallback
  const i = Math.min(glyphs.length - 1, Math.max(0, Math.round((pct / 100) * (glyphs.length - 1))))
  return glyphs[i] ?? ""
}

export interface Sample {
  title: string | null
  /** The focused window's app id, for the title's app-color dot. */
  app: string | null
  clock: string
  look: string
  volume: number
  showAll: boolean
  /** The bell module's state: the unread count and do-not-disturb. */
  unread: number
  dnd: boolean
  /** What an agent at work says it does; null while none is. */
  agent: string | null
  /** The work that notifications tell the progress of. */
  activities: Activity[]
}

export function moduleView(id: string, bar: BarLook, s: Sample, networkText: boolean): ModView | null {
  // A module's `icon-path` is drawn in every state (in place of its glyphs).
  const icon = (key: string) => bar.icons[`${key.split(".")[0]}.icon-path`] ?? bar.icons[key]
  const all = s.showAll
  switch (id) {
    case "workspaces":
      return { id, kind: "ws", cls: "normal", binding: true, label: "Workspaces" }
    case "minimap":
      return { id, kind: "minimap", cls: "normal", binding: true, label: "Column minimap" }
    case "window-title": {
      if (!s.title) return null
      const glyph = icon("window-title.icon") ?? (all ? DEFAULT_GLYPHS.title : null)
      // scootbar's app dot: before the title, in the app's color, where no icon is set (`app-dot = false` drops it).
      const dot = bar.titleDot && !glyph && s.app ? appColor(s.app, bar.colors.background, bar.colors.foreground)?.fill : undefined
      return { id, kind: "std", icon: glyph, dot, text: s.title, cls: "normal", binding: false, maxWidth: bar.titleMaxWidth, label: "Window title" }
    }
    case "clock":
      return { id, kind: "std", icon: icon("clock.icon") ?? (all ? DEFAULT_GLYPHS.clock : null), text: s.clock, cls: "normal", binding: false, label: "Clock" }
    case "load":
      return { id, kind: "std", icon: icon("exec.load.icon") ?? DEFAULT_GLYPHS.load, text: "0.43", cls: "normal", binding: false, label: "Load" }
    case "cpu":
      return { id, kind: "std", icon: icon("exec.cpu.icon") ?? DEFAULT_GLYPHS.cpu, text: "14%", cls: "normal", binding: false, label: "CPU" }
    case "network":
      return {
        id,
        kind: "std",
        icon: level(icon("network.icon-wifi") ?? icon("network.icon"), DEFAULT_GLYPHS.wifi, 100),
        text: networkText ? "HomeNet" : undefined,
        cls: "normal",
        binding: true,
        popup: all ? "network" : undefined,
        label: "Network",
      }
    case "volume":
      return { id, kind: "std", icon: icon("volume.icon") ?? volumeIcon(false, s.volume), text: `${s.volume}%`, cls: "normal", binding: true, popup: "volume", label: "Volume" }
    case "microphone":
      return { id, kind: "std", icon: icon("microphone.icon") ?? DEFAULT_GLYPHS.mic, text: "muted", cls: "muted", binding: true, label: "Microphone" }
    case "brightness":
      return { id, kind: "std", icon: level(icon("brightness.icon"), DEFAULT_GLYPHS.brightness, 21), text: "21%", cls: "normal", binding: true, label: "Brightness" }
    case "battery":
      return { id, kind: "std", icon: level(icon("battery.icon"), DEFAULT_GLYPHS.battery, 80), text: "80%", cls: "normal", binding: false, popup: undefined, label: "Battery" }
    case "bluetooth":
      // `connected-only` (the built-in default): the sample adapter is on
      // with nothing connected, so the module takes no space.
      if (bar.bluetoothConnectedOnly) return null
      return { id, kind: "std", icon: icon("bluetooth.icon-on") ?? DEFAULT_GLYPHS.bluetoothOn, text: "on", cls: "normal", binding: true, label: "Bluetooth" }
    case "media":
      return { id, kind: "std", icon: icon("media.icon") ?? "media:pause", text: "Khruangbin - Maria También", cls: "normal", binding: true, maxWidth: 320, label: "Media" }
    case "tray":
      return { id, kind: "tray", cls: "normal", binding: true, popup: "tray", label: "Tray" }
    case "notifications":
      // scootbar's bell module ([bell.notifications]): the bell with an
      // unread badge (none at 0), the crescent while do-not-disturb is on.
      return {
        id,
        kind: "bell",
        icon: s.dnd ? "bell:quiet" : "bell",
        badge: s.unread > 0 ? s.unread : undefined,
        cls: s.dnd ? "muted" : "normal",
        binding: true,
        label: "Notifications",
      }
    case "agent":
      // scootbar's agent module: a chip while an agent is at work, else no space.
      if (s.agent === null) return null
      return { id, kind: "agent", text: s.agent ? `Agent · ${s.agent}` : "Agent", cls: "normal", binding: false, maxWidth: 280, label: "Agent" }
    case "activities":
      // scootbar's activities module: a ring for each, else no space.
      if (s.activities.length === 0) return null
      return { id, kind: "activities", text: s.activities.map((a) => `${a.app} ${a.value}%`).join(" · "), activities: s.activities, cls: "normal", binding: true, label: "Activities" }
    case "looks":
      return { id, kind: "std", icon: DEFAULT_GLYPHS.looks, text: s.look, cls: "normal", binding: true, popup: "looks", label: "Looks" }
    case "power":
      return { id, kind: "std", icon: icon("power.icon") ?? "power", cls: "normal", binding: true, popup: "power", label: "Power" }
    case "terminal":
      return { id, kind: "std", icon: icon("button.terminal.icon") ?? DEFAULT_GLYPHS.terminal, cls: "normal", binding: true, label: "Terminal" }
    case "browser":
      return { id, kind: "std", icon: icon("button.browser.icon") ?? DEFAULT_GLYPHS.browser, cls: "normal", binding: true, label: "Browser" }
    default: {
      const g = icon(`button.${id}.icon`) ?? icon(`exec.${id}.icon`) ?? icon(`push.${id}.icon`)
      return { id, kind: "std", icon: g ?? null, text: g ? undefined : id, cls: "normal", binding: true, label: id }
    }
  }
}
