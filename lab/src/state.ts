// The lab's one store: the look being designed (A), an optional second look
// (B) for side-by-side compare, the user-config desktop around them, which
// surfaces show, the fidelity mode, and the live scene (workspaces, focus,
// scroll, launcher query). Everything the scene draws derives from here, and
// the agent bridge reads and writes it through `lab` (agent.ts).

import { computed, reactive, watch } from "vue"
import { GAP_BY_ID, GAPS, type GapId } from "./fidelity"
import { activeGaps } from "./tokens/lab-ext"
import { PRESETS, fallbackPreset, presetByName } from "./tokens/presets"
import { defaultDesktop, DESKTOP_LEAVES, type DesktopConfig } from "./tokens/desktop"
import { checkKind } from "./tokens/validate"
import { hasOwn } from "./tokens/grammar"
import type { Look } from "./tokens/schema"
import { exportLook, importLook } from "./tokens/toml"
import { defaultGreet, greetView } from "./greet"
import { ARTICLE_WINDOW_TITLE } from "./scene/clients/article"
import type { LockOutput, LockState, LockVariant } from "./scene/lock/layout"

export type FidelityMode = "native" | "aspirational"
export type PopupKind = "volume" | "network" | "power" | "looks" | "tray" | "tooltip"
export type ClientKind = "terminal" | "fastfetch" | "editor" | "browser" | "btop" | "gitlog" | "files" | "music" | "chat" | "settings"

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
/**
 * A window in the workspace's floating layer: `w`, `h` in logical px (kept
 * inside the usable area), held by its centre at `cx`, `cy`, fractions of
 * the usable area, so one scene fits every output. Native holds a floating
 * window by an absolute point in px relative to the output's area, with
 * which point of the window sits on it per axis (start, middle or end:
 * scoot-core world/tree.rs `Floating::anchor`); the scene's fractions, and
 * `beside` and `fit` below, are how the lab picks that point and size per
 * output. Floating windows never change the strip, and focus stays on the
 * strip.
 */
export interface FloatingModel {
  window: WindowModel
  w: number
  h: number
  cx: number
  cy: number
  /** Hold its left edge one gap past the strip's right edge instead of at `cx` (natively a start-aligned anchor there); `cx` when the strip has no columns. */
  beside?: boolean
  /** On a usable area narrower than this many px, `w` and `h` shrink in proportion (the scene opens a smaller window on a small output). */
  fit?: number
}
export interface WorkspaceModel {
  columns: ColumnModel[]
  focused: number
  view: number
  /** The floating layer, bottom first, drawn above the strip. */
  floating?: FloatingModel[]
  /**
   * Laid out around the wallpaper's subject: mirrored (the strip flush
   * right, the floating layer reflected) when the subject sits in the left
   * third (scene/strip.ts placeWindows). The judging desktop only; scoot's
   * strip always starts at the left edge (LAB_APPROXIMATIONS
   * judging-desktop-mirror).
   */
  followsSubject?: boolean
}

export const SURFACES = ["wallpaper", "windows", "bar", "popup", "launcher", "switcher", "notifications", "center", "picker", "osd", "toast", "quit", "lock", "greeter", "agent", "activities", "authkit"] as const
export type SurfaceKey = (typeof SURFACES)[number]

export const OUTPUTS = {
  "1920x1080": { w: 1920, h: 1080 },
  "1280x800": { w: 1280, h: 800 },
  // An ultrawide (21:9): a shape a look's aspect bakes are for
  // (wallpaper/aspects.ts).
  "2560x1080": { w: 2560, h: 1080 },
} as const
export type OutputKey = keyof typeof OUTPUTS

let nextId = 1
const win = (kind: ClientKind, title: string, app = "foot"): WindowModel => ({ id: `w${nextId++}`, kind, title, app })

/**
 * The scene's layout presets: what the first workspace holds.
 * `wallpaper-forward` (the default, and the desktop every look is reviewed
 * on) leaves about half the output to the wallpaper; `classic` is the
 * earlier hero, two columns over two thirds of it; `settings` opens
 * scootsettings over the default's windows.
 */
export const LAYOUT_PRESETS = ["wallpaper-forward", "classic", "settings"] as const
export type LayoutPreset = (typeof LAYOUT_PRESETS)[number]
export const isLayoutPreset = (v: unknown): v is LayoutPreset => typeof v === "string" && (LAYOUT_PRESETS as readonly string[]).includes(v)

