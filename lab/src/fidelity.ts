// The fidelity gate. Every visual effect the lab can draw is either
// `native` (scootui or the compositor draws it today, per the inventory's
// §4.10 "explicitly NOT supported" list) or `gap:<id>` (needs new scootui or
// compositor work). In "scoot-native only" mode the scene draws native
// effects alone, so what you see is what ships; "aspirational" mode draws
// gap effects too and badges them.
//
// Each gap is its own file, fidelity/gaps/<id>.ts, with its id on a line of
// fidelity/gap-ids.ts; each lab approximation is fidelity/approximations/<id>.ts.
// One file per entry keeps parallel PRs from colliding here.
//
// CPU cost ratings come from research-b §6 (software rasterizer, pixman or
// scootui, damage-limited, 1080p-4K): free < cheap < moderate < expensive.

import { GAP_IDS, type GapId } from "./fidelity/gap-ids"
import { gather } from "./fidelity/gather"
import type { GapEffect, LabApproximation } from "./fidelity/types"

export type { GapId } from "./fidelity/gap-ids"
export { GAP_SURFACES, type CpuCost, type GapEffect, type LabApproximation, type Surface } from "./fidelity/types"

/** The gathered list, or a load-time error naming every problem in it. */
function load<T extends { id: string }>(kind: string, shards: Record<string, T>, order?: readonly string[]): readonly T[] {
  const { entries, problems } = gather(kind, shards, order)
  if (problems.length > 0) throw new Error(`src/fidelity: ${problems.join("; ")}`)
  return entries
}

/** Every gap, in gap-ids.ts's order. */
export const GAPS: readonly GapEffect[] = load("gap", import.meta.glob<GapEffect>("./fidelity/gaps/*.ts", { eager: true, import: "default" }), GAP_IDS)

export type EffectTag = "native" | `gap:${GapId}`

/** The gap list, for iteration (the same array as GAPS). */
export const GAP_LIST: readonly GapEffect[] = GAPS

export const GAP_BY_ID: ReadonlyMap<string, GapEffect> = new Map(GAPS.map((g) => [g.id, g]))


/** Is `id` a known gap? */
export function isGapId(id: string): id is GapId {
  return GAP_BY_ID.has(id)
}

/**
 * What scootui and the compositor draw natively today, as the lab renders
 * it. Kept as data so the fidelity panel can list both sides.
 */
