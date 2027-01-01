// The Nix side of an export: a home-manager module (`look.nix`) that sits
// in the look's folder beside look.toml and the wallpaper, so importing it
// is the whole setup:
//
//   imports = [ ./scoot-looks/<name>/look.nix ];
//
// It adds the folder to `programs.scoot.looks` (`./.`, the directory the
// file is in: nix/look-catalog.nix reads its look.toml and renders it with
// scoot-look), declares it the default with `programs.scoot.look`, and maps
// the lab's desktop config onto the real module options:
//
// - `programs.scoot.settings.layout` / `.animation` (scoot's config.toml;
//   nix/modules/home.nix `settings`, free-form TOML);
// - `programs.scootbar.settings` (bar.toml; nix/modules/scootbar.nix);
// - `programs.scootlaunch.settings` (launch.toml; nix/modules/scootlaunch.nix);
// - `programs.scootnotify.settings` (notify.toml; nix/modules/scootnotify.nix).
//
// Nothing without an option is invented: foot's alpha belongs to foot's own
// config (home-manager's programs.foot) and is written as a comment, and
// lab-only tokens (gap effects scoot does not draw yet) are a comment block.

import type { DesktopConfig } from "./desktop"
import type { Look } from "./schema"

const IDENT = /^[A-Za-z_][A-Za-z0-9_'-]*$/
const NIX_KEYWORDS = new Set(["if", "then", "else", "let", "in", "with", "rec", "inherit", "assert", "or"])

/** A Nix attribute name: bare when it can be, quoted otherwise. */
export function nixKey(k: string): string {
  return IDENT.test(k) && !NIX_KEYWORDS.has(k) ? k : nixString(k)
}

/** A Nix double-quoted string (escapes \, ", and ${). */
export function nixString(s: string): string {
  return `"${s.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\$\{/g, "\\${").replace(/\n/g, "\\n").replace(/\t/g, "\\t")}"`
}

function nixNumber(n: number): string {
  if (!Number.isFinite(n)) throw new Error(`not a finite number: ${n}`)
  if (Number.isInteger(n)) return String(n)
  const s = String(n)
  return s.startsWith(".") ? `0${s}` : s.startsWith("-.") ? `-0${s.slice(1)}` : s
}

/**
 * A JSON-ish value as a Nix expression, indented. With `mkDefault`, every
 * leaf (anything but an attribute set) is wrapped in `lib.mkDefault`, so a
 * user's own definition of the same key wins outright: a list replaces
 * ours instead of concatenating with it, a scalar never conflicts.
 */
export function nixValue(v: unknown, indent = "", mkDefault = false): string {
  const next = indent + "  "
  const isSet = typeof v === "object" && v !== null && !Array.isArray(v)
  if (mkDefault && !isSet && v !== undefined) return `lib.mkDefault ${wrapArg(nixValue(v, indent))}`
  if (v === null || v === undefined) return "null"
  if (typeof v === "boolean") return v ? "true" : "false"
  if (typeof v === "number") return nixNumber(v)
  if (typeof v === "string") return nixString(v)
  if (Array.isArray(v)) return v.length ? `[ ${v.map((x) => nixValue(x, next)).join(" ")} ]` : "[ ]"
  if (typeof v === "object") {
    const entries = Object.entries(v as Record<string, unknown>).filter(([, x]) => x !== undefined)
    if (!entries.length) return "{ }"
    return `{\n${entries.map(([k, x]) => `${next}${nixKey(k)} = ${nixValue(x, next, mkDefault)};`).join("\n")}\n${indent}}`
  }
  throw new Error(`no Nix form for ${typeof v}`)
}

/** A function argument: lists, sets, negative numbers and null need parentheses or are atoms already. */
function wrapArg(expr: string): string {
  return /^-/.test(expr) ? `(${expr})` : expr
}

const defined = <T extends Record<string, unknown>>(o: T): T => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined)) as T

/**
 * The module-table keys the lab models (desktopFromExamples reads them into
 * the desktop config; barSettings writes them back), besides every `icon*`
 * key, which the lab keeps flattened in `bar.icons`.
 */
const MODELLED: Readonly<Record<string, readonly string[]>> = {
  workspaces: ["pill-shape", "pill-inset", "item-gap", "margin", "disc", "display"],
  "window-title": ["max-width", "app-dot"],
  network: ["show-text"],
  bluetooth: ["connected-only"],
}

