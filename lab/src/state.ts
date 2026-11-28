// The lab's one store: the look being designed (A), an optional second look
// (B) for side-by-side compare, the user-config desktop around them, which
// surfaces show, the fidelity mode, and the live scene (workspaces, focus,
// scroll, launcher query). Everything the scene draws derives from here, and
// the agent bridge reads and writes it through `lab` (agent.ts).

import { computed, reactive, watch } from "vue"
import { GAP_BY_ID, type GapId } from "./fidelity"
import { activeGaps } from "./tokens/lab-ext"
import { PRESETS, presetByName } from "./tokens/presets"
import { defaultDesktop, type DesktopConfig } from "./tokens/desktop"
import type { Look } from "./tokens/schema"

export type FidelityMode = "native" | "aspirational"
export type PopupKind = "volume" | "network" | "power" | "looks" | "tray" | "tooltip"
export type ClientKind = "terminal" | "fastfetch" | "editor" | "browser" | "btop" | "gitlog"

export interface WindowModel {
  id: string
  kind: ClientKind
  title: string
  app: string
}
export interface ColumnModel {
  /** Index into the desktop's column_widths. */
  width: number
  windows: WindowModel[]
  focused: number
}
export interface WorkspaceModel {
  columns: ColumnModel[]
  focused: number
  view: number
}

export const SURFACES = ["wallpaper", "windows", "bar", "popup", "launcher", "notifications", "osd", "lock", "agent"] as const
export type SurfaceKey = (typeof SURFACES)[number]

export const OUTPUTS = {
  "1920x1080": { w: 1920, h: 1080 },
  "1280x800": { w: 1280, h: 800 },
} as const
export type OutputKey = keyof typeof OUTPUTS

let nextId = 1
const win = (kind: ClientKind, title: string, app = "foot"): WindowModel => ({ id: `w${nextId++}`, kind, title, app })

export function initialWorkspaces(): WorkspaceModel[] {
  return [
    {
      focused: 1,
      view: 0,
      columns: [
        { width: 1, focused: 0, windows: [win("fastfetch", "fastfetch"), win("btop", "btop")] },
        { width: 1, focused: 0, windows: [win("editor", "hx crates/scootbar/src/main.rs")] },
        { width: 2, focused: 0, windows: [win("browser", "Looks — scoot", "firefox")] },
        { width: 0, focused: 0, windows: [win("gitlog", "git log"), win("terminal", "foot")] },
      ],
    },
    {
      focused: 0,
      view: 0,
      columns: [
        { width: 2, focused: 0, windows: [win("browser", "Release notes — scoot", "firefox")] },
        { width: 0, focused: 0, windows: [win("terminal", "foot")] },
      ],
    },
    // A calm workspace: two narrow columns, wallpaper on the right third.
    {
      focused: 1,
      view: 0,
      columns: [
        { width: 0, focused: 0, windows: [win("fastfetch", "fastfetch")] },
        { width: 0, focused: 0, windows: [win("editor", "hx crates/scootbar/src/main.rs")] },
      ],
    },
  ]
}

function clone<T>(v: T): T {
  // JSON, not structuredClone: values may be Vue proxies, which structuredClone refuses.
  return JSON.parse(JSON.stringify(v)) as T
}

const first = PRESETS[0]!

export const state = reactive({
  /** The look being designed. */
  look: clone(first.look) as Look,
  /** Which preset the look started from (for wallpaper assets and resets). */
  basePreset: first.name,
  /** User-config desktop (bar geometry, gaps, terminal alpha). */
  desktop: clone(first.desktop) as DesktopConfig,
  /** Look B for A/B compare (null = off). */
  compare: null as null | { look: Look; basePreset: string; desktop: DesktopConfig },
  fidelity: "aspirational" as FidelityMode,
  badges: true,
  output: "1920x1080" as OutputKey,
  surfaces: {
    wallpaper: true,
    windows: true,
    bar: true,
    popup: false,
    launcher: false,
    notifications: false,
    osd: false,
    lock: false,
    /** An AI agent driving the desktop (gap:agent-presence). */
    agent: false,
  } as Record<SurfaceKey, boolean>,
  popup: "volume" as PopupKind,
  barLayout: "example" as "example" | "all",
  workspaces: initialWorkspaces(),
  activeWorkspace: 0,
  launcherQuery: "",
  /** A fixed clock for reproducible screenshots; null = live. */
  clock: "9:06 pm" as string | null,
  osdValue: 49,
  /** User-uploaded wallpapers by file name (object URLs). */
  uploads: {} as Record<string, string>,
})