function heroWorkspace(preset: LayoutPreset): WorkspaceModel {
  if (preset === "classic")
    // A terminal over a music player, a browser, and the right third of the
    // output left to the wallpaper (where a right-composed scene puts its
    // subject; see a scene's `composition`).
    return {
      focused: 1,
      view: 0,
      columns: [
        { width: 0, focused: 0, windows: [win("fastfetch", "fastfetch"), win("music", "Music", "music")] },
        { width: 0, focused: 0, windows: [win("browser", ARTICLE_WINDOW_TITLE, "firefox")] },
      ],
    }
  // The settings window where it opens: afloat in the middle, over what was there.
  if (preset === "settings")
    return {
      focused: 0,
      view: 0,
      columns: [{ width: 1, focused: 0, windows: [win("browser", ARTICLE_WINDOW_TITLE, "firefox"), win("music", "Music", "music")] }],
      floating: [{ window: win("settings", "Settings", "scootsettings"), w: 900, h: 680, cx: 0.5, cy: 0.5 }],
    }
  // One half-width column (column_widths' 1/2: a browser over a music
  // player) and a floating terminal low beside it, one gap from its edge,
  // so the look's terminal shows over the wallpaper and about half the
  // output is the wallpaper's. The terminal is 560x340 from a 1600 px
  // output up (1576 px of usable width at the default 12 px gap) and
  // shrinks in proportion below, so on a 1280x800 output it leaves the
  // right third's low subjects showing. Mirrored, column on the right,
  // when the wallpaper's subject sits on the left (followsSubject).
  return {
    focused: 0,
    view: 0,
    followsSubject: true,
    columns: [{ width: 1, focused: 0, windows: [win("browser", ARTICLE_WINDOW_TITLE, "firefox"), win("music", "Music", "music")] }],
    floating: [{ window: win("fastfetch", "fastfetch"), w: 560, h: 340, cx: 0.75, cy: 0.84, beside: true, fit: 1576 }],
  }
}

export function initialWorkspaces(preset: LayoutPreset = "wallpaper-forward"): WorkspaceModel[] {
  return [
    heroWorkspace(preset),
    // Work: files, chat, and an editor over btop.
    {
      focused: 1,
      view: 0,
      columns: [
        { width: 1, focused: 0, windows: [win("files", "Wallpapers", "nautilus")] },
        { width: 0, focused: 0, windows: [win("chat", "scoot", "fractal")] },
        { width: 0, focused: 0, windows: [win("editor", "hx crates/scootbar/src/main.rs"), win("btop", "btop")] },
      ],
    },
    // A calm workspace: two narrow columns, the wallpaper showing in the right third.
    {
      focused: 1,
      view: 0,
      columns: [
        { width: 0, focused: 0, windows: [win("fastfetch", "fastfetch")] },
        { width: 0, focused: 0, windows: [win("editor", "hx crates/scootbar/src/main.rs")] },
      ],
    },
    // Dense: the terminal-heavy strip, scrolled.
    {
      focused: 1,
      view: 0,
      columns: [
        { width: 1, focused: 0, windows: [win("fastfetch", "fastfetch"), win("btop", "btop")] },
        { width: 1, focused: 0, windows: [win("editor", "hx crates/scootbar/src/main.rs")] },
        { width: 2, focused: 0, windows: [win("browser", ARTICLE_WINDOW_TITLE, "firefox")] },
        { width: 0, focused: 0, windows: [win("gitlog", "git log"), win("terminal", "foot")] },
      ],
    },
  ]
}

function clone<T>(v: T): T {
  // JSON, not structuredClone: values may be Vue proxies, which structuredClone refuses.
  return JSON.parse(JSON.stringify(v)) as T
}

