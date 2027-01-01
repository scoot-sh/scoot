// The user's own config files around a look: scoot.toml [layout] and
// [animation], scootbar's bar.toml geometry and layout, foot's alpha,
// scootlaunch's launch.toml (width_em, rows) and scootnotify's notify.toml
// (width_px, border_px, margin_px). None
// of these are look tokens (scoot-look never writes bar geometry, gaps or
// modules), but the preview screenshots depend on them, so each preset
// carries the example desktop from docs/examples/<look>/. Colors in those
// example files are ignored on purpose: they restate the look, and the lab
// must show the look's palette as you edit it.

import { parse } from "smol-toml"
import { GAP } from "./surface"
import type { LeafKind } from "./schema"

/** scootbar's `bar.shape` values (scoot-look BAR_SHAPES). */
export const BAR_SHAPES = ["span", "islands", "island"] as const
export type BarShape = (typeof BAR_SHAPES)[number]
/** scootbar's `bar.chrome` values (scoot-look BAR_CHROMES). */
export const BAR_CHROMES = ["none", "chips", "separators"] as const
export type BarChrome = (typeof BAR_CHROMES)[number]
/** scootbar's `workspaces.pill-shape` values (scoot-look PILL_SHAPES). */
export const PILL_SHAPES = ["square", "rect", "pill", "circle", "underline"] as const
export type PillShape = (typeof PILL_SHAPES)[number]

export interface DesktopConfig {
  layout: {
    gap: number
    columnWidths: number[]
    defaultColumn: number
  }
  animation: { enabled: boolean; durationMs: number; easing: "ease-out" | "linear" | "spring" }
  /**
   * scoot's `[accessibility]`: `reduce-transparency` makes every frosted or translucent floating surface opaque,
   * `reduce-motion` puts everything at its end state at once, whatever the look's motion.
   */
  accessibility: { reduceTransparency: boolean; reduceMotion: boolean }
  /** foot.ini `alpha` (the user's terminal file wins over opacity.terminal). */
  terminalAlpha: number | null
  terminalPad: [number, number]
  /** foot.ini `font=...:size=` in points (foot renders pt at 96 dpi). */
  terminalFontPt: number | null
  bar: {
    edge: "top" | "bottom"
    height: number
    margin: [number, number, number, number]
    /** `margin = "gap"`: the margin is the layout gap on every side (scootbar `Config::follow_gap`); `margin` then holds what it resolved to. */
    marginGap: boolean
    radius?: number
    popupRadius?: number
    opacity?: number
    fontSize?: number
    /** `[bar] font-weight`, 100..900. */
    fontWeight?: number
    padding?: number
    spacing?: number
    separator?: number
    /** `bar.shape`: one fill, a capsule per section, or one centered capsule. */
    shape?: BarShape
    /** `bar.chrome`: nothing, a chip under each module, or hairline separators. */
    chrome?: BarChrome
    colors?: Partial<Record<"background" | "foreground" | "accent" | "hover" | "dim" | "urgent", string>>
    ws: {
      pillShape?: PillShape
      pillInset?: number
      itemGap?: number
      margin?: number
      disc?: boolean
      display?: "numbers" | "dots"
      inactiveColor?: string
    }
    titleMaxWidth: number
    /** network `show-text` (false in the shipped examples: icon only). */
    networkText: boolean
    /** bluetooth `connected-only`: shown only while a device is connected. */
    bluetoothConnectedOnly: boolean
    /** window-title `app-dot`: unset is on, as scootbar's default. */
    titleDot?: boolean
    /** minimap `app-colors`: unset leaves the look's key (scootbar's default, on). */
    minimapAppColors?: boolean
    /**
     * Every module table of the bar.toml as written (`[network]`,
     * `[bell.notifications]`, `[media] max-width`, ...), so look.nix carries
     * the keys the lab does not model; the modelled keys are written over them.
     */
    tables?: Record<string, unknown>
    /** scootbar's built-in default (no bar.toml): a look's keys win over it. */
    builtIn?: boolean
    left: string[]
    center: string[]
    right: string[]
    icons: Record<string, string>
  }
  launcher: { widthEm: number; rows: number }
  /** `marginGap`: notify.toml sets no `margin_px`, so the stack follows the layout gap (scootnotify `Config::margin`); `marginPx` then holds what it resolved to. */
  notify: { widthPx: number; borderPx: number; marginPx: number; marginGap: boolean }
}

