// Setting a token by dotted path, validated with the same rules as import.
// Paths:
//   palette.accent, fonts.size, shape.radius, ...   look leaves
//   terminal.colors.3                               one ANSI color
//   apps.scootbar.bar.padding                       apps.<app>.<key>
//   lab.hairline                                    proposed tokens
//   desktop.layout.gap, desktop.bar.height          user config
// `undefined` unsets (back to the fallback).

import { state } from "./state"
import { isHex } from "./tokens/color"
import { LAB_LEAF_BY_KEY, validateLab, type LabExt } from "./tokens/lab-ext"
import { APP_ALLOWLIST, LEAF_BY_PATH, getLeaf, setLeaf, type Look } from "./tokens/schema"
import { checkKind } from "./tokens/validate"
import type { DesktopConfig } from "./tokens/desktop"

export type Slot = "a" | "b"

function target(slot: Slot): { look: Look; desktop: DesktopConfig } | null {
  if (slot === "a") return { look: state.look, desktop: state.desktop }
  return state.compare ? { look: state.compare.look, desktop: state.compare.desktop } : null
}

/** Coerce agent/console input ("14", "true") to the leaf's type. */
function coerce(kindType: string, value: unknown): unknown {
  if (value === undefined || value === null || value === "") return undefined
  if ((kindType === "int" || kindType === "float" || kindType === "alpha") && typeof value === "string" && value.trim() !== "" && !Number.isNaN(Number(value)))
    return Number(value)
  if (kindType === "bool" && typeof value === "string") return value === "true" ? true : value === "false" ? false : value
  return value
}

export function getToken(path: string, slot: Slot = "a"): unknown {
  const t = target(slot)
  if (!t) return undefined
  if (path.startsWith("apps.")) {
    const [, app, ...rest] = path.split(".")
    return t.look.apps[app ?? ""]?.[rest.join(".")]
  }
  if (path.startsWith("lab.")) return t.look.lab?.[path.slice(4) as keyof LabExt]
  if (path.startsWith("desktop.")) return getLeaf(t.desktop as unknown as Look, path.slice(8))
  return getLeaf(t.look, path)
}

/** Set a token; returns an error message, or null when it took. */
export function setToken(path: string, raw: unknown, slot: Slot = "a"): string | null {
  const t = target(slot)
  if (!t) return "no look B: turn compare on first"
  const { look } = t

  if (path.startsWith("apps.")) {
    const [, app = "", ...rest] = path.split(".")
    const key = rest.join(".")
    const kind = APP_ALLOWLIST[app]?.[key]
    if (!kind) return `${path}: not a themable key (apps.${app} allowlist)`
    const value = coerce(kind.type, raw)
    if (value === undefined) {
      if (look.apps[app]) {
        delete look.apps[app]![key]
        if (!Object.keys(look.apps[app]!).length) delete look.apps[app]
      }
      return null
    }
    const bad = checkKind(kind, value)
    if (bad) return `${path}: ${bad}`
    look.apps[app] = { ...(look.apps[app] ?? {}), [key]: value }
    return null
  }

  if (path.startsWith("lab.")) {
    const key = path.slice(4)
    const leaf = LAB_LEAF_BY_KEY.get(key)
    if (!leaf) return `${path}: unknown lab token`
    const value = coerce(leaf.kind, raw)
    const next: LabExt = { ...(look.lab ?? {}) }
    if (value === undefined) delete next[key as keyof LabExt]
    else (next as Record<string, unknown>)[key] = value
    const errors = validateLab(next).filter((e) => e.startsWith(`${path}:`))
    if (errors.length) return errors[0]!
    look.lab = Object.keys(next).length ? next : undefined
    return null
  }

  if (path.startsWith("desktop.")) {
    const sub = path.slice(8)
    const current = getLeaf(t.desktop as unknown as Look, sub)
    let value = raw
    if (typeof current === "number" && typeof raw === "string") value = Number(raw)
    if (typeof current === "number" && (typeof value !== "number" || Number.isNaN(value))) return `${path}: must be a number`
    setLeaf(t.desktop as unknown as Look, sub, value)
    return null
  }

  const ansi = /^terminal\.colors\.(\d+)$/.exec(path)
  if (ansi) {
    const i = Number(ansi[1])
    if (i > 15) return `${path}: index must be 0 to 15`
    if (!isHex(raw)) return `${path}: must be exactly #rrggbb`
    const colors = [...(look.terminal?.colors ?? Array<string>(16).fill(look.palette.foreground ?? "#ffffff"))]
    colors[i] = raw
    look.terminal = { colors }
    return null
  }

  const leaf = LEAF_BY_PATH.get(path)
  if (!leaf) return `${path}: unknown token`
  const value = coerce(leaf.kind.type, raw)
  if (value === undefined) {
    if (leaf.required) return `${path}: required, cannot be unset`
    setLeaf(look, path, undefined)
    if (path.startsWith("wallpaper.") && look.wallpaper && !Object.keys(look.wallpaper).length) delete look.wallpaper
    return null
  }
  const bad = checkKind(leaf.kind, value)
  if (bad) return `${path}: ${bad}`
  // image and color are mutually exclusive: setting one clears the other.
  if (path === "wallpaper.image") setLeaf(look, "wallpaper.color", undefined)
  if (path === "wallpaper.color") setLeaf(look, "wallpaper.image", undefined)
  setLeaf(look, path, value)
  return null
}