export const NATIVE_EFFECTS = [
  "Solid fills, flat alpha (bar opacity, popup/card/launcher opacity, terminal alpha)",
  "Rounded rects with anti-aliased corners (bar, popups, launcher, cards)",
  "Focus ring outside the window, solid, snaps on focus change; the focused ring's OKLCH hue turns shape.ring-tint of the way toward its window's app hue at the accent's lightness and chroma, a #rrggbbaa accent keeping its alpha (focus_tint.rs tint_toward_app, scoot-look rotate_toward_hue; the lab's tintedRing and rotateTowardHue; tests/fixtures/ring-tint-sweep.json pins the two byte for byte)",
  "Calm focus ring and faint window edge: render_scoot writes the focused ring as focus at shape.ring-chroma of its OKLCH chroma (scoot-look scale_chroma, twin scaleChroma; tests/fixtures/ring-chroma-sweep.json pins the two) and the inactive ring as foreground at shape.ring-edge's alpha, #rrggbbaa, composited over the wallpaper in the gap (tests/parity.test.ts compares the lab's ring colors with scoot-look build for every shipped look)",
  "One gap (scootui surface.rs GAP, scoot [layout] gap): between windows, around them, under the bar, the bar's inset (bar.margin = \"gap\") and the notification stack's (an unset margin_px), so cards line up with the windows' top and right edges",
  "Lit focus ring (shape.ring-glow, focus_ring_glow): a soft bloom of the focused ring's color around its window, the rounded rect grown 1 px and blurred 12 px at 0.55 x the strength (a #rrggbbaa ring at its alpha's share of that, none at alpha 00: the premultiplied ring pixel scaled), under every window so it shows only in the gaps (decorations/glow.rs: nine tiles built once per corner, color, strength and scale)",
  "Agent presence (`scoot msg agent status`, palette.agent, src/scoot/agent.blood and src/scootbar/agent.blood): while an agent is at work, a ring in its color on the window it acts on (as wide as the window's own, at least 2 px, never past half the gap), the lit ring's glow in that color at 0.6 or the look's strength, whichever is more, scoot's own arrow in that color where it points (Mocu's pairing for the rim), and the bar's `agent` module: a chip 66 % of the bar tall, the color at 18 % under a 1 px line at 45 %, with a dot and its 3 px halo at 30 %",
  "Rings for work that goes on (scootbar's `activities` module, src/scootbar/activities.blood and painter.blood paint_rings): for each notification whose latest update carries a value, a ring 1.5 em wide and 0.12 of that thick, 0.45 em apart, filled clockwise from the top in the app's color over the foreground at 22 %, the app's letter at 0.64 em inside, at most four and then +N; its card is on the stack only where no bar shows the ring",
  "Rounded window corners, anti-aliased under a painted ring: blended toward the focused ring (rounded/fringe.rs) and toward the unfocused edge over what lies behind the window (rounded/blend.rs); a window with no ring (width 0, or a ring color with alpha 00) keeps the 1 px pixel-center staircase (rounded.rs, the lab's windowCorners)",
  "Vertical 2-stop gradient fill (effects.fill = gradient, ±26/20 shift)",
  "Shadow presets soft / deep / glow per surface, windows included (effects.shadow, scoot's window_shadow, decorations/shadow.rs): every window casts the look's preset, a tiled window's under the strip and a floating window's directly under it (over the strip), never over a tiled neighbor and never through its own body, glow in the focused ring's active color; none for a fullscreen window or a self-decorated one drawn with square corners",
  "Workspace pill / circle / square / dots / underline (workspaces.pill-shape = \"underline\": the active number in the text color over a 2 px accent bar along the pill's bottom row, as wide as the number plus a quarter of the padding each side)",
  "Bar shapes (bar.shape, scootbar render/shape.rs): span (one fill), islands (a capsule per section that shows something, transparent between them, each with the bar's fill, radius, shadow and, with a look's [state], hairline and lit top edge; clicks between them fall through) and island (one capsule as wide as the content, centered; sections in order, 12 px apart)",
  "Module chrome (bar.chrome): chips (a capsule under each module in the state ladder's hover step, selected under the pointer, 4 px in from the bar's top and bottom, corners concentric with the bar's, at least 4 px apart) and separators (the separator line in the ladder's hairline, 1 px unless bar.separator is wider; in one island also between sections)",
  "Column minimap (scootbar `minimap`): blocks at their columns' widths, focused in the accent, the viewport outlined (an empty workspace keeps the capsule's width with nothing drawn in it), and the hovered/focused card's source column lit in its app color. The lab marks the card's modeled column; native marks when the card's source window is its column's focused window (the only window id scoot's `columns` event carries), so a stacked column's other windows mark nothing. Both let the focused column keep its focused fill and mark nothing when the column is clipped out of the plan's drawn blocks; the lab has no minimap `active-color` token, so it draws the focused app/accent where native can use a configured active color.",
  "Popup entrance slide (12 px), launcher scale 0.96 + fade, card slide/fade/scale/drop",
  "Spring and ease-out curves (one baked spring, bounce blend)",
  "Text weights 100-900 in the family's nearest face by CSS's matching rule (scootui text/face.rs): a variable font instanced at the weight, else the Medium/SemiBold/Bold file beside the regular one; the bar's and launcher's text at fonts.ui-weight, the notification summary at title.weight (600), bold runs bold. A real italic face for <i>, else the upright face slanted 14° as a browser synthesizes it. Title tracking in the notifier",
  "scootlock's lock screen, the Nix desktop profile's default locker (scootlock layout.rs, bake.rs, view.rs): the editorial column in the third opposite the wallpaper's subject (the look's [apps.scootlock] text-side, else the worn scene's composition, else the left; both shipped looks on the left) (a capitals date kicker, the clock at 15 % of the output height, the avatar (the user's picture, else the initials tile in the login's color) and name, the 360x48 capsule field and a two-line message row), or the centred hero for a centred subject or on an output narrower than 1.25:1; other outputs the date and clock only. The backdrop is scootbg's ≤320 px blurred picture per output (lockblur.rs) scaled to the output once, baked with the auth kit's scrim and glow (scootui surface/auth.rs, bake.rs): the look's background as a scrim, 140/255 behind the text column to 64/255 over the subject on dark looks (77/255 to 26/255 light), which the solver raises in 13/255 steps until every ink of the column (the time, the full-foreground kicker, the date, the name, the message and the colon) reads over the scrim and glow as composited, capped at 204/255 and then taking high contrast's 217/255 (then held to where the text ends, and a look with no contrast to spare goes on to 255/255, with no glow and the colon and the hint in full foreground); and an accent glow on the clock's ink, radius 1.3x the ink's width, 51/255 dark / 28/255 light (none under high contrast). The time is 300 on dark looks and 400 on light, at the display optical size; then only damage. swaylock-effects (its ring and banner) stays one option away and is not drawn in the lab",
  "Frosted notification cards, deck sheets, pill and center (effects.backdrop = \"frosted\", backdrop-tint, backdrop-blur): scootbg's small copy of the wallpaper, blurred once per change by scootnotify (scootui::frost), under the fill at the tint; the wallpaper, never the windows. Off under [accessibility] reduce-transparency (desktop.accessibility.reduceTransparency), which makes the cards, pill and center opaque; the look picker (scootlaunch --looks) does not follow it yet and stays frosted",
  "One color per app (scoot-look app_color.rs, tokens/app-color.ts): notification tile, halo, wash and first button; the center's group tile, halo and block wash; launcher letter tiles and the selected row's wash",
  "Notification center groups as Wash blocks on the one gap (center/layout.rs, NotifyCenter.vue): the panel's fill lifted half a hover step, the app's wash, a lit top edge on dark looks, the card's glowing tile, no hairlines; under the pointer \"Go to app →\" and a dismiss button; a critical row on the urgent tint with its \"!\" badge; a progress bar",
  "The notification center opens centered under the bar's bell on its output, held the stack's margin from the output's sides; without a bell, in its configured corner (center/anchor.rs, tokens/notify.ts centerSideMargin)",
  "A dismissed center row slides 56 px toward the near edge, fading, and the rows under it close the gap once it is half out (center/motion.rs); none with motion = \"none\"",
  "A line break (newline, CR, VT, FF or NEL) in a notification body starts a line, blank lines dropped; one in a summary reads as a space (view/layout.rs wrap_spans and one_line, tokens/notify.ts bodyLines and oneLine)",
  "The daemon's own refused-config card (scootnotify refused.rs; the lab has no such card): the `--check` command opens the body, the error is cut at 80 characters, and the pointer leaves its meta line as it is, with no \"Go to scootnotify\" (view/layout.rs Card.goes, center/layout.rs)",
  "The compositor toast (scootnotify toast.rs, Toast.vue): one line on the [toast] corner, the Wash fill/ring/radius/shadow, a source-colored dot and wash, an optional 4 px value bar, no tile and no history",
  "The question before a key ends the session (src/scoot/question.blood, Quit.vue; tokens/question.ts and tokens/strokes.ts twin it): a 440 by 138 px card the compositor draws itself in the middle of every output, appearance.background under inks mixed from it toward white or black, in the focused window's ring, glow, shadow and corners, its words lines and arcs of scoot's own (read from strokes.blood)",
  "Shared surface tokens (scootui surface.rs, tokens/surface.ts): 8 px step, 16 px floating pad, 8 px compact pad, radius 8 when the look names none, row radius 8 and inset 6, control radius 7, the 56/255 wash over 58 %",
  "Translucent text surfaces held legible over any wallpaper (scoot-look contrast/wallpaper.rs, tokens/wallpaper-contrast.ts): a translucent bar, terminal or popup measured against the worst wallpaper, foreground 4.5:1 (refusing a shipped look), the quiet inks reported; --from-image raises an opacity only as far as its colors need",
  "A photo in place of the look's wallpaper (scootbg set PHOTO --mode fill; the lab's Photo control and lab.setPhoto)",
  "Wallpaper transitions along an arrival field (scootbg transition/field.rs, transition/field.ts): bloom from the look's subject (`position`) or the picture's brightest region, its front following the light; curtain from an edge; dawn and dusk led by the picture's light; feathered wipe and grow; a glow of the look's accent in the soft front. One field per change from the picture's light (one byte per 8 px cell, made on scootbg's worker), then per frame only the tiles the front crossed",
  "The window switcher (scoot's Alt+Tab, drawn by scootlaunch --switcher; tokens/switcher.ts twins switcher/model.rs and paint.rs): the launcher's panel chrome centered on the output, 136 px cards most recent first with the previous window selected, the app's letter tile, the title cut with an ellipsis, the workspace number and one bar per column with the window's own lit in its app color; the selected card lifted 20/255 toward the ink, washed in its app's color and ringed 2 px in the window's own focus-ring color",
  "The look and wallpaper picker (scootlaunch --looks, src/scene/picker/): columns at geometry.rs's sizes, the launcher's surface tinted to inks.rs's legible opacity over the blurred lock picture, mini desktops in each look's palette, a 150 ms debounced live preview, Esc restoring look and wallpaper",
] as const

/**
 * Where the lab draws a native effect a little differently from scoot,
 * named so "lab == native" stays an honest claim: each entry says what
 * differs and why it does not change what the picture shows. Ordered by id.
 */
export const LAB_APPROXIMATIONS: readonly LabApproximation[] = load(
  "approximation",
  import.meta.glob<LabApproximation>("./fidelity/approximations/*.ts", { eager: true, import: "default" }),
)