/** scootui / scootbar / scoot-core defaults with the bare bar layout. */
export function defaultDesktop(): DesktopConfig {
  return {
    layout: { gap: GAP, columnWidths: [1 / 3, 1 / 2, 2 / 3], defaultColumn: 1 },
    animation: { enabled: false, durationMs: 150, easing: "ease-out" },
    accessibility: { reduceTransparency: false, reduceMotion: false },
    terminalAlpha: null,
    terminalPad: [2, 2],
    terminalFontPt: null,
    bar: {
      edge: "top",
      height: 28,
      margin: [0, 0, 0, 0],
      marginGap: false,
      ws: {},
      titleMaxWidth: 480,
      networkText: true,
      bluetoothConnectedOnly: false,
      left: [],
      center: ["clock"],
      right: [],
      icons: {},
    },
    launcher: { widthEm: 40, rows: 10 },
    notify: { widthPx: 360, borderPx: 2, marginPx: GAP, marginGap: true },
  }
}

/**
 * The desktop with every gap-following margin resolved from `layout.gap`,
 * as the apps resolve them at start-up and on reload: the bar's
 * `margin = "gap"` on every side (scootbar), an unset `margin_px` (scootnotify,
 * capped at 128 like its own). What the scene draws from.
 */
export function followGap(d: DesktopConfig): DesktopConfig {
  const gap = Math.max(0, d.layout.gap)
  if (!d.bar.marginGap && !d.notify.marginGap) return d
  return {
    ...d,
    bar: d.bar.marginGap ? { ...d.bar, margin: [gap, gap, gap, gap] } : d.bar,
    notify: d.notify.marginGap ? { ...d.notify, marginPx: Math.min(gap, 128) } : d.notify,
  }
}

/**
 * CSS-order margin, as scootbar reads `bar.margin` (scootui `Margin::parse`):
 * one whole number, or a string of one to four whole numbers separated by
 * commas with no spaces. Anything else throws, so a desktop file the real
 * bar would refuse is reported instead of drawn. `"gap"` is read by
 * `desktopFromExamples` before this.
 */
export function parseMargin(v: unknown): [number, number, number, number] {
  if (typeof v === "number" && Number.isInteger(v) && v >= 0 && v <= 1024) return [v, v, v, v]
  if (typeof v !== "string" || !/^\d+(,\d+){0,3}$/.test(v))
    throw new Error(`bar.margin ${JSON.stringify(v)}: one to four whole numbers separated by commas (no spaces), or one number`)
  const n = v.split(",").map(Number)
  if (n.some((x) => x > 1024)) throw new Error(`bar.margin ${JSON.stringify(v)}: each side is at most 1024`)
  const [a = 0, b = a, c = a, d = b] = n
  return [a, b, c, d]
}

type T = Record<string, unknown>
const tab = (v: unknown): T => (v && typeof v === "object" && !Array.isArray(v) ? (v as T) : {})
const n = (v: unknown) => (typeof v === "number" ? v : undefined)
/** `v` when it is one of `names`, else unset (scootbar refuses the file; the lab draws its default). */
const oneOf = <K extends string>(v: unknown, names: readonly K[]): K | undefined =>
  typeof v === "string" && (names as readonly string[]).includes(v) ? (v as K) : undefined
/** An integer config value inside scoot's accepted range, else undefined (scoot refuses the file). */
const clampInt = (v: unknown, lo: number, hi: number) =>
  typeof v === "number" && Number.isInteger(v) && v >= lo && v <= hi ? v : undefined

