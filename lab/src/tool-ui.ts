// Every WebMCP tool the lab registers (agent.ts LAB_TOOLS, and ui-sdk's
// three) and the control in the page that does the same thing. The rule
// (lab/README.md, "Every tool has a control"): a tool lands with its
// control and its entry here, in the same PR.
//
// - ui: the control, by ARIA role and accessible name (exact), after the
//   `open` steps that reveal it. partial: what the tool can do that the
//   control cannot yet.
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

/** A step that reveals a control: an editor tab, a surface switched on (its toggle's name after "Surface "), or a window.lab call. */
export type Reveal = { tab: string } | { surface: string } | { lab: string; args?: unknown[] }

export type ToolUi =
  | { ui: Control; open?: Reveal[]; partial?: string }
  | { reference: string; panel?: Control; open?: Reveal[] }
  | { missing: string }
  | { page: string }

const button = (name: string): Control => ({ role: "button", name })
const combobox = (name: string): Control => ({ role: "combobox", name })
const SLOT_B = "slot B (the compare look) has no editing controls"

export const TOOL_UI: Record<string, ToolUi> = {
  // ui-sdk's tools: the page itself.
  snapshot: { page: "reads the page's accessibility tree" },
  query: { page: "finds the page's controls by role and name" },
  act: { page: "operates the page's controls" },

  lab_snapshot: { reference: "the whole lab state: both slots' looks, validation, contrast failures, gap effects, surfaces, fidelity, WebMCP status" },
  lab_list_looks: { ui: combobox("Look") },
  lab_apply_look: { ui: combobox("Look"), partial: "fresh: the shipped file instead of slot A's draft (Revert does it after the fact)" },
  lab_revert_look: { ui: button("Revert look"), open: [{ lab: "setTokens", args: [{ "palette.accent": "#3a7bd5" }] }] },
  lab_export_look: { ui: button("Download look.toml"), open: [{ tab: "File" }], partial: SLOT_B },
  lab_import_look: { ui: button("Open file…"), open: [{ tab: "File" }], partial: SLOT_B },
  lab_set_tokens: { ui: { role: "textbox", name: "palette.accent" }, open: [{ tab: "Look" }], partial: SLOT_B },
  lab_describe_tokens: { reference: "every token path with its type, range, fallback and help; the palette roles' fallbacks; the bundled fonts" },
  lab_look_from_image: { ui: button("Make a look from an image…"), open: [{ tab: "Look" }] },
  lab_generate_from_seeds: { ui: button("Apply to A"), open: [{ tab: "Seeds" }] },
  lab_generate_look: { missing: "a whole new look from seeds: its name, the preset it starts from or a clean start, and a scene (Seeds repaints the current look only)" },

  lab_describe_catalog: { reference: "the scene catalog: primitives and their params, palette roles, anchors, limits, filters, styles, 3D props and the style chain" },
  lab_wallpaper_schema: { reference: "the JSON Schema of a scene spec" },
  lab_validate_wallpaper: { missing: "a scene JSON editor with a Validate action" },
  lab_compose_wallpaper: { missing: "a scene JSON editor with an Apply action (Generate's Keep composes only a generated variant)" },
  lab_preset_scene: { missing: "a scene JSON editor that loads a look's or the library's scene" },
  lab_list_scenes: { ui: combobox("Generate start scene"), open: [{ tab: "Generate" }] },
  lab_generate_scene: { ui: combobox("Generate style"), open: [{ tab: "Generate" }] },
  lab_sweep: { ui: button("Generate variants"), open: [{ tab: "Generate" }] },
  lab_wallpaper_file: { ui: button("Generate download WebP"), open: [{ tab: "Generate" }], partial: "widths other than 1920 (2560, 3840) and chunked reads" },
  lab_wallpaper_id_map: { reference: "the scene's G-buffer: a PNG of its layer IDs and every ID's type, depth and coverage" },
  lab_preview: { missing: "a preview of the slot's desktop under scoot's default layouts (empty, one window, two columns)" },
  lab_critique: { reference: "the critique: validation, contrast as drawn, gap effects and cost, bar calm, subject visibility and image metrics" },

  lab_scene: { ui: button("Workspace 2"), partial: "focus-left and focus-right are the Alt+H and Alt+L keys, with no control" },
  lab_toggle_surface: { ui: button("Surface launcher") },
  lab_set_fidelity: { ui: { role: "switch", name: "scoot-native only" } },
  lab_set_reduced_motion: { ui: { role: "switch", name: "Reduced motion" } },
  lab_gaps: { reference: "every gap effect with its description and CPU cost", panel: { role: "tabpanel", name: "Gaps" }, open: [{ tab: "Gaps" }] },
  lab_transition: { ui: button("Play"), open: [{ tab: "Gaps" }], partial: "duration, feather, origin, angle, glow and photo" },

  lab_set_greeter: { ui: combobox("Greeter direction"), open: [{ surface: "greeter" }], partial: "user index, session index, power confirm, lockout seconds and PAM messages" },
  lab_describe_greeter: { reference: "the greeter's directions, scenarios, field states, user modes, sessions and power actions" },
  lab_set_lock: { missing: "lock screen controls: variant, field state, typed characters, message, Caps Lock, layout, lockout, checking time, output and user" },
  lab_set_picker: { ui: button("Surface look picker"), partial: "focus by name and a borrowed wallpaper are reached with the keys, one step at a time" },
  lab_picker_action: { ui: { role: "listbox", name: "Looks" }, open: [{ surface: "look picker" }] },
  lab_picker: { reference: "the picker's state with every column's and wallpaper's rect", panel: { role: "listbox", name: "Looks" }, open: [{ surface: "look picker" }] },
  lab_set_notify_hover: { missing: "a Surface control for the card the pointer rests on (focus inside a card lifts it, but nothing picks a card by index)" },
  lab_set_notify_fan: { missing: "a Surface control to fan the deck (focus inside the deck fans it, but nothing holds it open)" },
  lab_set_notifications: { missing: "a Surface control for how many cards show (1 to 4)" },
  lab_set_auth_kit: { missing: "auth kit controls: the view (sheet, lock, greeter) and every state it drives" },
  lab_auth_kit_report: { reference: "the auth kit's solved scrim and every text's contrast over the pixels behind it (the sheet shows a summary and the four lowest)" },

  lab_bar_schema: { reference: "the JSON Schema of a bar design" },
  lab_validate_bar: { missing: "a Bar tab that checks a bar design" },
  lab_generate_bar: { missing: "a Bar tab that generates bar designs" },
  lab_compose_bar: { missing: "a Bar tab that draws a bar design in a slot" },
  lab_export_bar: { missing: "a Bar tab that exports bar.toml" },
}

/** A tool's entry still waits for its control (missing) or its readable panel (a reference without one). */
export function pending(entry: ToolUi): boolean {
  return "missing" in entry || ("reference" in entry && !entry.panel)
}
