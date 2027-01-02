// The agent bridge. Two layers:
//
// 1. ui-sdk's `createAgent()`: every control in the lab is a ui-sdk
//    component named by what it sets (token paths, "Look", "scoot-native
//    only", surface names), so `agent.snapshot()`, `agent.query()` and
//    `agent.act()` drive the page semantically.
//
// 2. `window.lab`: lab-level actions (list/apply/export/import looks, set
//    tokens, seed a look, toggle surfaces and fidelity, take a snapshot).
//
// Both go to the browser's agent over WebMCP as tools, ui-sdk's three under
// their own names and the lab's as `lab_*`, through one helper (webmcp.ts)
// that reports whether the browser took them: lab.snapshot().webmcp.
//
// Import this before mounting the app: the bridge hears components as
// they are created.

import { createAgent } from "@ui-sdk/vue/agent"
import { registerWebMcp, webmcpStatus, type ModelContext, type WebMcpTool } from "./webmcp"
import { GAPS } from "./fidelity"
import { getToken, type Slot } from "./edit"
import { applyLook, applyPreset, drawnGaps, revertLook, focusColumn, focusWorkspace, LAYOUT_PRESETS, OUTPUTS, setLayoutPreset, state, SURFACES, type OutputKey, type PopupKind, type SurfaceKey } from "./state"
import { allPairs } from "./tokens/contrast"
import { activeGaps } from "./tokens/lab-ext"
import { PRESETS } from "./tokens/presets"
import { resolveLook } from "./tokens/resolve"
import { hasOwn } from "./tokens/grammar"
import { importLook } from "./tokens/toml"
import { validateLook } from "./tokens/validate"
import { composeWallpaper, critique, setLookToken, settleLicense, exportBundle, generateLook, reseedLook, wallpaperFile, wallpaperIdMap, type IdMapOptions } from "./design"
import { describeCatalog, sceneJsonSchema, usesGl, validateSpec, variantSpec } from "./wallpaper/spec.ts"
import { glSupport, NO_WEBGL } from "./wallpaper/gl/bitmaps.ts"
import { describeTokens, fontWarning } from "./tokens/describe"
import { CHUNK_MAX } from "./design"
import { preview, sweep, SWEEP_MAX, SWEEP_TOP_KEYS, type PreviewOptions, type SweepOptions } from "./critique/loop"
import { PREVIEW } from "./critique/picture"
import { generateScene, STYLES, type GenerateSceneOptions } from "./generate"
import { SHAPES } from "./wallpaper/gl/shapes.ts"
import { HOURS } from "./wallpaper/gl/light.ts"
import { clip } from "./clip"
import { lookFromImage } from "./look-from-image"
import { clearPhoto, photoFromUrl } from "./photo/photo"
import { endTransition, seek, startTransition, tx, type TransitionOpts } from "./transition/player"
import { applyGreetOptions, describeGreeter, greetOptionsOf, greetView, type GreetOptions } from "./greet"
import { LAYOUT_PATTERN, LOGIN_PATTERN, MESSAGE_LIMIT, USER_LIMIT, nextLock, type LockOptions } from "./scene/lock/options"
import { LOCK_STATES, LOCK_VARIANTS } from "./scene/lock/layout"
import { BAR_TOML_PATH, barJsonSchema, validateBar } from "./bar/spec"
import { BAR_MOODS } from "./bar/generate"
import { composeBar, exportBar, generateAndCompose } from "./bar/apply"
import { setAuthKit } from "./scene/auth/kit"
import { authReport } from "./scene/auth/useBackdrop"
import { cancelPicker, focusLook, focusWallpaper, keepPicker, movePicker, openPicker, setQuery } from "./scene/picker/control"
import { allLooks, clampIndex, filtered, wallpapersFor } from "./scene/picker/model"

export const agent = createAgent()

function lookOf(slot: Slot) {
  return slot === "a" ? state.look : (state.compare?.look ?? null)
}

const POPUPS: PopupKind[] = ["volume", "network", "power", "looks", "tray", "tooltip"]