const first = PRESETS[0] ?? fallbackPreset()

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
  /** A photo shown in place of the look's wallpaper (src/photo/photo.ts), or null. Not saved. */
  photo: null as null | { url: string; name: string },
  output: "1920x1080" as OutputKey,
  surfaces: {
    wallpaper: true,
    windows: true,
    bar: true,
    popup: false,
    launcher: false,
    /** scoot's Alt+Tab window switcher, held open. */
    switcher: false,
    notifications: false,
    /** scootnotify's notification center, opened from the bar's bell. */
    center: false,
    /** The look picker (scene/picker/, scootlaunch --looks). */
    picker: false,
    osd: false,
    /** scoot's own brief confirmation (scene/Toast.vue). */
    toast: false,
    /** What scoot asks before a key ends the session (scene/Quit.vue). */
    quit: false,
    lock: false,
    /** scootgreet's login screen (lab-only): it replaces the whole desktop, as the greeter runs before any session. */
    greeter: false,
    /** An AI agent driving the desktop (scootctl agent status). */
    agent: false,
    /** Work that notifications tell the progress of, as rings in the bar (scene/activities.ts). */
    activities: false,
    /** The auth kit's showcase (src/scene/auth/): the lock and greeter components. */
    authkit: false,
  } as Record<SurfaceKey, boolean>,
  /** The lab's reduced-motion switch; the page's prefers-reduced-motion also turns it on. */
  reducedMotion: false,
  popup: "volume" as PopupKind,
  /** The bar's modules: the preset's bar.toml ("example"), every module kind ("all"), or scootbar's built-in default with no bar.toml ("default"). */
  barLayout: "example" as "example" | "all" | "default",
  /** The layout preset the workspaces were built from (LAYOUT_PRESETS). */
  layoutPreset: "wallpaper-forward" as LayoutPreset,
  workspaces: initialWorkspaces(),
  activeWorkspace: 0,
  launcherQuery: "",
  /** The switcher's selected card (0 is the focused window; 1, the previous one, is where Alt+Tab opens). */
  switcherSelected: 1,
  /** How many notification cards the stack shows (1-4; the rest fold into the overflow pill). */
  notifyCount: 3,
  /** The deck direction fanned out (the pointer is on it), else collapsed. */
  notifyFan: false,
  /** Which shown card the pointer rests on (-1: none): the hover state. */
  notifyHover: -1,
  /** The hovered card's source: its 1-based column, workspace and app, for the bar minimap's mark (null: none). */
  notifySource: null as null | { column: number; workspace: number; app: string },
  /** The notification center's focused row's source, for the same mark; it wins while the center is open. */
  centerSource: null as null | { column: number; workspace: number; app: string },
  /** The notification center mock: direction, do-not-disturb, collapsed groups, the keyboard's row, the pointer's. */
  center: {
    variant: "wash" as "wash" | "islands" | "rail",
    dnd: false,
    collapsed: [] as string[],
    focus: null as number | string | null,
    /** The pointer on an entry: its text (where a click goes) or its dismiss button. */
    hover: null as { key: number; part: "go" | "dismiss" } | null,
    empty: false,
    /** The sample's Power group draws its app icon on the tile, as scootnotify does where the icon theme (or the desktop entry) has one; off, every tile is the app's letter (the default shot installs no icons). */
    icons: false,
    /** Place the bell on the example bar when it has none. */
    bell: true,
  },
  /** The login greeter mock (src/greet.ts): direction, conversation step, user list or typed name, Caps Lock, pickers. */
  greet: defaultGreet(),
  /**
   * scootlock's lock screen mock (scene/lock/): the layout variant, the
   * field's state and props (the scootui auth field's), and which output is
   * shown. Drawn in both modes; the subject-aware side and the card and
   * column directions only in aspirational mode (LOCK_GAPS).
   */
  lock: {
    variant: "editorial" as LockVariant,
    state: "idle" as LockState,
    /** Characters typed (the mask's dots). */
    chars: 0,
    /** A PAM or client message for the line (untrusted plain text); null: the state's own. */
    message: null as string | null,
    caps: false,
    /** The active layout's short name when the keymap has more than one; null otherwise. */
    layout: null as string | null,
    lockoutSeconds: 30,
    /** How long the current check has run, ms (checking: the spinner shows from 300). */
    checkingMs: 1200 as number,
    output: "focused" as LockOutput,
    /** The display name (GECOS), drawn under the avatar. */
    user: "Alex Rivera",
    /** The login name: keys the avatar's color, and names the AccountsService picture. */
    login: "alex",
    /** Whether that picture exists (the lab draws the kit's sample picture). */
    picture: false,
  },
  /**
   * The look picker (scene/picker/, the twin of scootlaunch --looks): the
   * filter, the focused look (index into the filtered list) and wallpaper
   * (index into wallpapersFor: 0 is the look's own), and the look and
   * wallpaper it opened on (Esc goes back to them).
   */
  picker: {
    query: "",
    focus: 0,
    wallpaper: 0,
    original: null as null | { look: string; photo: null | { url: string; name: string } },
  },
  /** A fixed clock for reproducible screenshots; null = live. */
  clock: "9:06 pm" as string | null,
  osdValue: 49,
  /** The compositor toast (scene/Toast.vue): what a script asked scoot for. */
  toast: {
    source: "clipboard",
    message: "Screenshot copied",
    position: "top-right" as "top-right" | "top-left" | "bottom-right" | "bottom-left",
    durationMs: 2200,
    /** A level 0..100, or null for a plain line. */
    value: null as number | null,
    muted: false,
  },
  /** User-uploaded wallpapers by file name (object URLs). */
  uploads: {} as Record<string, string>,
  /** Edited looks set aside when slot A switches to another preset, by preset name. */
  drafts: {} as Record<string, { look: Look; desktop: DesktopConfig }>,
})

