// The agent bridge. Two layers:
//
// 1. ui-sdk's `createAgent()`: every control in the lab is a ui-sdk
//    component named by what it sets (token paths, "Look", "scoot-native
//    only", surface names), so `agent.snapshot()`, `agent.query()` and
//    `agent.act()` drive the page semantically. `registerTools` hands those
//    three to the browser's agent over WebMCP where the browser has it.
//
// 2. `window.lab`: lab-level actions (list/apply/export/import looks, set
//    tokens, seed a look, toggle surfaces and fidelity, take a snapshot),
//    also registered as WebMCP tools (`lab_*`) next to ui-sdk's.
//
// Import this before mounting the app: the bridge hears components as
// they are created.

import { createAgent, registerTools } from "@ui-sdk/vue/agent"
import { GAPS } from "./fidelity"
import { getToken, setToken, type Slot } from "./edit"
import { applyLook, applyPreset, drawnGaps, revertLook, focusColumn, focusWorkspace, OUTPUTS, state, SURFACES, type OutputKey, type PopupKind, type SurfaceKey } from "./state"
import { allPairs } from "./tokens/contrast"
import { activeGaps } from "./tokens/lab-ext"
import { PRESETS } from "./tokens/presets"
import { resolveLook } from "./tokens/resolve"
import { hasOwn } from "./tokens/grammar"
import { importLook } from "./tokens/toml"
import { validateLook } from "./tokens/validate"
import { composeWallpaper, critique, exportBundle, generateLook, seedLook, wallpaperFile } from "./design"
import { describeCatalog, sceneJsonSchema, validateSpec } from "./wallpaper/spec.ts"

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
    return applyPreset(name, slot, opts) ? { ok: true } : { ok: false, error: `no look named ${name}` }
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
  /** Set one token (palette.accent, apps.scootbar.bar.padding, lab.hairline, desktop.layout.gap). */
  setToken(path: string, value: unknown, slot: Slot = "a") {
    const error = setToken(path, value, slot)
    return error ? { ok: false, error } : { ok: true, value: getToken(path, slot) }
  },
  /** Set several tokens at once; stops at the first refusal. */
  setTokens(tokens: Record<string, unknown>, slot: Slot = "a") {
    if (!tokens || typeof tokens !== "object" || Array.isArray(tokens)) return { ok: false, error: "tokens must be an object of path → value" }
    for (const [path, value] of Object.entries(tokens)) {
      const error = setToken(path, value, slot)
      if (error) return { ok: false, error }
    }
    return { ok: true }
  },
  /** Repaint a slot from three seeds; keeps fonts, shape, effects, wallpaper. */
  generateFromSeeds(seeds: { base: string; accent: string; contrast?: number }, slot: Slot = "a") {
    if (slot !== "a" && slot !== "b") return { ok: false, error: 'slot must be "a" or "b"' }
    return seedLook(seeds, slot)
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
  setBarLayout(layout: "example" | "all") {
    if (layout !== "example" && layout !== "all") return { ok: false, error: 'layout must be "example" or "all"' }
    state.barLayout = layout
    return { ok: true }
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
  /** Check a scene spec without applying it: errors, or the spec with defaults filled. */
  validateWallpaper(spec: unknown) {
    const r = validateSpec(spec)
    return r.spec ? { ok: true, spec: r.spec, elements: r.elements } : { ok: false, errors: r.errors, elements: r.elements }
  },
  /** Validate, render and apply a scene spec as a slot's wallpaper. */
  composeWallpaper(spec: unknown, slot: Slot = "a") {
    return composeWallpaper(spec, slot)
  },
  /** Build a whole look in slot a from seeds, a name and (optionally) a scene spec. */
  generateLook(opts: unknown) {
    return generateLook(opts)
  },
  /** Machine-readable checks: validation, contrast, gap costs, bar calmness, subject placement. */
  critique(slot: Slot = "a") {
    return critique(slot)
  },
  /** The wallpaper as an image data URL: { type: "png" | "webp", width }. */
  wallpaperFile(opts: { slot?: Slot; type?: "webp" | "png"; width?: number } = {}) {
    return wallpaperFile(opts ?? {})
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
      const pairs = allPairs(r)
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
      barLayout: state.barLayout,
      workspace: state.activeWorkspace,
      focusedColumn: state.workspaces[state.activeWorkspace]?.focused ?? 0,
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
    modelContext?: {
      registerTool: (tool: object, options?: { signal?: AbortSignal }) => Promise<void>
    }
  }
}

window.agent = agent
window.lab = lab

// WebMCP: ui-sdk's snapshot/query/act, then the lab's own tools.
const allowAll = () => true
const cleanup = registerTools(agent, { allow: allowAll })

const LAB_TOOLS: { name: string; description: string; inputSchema: object; readOnly?: boolean; run: (i: Record<string, unknown>) => unknown }[] = [
  { name: "lab_snapshot", description: "The design lab's state: looks in slots a/b with resolved palette, validation, contrast failures, gap effects; surfaces; fidelity mode.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.snapshot() },
  { name: "lab_list_looks", description: "List the shipped looks (presets) and which look each slot shows.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.listLooks() },
  { name: "lab_apply_look", description: "Apply a shipped look by name to slot a (default) or b. Slot a's edits are kept as a draft; fresh: true loads the shipped file instead of its draft.", inputSchema: { type: "object", properties: { name: { type: "string" }, slot: { enum: ["a", "b"] }, fresh: { type: "boolean" } }, required: ["name"] }, run: (i) => lab.applyLook(String(i.name), (i.slot as Slot) ?? "a", { fresh: i.fresh === true }) },
  { name: "lab_revert_look", description: "Drop slot a's edits: back to its shipped look.", inputSchema: { type: "object", properties: {} }, run: () => lab.revertLook() },
  { name: "lab_export_look", description: "Export a slot: look.toml (valid for scoot; lab tokens as trailing comments), the wallpaper scene JSON, and look.nix (a home-manager module for ./scoot-looks/<name>/).", inputSchema: { type: "object", properties: { slot: { enum: ["a", "b"] } } }, readOnly: true, run: (i) => lab.exportLook((i.slot as Slot) ?? "a") },
  { name: "lab_describe_catalog", description: "The wallpaper scene catalog: every primitive with params (type, range, default, help), CPU cost and an example; palette roles; position anchors; limits. Read this before composing.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.describeCatalog() },
  { name: "lab_wallpaper_schema", description: "The JSON Schema (draft 2020-12) of a wallpaper scene spec.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.wallpaperSchema() },
  { name: "lab_validate_wallpaper", description: "Check a scene spec without applying it: errors, or the spec with defaults filled.", inputSchema: { type: "object", properties: { spec: { type: "object" } }, required: ["spec"] }, readOnly: true, run: (i) => lab.validateWallpaper(i.spec) },
  { name: "lab_compose_wallpaper", description: "Validate, render and apply a scene spec (JSON: version 1, seed, layers of catalog primitives colored by palette roles) as a slot's wallpaper. Returns errors or where the subjects landed.", inputSchema: { type: "object", properties: { spec: { type: "object" }, slot: { enum: ["a", "b"] } }, required: ["spec"] }, run: (i) => lab.composeWallpaper(i.spec, (i.slot as Slot) ?? "a") },
  { name: "lab_generate_look", description: "Build a whole look in slot a: seeds { base, accent, contrast? }, name ([a-z0-9-]), optional title, description, wallpaperSpec (a scene spec) and from (a lab look to start from).", inputSchema: { type: "object", properties: { seeds: { type: "object" }, name: { type: "string" }, title: { type: "string" }, description: { type: "string" }, wallpaperSpec: { type: "object" }, from: { type: "string" } }, required: ["seeds", "name"] }, run: (i) => lab.generateLook(i) },
  { name: "lab_critique", description: "Machine-readable checks on a slot's look: validation, contrast failures, gap effects and their CPU cost, bar-band calmness of the wallpaper, and whether its focal subjects land where wallpaper is visible. `issues` lists what to fix.", inputSchema: { type: "object", properties: { slot: { enum: ["a", "b"] } } }, readOnly: true, run: (i) => lab.critique((i.slot as Slot) ?? "a") },
  { name: "lab_wallpaper_file", description: "The slot's wallpaper as an image data URL (type png or webp, width 64-3840), to look at or save as the look's wallpaper file.", inputSchema: { type: "object", properties: { slot: { enum: ["a", "b"] }, type: { enum: ["png", "webp"] }, width: { type: "integer" } } }, readOnly: true, run: (i) => lab.wallpaperFile(i as { slot?: Slot; type?: "webp" | "png"; width?: number }) },
  { name: "lab_scene", description: "Drive the scene: focus-left, focus-right, or workspace with index (0 hero: terminal, music, browser; 1 files, chat, editor; 2 calm; 3 dense).", inputSchema: { type: "object", properties: { action: { enum: ["focus-left", "focus-right", "workspace"] }, index: { type: "integer" } }, required: ["action"] }, run: (i) => lab.scene(i.action as "workspace", (i.index as number) ?? 0) },
  { name: "lab_set_notifications", description: "How many notification cards show, 1 to 4.", inputSchema: { type: "object", properties: { count: { type: "integer" } }, required: ["count"] }, run: (i) => lab.setNotifications(i.count as number) },
  { name: "lab_import_look", description: "Load look.toml text into a slot.", inputSchema: { type: "object", properties: { toml: { type: "string" }, slot: { enum: ["a", "b"] } }, required: ["toml"] }, run: (i) => lab.importLook(String(i.toml), (i.slot as Slot) ?? "a") },
  { name: "lab_set_tokens", description: "Set tokens by dotted path: palette.accent, fonts.size, shape.radius, apps.scootbar.bar.padding, lab.hairline, desktop.layout.gap. A null value unsets.", inputSchema: { type: "object", properties: { tokens: { type: "object" }, slot: { enum: ["a", "b"] } }, required: ["tokens"] }, run: (i) => lab.setTokens(i.tokens as Record<string, unknown>, (i.slot as Slot) ?? "a") },
  { name: "lab_generate_from_seeds", description: "Repaint a look from three seeds (base, accent hex; contrast 30-100) in OKLCH, keeping fonts, shape and wallpaper.", inputSchema: { type: "object", properties: { base: { type: "string" }, accent: { type: "string" }, contrast: { type: "number" }, slot: { enum: ["a", "b"] } }, required: ["base", "accent"] }, run: (i) => lab.generateFromSeeds({ base: String(i.base), accent: String(i.accent), contrast: Number(i.contrast ?? 60) }, (i.slot as Slot) ?? "a") },
  { name: "lab_toggle_surface", description: `Show or hide a surface: ${SURFACES.join(", ")}.`, inputSchema: { type: "object", properties: { name: { enum: [...SURFACES] }, on: { type: "boolean" } }, required: ["name"] }, run: (i) => lab.toggleSurface(i.name as SurfaceKey, i.on as boolean | undefined) },
  { name: "lab_set_fidelity", description: "native = only what scoot draws today; aspirational = also draw (badged) gap effects.", inputSchema: { type: "object", properties: { mode: { enum: ["native", "aspirational"] } }, required: ["mode"] }, run: (i) => lab.setFidelity(i.mode as "native" | "aspirational") },
  { name: "lab_gaps", description: "Every gap effect id with its description and CPU cost.", inputSchema: { type: "object", properties: {} }, readOnly: true, run: () => lab.gaps() },
]
const labTools = new AbortController()
for (const tool of LAB_TOOLS) {
  document.modelContext
    ?.registerTool(
      {
        name: tool.name,
        description: tool.description,
        inputSchema: tool.inputSchema,
        annotations: { readOnlyHint: !!tool.readOnly },
        execute: (input: Record<string, unknown>) => tool.run(input ?? {}),
      },
      { signal: labTools.signal },
    )
    .catch(() => {})
}

if (import.meta.hot)
  import.meta.hot.dispose(() => {
    cleanup()
    labTools.abort()
  })