/** Build a desktop config from the example files of a look. */
export function desktopFromExamples(files: { scoot?: string; bar?: string; foot?: string; launch?: string; notify?: string }): DesktopConfig {
  const d = defaultDesktop()
  if (files.launch) {
    const l = parse(files.launch) as T
    d.launcher.widthEm = clampInt(l.width_em, 10, 200) ?? d.launcher.widthEm
    d.launcher.rows = clampInt(l.rows, 1, 64) ?? d.launcher.rows
  }
  if (files.notify) {
    const nt = parse(files.notify) as T
    d.notify.widthPx = clampInt(nt.width_px, 1, 4096) ?? d.notify.widthPx
    d.notify.borderPx = clampInt(nt.border_px, 0, 8) ?? d.notify.borderPx
    const margin = clampInt(nt.margin_px, 0, 128)
    if (margin !== undefined) {
      d.notify.marginPx = margin
      d.notify.marginGap = false
    }
  }
  if (files.scoot) {
    const s = parse(files.scoot) as T
    const layout = tab(s.layout)
    d.layout.gap = n(layout.gap) ?? d.layout.gap
    if (Array.isArray(layout.column_widths)) d.layout.columnWidths = layout.column_widths as number[]
    d.layout.defaultColumn = n(layout.default_column_width) ?? d.layout.defaultColumn
    const anim = tab(s.animation)
    if (typeof anim.enabled === "boolean") d.animation.enabled = anim.enabled
    d.animation.durationMs = n(anim.duration_ms) ?? d.animation.durationMs
    if (typeof anim.easing === "string") d.animation.easing = anim.easing as DesktopConfig["animation"]["easing"]
    const a11y = tab(s.accessibility)
    if (typeof a11y["reduce-transparency"] === "boolean") d.accessibility.reduceTransparency = a11y["reduce-transparency"]
    if (typeof a11y["reduce-motion"] === "boolean") d.accessibility.reduceMotion = a11y["reduce-motion"]
  }
  if (files.bar) {
    const b = parse(files.bar) as T
    const bar = tab(b.bar)
    const ws = tab(b.workspaces)
    d.bar.left = (b.left as string[]) ?? []
    d.bar.center = (b.center as string[]) ?? []
    d.bar.right = (b.right as string[]) ?? []
    if (bar.edge === "bottom") d.bar.edge = "bottom"
    d.bar.height = n(bar.height) ?? d.bar.height
    if (bar.margin === "gap") {
      d.bar.marginGap = true
      const g = d.layout.gap
      d.bar.margin = [g, g, g, g]
    } else if (bar.margin !== undefined) d.bar.margin = parseMargin(bar.margin)
    d.bar.radius = n(bar.radius)
    d.bar.popupRadius = n(bar["popup-radius"])
    d.bar.opacity = n(bar.opacity)
    d.bar.fontSize = n(bar["font-size"])
    d.bar.fontWeight = n(bar["font-weight"])
    d.bar.padding = n(bar.padding)
    d.bar.spacing = n(bar.spacing)
    d.bar.separator = n(bar.separator)
    d.bar.shape = oneOf(bar.shape, BAR_SHAPES)
    d.bar.chrome = oneOf(bar.chrome, BAR_CHROMES)
    d.bar.ws = {
      pillShape: oneOf(ws["pill-shape"], PILL_SHAPES),
      pillInset: n(ws["pill-inset"]),
      itemGap: n(ws["item-gap"]),
      margin: n(ws.margin),
      disc: typeof ws.disc === "boolean" ? ws.disc : undefined,
      display: ws.display as "numbers" | "dots" | undefined,
    }
    d.bar.titleMaxWidth = n(tab(b["window-title"])["max-width"]) ?? d.bar.titleMaxWidth
    d.bar.networkText = tab(b.network)["show-text"] !== false
    d.bar.bluetoothConnectedOnly = tab(b.bluetooth)["connected-only"] === true
    const appDot = tab(b["window-title"])["app-dot"]
    if (typeof appDot === "boolean") d.bar.titleDot = appDot
    const appColors = tab(b.minimap)["app-colors"]
    if (typeof appColors === "boolean") d.bar.minimapAppColors = appColors
    const tables: Record<string, unknown> = {}
    for (const [k, v] of Object.entries(b)) if (!["bar", "colors", "look"].includes(k) && v && typeof v === "object" && !Array.isArray(v)) tables[k] = structuredClone(v)
    if (Object.keys(tables).length) d.bar.tables = tables
    // Module glyphs: every `icon*` key of every module table, flattened as
    // "<module>.<key>" (exec.load.icon, network.icon-wifi, ...).
    const walk = (t: T, prefix: string) => {
      for (const [k, v] of Object.entries(t)) {
        if (k.startsWith("icon")) d.bar.icons[`${prefix}${k}`] = Array.isArray(v) ? (v as string[]).join("|") : String(v)
        else if (v && typeof v === "object" && !Array.isArray(v)) walk(v as T, `${prefix}${k}.`)
      }
    }
    for (const [k, v] of Object.entries(b)) if (!["bar", "colors", "workspaces"].includes(k) && v && typeof v === "object" && !Array.isArray(v)) walk(v as T, `${k}.`)
  }
  if (files.foot) {
    const alpha = /^\s*alpha\s*=\s*([0-9.]+)/m.exec(files.foot)
    if (alpha) d.terminalAlpha = Number(alpha[1])
    const pad = /^\s*pad\s*=\s*(\d+)x(\d+)/m.exec(files.foot)
    if (pad) d.terminalPad = [Number(pad[1]), Number(pad[2])]
    const size = /^\s*font\s*=.*:size=([0-9.]+)/m.exec(files.foot)
    if (size) d.terminalFontPt = Number(size[1])
  }
  return d
}

