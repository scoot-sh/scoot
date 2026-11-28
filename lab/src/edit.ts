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
import { hasOwn } from "./tokens/grammar"
import { LEAF_BY_PATH, appValueKind, getLeaf, isSafePath, setLeaf, type Look } from "./tokens/schema"
import { checkAppValue, checkKind } from "./tokens/validate"
import { validateSpec } from "./wallpaper/spec.ts"
import { DESKTOP_LEAVES, type DesktopConfig } from "./tokens/desktop"
import { clip } from "./clip"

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
  if (!t || typeof path !== "string" || !isSafePath(path)) return undefined
  if (path.startsWith("apps.")) {
    const [, app = "", ...rest] = path.split(".")
    const key = rest.join(".")
    const table = hasOwn(t.look.apps, app) ? t.look.apps[app]! : undefined
    return table && hasOwn(table, key) ? table[key] : undefined
  }
  if (path.startsWith("lab.")) {
    const key = path.slice(4)
    return LAB_LEAF_BY_KEY.has(key) && t.look.lab && hasOwn(t.look.lab, key) ? t.look.lab[key as keyof LabExt] : undefined
  }
  if (path.startsWith("desktop.")) return getLeaf(t.desktop as unknown as Look, path.slice(8))
  return getLeaf(t.look, path)
}

/** Set a token; returns an error message, or null when it took. */
export function setToken(path: string, raw: unknown, slot: Slot = "a"): string | null {
  const t = target(slot)
  if (!t) return "no look B: turn compare on first"
  if (typeof path !== "string" || !isSafePath(path)) return `${clip(path)}: not a token path`
  const { look } = t

  if (path.startsWith("apps.")) {
    const [, app = "", ...rest] = path.split(".")
    const key = rest.join(".")
    const kind = appValueKind(app, key)
    if (!kind) return `${clip(path)}: not a themable key (apps.${clip(app)} allowlist)`
    const value = coerce(kind.type, raw)
    if (value === undefined) {
      if (hasOwn(look.apps, app)) {
        delete look.apps[app]![key]
        if (!Object.keys(look.apps[app]!).length) delete look.apps[app]
      }
      return null
    }
    const bad = checkAppValue(app, key, value)
    if (bad) return `${clip(path)}: ${bad}`
    look.apps[app] = { ...(look.apps[app] ?? {}), [key]: value }
    return null
  }

  if (path.startsWith("lab.")) {
    const key = path.slice(4)
    const leaf = LAB_LEAF_BY_KEY.get(key)
    if (!leaf) return `${clip(path)}: unknown lab token`
    let value = coerce(leaf.kind, raw)
    if (leaf.kind === "scene" && value !== undefined) {
      // Store the normalized spec (defaults filled), so every reader agrees.
      const r = validateSpec(value)
      if (!r.spec) return `${clip(path)}: ${r.errors.slice(0, 5).join("; ")}`
      value = r.spec
    }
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
    const leaf = hasOwn(DESKTOP_LEAVES, sub) ? DESKTOP_LEAVES[sub]! : undefined
    if (!leaf) return `${clip(path)}: not a desktop setting`
    const value = coerce(leaf.kind.type, raw)
    if (value === undefined) {
      if (!leaf.optional) return `${clip(path)}: required, cannot be unset`
      setLeaf(t.desktop as unknown as Look, sub, sub === "terminalAlpha" || sub === "terminalFontPt" ? null : undefined)
      return null
    }
    const bad = checkKind(leaf.kind, value)
    if (bad) return `${clip(path)}: ${bad}`
    setLeaf(t.desktop as unknown as Look, sub, value)
    return null
  }

  const ansi = /^terminal\.colors\.(\d+)$/.exec(path)
  if (ansi) {
    const i = Number(ansi[1])
    if (i > 15) return `${clip(path)}: index must be 0 to 15`
    if (!isHex(raw)) return `${clip(path)}: must be exactly #rrggbb`
    const colors = [...(look.terminal?.colors ?? Array<string>(16).fill(look.palette.foreground ?? "#ffffff"))]
    colors[i] = raw
    look.terminal = { colors }
    return null
  }

  const leaf = LEAF_BY_PATH.get(path)
  if (!leaf) return `${clip(path)}: unknown token`
  const value = coerce(leaf.kind.type, raw)
  if (value === undefined) {
    if (leaf.required) return `${clip(path)}: required, cannot be unset`
    setLeaf(look, path, undefined)
    if (path.startsWith("wallpaper.") && look.wallpaper && !Object.keys(look.wallpaper).length) delete look.wallpaper
    return null
  }
  const bad = checkKind(leaf.kind, value)
  if (bad) return `${clip(path)}: ${bad}`
  // image and color are mutually exclusive: setting one clears the other.
  if (path === "wallpaper.image") setLeaf(look, "wallpaper.color", undefined)
  if (path === "wallpaper.color") setLeaf(look, "wallpaper.image", undefined)
  setLeaf(look, path, value)
  return null
}