/** bar.toml as the lab's desktop config holds it (the keys scootbar reads). */
export function barSettings(d: DesktopConfig): Record<string, unknown> {
  const b = d.bar
  const [t, r, bo, l] = b.margin
  const bar = defined({
    edge: b.edge === "bottom" ? "bottom" : undefined,
    height: b.height,
    margin: b.marginGap ? "gap" : t === r && r === bo && bo === l ? t : `${t},${r},${bo},${l}`,
    radius: b.radius,
    "popup-radius": b.popupRadius,
    opacity: b.opacity,
    "font-size": b.fontSize,
    "font-weight": b.fontWeight,
    padding: b.padding,
    spacing: b.spacing,
    separator: b.separator,
    shape: b.shape,
    chrome: b.chrome,
  })
  const workspaces = defined({
    "pill-shape": b.ws.pillShape,
    "pill-inset": b.ws.pillInset,
    "item-gap": b.ws.itemGap,
    margin: b.ws.margin,
    disc: b.ws.disc,
    display: b.ws.display,
  })
  const out: Record<string, unknown> = { left: b.left, center: b.center, right: b.right, bar }
  // The bar.toml's own module tables first (a bell or exec module's table
  // defines the module: dropping it leaves a name scootbar refuses), then
  // the keys the lab models over them.
  const isTable = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v)
  if (isTable(b.tables)) for (const [k, v] of Object.entries(b.tables)) if (isTable(v) && !(k in out)) out[k] = JSON.parse(JSON.stringify(v)) as unknown // a reactive proxy (the stage's desktop) cannot be structuredClone'd
  // Every key the lab models is dropped from that snapshot first, so a value
  // the lab has since cleared is not written back at its old value: the
  // lab's own values (only the defined ones) are the whole truth for them.
  for (const [name, keys] of Object.entries(MODELLED)) if (isTable(out[name])) for (const k of keys) delete (out[name] as Record<string, unknown>)[k]
  const dropIcons = (t: Record<string, unknown>) => {
    for (const [k, v] of Object.entries(t)) {
      if (k.startsWith("icon")) delete t[k]
      else if (isTable(v)) dropIcons(v)
    }
  }
  for (const [k, v] of Object.entries(out)) if (k !== "bar" && isTable(v)) dropIcons(v)
  const over = (name: string, keys: Record<string, unknown>) => {
    out[name] = { ...(isTable(out[name]) ? out[name] : {}), ...keys }
  }
  if (Object.keys(workspaces).length) over("workspaces", workspaces)
  over("window-title", b.titleDot === false ? { "max-width": b.titleMaxWidth, "app-dot": false } : { "max-width": b.titleMaxWidth })
  over("network", { "show-text": b.networkText })
  if (b.bluetoothConnectedOnly) over("bluetooth", { "connected-only": true })
  // Module glyphs, flattened by the lab as "<module>.<key>" ("a|b" for lists).
  for (const [path, glyph] of Object.entries(b.icons)) {
    const parts = path.split(".")
    const key = parts.pop()!
    let table = out
    for (const p of parts) table = (table[p] = (table[p] as Record<string, unknown>) ?? {}) as Record<string, unknown>
    table[key] = glyph.includes("|") ? glyph.split("|") : glyph
  }
  return out
}

export interface NixExportOptions {
  /** Where the bundle's folder goes, for the comment (default ./scoot-looks/<name>). */
  dir?: string
  /** Lab-token lines (`lab.key = value`) for the comment block. */
  labLines?: string[]
  /** foot.ini alpha, if the desktop sets one. */
  terminalAlpha?: number | null
}

/** The look.nix home-manager module for a look and its desktop config. */
export function lookNix(look: Look, d: DesktopConfig, opts: NixExportOptions = {}): string {
  const dir = opts.dir ?? `./scoot-looks/${look.name}`
  // Only when set: the default is scoot's own.
  const accessibility = {
    ...(d.accessibility.reduceTransparency ? { "reduce-transparency": true } : {}),
    ...(d.accessibility.reduceMotion ? { "reduce-motion": true } : {}),
  }
  const settings = {
    layout: { gap: d.layout.gap, column_widths: d.layout.columnWidths, default_column_width: d.layout.defaultColumn },
    animation: { enabled: d.animation.enabled, duration_ms: d.animation.durationMs, easing: d.animation.easing },
    ...(Object.keys(accessibility).length ? { accessibility } : {}),
  }
  const lines: string[] = [
    `# scoot look "${look.name}"${look.title ? ` (${look.title})` : ""}, exported by the scoot design lab.`,
    `#`,
    `# This file is a home-manager module. Keep it in its folder with look.toml`,
    `# and the wallpaper (${dir}/), then import it from your home.nix:`,
    `#`,
    `#   imports = [ ${dir}/look.nix ];`,
    `#`,
    `# It needs scoot's home-manager module (the flake's homeModules.default).`,
    `# Importing it turns on scoot (programs.scoot.enable) and its desktop`,
    `# profile (programs.scoot.desktop.enable: bar, launcher, notifications),`,
    `# which needs scoot. Every value here is a default: set the same option in`,
    `# your own config to override it (a list you set replaces this one).`,
    `# \`looks\` adds this folder to the catalog and replaces the default list:`,
    `# add shipped names you want to keep.`,
    `{ lib, ... }:`,
    `{`,
    `  programs.scoot.enable = lib.mkDefault true;`,
    `  programs.scoot.desktop.enable = lib.mkDefault true;`,
    `  programs.scoot.looks = [ ./. ];`,
    `  programs.scoot.look = lib.mkDefault ${nixString(look.name)};`,
    ``,
    `  # config.toml (scoot): the layout and animation the look was designed with.`,
    `  programs.scoot.settings = ${nixValue(settings, "  ", true)};`,
    ``,
    `  # bar.toml (scootbar): geometry, layout and module glyphs.`,
    `  programs.scootbar.settings = ${nixValue(barSettings(d), "  ", true)};`,
    ``,
    `  # launch.toml (scootlaunch) and notify.toml (scootnotify).`,
    `  programs.scootlaunch.settings = ${nixValue({ width_em: d.launcher.widthEm, rows: d.launcher.rows }, "  ", true)};`,
    `  programs.scootnotify.settings = ${nixValue(defined({ width_px: d.notify.widthPx, border_px: d.notify.borderPx, margin_px: d.notify.marginGap ? undefined : d.notify.marginPx }), "  ", true)};`,
  ]
  const alpha = opts.terminalAlpha ?? d.terminalAlpha
  if (alpha !== null && alpha !== undefined && alpha < 1) {
    lines.push(``, `  # foot's alpha is foot's own setting (home-manager's programs.foot), not scoot's:`, `  # programs.foot.settings.colors-dark.alpha = ${nixNumber(alpha)};`)
  }
  if (opts.labLines?.length) {
    lines.push(``, `  # Lab-only tokens: gap effects scoot does not draw yet (no option; for reference).`)
    for (const l of opts.labLines) lines.push(`  #   ${l}`)
  }
  lines.push(`}`, ``)
  return lines.join("\n")
}
