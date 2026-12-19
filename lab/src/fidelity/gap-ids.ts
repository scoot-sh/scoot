// The gap ids, one per line, in the order the lab lists them. Add a gap's
// line here with its file in gaps/<id>.ts. This file is `merge=union` in
// .gitattributes: two branches that each add a gap merge with no conflict,
// and tests/fidelity-list.test.ts catches what a union merge can get wrong
// (an id twice, an id with no file, a file with no id). Keep each line of
// the list a whole entry or a comment, so a union of the two sides is still
// TypeScript. That holds for the list's lines only: if both sides edit the
// `export const` line, the closing `] as const` or the GapId type, the
// union keeps both versions, and the typecheck fails.
export const GAP_IDS = [
  "backdrop-blur",
  "wallpaper-preblur",
  "continuous-corners",
  "concentric-radii",
  "notify-header-card",
  "color-emoji",
  "wallpaper-parallax",
  "notify-origin",
  "agent-presence",
  "spotlight-launcher",
  "hairline",
  "top-highlight",
  "surface-levels",
  "alpha-states",
  "gradient-ring",
  "letter-spacing",
  "tabular-nums",
  "display-font",
  "bar-vertical",
  "grain",
  "procedural-wallpaper",
  "window-glass",
  "launcher-scrim",
  "launcher-hints",
  "focus-dim",
  "lock-subject-side",
  "lock-directions",
  "hover-transition",
  "transition-from-pointer",
  "greeter",
  // The auth kit (src/scene/auth/, the `authkit` surface): the lock
  // screen's and greeter's input components, lab-only until their native
  // scootui widgets land, one PR per group (
  // https://linear.app/yackey-labs/issue/YAC-538). Each native PR removes its entry. They
  // switch on with the surface, not a look token.
  "auth-password-field",
  "auth-button-tweens",
  "auth-focus-ring",
  "auth-avatar",
  "auth-picker-motion",
  "auth-power-actions",
  "auth-backdrop",
  "auth-access-settings",
  "auth-screen-reader",
] as const

export type GapId = (typeof GAP_IDS)[number]
