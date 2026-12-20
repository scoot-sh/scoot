// Every WebMCP tool the lab registers (agent.ts LAB_TOOLS, and ui-sdk's
// three) and the control in the page that does the same thing. The rule
// (lab/README.md, "Every tool gets a control"): a tool lands with its
// control and its entry here, in the same PR.
//
// - ui: the control, by ARIA role and accessible name (exact), after the
//   `open` steps that reveal it. more: the further controls that cover the
//   rest of the tool's options (each after its own `open`, or the entry's).
//   partial: what the tool can do that the controls cannot yet.
// - reference: a read-only dump. `panel` names the readable region that
//   shows it; without one the panel is still missing.
// - missing: no control yet, and what it would take.
// - page: ui-sdk's own tools, which read and drive the page's controls, so
//   the page is their UI.
//
// tests/tool-ui.test.ts holds this list to the registered tools, and
// scripts/a11y-check.cjs opens the built lab and checks that every control
// named here is visible, enabled and reachable with Tab. Neither file
// imports anything at run time: a11y-check.cjs reads this one with
// TypeScript's transpiler.

/** A control or region by ARIA role and exact accessible name. */
export interface Control {
  role: string
  name: string
}

/**
 * A step that reveals a control: an editor tab, a surface switched on (its
 * toggle's name after "Surface "), a card opened (its disclosure button's
 * name), or a window.lab call.
 */
export type Reveal = { tab: string } | { surface: string } | { expand: string } | { lab: string; args?: unknown[] }

/** A further control for the same tool, and the steps that reveal it when they differ from the entry's. */
export interface More {
  ui: Control
  open?: Reveal[]
}

export type ToolUi =
  | { ui: Control; open?: Reveal[]; more?: More[]; partial?: string }
  | { reference: string; panel?: Control; open?: Reveal[] }
  | { missing: string }
  | { page: string }

const button = (name: string): Control => ({ role: "button", name })
const combobox = (name: string): Control => ({ role: "combobox", name })
const textbox = (name: string): Control => ({ role: "textbox", name })
const region = (name: string): Control => ({ role: "region", name })
/** A Reference card: the tab, then its disclosure. */
const reference = (card: string): Reveal[] => [{ tab: "Reference" }, { expand: card }]
/** The editor head's slot switch: the token tabs edit slot B (the compare look). */
const EDIT_B: More = { ui: { role: "radio", name: "Edit slot B" } }

/**
 * The Generate tab with a scene to start from: the shipped looks wear photos
 * and the lab ships no scene library, so slot A first gets a small scene of
 * its own (sky, sun, ridges), which the tab (and the Scene tab's Load) then
 * offers.
 */
const WITH_SCENE: Reveal[] = [{ lab: "composeWallpaper", args: [{ version: 1, seed: 3, layers: [{ type: "sky" }, { type: "sun" }, { type: "ridges" }] }, "a"] }, { tab: "Generate" }]