/** Asset URL for a file a look names, from its preset or an upload. */
export function assetUrl(file: string | null, basePreset: string): string | null {
  if (!file) return null
  if (state.uploads[file]) return state.uploads[file]!
  if (file.startsWith("https://")) return file
  return presetByName(basePreset)?.assets[file] ?? null
}

export const workspace = computed(() => state.workspaces[state.activeWorkspace]!)

/** Gap ids the current look switches on (whatever the mode). */
export const lookGaps = computed<GapId[]>(() => activeGaps(state.look.lab))

/** Gap ids actually drawn right now. */
export function drawnGaps(look: Look): GapId[] {
  if (state.fidelity === "native") return []
  const ids = activeGaps(look.lab)
  return ids.filter((id) => GAP_BY_ID.get(id)?.rendered)
}

export function applyPreset(name: string, slot: "a" | "b" = "a"): boolean {
  const p = presetByName(name)
  if (!p) return false
  if (slot === "a") {
    state.look = clone(p.look)
    state.basePreset = p.name
    state.desktop = clone(p.desktop)
  } else {
    state.compare = { look: clone(p.look), basePreset: p.name, desktop: clone(p.desktop) }
  }
  return true
}

export function applyLook(look: Look, slot: "a" | "b" = "a") {
  const keepPreset = presetByName(look.name)?.name
  if (slot === "a") {
    state.look = clone(look)
    if (keepPreset) state.basePreset = keepPreset
  } else {
    const base = keepPreset ?? state.basePreset
    state.compare = { look: clone(look), basePreset: base, desktop: clone(presetByName(base)?.desktop ?? defaultDesktop()) }
  }
}

// --- scene actions (the in-page keyboard drives these) -----------------------

export function focusColumn(delta: number) {
  const ws = workspace.value
  if (!ws.columns.length) return
  ws.focused = Math.max(0, Math.min(ws.columns.length - 1, ws.focused + delta))
}

export function focusWindow(delta: number) {
  const col = workspace.value.columns[workspace.value.focused]
  if (!col) return
  col.focused = Math.max(0, Math.min(col.windows.length - 1, col.focused + delta))
}

export function focusWorkspace(index: number) {
  if (index >= 0 && index < state.workspaces.length) state.activeWorkspace = index
}

export function moveColumn(delta: number) {
  const ws = workspace.value
  const to = ws.focused + delta
  if (to < 0 || to >= ws.columns.length) return
  const [col] = ws.columns.splice(ws.focused, 1)
  ws.columns.splice(to, 0, col!)
  ws.focused = to
}

export function cycleWidth(count: number) {
  const col = workspace.value.columns[workspace.value.focused]
  if (col) col.width = (col.width + 1) % Math.max(1, count)
}

export function openTerminal() {
  const ws = workspace.value
  ws.columns.splice(ws.focused + 1, 0, { width: state.desktop.layout.defaultColumn, focused: 0, windows: [win("terminal", "foot")] })
  ws.focused += 1
}

export function closeWindow() {
  const ws = workspace.value
  const col = ws.columns[ws.focused]
  if (!col) return
  col.windows.splice(col.focused, 1)
  if (!col.windows.length) {
    ws.columns.splice(ws.focused, 1)
    ws.focused = Math.max(0, Math.min(ws.focused, ws.columns.length - 1))
  } else col.focused = Math.min(col.focused, col.windows.length - 1)
}

export function resetScene() {
  state.workspaces = initialWorkspaces()
  state.activeWorkspace = 0
}

/** The focused window of the active workspace, if any. */
export const focusedWindow = computed(() => {
  const ws = workspace.value
  const col = ws.columns[ws.focused]
  return col?.windows[col.focused] ?? null
})

// Keep the last-used look in the viewer's browser (a per-viewer convenience;
// the page renders fine without it).
const KEY = "scoot-lab:v1"
try {
  const saved = localStorage.getItem(KEY)
  if (saved) {
    const s = JSON.parse(saved)
    if (s.look?.schema === 1) state.look = s.look
    if (typeof s.basePreset === "string" && presetByName(s.basePreset)) state.basePreset = s.basePreset
    if (s.desktop?.bar) state.desktop = s.desktop
    if (s.fidelity === "native" || s.fidelity === "aspirational") state.fidelity = s.fidelity
  }
} catch {
  /* storage unavailable: start from the default look */
}
watch(
  () => [state.look, state.basePreset, state.desktop, state.fidelity],
  () => {
    try {
      localStorage.setItem(
        KEY,
        JSON.stringify({ look: state.look, basePreset: state.basePreset, desktop: state.desktop, fidelity: state.fidelity }),
      )
    } catch {
      /* ignore */
    }
  },
  { deep: true },
)