/** Asset URL for a file a look names, from its preset or an upload. */
export function assetUrl(file: string | null, basePreset: string): string | null {
  if (!file) return null
  // Own keys only: a look naming "toString" must not get a function back.
  if (hasOwn(state.uploads, file)) return state.uploads[file]!
  if (file.startsWith("https://")) return file
  const assets = presetByName(basePreset)?.assets
  return assets && hasOwn(assets, file) ? assets[file]! : null
}

export const workspace = computed(() => state.workspaces[state.activeWorkspace]!)

/** Gap ids the current look switches on (whatever the mode). */
export const lookGaps = computed<GapId[]>(() => activeGaps(state.look.lab))

/** Gap ids actually drawn right now (or in `mode`). */
export function drawnGaps(look: Look, mode: FidelityMode = state.fidelity): GapId[] {
  if (mode === "native") return []
  const ids = activeGaps(look.lab)
  // scootlock is native; what it does not draw yet is drawn while the lock is open.
  if (state.surfaces.lock) ids.push(...LOCK_GAPS)
  // The greeter replaces the whole desktop, so while it is open the kit is
  // hidden; the greeter draws the kit's components itself, so its own gaps
  // draw instead. Otherwise the kit is lab-only as a whole: every auth-* gap
  // draws while it shows.
  // The avatar only while its picker lists users (GreetForm draws the list picker for a chosen login): every direction draws it then, a typed name none.
  if (state.surfaces.greeter) ids.push(...GREETER_GAPS.filter((id) => id !== "auth-avatar" || greetView(state.greet).chosen !== null))
  else if (state.surfaces.authkit) ids.push(...AUTH_GAPS)
  return ids.filter((id) => GAP_BY_ID.get(id)?.rendered)
}

/** The lock's lab-only parts (src/scene/lock/layout.ts lockChoice): drawn whenever the lock shows, never by a look token. */
export const LOCK_GAPS: GapId[] = ["lock-subject-side", "lock-directions"]

/** The auth kit's gaps (src/scene/auth/): drawn whenever its surface shows, never by a look token. */
export const AUTH_GAPS = GAPS.map((g) => g.id).filter((id): id is GapId => id.startsWith("auth-"))

/** The greeter's gaps (gap:greeter and the auth kit's that list the greeter): drawn while it shows, gap:auth-avatar only with a user list. */
export const GREETER_GAPS: GapId[] = ["greeter", ...AUTH_GAPS.filter((id) => (GAP_BY_ID.get(id)?.surfaces as readonly string[] | undefined)?.includes("greeter"))]

/** Whether slot A differs from the preset it started from. */
export function isModified(): boolean {
  const p = presetByName(state.basePreset)
  if (!p) return true
  return JSON.stringify(p.look) !== JSON.stringify(state.look) || JSON.stringify(p.desktop) !== JSON.stringify(state.desktop)
}

/** Set slot A's edits aside under its preset's name, so switching away never discards them. */
function stashDraft() {
  if (isModified()) state.drafts[state.basePreset] = { look: clone(state.look), desktop: clone(state.desktop) }
  else delete state.drafts[state.basePreset]
}

/**
 * Show a preset. In slot A the current edits are kept as a draft first, and
 * a preset with a draft comes back with its edits; `fresh` loads the shipped
 * look instead (the draft stays until it is replaced or reverted).
 */
export function applyPreset(name: string, slot: "a" | "b" = "a", opts: { fresh?: boolean } = {}): boolean {
  const p = presetByName(name)
  if (!p) return false
  if (slot === "a") {
    stashDraft()
    const draft = opts.fresh ? undefined : state.drafts[p.name]
    state.look = clone(draft?.look ?? p.look)
    state.basePreset = p.name
    state.desktop = clone(draft?.desktop ?? p.desktop)
    delete state.drafts[p.name]
  } else {
    state.compare = { look: clone(p.look), basePreset: p.name, desktop: clone(p.desktop) }
  }
  return true
}

/** Drop slot A's edits: back to the shipped preset. */
export function revertLook(): boolean {
  const p = presetByName(state.basePreset)
  if (!p) return false
  delete state.drafts[p.name]
  state.look = clone(p.look)
  state.desktop = clone(p.desktop)
  return true
}