/** One desktop-config leaf the editor and the agent may set (`desktop.<path>`). */
export interface DesktopLeaf {
  kind: LeafKind
  /** Unsetting goes back to the app's own default (`null` for `terminalAlpha`/`terminalFontPt`). */
  optional?: boolean
}

const int = (min: number, max: number): LeafKind => ({ type: "int", min, max })
const float = (min: number, max: number): LeafKind => ({ type: "float", min, max })

/**
 * Every settable `desktop.*` path, with its type and range: the user-config
 * bounds the apps clamp to. Anything else (lists, margins, icons, the
 * object's own prototype) is not a token path.
 */
export const DESKTOP_LEAVES: Readonly<Record<string, DesktopLeaf>> = {
  "layout.gap": { kind: int(0, 200) },
  "layout.defaultColumn": { kind: int(0, 15) },
  "animation.enabled": { kind: { type: "bool" } },
  "animation.durationMs": { kind: int(0, 1000) },
  "animation.easing": { kind: { type: "enum", options: ["ease-out", "linear", "spring"] } },
  "accessibility.reduceTransparency": { kind: { type: "bool" } },
  "accessibility.reduceMotion": { kind: { type: "bool" } },
  terminalAlpha: { kind: float(0, 1), optional: true },
  terminalFontPt: { kind: float(4, 192), optional: true },
  "bar.edge": { kind: { type: "enum", options: ["top", "bottom"] } },
  "bar.height": { kind: int(1, 200) },
  "bar.radius": { kind: int(0, 512), optional: true },
  "bar.popupRadius": { kind: int(0, 512), optional: true },
  "bar.opacity": { kind: float(0, 1), optional: true },
  "bar.fontSize": { kind: int(1, 256), optional: true },
  "bar.fontWeight": { kind: int(100, 900), optional: true },
  "bar.padding": { kind: int(0, 1024), optional: true },
  "bar.spacing": { kind: int(0, 1024), optional: true },
  "bar.separator": { kind: int(0, 1024), optional: true },
  "bar.shape": { kind: { type: "enum", options: BAR_SHAPES }, optional: true },
  "bar.chrome": { kind: { type: "enum", options: BAR_CHROMES }, optional: true },
  "bar.titleMaxWidth": { kind: int(0, 4096) },
  "bar.networkText": { kind: { type: "bool" } },
  "bar.ws.pillShape": { kind: { type: "enum", options: PILL_SHAPES }, optional: true },
  "bar.ws.pillInset": { kind: int(0, 1024), optional: true },
  "bar.ws.itemGap": { kind: int(0, 1024), optional: true },
  "bar.ws.margin": { kind: int(0, 1024), optional: true },
  "bar.ws.disc": { kind: { type: "bool" }, optional: true },
  "bar.ws.display": { kind: { type: "enum", options: ["numbers", "dots"] }, optional: true },
  "launcher.widthEm": { kind: int(10, 200) },
  "launcher.rows": { kind: int(1, 64) },
  "notify.widthPx": { kind: int(1, 4096) },
  "notify.borderPx": { kind: int(0, 8) },
  "notify.marginPx": { kind: int(0, 128) },
  "bar.marginGap": { kind: { type: "bool" } },
  "notify.marginGap": { kind: { type: "bool" } },
}