export const lab = {
  /** The presets (shipped and lab) and which one each slot shows. */
  listLooks() {
    return {
      presets: PRESETS.map((p) => ({ name: p.name, title: p.look.title, polarity: p.look.polarity, origin: p.origin })),
      a: state.look.name,
      b: state.compare?.look.name ?? null,
    }
  },
  /**
   * Apply a shipped look to slot a (default) or b. Slot a's edits are kept
   * as a draft and come back when that look is applied again; `fresh` loads
   * the shipped file instead of a draft.
   */
  applyLook(name: string, slot: Slot = "a", opts: { fresh?: boolean } = {}) {
    return applyPreset(name, slot, opts) ? { ok: true } : { ok: false, error: `no look named ${clip(name)}` }
  },
  /** Drop slot a's edits and its draft: back to the shipped look. */
  revertLook() {
    return revertLook() ? { ok: true } : { ok: false, error: "slot a is not a shipped look" }
  },
  /**
   * Export a slot: look.toml (valid for scoot; lab tokens as comments), the
   * scene spec JSON, and look.nix (a home-manager module for the folder
   * ./scoot-looks/<name>/ holding all three plus the wallpaper).
   */
  exportLook(slot: Slot = "a") {
    return exportBundle(slot)
  },
  /** Load look.toml text into a slot. Refuses on grammar errors. */
  importLook(text: string, slot: Slot = "a") {
    if (typeof text !== "string") return { ok: false, errors: [{ path: "", message: "toml must be text" }], warnings: [] }
    if (slot !== "a" && slot !== "b") return { ok: false, errors: [{ path: "", message: 'slot must be "a" or "b"' }], warnings: [] }
    const { look, errors, warnings } = importLook(text)
    if (!look || errors.length) return { ok: false, errors, warnings }
    applyLook(look, slot)
    return { ok: true, errors: [], warnings: [...warnings, ...validateLook(look)] }
  },
  getToken(path: string, slot: Slot = "a") {
    return getToken(path, slot)
  },
  /** Set one token (palette.accent, apps.scootbar.bar.padding, lab.hairline, desktop.layout.gap). Warns about fonts the lab does not bundle. */
  setToken(path: string, value: unknown, slot: Slot = "a") {
    const error = setLookToken(path, value, slot)
    if (error) return { ok: false, error }
    const warning = fontWarning(path, value)
    return warning ? { ok: true, value: getToken(path, slot), warnings: [warning] } : { ok: true, value: getToken(path, slot) }
  },
  /** Set several tokens at once; stops at the first refusal (the ones before it stay set). */
  setTokens(tokens: Record<string, unknown>, slot: Slot = "a") {
    if (!tokens || typeof tokens !== "object" || Array.isArray(tokens)) return { ok: false, error: "tokens must be an object of path → value" }
    const warnings: string[] = []
    const picture = getToken("wallpaper.image", slot)
    let licenseTaken = false
    // A license given with a new picture is that picture's, wherever it
    // came in the batch, and whether or not a later token was refused:
    // the next picture change drops it, and there is nothing to announce.
    const settle = () => {
      if (licenseTaken && getToken("wallpaper.image", slot) !== picture) settleLicense(slot)
    }
    for (const [path, value] of Object.entries(tokens)) {
      const error = setLookToken(path, value, slot)
      if (error) {
        settle()
        return { ok: false, error, ...(warnings.length ? { warnings } : {}) }
      }
      if (path === "license") licenseTaken = true
      const w = fontWarning(path, value)
      if (w) warnings.push(w)
    }
    settle()
    return warnings.length ? { ok: true, warnings } : { ok: true }
  },
  /** Every settable token path with its type, range, options and fallback; palette roles; bundled fonts. */
  describeTokens() {
    return describeTokens()
  },
  /**
   * A whole look from an image, as `scoot look new NAME --from-image PATH`
   * makes it: palette, terminal colors and wallpaper from the picture, every
   * scoot contrast pair passing. `file` (a File or Blob) or `dataUrl`;
   * `polarity` forces dark or light; `name` defaults to "from-image";
   * `base` (or `from`) keeps a designed look's structure and repaints it.
   */
  lookFromImage(opts: { file?: Blob; dataUrl?: string; polarity?: "dark" | "light"; name?: string; slot?: Slot; base?: string | null; from?: string | null }) {
    return lookFromImage(opts)
  },
  /** Repaint a slot from three seeds; keeps fonts, shape and effects, and redraws a scene wallpaper in the new colors. */
  async generateFromSeeds(seeds: { base: string; accent: string; contrast?: number }, slot: Slot = "a") {
    if (slot !== "a" && slot !== "b") return { ok: false, error: 'slot must be "a" or "b"' }
    return reseedLook(seeds, slot)
  },
  /** Show, hide or flip a surface. */
  toggleSurface(name: SurfaceKey, on?: boolean) {
    if (!SURFACES.includes(name)) return { ok: false, error: `surfaces: ${SURFACES.join(", ")}` }
    if (on !== undefined && typeof on !== "boolean") return { ok: false, error: "on must be true or false" }
    state.surfaces[name] = on ?? !state.surfaces[name]
    return { ok: true, on: state.surfaces[name] }
  },
  /** Which bar popup the popup surface shows. */
  setPopup(kind: PopupKind) {
    if (!POPUPS.includes(kind)) return { ok: false, error: `popups: ${POPUPS.join(", ")}` }
    state.popup = kind
    state.surfaces.popup = true
    return { ok: true }
  },
  /**
   * The compositor toast: `source` colors the dot and names the event
   * (`clipboard`, `screenshot`, `reload`, `look`, `volume`, ...);
   * `message` is the one line; `value` (0..100) adds a bar; `position` is
   * a corner. Shows the surface.
   */
  setToast(opts: {
    source?: string
    message?: string
    position?: "top-right" | "top-left" | "bottom-right" | "bottom-left"
    value?: number | null
    muted?: boolean
    durationMs?: number
  }) {
    const position = opts.position ?? "top-right"
    if (!["top-right", "top-left", "bottom-right", "bottom-left"].includes(position)) {
      return { ok: false, error: "position: top-right | top-left | bottom-right | bottom-left" }
    }
    if (opts.source !== undefined) state.toast.source = String(opts.source)
    if (opts.message !== undefined) state.toast.message = String(opts.message)
    state.toast.position = position
    state.toast.value = opts.value === undefined ? state.toast.value : opts.value
    if (opts.muted !== undefined) state.toast.muted = !!opts.muted
    if (opts.durationMs !== undefined) state.toast.durationMs = Number(opts.durationMs)
    state.surfaces.toast = true
    return { ok: true, toast: { ...state.toast } }
  },
  /** "native" draws only what scoot draws today; "aspirational" adds badged gap effects. */
  setFidelity(mode: "native" | "aspirational") {
    if (mode !== "native" && mode !== "aspirational") return { ok: false, error: "native | aspirational" }
    state.fidelity = mode
    return { ok: true }
  },
  toggleFidelity() {
    state.fidelity = state.fidelity === "native" ? "aspirational" : "native"
    return { ok: true, mode: state.fidelity }
  },
  /** Show or hide the gap badges in aspirational mode (for clean captures). */
  setBadges(on: boolean) {
    if (typeof on !== "boolean") return { ok: false, error: "on must be true or false" }
    state.badges = on
    return { ok: true }
  },
  setOutput(output: OutputKey) {
    if (typeof output !== "string" || !hasOwn(OUTPUTS, output)) return { ok: false, error: Object.keys(OUTPUTS).join(" | ") }
    state.output = output
    return { ok: true }
  },
  /** Compare against a shipped look (side by side), or null to stop. */
  compare(name: string | null) {
    if (name === null) {
      state.compare = null
      return { ok: true }
    }
    return lab.applyLook(name, "b")
  },
  /** Show the look over a photo (a test-set id, or an http(s) or data: image link), or null for its own wallpaper. */
  setPhoto(photo: string | null) {
    if (photo === null) {
      clearPhoto()
      return { ok: true, photo: null }
    }
    if (typeof photo !== "string") return { ok: false, error: "photo must be a test-set id, an image link, or null" }
    const error = photoFromUrl(photo)
    return error ? { ok: false, error } : { ok: true, photo: state.photo?.name ?? null }
  },
  setBarLayout(layout: "example" | "all" | "default") {
    if (layout !== "example" && layout !== "all" && layout !== "default")
      return { ok: false, error: 'layout must be "example", "all" or "default"' }
    state.barLayout = layout
    return { ok: true }
  },
  /**
   * Rebuild the scene from a layout preset, on its first workspace:
   * "wallpaper-forward" (the default and the look-review desktop: one
   * half-width column and a floating terminal beside it, about half the
   * output left to the wallpaper, mirrored when the wallpaper's subject
   * sits on the left: the look's lock text-side is "right", or it states
   * none and its scene is composed left) or "classic" (two columns over
   * two thirds of it).
   */
  setLayoutPreset(preset: string) {
    if (!setLayoutPreset(preset)) return { ok: false, error: `preset must be one of ${LAYOUT_PRESETS.map((p) => `"${p}"`).join(", ")}` }
    return { ok: true, preset: state.layoutPreset }
  },
  /** Drive the scene: focus a column (±1) or a workspace (index). */
  scene(action: "focus-left" | "focus-right" | "workspace", index = 0) {
    if (action === "focus-left") focusColumn(-1)
    else if (action === "focus-right") focusColumn(1)
    else if (action === "workspace") {
      if (!focusWorkspace(index)) return { ok: false, error: `workspace must be a whole number 0 to ${state.workspaces.length - 1}` }
    } else return { ok: false, error: "action: focus-left, focus-right or workspace" }
    return { ok: true }
  },
  /**
   * The notification center mock: open it (the `center` surface) and set its
   * direction, do-not-disturb, collapsed groups, the focused row (an entry
   * key, an app name, "clear", or null), the pointer (an entry's text,
   * "go", or its dismiss button), the empty state and whether the sample's
   * Power group draws its app icon on its tile (`icons`).
   */
  setCenter(opts: {
    open?: boolean
    variant?: "wash" | "islands" | "rail"
    dnd?: boolean
    collapsed?: string[]
    focus?: number | string | null
    hover?: { key: number; part: "go" | "dismiss" } | null
    empty?: boolean
    icons?: boolean
  }) {
    if (typeof opts !== "object" || opts === null) return { ok: false, error: "takes an object" }
    if (opts.variant !== undefined && !["wash", "islands", "rail"].includes(opts.variant)) return { ok: false, error: 'variant: "wash", "islands" or "rail"' }
    if (opts.hover !== undefined && opts.hover !== null && (typeof opts.hover !== "object" || typeof opts.hover.key !== "number" || (opts.hover.part !== "go" && opts.hover.part !== "dismiss"))) {
      return { ok: false, error: 'hover: { key, part: "go" | "dismiss" } or null' }
    }
    if (opts.dnd !== undefined && typeof opts.dnd !== "boolean") return { ok: false, error: "dnd must be true or false" }
    if (opts.empty !== undefined && typeof opts.empty !== "boolean") return { ok: false, error: "empty must be true or false" }
    if (opts.icons !== undefined && typeof opts.icons !== "boolean") return { ok: false, error: "icons must be true or false" }
    if (opts.collapsed !== undefined && (!Array.isArray(opts.collapsed) || opts.collapsed.some((a) => typeof a !== "string"))) return { ok: false, error: "collapsed: app names" }
    if (opts.focus !== undefined && opts.focus !== null && typeof opts.focus !== "number" && typeof opts.focus !== "string") return { ok: false, error: "focus: an entry key, an app name, \"clear\" or null" }
    if (opts.variant !== undefined) state.center.variant = opts.variant
    if (opts.dnd !== undefined) state.center.dnd = opts.dnd
    if (opts.empty !== undefined) state.center.empty = opts.empty
    if (opts.icons !== undefined) state.center.icons = opts.icons
    if (opts.collapsed !== undefined) state.center.collapsed = [...opts.collapsed]
    if (opts.focus !== undefined) state.center.focus = opts.focus
    if (opts.hover !== undefined) state.center.hover = opts.hover ? { key: opts.hover.key, part: opts.hover.part } : null
    if (opts.open !== undefined) state.surfaces.center = !!opts.open
    return { ok: true }
  },
  /**
   * The login greeter mock (scootgreet, lab-only): open it (the `greeter`
   * surface, which replaces the desktop) and set its direction, conversation
   * state, typed name or listed users, Caps Lock, the session picker and a
   * power confirm. A bad key changes nothing.
   */
  setGreeter(opts: GreetOptions) {
    const r = applyGreetOptions(state.greet, opts)
    if (!r.ok) return r
    if (opts.open !== undefined) state.surfaces.greeter = opts.open
    return { ok: true, ...greetOptionsOf(state.greet, state.surfaces.greeter), view: greetView(state.greet) }
  },
  /** Every greeter direction, state and option, and what the current state shows. */
  describeGreeter() {
    // `current` takes setGreeter's own keys, so it round-trips.
    return { ...describeGreeter(), current: greetOptionsOf(state.greet, state.surfaces.greeter), view: greetView(state.greet) }
  },
  /**
   * scootlock's lock screen mock: open it (the `lock` surface), pick the
   * layout variant ("editorial", the default, which falls back to "hero" on a narrow output or a centred subject; "hero"; "card"; "column"), the
   * field's state (idle, typing, checking, failed, lockout, disabled) and
   * props (chars, message, caps, layout, lockoutSeconds, checkingMs), and which output
   * shows ("focused": the one with the field; "other": backdrop, clock and
   * date). scootlock draws in both modes, its text opposite the wallpaper's
   * subject; native mode draws card and column as editorial, as scootlock
   * does. Refused
   * input changes nothing.
   */
  setLock(opts: LockOptions) {
    const r = nextLock(state.lock, opts)
    if (!r.ok) return r
    Object.assign(state.lock, r.lock)
    if (r.open !== undefined) state.surfaces.lock = r.open
    // The variant drawn (after editorial's fallback) is the lock's data-lock-variant once it renders.
    const drawn = state.surfaces.lock ? "scootlock" : null
    return { ok: true, lock: { ...state.lock, open: state.surfaces.lock }, drawn }
  },
  /**
   * The look picker (scootlaunch --looks): open or close it (false cancels
   * back to what it opened on), filter it, focus a look (a name or an index
   * into the filtered list) and a wallpaper (a look name whose wallpaper to
   * wear, `own`, or an index: 0 is the look's own).
   */
  setPicker(opts: { open?: boolean; query?: string; focus?: string | number; wallpaper?: string | number }) {
    if (typeof opts !== "object" || opts === null) return { ok: false, error: "takes an object" }
    if (opts.query !== undefined && (typeof opts.query !== "string" || [...opts.query].length > 64)) return { ok: false, error: "query: a string of at most 64 characters" }
    if (opts.open === false) {
      cancelPicker()
      return { ok: true }
    }
    if (opts.open && !state.surfaces.picker) openPicker()
    if (!state.surfaces.picker) return { ok: false, error: "the picker is closed: pass open: true" }
    if (opts.query !== undefined) setQuery(opts.query)
    if (opts.focus !== undefined) {
      const list = filtered(state.picker.query)
      const i = typeof opts.focus === "number" ? opts.focus : list.findIndex((l) => l.name === opts.focus)
      if (!Number.isInteger(i) || i < 0 || i >= list.length) return { ok: false, error: `focus: a look shown (${list.map((l) => l.name).join(", ") || "none match"}) or an index below ${list.length}` }
      focusLook(i)
    }
    if (opts.wallpaper !== undefined) {
      const list = filtered(state.picker.query)
      const look = list[clampIndex(state.picker.focus, list.length)]
      if (!look) return { ok: false, error: "no look is focused" }
      const walls = wallpapersFor(look)
      const i = opts.wallpaper === "own" ? 0 : typeof opts.wallpaper === "number" ? opts.wallpaper : walls.findIndex((w) => w.from === opts.wallpaper)
      if (!Number.isInteger(i) || i < 0 || i >= walls.length) return { ok: false, error: `wallpaper: own, a look name (${walls.map((w) => w.from).join(", ")}) or an index below ${walls.length}` }
      focusWallpaper(i)
    }
    return { ok: true }
  },
  /** A key in the open picker: what `scootlaunch --looks-msg` sends (move left|right|up|down, keep, cancel). */
  pickerAction(action: "left" | "right" | "up" | "down" | "keep" | "cancel") {
    if (!state.surfaces.picker) return { ok: false, error: "the picker is closed" }
    const moves: Record<string, [number, number]> = { left: [-1, 0], right: [1, 0], up: [0, -1], down: [0, 1] }
    if (action in moves) movePicker(...moves[action]!)
    else if (action === "keep") keepPicker()
    else if (action === "cancel") cancelPicker()
    else return { ok: false, error: "action: left, right, up, down, keep or cancel" }
    return { ok: true }
  },
  /**
   * The picker as an agent reads it, the shape of `scootlaunch --looks-msg
   * state` (ipc.rs View): the state, and every shown look and the focused
   * look's wallpapers with their rectangles ([x, y, width, height], logical
   * px on the output here; native ones are surface-relative) and whether
   * each is in view.
   */
  picker() {
    const open = state.surfaces.picker
    const list = filtered(state.picker.query)
    const focus = list.length ? clampIndex(state.picker.focus, list.length) : null
    const look = focus === null ? null : list[focus]!
    const walls = look ? wallpapersFor(look) : []
    const root = document.querySelector('.stage-box[data-side="a"] .output') as HTMLElement | null
    const rect = (sel: string) => {
      const el = root?.querySelector(sel) as HTMLElement | null
      if (!root || !el) return { rect: [0, 0, 0, 0], visible: false }
      const o = root.getBoundingClientRect()
      const k = o.width / OUTPUTS[state.output].w
      const r = el.getBoundingClientRect()
      const clip = (el.parentElement?.closest(".strip") as HTMLElement | null)?.getBoundingClientRect() ?? o
      const x0 = Math.max(r.left, clip.left), x1 = Math.min(r.right, clip.right)
      const visible = x1 > x0 && r.bottom > clip.top && r.top < clip.bottom
      return { rect: visible ? [x0 - o.left, r.top - o.top, x1 - x0, r.height].map((v) => Math.round(v / k)) : [0, 0, 0, 0], visible }
    }
    const orig = state.picker.original
    return {
      ok: true,
      open,
      query: state.picker.query,
      live: true,
      focus: look ? { look: look.name, wallpaper: state.picker.wallpaper > 0 ? (walls[state.picker.wallpaper]?.from ?? null) : null } : null,
      original: { look: orig?.look ?? null },
      looks: list.map((l, i) => ({ name: l.name, title: l.title, dark: l.polarity === "dark", focused: i === focus, current: orig?.look === l.name, ...(open ? rect(`[data-picker-look="${l.name}"]`) : { rect: [0, 0, 0, 0], visible: false }) })),
      total: allLooks().length,
      wallpapers: walls.map((w, i) => ({ from: w.from, own: i === 0, focused: i === state.picker.wallpaper, ...(open ? rect(`[data-picker-wallpaper="${w.from}"]`) : { rect: [0, 0, 0, 0], visible: false }) })),
    }
  },
  /** Fan the deck direction out (as the pointer on it does), or collapse it. */
  setNotifyFan(on: boolean) {
    if (typeof on !== "boolean") return { ok: false, error: "on must be true or false" }
    state.notifyFan = on
    return { ok: true }
  },
  /** Rest the pointer on shown card `index` (0 the newest; -1 none): the lift, "Go to …" and the close button. */
  setNotifyHover(index: number) {
    if (typeof index !== "number" || !Number.isInteger(index) || index < -1 || index > 3) return { ok: false, error: "index must be a whole number -1 to 3" }
    state.notifyHover = index
    return { ok: true }
  },
  /**
   * The auth kit showcase (the `authkit` surface, shown by this call): the
   * view ("sheet", "lock", "greeter") and the state its components are
   * driven into: the field's state, chars, caps, layout, message,
   * lockoutSeconds, focused; users ("one", "few", "many"), picker ("typed", "menu", "avatars"), userMenuOpen,
   * sessions, sessionOpen, armed ("none", "suspend", "restart", "shutdown"); hour12,
   * highContrast, textScale (1-2), time ("YYYY-MM-DDTHH:MM" or null).
   */
  setAuthKit(opts: Record<string, unknown>) {
    const r = setAuthKit(opts)
    if (!r.ok) return r
    // The greeter replaces the whole desktop and would hide the kit: close it.
    state.surfaces.greeter = false
    state.surfaces.authkit = true
    return r
  },
  /** What the auth kit measured: the solved scrim and each text's contrast against the pixels behind it. */
  authKitReport() {
    return { ok: true, ...JSON.parse(JSON.stringify(authReport)) }
  },
  /** The lab's reduced-motion switch (the page's prefers-reduced-motion also turns it on). */
  setReducedMotion(on: boolean) {
    if (typeof on !== "boolean") return { ok: false, error: "on must be true or false" }
    state.reducedMotion = on
    return { ok: true }
  },
  /** How many notification cards show (1-4); the rest fold into the pill. */
  setNotifications(count: number) {
    if (typeof count !== "number" || !Number.isInteger(count) || count < 1 || count > 4) return { ok: false, error: "count must be a whole number 1 to 4" }
    state.notifyCount = count
    return { ok: true }
  },
  // --- wallpaper and look design ---------------------------------------------
  /** Every wallpaper primitive: params with ranges, help, CPU cost, examples; roles; limits. */
  describeCatalog() {
    return describeCatalog()
  },
  /** The JSON Schema of a scene spec. */
  wallpaperSchema() {
    return sceneJsonSchema()
  },
  /** A look's own scene spec (defaults filled), to read and remix. */
  presetScene(name: string) {
    const withScene = PRESETS.filter((p) => p.look.lab?.["wallpaper-scene"])
    const p = typeof name === "string" ? withScene.find((x) => x.name === name) : undefined
    if (!p) return { ok: false, error: `no scene for ${clip(name)}; looks with one: ${withScene.map((x) => x.name).join(", ") || "none"}; compose a scene into the slot first` }
    return { ok: true, name: p.name, origin: "look", scene: JSON.parse(JSON.stringify(p.look.lab!["wallpaper-scene"])) }
  },
  /** Each look's own scene, with whether it needs WebGL2. */
  listScenes() {
    const scenes = PRESETS.filter((p) => p.look.lab?.["wallpaper-scene"]).map((p) => {
      const s = p.look.lab!["wallpaper-scene"]!
      return { name: p.name, origin: "look" as const, title: s.name ?? p.name, gl: usesGl(s) }
    })
    return { ok: true, scenes, webgl: glSupport() ?? null }
  },
  /** Check a scene spec without applying it: errors, or the spec with defaults filled. A scene with a GL layer is refused in a browser without WebGL2. */
  validateWallpaper(spec: unknown) {
    const r = validateSpec(spec)
    if (r.spec && usesGl(r.spec) && glSupport() === false) return { ok: false, errors: [NO_WEBGL], elements: r.elements, raster: r.raster }
    return r.spec ? { ok: true, spec: r.spec, elements: r.elements, raster: r.raster, gl: usesGl(r.spec), warnings: r.warnings } : { ok: false, errors: r.errors, elements: r.elements, raster: r.raster }
  },
  /**
   * Validate, render and apply a scene spec as a slot's wallpaper; with
   * `variant`, one of the scene's own variants (its `variants`, by name)
   * instead of the base, as scootbg shows it when its time or scheme comes.
   */
  composeWallpaper(spec: unknown, slot: Slot = "a", variant?: string) {
    if (variant === undefined) return composeWallpaper(spec, slot)
    const refused = (error: string, errors?: string[]) => Promise.resolve({ ok: false as const, error, errors })
    if (typeof variant !== "string") return refused("variant must be the name of one of the scene's variants")
    const merged = variantSpec(spec, variant)
    if (!merged.spec) return refused("the scene variant was refused", merged.errors)
    return composeWallpaper(merged.spec, slot)
  },
  /** Build a whole look in slot a from seeds, a name and (optionally) a scene spec. */
  generateLook(opts: unknown) {
    return generateLook(opts)
  },
  /** Machine-readable checks: validation, contrast, gap costs, bar calmness, subject placement. */
  critique(slot: Slot = "a") {
    return critique(slot)
  },
  /** The whole desktop (wallpaper, a default layout's windows, the bar) and the wallpaper alone, as small base64 PNGs, in native mode. */
  preview(opts: PreviewOptions = {}) {
    return preview(opts ?? {})
  },
  /** Render a spec at up to 8 seeds, or 8 values of one parameter, and score each variant (never applied). */
  sweep(opts: SweepOptions) {
    return sweep(opts ?? {})
  },
  /** The Generate tab's spec: a start scene restyled (flat, duotone, lineart, pixel), its terrain's shape and hour, a seed; validated, never applied. */
  generateScene(opts: GenerateSceneOptions) {
    return generateScene(opts ?? {})
  },
  /** The wallpaper as an image: the whole data URL, or with offset/length a base64 chunk. */
  wallpaperFile(opts: { slot?: Slot; type?: "webp" | "png"; width?: number; offset?: number; length?: number } = {}) {
    return wallpaperFile(opts ?? {})
  },
  // --- bar design -----------------------------------------------------------
  /** The JSON Schema of a bar design (modules per section, shape, chrome, spacing: bar.toml keys). */
  barSchema() {
    return barJsonSchema()
  },
  /** Check a bar design without applying it: errors and warnings, or the clean design. */
  validateBar(spec: unknown) {
    return validateBar(spec)
  },
  /** Generate a bar design from a seed (mood calm, dense, floating or flush; look: the preset whose palette judges chips) and draw it in a slot. */
  generateBar(opts: unknown, slot: Slot = "a") {
    return generateAndCompose(opts, slot)
  },
  /** Validate a bar design and draw it in a slot. */
  composeBar(spec: unknown, slot: Slot = "a") {
    return composeBar(spec, slot)
  },
  /** The slot's composed bar as bar.toml text, for ~/.config/scoot/bar.toml ($XDG_CONFIG_HOME/scoot/bar.toml). */
  exportBar(slot: Slot = "a") {
    return exportBar(slot)
  },
  /**
   * Play a wallpaper transition from look `from` to look `to` on slot A,
   * as scootbg draws it (its field math, src/scootbg/field.blood; the chrome cross-fade as scoot and scootbar draw it):
   * kind fade, wipe, grow, bloom, dawn, dusk or curtain, by default the
   * incoming look's own with its duration, position and glow. `t` (eased
   * progress, 0..1) freezes a frame for a screenshot; without it, or with
   * play: true, it plays over durationMs. Slot A ends on `to`. `photo` brings
   * your own incoming picture (a photo-set id or link). null ends a frozen
   * transition.
   */
  transition(opts: TransitionOpts | null) {
    if (opts === null) {
      endTransition()
      return Promise.resolve({ ok: true })
    }
    return startTransition(opts)
  },
  /** Move a frozen transition to eased progress t. */
  seekTransition(t: number) {
    if (!tx.active) return { ok: false, error: "no transition is running" }
    if (typeof t !== "number" || !Number.isFinite(t) || t < 0 || t > 1) return { ok: false, error: "t must be a number from 0 to 1" }
    seek(t)
    return { ok: true, t: tx.t, frameMs: tx.frameMs, band: tx.band }
  },
  /** The scene's G-buffer (the structure map style stages read) as a PNG, with every ID and its share. */
  wallpaperIdMap(opts: IdMapOptions = {}) {
    return wallpaperIdMap(opts ?? {})
  },
  /** Every gap effect: id, description, CPU cost. */
  gaps() {
    return GAPS
  },
  /** The lab's whole state as data. */
  snapshot() {
    const summarize = (slot: Slot) => {
      const look = lookOf(slot)
      if (!look) return null
      const r = resolveLook(look)
      const pairs = allPairs(r, look)
      return {
        name: look.name,
        title: look.title,
        polarity: r.polarity,
        palette: r.palette,
        fonts: r.fonts,
        radius: r.radius,
        ring: [r.ringWidth, r.ringInactiveWidth],
        effects: r.effects,
        opacity: r.opacity,
        apps: look.apps,
        lab: look.lab ?? {},
        validation: validateLook(look),
        contrastFailures: pairs.filter((p) => !p.passWcag).map((p) => ({ pair: p.name, ratio: Number(p.ratio.toFixed(2)), needs: p.threshold, refuses: p.refuses })),
        apcaFailures: pairs.filter((p) => !p.passApca).map((p) => ({ pair: p.name, lc: Number(p.lc.toFixed(1)), needs: p.lcTarget })),
        gapsSet: activeGaps(look.lab),
        gapsDrawn: drawnGaps(look),
      }
    }
    return {
      fidelity: state.fidelity,
      output: state.output,
      surfaces: { ...state.surfaces },
      popup: state.popup,
      greeter: { labOnly: true, ...greetOptionsOf(state.greet, state.surfaces.greeter) },
      barLayout: state.barLayout,
      photo: state.photo?.name ?? null,
      layoutPreset: state.layoutPreset,
      workspace: state.activeWorkspace,
      focusedColumn: state.workspaces[state.activeWorkspace]?.focused ?? 0,
      // Whether the browser's agent has the lab's tools: "on", "absent"
      // (no WebMCP in this browser), "refused: <reason>", or "pending"
      // while the browser answers.
      webmcp: webmcpStatus(),
      a: summarize("a"),
      b: summarize("b"),
    }
  },
}

