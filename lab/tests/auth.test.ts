import { describe, expect, it } from "vitest"
import * as auth from "../src/tokens/auth"
import { clockPx, columnX, compact, datePx, shakeOffset } from "../src/tokens/auth"
import { drawn } from "./native"

/** Where the lock and the login screen have each number: the file, its line with a # for the number, and what one of the twin's units is. */
const SCREEN: Record<string, readonly [string, string, number?]> = {
  FIELD_WIDTH: ["scootui/draw/shape.blood", "let width = px.of(if compact { 320 } else { # })"],
  FIELD_WIDTH_COMPACT: ["scootui/draw/shape.blood", "let width = px.of(if compact { # }"],
  FIELD_HEIGHT: ["scootui/draw/shape.blood", "let height = px.of(if compact { 44 } else { # })"],
  FIELD_HEIGHT_COMPACT: ["scootui/draw/shape.blood", "let height = px.of(if compact { # }"],
  COMPACT_BELOW: ["scootui/draw/place.blood", "{ if h < # { (320.0"],
  FIELD_LIFT: ["scootui/draw/field.blood", "fill: scootui.draw.geom.mix(look.surface, look.foreground, #)"],
  REST_FILL_PCT: ["scootui/draw/field.blood", "204.0 * # / 100.0"],
  DOT: ["scootui/draw/shape.blood", "let (dot, step, slot) = (px.of(#)"],
  DOT_STEP: ["scootui/draw/shape.blood", "(px.of(8), px.of(#)"],
  DOT_FADE: ["scootui/draw/field.blood", "over: std.num.max(shape.px(#), 1)"],
  CARET: ["scootui/draw/field.blood", "w: shape.px(#), h: shape.caret_h"],
  SLOT_GLYPH: ["scootui/draw/shape.blood", "px.of(14), px.of(#))"],
  LAYOUT_CHIP: ["scootui/draw/field.blood", "w: to - x, h: shape.px(#)"],
  REVEAL_LIFT: ["scootui/draw/shape.blood", "(s.px(#).to_f32() * 1.1)"],
  CHIP_WEIGHT: ["scootui/draw/field.blood", "em: shape.px(11).to_f32(), weight: #, tabular"],
  MESSAGE_GAP: ["scootui/draw/shape.blood", "y + s.height + s.px(#)"],
  MESSAGE_SIZE: ["scootui/draw/place.blood", "message: Line { rect: row, em: # * s"],
  MESSAGE_LINE: ["scootui/draw/message.blood", "line: shape.px(#)"],
  MESSAGE_WEIGHT: ["scootui/draw/message.blood", "{ 450 } else { # }"],
  INFO_WEIGHT: ["scootui/draw/message.blood", ".Said(.Hint) { # }"],
  ICON_BUTTON: ["scootui/draw/control.blood", "pub const SIDE: i64 = #"],
  ICON_GLYPH: ["scootui/draw/control.blood", "const GLYPH: i64 = #"],
  BUTTON_HEIGHT: ["scootui/draw/control.blood", "pub const SIDE: i64 = #"],
  BUTTON_PAD: ["scootui/draw/control.blood", "priv const PAD: i64 = #"],
  BUTTON_TEXT: ["scootui/draw/control.blood", "priv const WORDS: i64 = #"],
  CONTROL_WEIGHT: ["scootui/draw/control.blood", "em: p.px(size).to_f32(), weight: #"],
  DISABLED_PCT: ["scootui/draw/control.blood", "{ alpha * # / 100 }"],
  ICON_STROKE: ["scootui/draw/control.blood", "const STROKE: f32 = #"],
  ICON_LABEL: ["scootui/draw/control.blood", "pub const TIP: i64 = #"],
  ICON_LABEL_GAP: ["scootui/draw/control.blood", "const TIP_GAP: i64 = #"],
  ICON_LABEL_PAD: ["scootui/draw/control.blood", "const TIP_PAD: i64 = #"],
  ICON_LABEL_TEXT: ["scootui/draw/control.blood", "const TIP_WORDS: i64 = #"],
  AVATAR: ["scootui/draw/place.blood", "{ 56.0 } else { # }"],
  AVATAR_SMALL: ["scootui/draw/place.blood", "card(g.rect(avatar_x, user_top, #"],
  INITIALS_PCT: ["scootui/draw/avatar.blood", "(d.side.to_f32() * # / 100.0)"],
  USER_NAME_MAX: ["scoot-greet/people_row.blood", "const NAME_ROOM: i64 = #"],
  USER_ROWS_SHOWN: ["scoot-greet/trim.blood", "if card.compact { 4 } else { # }"],
  LIST_FADE: ["scoot-greet/people_row.blood", "let fade = std.num.min(p.px(#)"],
  POWER_INSET: ["scoot-greet/corner.blood", "const INSET: i64 = #"],
  POWER_REFUSED_WIDTH: ["scoot-greet/corner.blood", "c.refused = std.num.min(c.px(#)"],
  RING_WIDTH_HIGH_CONTRAST: ["scootui/draw/control.blood", "if p.look.high_contrast { # } else { 2 }"],
  SHAKE_DECAY: ["scootui/draw/field.blood", "std.f32.exp(-# * p)"],
  REVEAL_MS: ["scootui/draw/field.blood", "const REVEAL_MS: u64 = #"],
  REST_MS: ["scootui/draw/field.blood", "const REST_MS: u64 = #"],
  DOT_MS: ["scootui/draw/field.blood", "const DOT_MS: u64 = #"],
  REDUCED_MS: ["scootui/draw/field.blood", "const REDUCED_MS: u64 = #"],
  MESSAGE_IN_MS: ["scootui/draw/message.blood", "const IN_MS: u64 = #"],
  MESSAGE_OUT_MS: ["scootui/draw/message.blood", "const OUT_MS: u64 = #"],
  BUSY_DELAY_MS: ["scootui/draw/field.blood", "const SPIN_FROM_MS: u64 = #"],
  BUSY_STOP_MS: ["scootui/draw/field.blood", "const SPIN_TO_MS: u64 = #"],
  SPINNER_REV_MS: ["scootui/draw/field.blood", "const TURN_MS: u64 = #"],
  SPINNER_STROKE: ["scootui/draw/field.blood", "shape.slot, shape.px(#), turn"],
  SPINNER_ARC_DEG: ["scootui/draw/icon.blood", "let sweep: f32 = # * RADIAN"],
  CONFIRM_REVERT_MS: ["scoot-greet/controls.blood", "const REVERT: u64 = #"],
  CONFIRM_GUARD_MS: ["scoot-greet/controls.blood", "const GUARD: u64 = #"],
  LAYOUT_HINT_MS: ["scoot-greet/present.blood", "const HINT_MS: u64 = #"],
  CLOCK_MIN: ["scootui/draw/place.blood", "* 8.0, #, 200.0)"],
  CLOCK_MAX: ["scootui/draw/place.blood", "* 8.0, 72.0, #)"],
  KICKER: ["scootui/draw/place.blood", "column_w, 16.0), em: # * s"],
  SCRIM_STEP: ["scootui/draw/bake.blood", "s.text + #, 204"],
  SCRIM_CAP: ["scootui/draw/bake.blood", "{ STRONGEST } else { std.num.min(s.text + 13, #)"],
  SCRIM_HIGH_CONTRAST: ["scootui/draw/bake.blood", "const STRONGEST: u32 = #"],
  SCRIM_HOLD_PERMILLE: ["scootui/draw/bake.blood", "whole: f32 = #"],
  SCRIM_REACH_PERMILLE: ["scootui/draw/bake.blood", "from >= # { subject }"],
  GLOW_DARK: ["scootui/draw/bake.blood", "(if dark { # }"],
  GLOW_LIGHT: ["scootui/draw/bake.blood", "(if dark { 51.0 } else { # })"],
  GLOW_RADIUS_PCT: ["scootui/draw/place.blood", "(p.ink * # + 50) / 100"],
  GLOW_CENTER_PCT: ["scootui/draw/place.blood", "(ink.h * # + 50) / 100"],
  COLUMN_X_MAX: ["scootui/draw/place.blood", "(lw * 0.08 / 8.0).round() * 8.0, #)"],
  ECHO_SIZE: ["scootui/draw/field_words.blood", "{ 15 } else { # }"],
  ECHO_SIZE_COMPACT: ["scootui/draw/field_words.blood", "{ # } else { 16 }"],
  LABEL_SIZE: ["scootui/draw/field_words.blood", "em: f.shape.px(#).to_f32(), weight: 500 }"],
  LABEL_LINE: ["scootui/draw/field_words.blood", "let line = f.shape.px(#)"],
  LABEL_WEIGHT: ["scootui/draw/field_words.blood", "em: f.shape.px(13).to_f32(), weight: #"],
  LABEL_GAP: ["scootui/draw/field_words.blood", "f.shape.px(#) + line)"],
  PRESSED_GLYPH_PCT: ["scootui/draw/control.blood", "&& !still { # } else { 1.0 }", 100],
  DATE_PCT: ["scootui/draw/place.blood", "let date_px = (clock * #).round()", 100],
  CLOCK_SCALE_PERMILLE: ["scootui/draw/place.blood", "(h * # / 8.0)", 1000],
  COLUMN_X_PCT: ["scootui/draw/place.blood", "(lw * # / 8.0)", 100],
  EDITORIAL_MIN_ASPECT_PERMILLE: ["scootui/draw/place.blood", "w / h >= # {", 1000],
}