export function applyLook(look: Look, slot: "a" | "b" = "a") {
  const keepPreset = presetByName(look.name)?.name
  if (slot === "a") {
    stashDraft()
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

/** Switch workspace; false (and no change) unless `index` is a whole number in range. */
export function focusWorkspace(index: unknown): boolean {
  if (typeof index !== "number" || !Number.isInteger(index) || index < 0 || index >= state.workspaces.length) return false
  state.activeWorkspace = index
  return true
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
  // Right of the focused column, or the first column of an empty workspace.
  const at = ws.columns.length ? Math.min(ws.focused, ws.columns.length - 1) + 1 : 0
  ws.columns.splice(at, 0, { width: state.desktop.layout.defaultColumn, focused: 0, windows: [win("terminal", "foot")] })
  ws.focused = at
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
  state.workspaces = initialWorkspaces(state.layoutPreset)
  state.activeWorkspace = 0
}

/** Rebuild the scene from a layout preset, on its first workspace; false (and no change) for anything but a preset's name. */
export function setLayoutPreset(name: unknown): boolean {
  if (!isLayoutPreset(name)) return false
  state.layoutPreset = name
  resetScene()
  return true
}

/** The focused window of the active workspace, if any. */
export const focusedWindow = computed(() => {
  const ws = workspace.value
  const col = ws.columns[ws.focused]
  return col?.windows[col.focused] ?? null
})

// Keep the last-used look (and drafts) in the viewer's browser: a per-viewer
// convenience. Whatever comes back is checked like an import, so a stale or
// hand-edited entry falls back to the default look instead of bricking the page.
const KEY = "scoot-lab:v1"

/** A stored look, only if it survives a look.toml round trip with no errors. */
export function restoreLook(stored: unknown): Look | null {
  if (!stored || typeof stored !== "object") return null
  try {
    const { look, errors } = importLook(exportLook(stored as Look))
    return look && !errors.length ? look : null
  } catch {
    return null
  }
}

/** A stored desktop, only if every key the default has comes back with the same type. */
export function restoreDesktop(stored: unknown): DesktopConfig | null {
  const same = (v: unknown, t: unknown): boolean => {
    // An empty default list (the bar's module lists) takes strings.
    if (Array.isArray(t)) return Array.isArray(v) && v.every((x) => typeof x === (t.length ? typeof t[0] : "string"))
    if (t && typeof t === "object")
      return !!v && typeof v === "object" && !Array.isArray(v) && Object.keys(t).every((k) => same((v as Record<string, unknown>)[k], (t as Record<string, unknown>)[k]))
    if (t === null) return v === null || typeof v === "number"
    return typeof v === typeof t && !(typeof v === "number" && !Number.isFinite(v))
  }
  if (!same(stored, defaultDesktop())) return null
  // Types match; now every settable leaf must be in its range too.
  for (const [path, leaf] of Object.entries(DESKTOP_LEAVES)) {
    let v: unknown = stored
    for (const k of path.split(".")) v = v && typeof v === "object" ? (v as Record<string, unknown>)[k] : undefined
    if (v === undefined || (v === null && leaf.optional)) continue
    if (checkKind(leaf.kind, v)) return null
  }
  return stored as DesktopConfig
}

export function restoreState(saved: string | null) {
  if (!saved) return
  let s: Record<string, unknown>
  try {
    s = JSON.parse(saved) as Record<string, unknown>
  } catch {
    return
  }
  if (!s || typeof s !== "object") return
  const look = restoreLook(s.look)
  const desktop = restoreDesktop(s.desktop)
  // The preset name and desktop only mean something beside the look they were saved with.
  if (look) {
    state.look = look
    if (typeof s.basePreset === "string" && presetByName(s.basePreset)) state.basePreset = s.basePreset
    if (desktop) state.desktop = desktop
  }
  if (s.fidelity === "native" || s.fidelity === "aspirational") state.fidelity = s.fidelity
  if (s.drafts && typeof s.drafts === "object")
    for (const [name, d] of Object.entries(s.drafts as Record<string, { look?: unknown; desktop?: unknown }>)) {
      const dl = presetByName(name) && d ? restoreLook(d.look) : null
      const dd = d ? restoreDesktop(d.desktop) : null
      if (dl && dd && name !== state.basePreset) state.drafts[name] = { look: dl, desktop: dd }
    }
}

function storage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage
  } catch {
    return null
  }
}

try {
  restoreState(storage()?.getItem(KEY) ?? null)
} catch {
  /* storage unavailable or unreadable: start from the default look */
}
watch(
  () => [state.look, state.basePreset, state.desktop, state.fidelity, state.drafts],
  () => {
    try {
      storage()?.setItem(
        KEY,
        JSON.stringify({ look: state.look, basePreset: state.basePreset, desktop: state.desktop, fidelity: state.fidelity, drafts: state.drafts }),
      )
    } catch {
      /* full or blocked: the page works without it */
    }
  },
  { deep: true },
)