export const TOOL_UI: Record<string, ToolUi> = {
  // ui-sdk's tools: the page itself.
  snapshot: { page: "reads the page's accessibility tree" },
  query: { page: "finds the page's controls by role and name" },
  act: { page: "operates the page's controls" },

  lab_snapshot: { reference: "the whole lab state: both slots' looks, validation, contrast failures, gap effects, surfaces, fidelity, WebMCP status", panel: region("Lab state"), open: reference("Lab state") },
  lab_list_looks: { ui: combobox("Look") },
  lab_apply_look: { ui: combobox("Look"), more: [{ ui: button("Load shipped file"), open: [{ tab: "File" }] }] },
  lab_revert_look: { ui: button("Revert look"), open: [{ lab: "setTokens", args: [{ "palette.accent": "#3a7bd5" }] }] },
  // Slot B: the Generate tab's bundle of the slot it works in (look.toml, look.nix and the scene in one zip).
  lab_export_look: { ui: button("Download look.toml"), open: [{ tab: "File" }], more: [{ ui: { role: "radio", name: "Generate in slot B" }, open: [{ tab: "Generate" }] }, { ui: button("Download bundle (.zip) of slot A"), open: [{ tab: "Generate" }] }] },
  lab_import_look: { ui: button("Open file…"), open: [{ tab: "File" }], more: [{ ui: textbox("Paste a look.toml") }, EDIT_B] },
  lab_set_tokens: { ui: { role: "textbox", name: "palette.accent" }, open: [{ tab: "Look" }], more: [EDIT_B] },
  lab_describe_tokens: { reference: "every token path with its type, range, fallback and help; the palette roles' fallbacks; the bundled fonts", panel: region("Tokens"), open: reference("Tokens") },
  lab_look_from_image: { ui: button("Make a look from an image…"), open: [{ tab: "Look" }] },
  lab_generate_from_seeds: { ui: button("Apply to A"), open: [{ tab: "Seeds" }] },
  // title, description and wallpaperSpec are set after Create look: in Look → About and the Scene tab.
  lab_generate_look: {
    ui: button("Create look"),
    open: [{ tab: "Seeds" }],
    more: [{ ui: textbox("New look name") }, { ui: combobox("New look start") }, { ui: textbox("title"), open: [{ tab: "Look" }] }, { ui: textbox("description"), open: [{ tab: "Look" }] }, { ui: textbox("Scene JSON"), open: [{ tab: "Scene" }] }],
  },

  lab_describe_catalog: { reference: "the scene catalog: primitives and their params, palette roles, anchors, limits, filters, styles, 3D props and the style chain", panel: region("Scene catalog"), open: reference("Scene catalog") },
  lab_wallpaper_schema: { reference: "the JSON Schema of a scene spec", panel: region("Scene schema"), open: reference("Scene schema") },
  lab_validate_wallpaper: { ui: button("Validate scene"), open: [{ tab: "Scene" }], more: [{ ui: textbox("Scene JSON") }] },
  lab_compose_wallpaper: { ui: button("Apply to A"), open: [{ tab: "Scene" }], more: [{ ui: button("Apply to B") }] },
  lab_preset_scene: { ui: button("Load scene"), open: [WITH_SCENE[0]!, { tab: "Scene" }], more: [{ ui: combobox("Scene to load") }] },
  lab_list_scenes: { ui: combobox("Generate start scene"), open: WITH_SCENE },
  lab_generate_scene: { ui: combobox("Generate style"), open: [{ tab: "Generate" }] },
  lab_sweep: { ui: button("Generate variants"), open: WITH_SCENE },
  // Chunked reads (offset, length) are how an agent's transport carries the file; a download takes it whole.
  lab_wallpaper_file: {
    ui: button("Generate download WebP"),
    open: [{ tab: "Generate" }],
    more: [{ ui: button("Generate download PNG") }, { ui: { role: "radio", name: "2560 px wide" } }, { ui: { role: "radio", name: "3840 px wide" } }],
  },
  lab_wallpaper_id_map: {
    ui: button("Draw ID map"),
    open: reference("Scene ID map"),
    more: [{ ui: { role: "radio", name: "Raw" } }, { ui: textbox("ID map width (px)") }, { ui: button("Map this scene"), open: [{ tab: "Scene" }] }],
  },
  lab_preview: { ui: button("Draw preview"), open: reference("Preview"), more: [{ ui: { role: "radio", name: "Two columns" } }, { ui: textbox("Preview width (px)") }] },
  lab_critique: { reference: "the critique: validation, contrast as drawn, gap effects and cost, bar calm, subject visibility and image metrics", panel: region("Critique"), open: reference("Critique") },

  lab_set_layout_preset: { ui: { role: "radio", name: "Classic" }, more: [{ ui: { role: "radio", name: "Wallpaper-forward" } }] },
  lab_scene: { ui: button("Workspace 2"), more: [{ ui: button("Focus left"), open: [{ tab: "Apps" }] }, { ui: button("Focus right"), open: [{ tab: "Apps" }] }] },
  lab_toggle_surface: { ui: button("Surface launcher") },
  lab_set_fidelity: { ui: { role: "switch", name: "scoot-native only" } },
  lab_set_reduced_motion: { ui: { role: "switch", name: "Reduced motion" } },
  lab_gaps: { reference: "every gap effect with its description and CPU cost", panel: { role: "tabpanel", name: "Gaps" }, open: [{ tab: "Gaps" }] },
  lab_transition: {
    ui: button("Play"),
    open: [{ tab: "Gaps" }],
    more: ["duration (ms)", "feather (px)", "origin x (px)", "origin y (px)", "angle (°)"].map((n) => ({ ui: textbox(`Transition ${n}`) })).concat([{ ui: combobox("Transition glow") }, { ui: combobox("Transition photo") }]),
  },

  lab_set_greeter: {
    ui: combobox("Greeter direction"),
    open: [{ surface: "greeter" }],
    more: [
      { ui: combobox("Greeter scenario") },
      { ui: button("Greeter user list") },
      { ui: combobox("Greeter user") },
      { ui: button("Greeter Caps Lock") },
      { ui: button("Greeter sessions") },
      { ui: combobox("Greeter session") },
      { ui: combobox("Greeter power confirm") },
      { ui: { role: "spinbutton", name: "Greeter lockout seconds" } },
      { ui: textbox("Greeter PAM messages") },
    ],
  },
  lab_describe_greeter: { reference: "the greeter's directions, scenarios, field states, user modes, sessions and power actions", panel: region("Greeter"), open: reference("Greeter") },
  lab_set_lock: {
    ui: combobox("Lock variant"),
    open: [{ surface: "lock" }],
    more: [
      { ui: combobox("Lock state") },
      { ui: combobox("Lock output") },
      { ui: button("Lock Caps Lock") },
      { ui: { role: "spinbutton", name: "Lock typed characters" } },
      { ui: { role: "spinbutton", name: "Lock lockout seconds" } },
      { ui: { role: "spinbutton", name: "Lock checking ms" } },
      { ui: textbox("Lock layout") },
      { ui: textbox("Lock user") },
      { ui: textbox("Lock login") },
      { ui: button("Lock picture") },
      { ui: textbox("Lock message") },
    ],
  },
  lab_set_picker: { ui: button("Surface look picker"), more: [{ ui: combobox("Picker look"), open: [{ surface: "look picker" }] }, { ui: combobox("Picker wallpaper") }] },
  lab_picker_action: { ui: { role: "listbox", name: "Looks" }, open: [{ surface: "look picker" }] },
  lab_picker: { reference: "the picker's state with every column's and wallpaper's rect", panel: { role: "listbox", name: "Looks" }, open: [{ surface: "look picker" }] },
  lab_set_notify_hover: { ui: combobox("Notifications pointer on"), open: [{ surface: "notifications" }] },
  lab_set_notify_fan: { ui: button("Notifications fan open"), open: [{ surface: "notifications" }] },
  lab_set_notifications: { ui: combobox("Notifications shown"), open: [{ surface: "notifications" }] },
  lab_set_auth_kit: {
    ui: combobox("Auth kit view"),
    open: [{ surface: "auth kit" }],
    more: [
      ...["field", "users", "picker", "armed"].map((n) => ({ ui: combobox(`Auth kit ${n}`) })),
      ...["Caps Lock", "focused", "user menu", "session menu", "12-hour", "high contrast"].map((n) => ({ ui: button(`Auth kit ${n}`) })),
      ...["typed characters", "lockout seconds", "sessions", "text scale"].map((n) => ({ ui: { role: "spinbutton", name: `Auth kit ${n}` } })),
      { ui: textbox("Auth kit layout") },
      { ui: textbox("Auth kit message") },
      // A datetime-local field has no ARIA role of its own; Chromium exposes it as a group of spin fields.
    ],
  },
  lab_auth_kit_report: {
    reference: "the auth kit's solved scrim and every text's contrast over the pixels behind it (the sheet shows a summary and the four lowest)",
    panel: region("Auth kit report"),
    open: reference("Auth kit report"),
  },

  lab_bar_schema: { reference: "the JSON Schema of a bar design", panel: region("Bar schema"), open: reference("Bar schema") },
  lab_validate_bar: { ui: button("Validate bar"), open: [{ tab: "Bar" }], more: [{ ui: textbox("Bar design JSON") }] },
  // Variants come from the generator behind lab.generateBar; Use puts one in the design JSON, and Compose draws it in a slot (the tool's slot).
  lab_generate_bar: {
    ui: button("Generate bar variants"),
    open: [{ tab: "Bar" }],
    more: [{ ui: textbox("Bar seed") }, { ui: combobox("Bar mood") }, { ui: combobox("Bar look") }, { ui: button("Compose into B") }],
  },
  lab_compose_bar: { ui: button("Compose into A"), open: [{ tab: "Bar" }], more: [{ ui: button("Compose into B") }, { ui: textbox("Bar design JSON") }] },
  lab_export_bar: { ui: button("Download bar.toml"), open: [{ tab: "Bar" }], more: [{ ui: button("Copy bar.toml") }, { ui: { role: "radio", name: "bar.toml: Slot B" } }] },
}

/** A tool's entry still waits for its control (missing) or its readable panel (a reference without one). */
export function pending(entry: ToolUi): boolean {
  return "missing" in entry || ("reference" in entry && !entry.panel)
}