/**
 * What only the kit draws. The screens do not animate a popup or a question
 * and have no spinner in a button (gaps auth-picker-motion and
 * auth-button-tweens), take the colon from the font (approximation
 * auth-clock-digits), and have one size of clock however low the output is.
 */
const KIT_ONLY = ["CHIP_HEIGHT", "BUTTON_SPINNER", "USER_ROW", "POPUP_MS", "POPUP_RISE", "CONFIRM_FADE_MS", "BUSY_MIN_MS", "REST_AFTER_MS", "CLOCK_SCALE_SMALL_PERMILLE", "CLOCK_SMALL_BELOW", "COLON_DOT_LIGHT_PERMILLE", "COLON_DOT_REGULAR_PERMILLE", "COLON_GAP_PERMILLE"]

const twin = auth as unknown as Record<string, unknown>

describe("the auth tokens (twin of what blood/scootui/draw and blood/scoot-greet draw)", () => {
  it.each(Object.entries(SCREEN))("%s is the screens' own", (name, [file, line, unit = 1]) => {
    expect(twin[name]).toBeCloseTo(drawn(file, line) * unit, 6)
  })

  it("names every scalar of the twin once: the screens', or the kit's alone", () => {
    const scalars = Object.entries(twin).filter(([, value]) => typeof value === "number").map(([name]) => name)
    expect(scalars.sort()).toEqual([...Object.keys(SCREEN), "SPINNER_FPS", ...KIT_ONLY].sort())
  })

  it("keeps the spinner's steps, the ring, the shake, the scrims, a hint's strength and the refusal's plate", () => {
    const field = "scootui/draw/field.blood"
    const bake = "scootui/draw/bake.blood"
    expect((auth.SPINNER_FPS * auth.SPINNER_REV_MS) / 1000).toBe(drawn(field, "const TURN_FRAMES: u64 = #"))
    expect(auth.RING).toMatchObject({
      offset: drawn(field, "let (gap, wide, halo) = (f.shape.px(#)"),
      width: drawn(field, "{ 3 } else { # }), f.shape.px(1))"),
      halo: drawn(field, "{ 3 } else { 2 }), f.shape.px(#))"),
      haloAlpha: drawn(field, "scootui.draw.layer.of(#, ring) })\n    }"),
    })
    expect(auth.SHAKE).toEqual({
      amplitude: drawn(field, "let swing: f32 = #"),
      ms: drawn(field, "const SHAKE_MS: u64 = #"),
      oscillations: drawn(field, "std.f32.TAU * # * p"),
    })
    expect(auth.SCRIM_DARK).toEqual({ text: drawn(bake, "if dark { Scrim { text: #"), subject: drawn(bake, "Scrim { text: 140, subject: #") })
    expect(auth.SCRIM_LIGHT).toEqual({ text: drawn(bake, "else { Scrim { text: #"), subject: drawn(bake, "Scrim { text: 77, subject: #") })
    expect(auth.GLOW_DITHER).toEqual({ least: drawn(bake, "const ENDS: [f32; 2] = [#, 0.4375]"), most: drawn(bake, "const ENDS: [f32; 2] = [-0.5, #]") })
    expect(auth.HINT).toEqual({ alpha: drawn("scootui/draw/message.blood", "pub const HINT: u32 = #") / 255 })
    const behind = "w: wide, h: c.w.line * lines }, "
    expect(auth.REFUSED_PLATE).toEqual({
      x: drawn("scoot-greet/corner.blood", `${behind}[c.px(#)`),
      y: drawn("scoot-greet/corner.blood", `${behind}[c.px(8), c.px(#)`),
      radius: drawn("scoot-greet/corner_paint.blood", "std.num.min(behind.h / 2, c.px(#))"),
    })
    const [first, second, third, last] = auth.GLOW_STOPS.map(([at, share]) => [at, share / 1000] as const)
    expect(first).toEqual([0, drawn(bake, "ramp(t, 0.0, 350.0, #, 0.7)")])
    expect(second).toEqual([drawn(bake, "ramp(t, 0.0, #, 1.0"), drawn(bake, "ramp(t, 350.0, 700.0, #")])
    expect(third).toEqual([drawn(bake, "ramp(t, 350.0, #, 0.7"), drawn(bake, "ramp(t, 700.0, 1000.0, #")])
    expect(last).toEqual([drawn(bake, "ramp(t, 700.0, #, 0.22"), drawn(bake, "ramp(t, 700.0, 1000.0, 0.22, #)")])
  })

  it("derives the sizes", () => {
    const clock: [number, number][] = [[1080, 160], [800, 120], [1440, 200], [2160, 200], [900, 136], [768, 112], [719, 88], [600, 72], [480, 72], [0, 72]]
    for (const [h, px] of clock) expect(clockPx(h), `output ${h}`).toBe(px)
    expect(clockPx(Number.MAX_SAFE_INTEGER)).toBe(auth.CLOCK_MAX)
    expect([datePx(160), datePx(120), datePx(200), datePx(0)]).toEqual([22, 17, 28, 0])
    expect([columnX(1920), columnX(1280), columnX(3440), columnX(0)]).toEqual([152, 104, auth.COLUMN_X_MAX, 0])
    expect([compact(800), compact(1080), compact(0)]).toEqual([true, false, true])
  })

  it("shakes less and less, and not at all after its time", () => {
    expect(shakeOffset(0)).toBe(0)
    expect(shakeOffset(auth.SHAKE.ms)).toBe(0)
    expect(shakeOffset(Number.NaN)).toBe(0)
    for (const [ms, want] of [[30, 7.66], [90, -4.49], [150, 2.64], [210, -1.55]] as const) expect(shakeOffset(ms)).toBeCloseTo(want, 2)
    for (let ms = 1; ms < auth.SHAKE.ms; ms++) expect(Math.abs(shakeOffset(ms))).toBeLessThan(auth.SHAKE.amplitude)
  })
})