// Every lab action returns { ok: false, error } instead of throwing, for
// the page and for WebMCP alike: a bad argument must never break the bridge.
function guard<F extends (...args: never[]) => unknown>(name: string, fn: F): F {
  return ((...args: never[]) => {
    try {
      const r = fn(...args)
      if (r instanceof Promise) return r.catch((e: unknown) => ({ ok: false, error: `${name}: ${(e as Error)?.message ?? String(e)}` }))
      return r
    } catch (e) {
      return { ok: false, error: `${name}: ${(e as Error)?.message ?? String(e)}` }
    }
  }) as F
}
for (const key of Object.keys(lab) as (keyof typeof lab)[]) {
  const fn = lab[key] as unknown as (...args: never[]) => unknown
  ;(lab as Record<string, unknown>)[key] = guard(key, fn.bind(lab))
}

declare global {
  interface Window {
    agent: typeof agent
    lab: typeof lab
  }
  interface Document {
    modelContext?: ModelContext
  }
}

window.agent = agent
window.lab = lab


const LAB_TOOLS: { name: string; description: string; inputSchema: object; readOnly?: boolean; run: (i: Record<string, unknown>) => unknown }[] = [
  { name: "lab_snapshot", description: "The design lab's state: looks in slots a/b with resolved palette, validation, contrast failures, gap effects; surfaces; fidelity mode; webmcp, whether the browser took these tools.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.snapshot() },
  { name: "lab_list_looks", description: "List the shipped looks (presets) and which look each slot shows.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.listLooks() },
  { name: "lab_apply_look", description: "Apply a shipped look by name to slot a (default) or b. Slot a's edits are kept as a draft; fresh: true loads the shipped file instead of its draft.", inputSchema: { type: "object", properties: { name: { type: "string" }, slot: { enum: ["a", "b"] }, fresh: { type: "boolean" } }, required: ["name"] }, run: (i) => lab.applyLook(String(i.name), (i.slot as Slot) ?? "a", { fresh: i.fresh === true }) },
  { name: "lab_revert_look", description: "Drop slot a's edits: back to its shipped look.", inputSchema: { type: "object", properties: {} }, run: () => lab.revertLook() },
  { name: "lab_export_look", description: "Export a slot: look.toml (valid for scoot; lab tokens as trailing comments), the wallpaper scene JSON, and look.nix (a home-manager module for ./scoot-looks/<name>/).", inputSchema: { type: "object", properties: { slot: { enum: ["a", "b"] } } }, readOnly: true, run: (i) => lab.exportLook((i.slot as Slot) ?? "a") },
  { name: "lab_describe_catalog", description: "The wallpaper scene catalog: every primitive with params (type, range, default, help), CPU cost and an example; palette roles; position anchors; limits; the filter layers (duotone, pixelate, outline: they transform every layer before them) and a recipe per style (styles: flat, duotone, lineart, pixel); how terrain3d's hour (day, golden, blue) lights the land and what its shape (mountains, dunes, mesas, snowfield) builds. And `props`, the 3D prop registry a scene3d layer places (each prop's params, parts, anchors and triangles), with `scene3d`, how that layer works. And the post-process style chain (styleChain: its rules, shared params, cost and every stage with its class, params and an example). Read this before composing.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.describeCatalog() },
  { name: "lab_wallpaper_schema", description: "The JSON Schema (draft 2020-12) of a wallpaper scene spec.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.wallpaperSchema() },
  { name: "lab_validate_wallpaper", description: "Check a scene spec without applying it: errors (including the keep-clear rules: a crisp layer in the bar band), or the spec with defaults filled (a terrain3d light or shape param left out stays out: its hour or shape decides it) and warnings (a subject the one-window layout covers).", inputSchema: { type: "object", properties: { spec: { type: "object" } }, required: ["spec"] }, readOnly: true, run: (i) => lab.validateWallpaper(i.spec) },
  { name: "lab_compose_wallpaper", description: "Validate, render and apply a scene spec (JSON: version 1, seed, composition (left, center or right: the third the subject sits in, default right), layers of catalog primitives colored by palette roles) as a slot's wallpaper, dropping the look's [apps.scootlock] text-side (it described the old picture; the result's textSide.dropped names it) unless the scene replaces the slot's own scene with its subject in the same third, so the lock text and the mirrored judging desktop follow the scene's composition. By the same rule it drops the look's credits and license, which described the old picture (the result's credits names them): a generated scene has no photographer. Rasterizes it first, timed: a scene that takes over 2 s to draw changes nothing and is refused from then on. Returns errors or where the subjects landed.", inputSchema: { type: "object", properties: { spec: { type: "object" }, slot: { enum: ["a", "b"] }, variant: { type: "string", description: "one of the scene's own variants (its variants, by name): draw that variant instead of the base, as scootbg shows it at its time or scheme" } }, required: ["spec"] }, run: (i) => lab.composeWallpaper(i.spec, (i.slot as Slot) ?? "a", i.variant as string | undefined) },
  {
    name: "lab_generate_look",
    description:
      "Build a whole look in slot a from three seeds, a name and optionally a wallpaper scene spec. It starts from a preset (from; default afterglow for dark seeds, linen for light) and keeps its fonts, shape, effects, gap-effect tokens and desktop config; the result's `inherited` lists exactly what was kept. from: null is a clean start (scoot defaults, no gap effects). The look picker shows the new name.",
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        seeds: {
          type: "object",
          additionalProperties: false,
          properties: {
            base: { type: "string", pattern: "^#[0-9a-fA-F]{6}$", description: "the background; its lightness sets dark or light polarity" },
            accent: { type: "string", pattern: "^#[0-9a-fA-F]{6}$", description: "the accent (nudged until it reaches contrast on the background)" },
            contrast: { type: "number", minimum: 30, maximum: 100, default: 60, description: "30 soft to 100 maximal: text, dim and accent contrast targets scale with it" },
          },
          required: ["base", "accent"],
        },
        name: { type: "string", pattern: "^[a-z0-9-]{1,32}$", description: "the look's name (not a preset's)" },
        title: { type: "string", maxLength: 120 },
        description: { type: "string", maxLength: 120 },
        // The spec's schema is lab_wallpaper_schema's (generateLook validates it):
        // nested here, it made this tool's record 276 KB, past agent-browser's
        // 256 KiB per-record cap, which blocked its whole WebMCP catalog.
        wallpaperSpec: { type: "object", description: "a scene spec (lab_wallpaper_schema); default: the base look's scene, re-themed; none for a clean start" },
        from: { anyOf: [{ enum: PRESETS.map((p) => p.name) }, { type: "null" }], description: "the look to start from, or null for a clean start" },
        base: { anyOf: [{ enum: PRESETS.map((p) => p.name) }, { type: "null" }], description: "the same as from" },
      },
      required: ["seeds", "name"],
    },
    run: (i) => lab.generateLook(i),
  },
  { name: "lab_critique", description: "Machine-readable checks on a slot's look: validation; palette contrast (WCAG and APCA); contrast as the scene draws it in both modes (bar over the wallpaper, launcher rows and selected row, popups, notification cards); gap effects and the CPU cost of what the current mode draws; bar-band calmness; whether each focal subject is visible on the workspace as it stands and on the layouts scoot's default config gives (empty, one window, two columns: wallpaper.layouts, and hidden_in per subject), and the same per shape the scene bakes at (wallpaper.aspects: each of its outputs.aspects at 1920 wide, a shape that hides a subject 16:9 shows is an issue); advisory image metrics on the wallpaper at 480 px before grain (wallpaper.image: Sobel busyness under the default windows, the share of salience in the composition's third, each subject's contrast at thumbnail size, banding, CIEDE2000 drift from the palette roles). `issues` lists every failure as a sentence. The layouts are gap 12, new columns at 1/2 width from the left edge, under the look's bar; each has visibleShare, and per subject shown (the share of its body nothing covers) and visible (half or more); two columns fill the output (coversAll), so a subject hidden there is reported but not an issue. contrast.drawn.native and .aspirational apply per-app colors and surface opacity; gaps.costs counts what the current mode draws, gaps.setCosts every gap effect the look sets. Each image metric is advisory and an issue past its limit: busy[].sobel (mean 3x3 Sobel magnitude, 8-bit luma levels, under the one-window and two-columns windows) over 60; focal.share (a center-surround salience map, CIELAB, two scales, below the bar band; a uniform texture scores about 0.33) under 0.3 with a subject; thumbnail[].ratio (each subject's square against the ring around it at 1/8 scale, a WCAG ratio) when the best subject is under 1.25:1; banding.run (the widest flat band in a smooth gradient, stairs of 1 or 2 levels, output px) over 64 px with grain under 0.02; palette.drift (share-weighted mean CIEDE2000 from the 5 dominant colors, seeded k-means in CIELAB, to the nearest role or mix of two roles on the OKLab segment; palette.clusters lists each with its role or mix; a pinned color is judged against the role it replaces) over 6. A busy bar band is a luminance spread over 0.05. wallpaper.image is null without a browser canvas.", inputSchema: { type: "object", properties: { slot: { enum: ["a", "b"] } } }, readOnly: true, run: (i) => lab.critique((i.slot as Slot) ?? "a") },
  {
    name: "lab_wallpaper_file",
    description: `The slot's wallpaper image, as base64 in chunks: call with offset 0, then with offset = next until next is null, and concatenate data. { type: "webp", width: 1920 } is the file the exported look names (lab_export_look's wallpaperFile; its height follows the output's aspect: 1080 at 1920x1080, 1200 at 1280x800); width 2560 or 3840 renders the same scene for larger outputs. length defaults to and is capped at ${CHUNK_MAX} characters. The webp at 1920 is the scene rendered with its grain at quality 0.9, named wallpaper-<hash>.webp by the hash of the normalized scene with its keys sorted (the order a spec writes its keys in never changes the name). At the output's size it reuses the bitmap baked by the last lab_compose_wallpaper or lab_generate_look and draws nothing (a look not composed draws its scene once); other widths and PNG draw the scene once more, and a scene whose cost scaled by its pixels passes the raster budget is refused (at 3840, at most a quarter of the budget). The encode runs off the main thread. In the page, lab.wallpaperFile returns a dataUrl instead.`,
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        slot: { enum: ["a", "b"] },
        type: { enum: ["webp", "png"], default: "webp" },
        width: { type: "integer", minimum: 64, maximum: 3840, description: "pixels; height follows the output's aspect. Default: the output's width" },
        offset: { type: "integer", minimum: 0, default: 0 },
        length: { type: "integer", minimum: 1, maximum: CHUNK_MAX, default: CHUNK_MAX },
      },
    },
    readOnly: true,
    run: (i) => lab.wallpaperFile({ ...(i as { slot?: Slot; type?: "webp" | "png"; width?: number; length?: number }), offset: (i.offset === undefined ? 0 : i.offset) as number }), // wallpaperFile refuses an offset that is not a whole number
  },
  {
    name: "lab_wallpaper_id_map",
    description:
      "A scene's G-buffer: the structure map style stages read (layer ID, depth, sub-index, coverage per pixel), drawn for the slot's scene or a given spec, as a PNG data URL, with every ID (r = layer index + 1, its type, sub-index count, depth span and the share of the canvas it covers). view color (default): a hue per layer, lighter nearer, a dark line at every layer or sub-index edge; raw: the bytes themselves. Only solid layers have IDs (sky, land, silhouettes, sun, moon, water, terrain3d, a scene3d room: its window's glass keeps the IDs under it); light and marks (glows, blobs, stars, patterns, textures, shaders, linework) and filters have none. Use it before scoping a style stage with layers or exceptLayers. Changes nothing.",
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        spec: { type: "object", description: "a scene spec; default: the slot's scene" },
        slot: { enum: ["a", "b"] },
        width: { type: "integer", minimum: 64, maximum: 1920, default: 960 },
        view: { enum: ["color", "raw"], default: "color" },
      },
    },
    readOnly: true,
    run: (i) => lab.wallpaperIdMap(i),
  },
  {
    name: "lab_preview",
    description: `Look at the slot's desktop as it ships (native mode): a small PNG of the whole desktop (the wallpaper under one of scoot's default layouts, with the terminal windows and the bar drawn from the look) and of the wallpaper alone, each base64 in one piece. The desktop is a model drawn from the lab's rects and colors (text as bars: LAB_APPROXIMATIONS preview-desktop-model), not a capture of the stage. Judge a look by the desktop image first. Returns desktop and wallpaper (mime image/png) with width, height and bytes. The picture has no grain. The bar and windows follow the stage's surface toggles and output, read once when the call starts. A response is kept under 1,000,000 base64 characters: when the two images together would pass that, wallpaper is null and dropped says so.`,
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        slot: { enum: ["a", "b"] },
        width: { type: "integer", minimum: PREVIEW.min, maximum: PREVIEW.max, default: PREVIEW.width, description: "pixels; height follows the output's aspect" },
        layout: { enum: ["empty", "one-window", "two-columns"], default: "one-window", description: "which of scoot's default layouts the desktop shows (two columns fill the output)" },
      },
    },
    readOnly: true,
    run: (i) => lab.preview(i as PreviewOptions),
  },
  {
    name: "lab_sweep",
    description: `Render a scene spec at up to ${SWEEP_MAX} seeds, or ${SWEEP_MAX} values of one parameter, with the slot's look at preview size, and score each variant: the image metrics lab_critique reports, the bar band's calm, the default layouts that hide each subject, the validator's raster cost and element count, the issues as sentences, and a desktop preview PNG (base64; images: false leaves them out). Never applies a variant: compose the one you pick with lab_compose_wallpaper. Each variant reports what it set (seed or value), raster, elements, ms, metrics, the bar band's calm, each subject's hidden_in, issues and preview. A variant the validator refuses, or one that cannot draw, reports ok: false with the reason and the sweep goes on; it stops starting variants after 20 s and reports the rest as skipped, and a variant still drawing then as timed out. One sweep runs at a time, reading the output and the surface toggles once, when it starts. The response is kept under 1,000,000 base64 characters: previews stay in variant order while they fit, the rest are marked previewDropped: true and listed in previews: { dropped, reason }; a busy picture fits fewer, so sweep four at a time, or pass images: false and preview the ones you pick. Each variant is drawn at its own width: an SVG-only scene's metrics match lab_critique exactly, while shader and terrain3d layers drawn at that width can differ a little, so compare variants with each other and critique the one you compose. Give seeds or param, not both.`,
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        spec: { type: "object", description: "the scene spec to vary (lab_wallpaper_schema)" },
        seeds: { type: "array", items: { type: "integer", minimum: 0, maximum: 2147483647 }, minItems: 1, maxItems: SWEEP_MAX },
        param: {
          type: "object",
          additionalProperties: false,
          properties: {
            layer: { anyOf: [{ type: "integer", minimum: 0 }, { type: "string" }], description: "a layer index, or a layer type (its first layer); leave out to vary a top-level key" },
            key: { type: "string", description: `the layer's parameter (lab_describe_catalog), or without layer one of ${SWEEP_TOP_KEYS.join(", ")}` },
            values: { type: "array", minItems: 1, maxItems: SWEEP_MAX },
          },
          required: ["key", "values"],
        },
        width: { type: "integer", minimum: PREVIEW.min, maximum: PREVIEW.max, default: PREVIEW.width },
        images: { type: "boolean", default: true, description: "include each variant's desktop preview PNG" },
        layout: { enum: ["empty", "one-window", "two-columns"], default: "one-window" },
        slot: { enum: ["a", "b"] },
        palette: {
          type: "object",
          additionalProperties: false,
          description: "seeds, as lab_generate_from_seeds takes them: draw every variant with the slot's look repainted from them (never applied)",
          properties: { base: { type: "string" }, accent: { type: "string" }, contrast: { type: "number", minimum: 30, maximum: 100 } },
          required: ["base", "accent"],
        },
        variant: { type: "string", description: "one of the scene's own variants (its variants, by name): sweep that variant instead of the base" },
      },
      required: ["spec"],
    },
    readOnly: true,
    run: (i) => lab.sweep(i as SweepOptions),
  },
  {
    name: "lab_generate_scene",
    description:
      "The spec the Generate tab sweeps, without drawing or applying it: a scene to start from (from: \"current\", the slot's own, composed into it with lab_compose_wallpaper; or give spec, for instance a look's own from lab_preset_scene), restyled with one of lab_describe_catalog's style recipes (own keeps the scene's filters; flat keeps its subjects over two flat fills; duotone, lineart and pixel replace its filters with a duotone, an outline or a color pixelate), every terrain3d layer given a shape and hour, and a seed. Returns the validated spec, its raster cost and element count, whether it needs WebGL2, and warnings. A refusal (keep-clear, the raster budget, no WebGL2) returns the reason. Pass the spec to lab_sweep, then lab_compose_wallpaper.",
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        from: { type: "string" },
        spec: { type: "object" },
        style: { enum: [...STYLES] },
        shape: { enum: [...SHAPES] },
        hour: { enum: [...HOURS] },
        seed: { type: "integer", minimum: 0, maximum: 2147483647 },
        slot: { enum: ["a", "b"] },
        pins: { enum: ["keep", "drop"], description: "drop the scene's pinned roles so it is drawn in the palette alone; the default; keep leaves them as the scene has them" },
      },
    },
    readOnly: true,
    run: (i) => lab.generateScene(i as GenerateSceneOptions),
  },
  { name: "lab_preset_scene", description: "A wallpaper scene spec to read and remix before lab_compose_wallpaper (defaults filled): a look's own, by look name (lab_list_scenes lists the looks that wear one).", inputSchema: { type: "object", properties: { name: { type: "string" } }, required: ["name"] }, readOnly: true, run: (i) => lab.presetScene(String(i.name)) },
  { name: "lab_list_scenes", description: "Each look's own scene (lab_preset_scene reads one), with titles and whether it has a shader, terrain3d or scene3d layer (gl: needs WebGL2; webgl says whether this page has it).", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.listScenes() },
  { name: "lab_describe_tokens", description: "Every settable token path for lab_set_tokens: look leaves, apps.<app>.<key>, lab.* gap tokens and desktop.* config, each with its type, range or options and fallback; the palette roles and what each falls back to; the fonts the lab bundles.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.describeTokens() },
  { name: "lab_set_layout_preset", description: "Rebuild the scene's workspaces from a layout preset and show its first workspace: wallpaper-forward (the default, used for look reviews: one half-width column, a browser over a music player, and a floating terminal beside it; about half the output left to the wallpaper; mirrored, the column on the right, when the look's wallpaper subject sits on the left) or classic (a terminal over a music player beside a browser, two thirds of the output covered) or settings (scootsettings, the settings window, open over the default's windows). Workspaces 2 to 4 are the same in both.", inputSchema: { type: "object", properties: { preset: { enum: [...LAYOUT_PRESETS] } }, required: ["preset"] }, run: (i) => lab.setLayoutPreset(i.preset as string) },
  { name: "lab_scene", description: "Drive the scene: focus-left, focus-right, or workspace with index (0 the layout preset's hero: lab_set_layout_preset; 1 files, chat, editor; 2 calm; 3 dense).", inputSchema: { type: "object", properties: { action: { enum: ["focus-left", "focus-right", "workspace"] }, index: { type: "integer" } }, required: ["action"] }, run: (i) => lab.scene(i.action as "workspace", (i.index as number) ?? 0) },
  {
    name: "lab_set_greeter",
    description:
      "The login screen (scootgreet; it replaces the desktop while open). In scoot-native mode it draws what ships: the lock screen's card, one step at a time, from scenario, caps, lockoutSeconds and pam alone; the other options are lab-only. open; variant (editorial: the default, the text column opposite the wallpaper's subject, falling back to hero for a centered scene; hero; card; column); scenario (a preset over the field's canonical states: idle, typing, checking, failed, lockout, plus info, otp, expired, fingerprint, going-back: checking with Shift+Tab pressed, the screen saying it goes back once the check is done, and going-back-finger: the same while PAM waits for a finger, PAM's text then that line); users (greet.toml's user-list: list, the machine's people, the default as natively; typed: user-list = false, a Username field, nobody listed or named, and the session chip the machine's last session whoever is typed) and user (the chosen user's login, or \"\\u0000other\" for Other…, which asks for a typed name like the typed mode); caps; sessionOpen and session (index); confirm (suspend, restart or poweroff: the inline confirm; null: none); lockoutSeconds (0: the lockout is over, \"You can try again now.\"); pam (PAM messages for the info scenario, bounded as the native greeter bounds them). A bad key changes nothing. Returns the state and what it shows (view).",
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        open: { type: "boolean" },
        variant: { enum: ["editorial", "hero", "card", "column"] },
        scenario: { enum: ["idle", "typing", "checking", "failed", "lockout", "info", "otp", "expired", "fingerprint", "going-back", "going-back-finger"] },
        users: { enum: ["typed", "list"] },
        user: { type: "string", description: "The chosen user's login (describeGreeter().listedUsers), or \"\\u0000other\" for Other…" },
        caps: { type: "boolean" },
        sessionOpen: { type: "boolean" },
        session: { type: "integer", minimum: 0 },
        confirm: { enum: ["suspend", "restart", "poweroff", null] },
        lockoutSeconds: { type: "integer", minimum: 0, maximum: 86400 },
        pam: { anyOf: [{ type: "array", maxItems: 16, items: { type: "string", maxLength: 4096 } }, { type: "null" }], description: "PAM messages for the info scenario (untrusted text: the screen keeps the newest 4, each cut to 512 bytes with control characters stripped); null: the sample" },
      },
    },
    run: (i) => lab.setGreeter(i as GreetOptions),
  },
  { name: "lab_describe_greeter", description: "The greeter mock's directions (and the default), scenarios, the field states, user modes, sessions and power actions, the current settings and what they show.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.describeGreeter() },
  {
    name: "lab_set_lock",
    description:
      "The lock screen mock (scootlock): open it and set the variant (editorial, the default, falls back to hero on a narrow output or a centred wallpaper subject; hero; card; column), the password field's state and props, and which output shows (focused: with the field; other: backdrop, clock and date only). Both modes draw scootlock; native mode keeps the text column on the left and draws card and column as editorial, as scootlock does.",
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        open: { type: "boolean" },
        variant: { enum: [...LOCK_VARIANTS] },
        state: { enum: [...LOCK_STATES] },
        chars: { type: "integer", minimum: 0, maximum: 256, description: "characters typed (mask dots); a state sets a sample count" },
        message: { type: ["string", "null"], maxLength: MESSAGE_LIMIT, description: "PAM or client text for the message row (untrusted: bounded by boundText to two lines of 120 characters, ellipsized past them); null: the state's own" },
        caps: { type: "boolean" },
        layout: { type: ["string", "null"], pattern: LAYOUT_PATTERN, description: "the active layout's short name when there is more than one; null otherwise" },
        lockoutSeconds: { type: "integer", minimum: 0, maximum: 3600, description: "the lockout's seconds left; 0: it is over ('You can try again now.')" },
        checkingMs: { type: "integer", minimum: 0, maximum: 60000, description: "how long the check has run: under 300 no spinner, from 10000 'Still checking…'" },
        output: { enum: ["focused", "other"] },
        user: { type: "string", minLength: 1, maxLength: USER_LIMIT, description: "the display name (bounded by boundText: control, bidi and invisible characters gone, drawn on one line)" },
        login: { type: "string", pattern: LOGIN_PATTERN, description: "the login name: it keys the avatar's color (scoot_look::avatar_color), as scootlock's does" },
        picture: { type: "boolean", description: "whether the user has an AccountsService picture: true draws the sample picture in the avatar, false the initials tile" },
      },
    },
    run: (i) => lab.setLock(i as LockOptions),
  },
  { name: "lab_set_picker", description: "The look picker (scootlaunch --looks): open (true/false: false cancels back to the look it opened on), query (type-to-filter), focus (a look name or index), wallpaper (own, a look name whose wallpaper to wear, or an index: 0 is the look's own).", inputSchema: { type: "object", additionalProperties: false, properties: { open: { type: "boolean" }, query: { type: "string", maxLength: 64 }, focus: { type: ["string", "integer"] }, wallpaper: { type: ["string", "integer"] } } }, run: (i) => lab.setPicker(i as Parameters<typeof lab.setPicker>[0]) },
  { name: "lab_picker_action", description: "A key in the open picker: left, right, up, down, keep (Enter) or cancel (Esc).", inputSchema: { type: "object", properties: { action: { enum: ["left", "right", "up", "down", "keep", "cancel"] } }, required: ["action"] }, run: (i) => lab.pickerAction(i.action as "keep") },
  { name: "lab_picker", description: "The picker's state as data, the shape of scootlaunch --looks-msg state: open, query, the focused look and wallpaper, the look it opened on, and every look and the focused look's wallpapers with its rect ([x, y, w, h], logical px on the output) and whether it is in view.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.picker() },
  { name: "lab_set_notify_hover", description: "Rest the pointer on notification card INDEX (0 the newest, -1 none).", inputSchema: { type: "object", properties: { index: { type: "integer" } }, required: ["index"] }, run: (i) => lab.setNotifyHover(i.index as number) },
  { name: "lab_set_notify_fan", description: "Fan the notification deck out (true) or collapse it (false).", inputSchema: { type: "object", properties: { on: { type: "boolean" } }, required: ["on"] }, run: (i) => lab.setNotifyFan(i.on as boolean) },
  { name: "lab_set_auth_kit", description: "The auth kit showcase (lock screen and greeter components): view sheet | lock | greeter, and the state to drive them into: state (idle, typing, checking, failed, lockout, disabled), chars, caps, layout (\"EN\" or null), message, lockoutSeconds, focused, users (one, few, many), picker (typed, menu, avatars), userMenuOpen, sessions, sessionOpen, armed (none, suspend, restart, shutdown), hour12, highContrast, textScale (1-2), time.", inputSchema: { type: "object", properties: { view: { enum: ["sheet", "lock", "greeter"] }, state: { enum: ["idle", "typing", "checking", "failed", "lockout", "disabled"] }, chars: { type: "integer" }, caps: { type: "boolean" }, layout: { type: ["string", "null"] }, message: { type: ["string", "null"] }, lockoutSeconds: { type: "integer" }, focused: { type: "boolean" }, users: { enum: ["one", "few", "many"] }, picker: { enum: ["typed", "menu", "avatars"] }, userMenuOpen: { type: "boolean" }, sessions: { type: "integer" }, sessionOpen: { type: "boolean" }, armed: { enum: ["none", "suspend", "restart", "shutdown"] }, hour12: { type: "boolean" }, highContrast: { type: "boolean" }, textScale: { type: "number" }, time: { type: ["string", "null"] } } }, run: (i) => lab.setAuthKit(i) },
  { name: "lab_auth_kit_report", description: "The auth kit's measurements: the solved scrim and every text's contrast against the pixels composited behind it.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.authKitReport() },
  { name: "lab_set_reduced_motion", description: "The lab's reduced-motion switch: the auth kit, windows, bar popups, launcher, notification cards, center and a played wallpaper transition stand still. desktop.accessibility.reduceMotion is scoot's own setting.", inputSchema: { type: "object", properties: { on: { type: "boolean" } }, required: ["on"] }, run: (i) => lab.setReducedMotion(i.on as boolean) },
  { name: "lab_set_notifications", description: "How many notification cards show, 1 to 4.", inputSchema: { type: "object", properties: { count: { type: "integer" } }, required: ["count"] }, run: (i) => lab.setNotifications(i.count as number) },
  { name: "lab_import_look", description: "Load look.toml text into a slot.", inputSchema: { type: "object", properties: { toml: { type: "string" }, slot: { enum: ["a", "b"] } }, required: ["toml"] }, run: (i) => lab.importLook(String(i.toml), (i.slot as Slot) ?? "a") },
  { name: "lab_set_tokens", description: "Set tokens by dotted path (lab_describe_tokens lists them): palette.accent, fonts.size, shape.radius, apps.scootbar.bar.padding, lab.hairline, desktop.layout.gap. A null value unsets. Stops at the first refusal; warns about fonts the lab does not bundle. A wallpaper.image naming another file, or a wallpaper.color replacing an image, drops the look's credits and license (they described the old picture); a license set since the last picture change (in the same call, before or after it, or in an earlier call) is kept as the new picture's.", inputSchema: { type: "object", properties: { tokens: { type: "object" }, slot: { enum: ["a", "b"] } }, required: ["tokens"] }, run: (i) => lab.setTokens(i.tokens as Record<string, unknown>, (i.slot as Slot) ?? "a") },
  {
    name: "lab_look_from_image",
    description:
      "Build a whole look from an image, as `scoot look new NAME --from-image PATH` does: the palette (background, surface, foreground, dim, border, accent, accent-fg, urgent) and 16 terminal colors from the image's colors, every scoot contrast pair passing, the image as the wallpaper. Polarity comes from the image unless given. Returns the palette, where the accent came from, and a warning when the image is busy behind the bar.",
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        dataUrl: { type: "string", description: "the image as a data: URL (PNG, JPEG, GIF or WebP, at most 32 MiB)" },
        polarity: { enum: ["dark", "light"], description: "force dark or light; default: from the image" },
        name: { type: "string", pattern: "^[a-z0-9-]{1,32}$", description: 'the look\'s name (not a preset\'s); default "from-image"' },
        slot: { enum: ["a", "b"] },
        base: { anyOf: [{ enum: PRESETS.map((p) => p.name) }, { type: "null" }], description: "a look to start from, as --base: keeps its fonts, bar shape and spacing, radii, effects, per-app keys and desktop config, and repaints only the colors and wallpaper; default: afterglow for a dark image, linen for a light one; null: a complete look with scoot's default structure (--no-base)" },
      },
      required: ["dataUrl"],
    },
    run: (i) => lab.lookFromImage({ dataUrl: i.dataUrl as string, polarity: i.polarity as "dark" | "light" | undefined, name: i.name as string | undefined, slot: (i.slot as Slot) ?? "a", base: i.base as string | null | undefined }),
  },
  { name: "lab_generate_from_seeds", description: "Repaint a look from three seeds (base, accent hex; contrast 30-100) in OKLCH, keeping fonts, shape and effects. A scene the slot shows is drawn again in the new colors (wallpaper: the compose result; refused, the old picture stays and wallpaperNote says why); an image or solid-color wallpaper stays (wallpaperNote says so).", inputSchema: { type: "object", properties: { base: { type: "string" }, accent: { type: "string" }, contrast: { type: "number" }, slot: { enum: ["a", "b"] } }, required: ["base", "accent"] }, run: (i) => lab.generateFromSeeds({ base: String(i.base), accent: String(i.accent), contrast: Number(i.contrast ?? 60) }, (i.slot as Slot) ?? "a") },
  { name: "lab_toggle_surface", description: `Show or hide a surface: ${SURFACES.join(", ")}.`, inputSchema: { type: "object", properties: { name: { enum: [...SURFACES] }, on: { type: "boolean" } }, required: ["name"] }, run: (i) => lab.toggleSurface(i.name as SurfaceKey, i.on as boolean | undefined) },
  { name: "lab_set_fidelity", description: "native = only what scoot draws today; aspirational = also draw (badged) gap effects.", inputSchema: { type: "object", properties: { mode: { enum: ["native", "aspirational"] } }, required: ["mode"] }, run: (i) => lab.setFidelity(i.mode as "native" | "aspirational") },
  { name: "lab_bar_schema", description: "The JSON Schema of a bar design: modules per section (left, center, right, from the default bar's twelve), shape (span, islands, island), chrome (none, chips, separators), margin (gap or flush), radius, padding, spacing, opacity, the workspaces pill shape and the title's app dot. Every field is a bar.toml key native scootbar reads.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.barSchema() },
  { name: "lab_validate_bar", description: "Check a bar design without applying it: errors (each naming its field) and coherence warnings, or the clean design.", inputSchema: { type: "object", properties: { spec: { type: "object" } }, required: ["spec"] }, readOnly: true, run: (i) => lab.validateBar(i.spec) },
  {
    name: "lab_generate_bar",
    description: "Generate a coherent bar design from a seed and draw it in a slot: the best-scored of 24 candidates drawn in the mood's rules (calm, dense, floating, flush), scored on section balance, what one island can hold, the chips' contrast on the look's palette and the measured paint cost. Returns the design, its bar.toml, the critique and the reasons. The same seed, mood and look give the same bar.",
    inputSchema: {
      type: "object",
      additionalProperties: false,
      properties: {
        seed: { type: "integer", minimum: 0, maximum: 4294967295 },
        mood: { enum: [...BAR_MOODS], description: "default: drawn from the seed" },
        look: { enum: PRESETS.map((p) => p.name), description: "the palette chips are judged on; default afterglow" },
        slot: { enum: ["a", "b"] },
      },
      required: ["seed"],
    },
    run: (i) => {
      const { slot, ...opts } = i
      return lab.generateBar(opts, (slot as Slot) ?? "a")
    },
  },
  { name: "lab_compose_bar", description: "Validate a bar design (lab_bar_schema) and draw it in a slot's bar. Returns errors, or the design, warnings, its measured paint cost and its bar.toml.", inputSchema: { type: "object", properties: { spec: { type: "object" }, slot: { enum: ["a", "b"] } }, required: ["spec"] }, run: (i) => lab.composeBar(i.spec, (i.slot as Slot) ?? "a") },
  { name: "lab_export_bar", description: `The slot's composed bar as bar.toml text (the built-in default's module tables with the design's keys over them), for ${BAR_TOML_PATH}.`, inputSchema: { type: "object", properties: { slot: { enum: ["a", "b"] } } }, readOnly: true, run: (i) => lab.exportBar((i.slot as Slot) ?? "a") },
  { name: "lab_transition", description: "Play a wallpaper transition on slot A from look `from` to look `to`, as scootbg draws it: kind fade, wipe, grow, bloom (from the look's subject position, else the picture's brightest region, its front following the light), dawn/dusk (led by the incoming picture's light), curtain (from an edge, the top by default); absent, the incoming look's own. t (eased progress 0..1) freezes a frame; omit it to play. Options: durationMs, feather (wipe/grow soft edge in px, 0 hard), origin {x,y} px (grow, bloom), angle (wipe, curtain), glow (#rrggbb or null; absent, the look's own), photo (photo-set id or link). Bar and window chrome cross-fade in OKLab (lab-only).", inputSchema: { type: "object", properties: { kind: { enum: ["fade", "wipe", "grow", "bloom", "dawn", "dusk", "curtain"] }, from: { type: "string" }, to: { type: "string" }, t: { type: "number", minimum: 0, maximum: 1 }, play: { type: "boolean" }, durationMs: { type: "number" }, feather: { type: "number" }, origin: { type: "object", properties: { x: { type: "number" }, y: { type: "number" } } }, angle: { type: "number" }, glow: { type: ["string", "null"] }, photo: { type: "string" } }, required: ["from", "to"] }, run: (i) => lab.transition(i as unknown as TransitionOpts) },
  { name: "lab_gaps", description: "Every gap effect id with its description and CPU cost.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.gaps() },
]

// ui-sdk's three tools as its own registerTools hands them over (same
// names, schemas and annotations), but through the lab's one helper, which
// reports a refusal where ui-sdk's drops it outside its dev build. `act`
// and `query` go through the agent's public methods: the lab marks nothing
// `data-agent-confirm`, so ui-sdk's extra `allow` (which answers for a
// person on such a step) has nothing to decide.
const AGENT_RUN: Record<string, WebMcpTool["execute"]> = {
  snapshot: () => agent.snapshot(),
  query: (input) => agent.query((input ?? {}) as Parameters<typeof agent.query>[0]),
  act: (input, options) => agent.act(input as Parameters<typeof agent.act>[0], { signal: options?.signal }),
}
// tests/webmcp.test.ts pins agent.tools to these three names, so a ui-sdk
// upgrade that adds a tool fails there instead of going unregistered here.
export const AGENT_TOOLS: WebMcpTool[] = agent.tools.flatMap((t) => {
  const execute = AGENT_RUN[t.name]
  return execute
    ? [{ name: t.name, description: t.description, inputSchema: t.inputSchema, annotations: { readOnlyHint: t.name === "snapshot", untrustedContentHint: true, consequentialHint: t.name === "act" }, execute }]
    : []
})

const webmcpTools = new AbortController()
void registerWebMcp(
  typeof document === "undefined" ? undefined : document.modelContext,
  [
    ...AGENT_TOOLS,
    ...LAB_TOOLS.map((tool) => ({
      name: tool.name,
      description: tool.description,
      inputSchema: tool.inputSchema,
      annotations: { readOnlyHint: !!tool.readOnly },
      execute: (input: Record<string, unknown>) => tool.run(input ?? {}),
    })),
  ],
  webmcpTools.signal,
  typeof isSecureContext === "undefined" || isSecureContext,
)

if (import.meta.hot) import.meta.hot.dispose(() => webmcpTools.abort())
