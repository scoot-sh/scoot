//! The lock screen's and the greeter's tokens: the sizes, timings and
//! alphas their input components share (the password field, buttons and
//! icon buttons, the focus ring, avatars, the clock, the power row).
//!
//! The numbers come from the input-components UX brief
//! (`https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf`) and are drawn
//! by the design lab's auth kit (`lab/src/scene/auth/`). The lab mirrors
//! them in `lab/src/tokens/auth.ts`, and `lab/tests/auth.test.ts` reads
//! this file to keep the two equal. The `entry` feature's widgets draw
//! them (the password field, its message line, the clock, the buttons);
//! the rest (avatars, the pickers, the power row) are fixed here ahead of
//! their widgets, so the native widgets and the lab cannot drift.
//!
//! Untrusted text (PAM's messages, names) is bounded by
//! [`crate::bound_text`], whose limits live there.
//!
//! Every size is in logical pixels, every alpha out of 255 and every
//! duration in milliseconds. Each animation is short and ends; nothing
//! here loops while idle (no caret blink, no seconds on the clock).

#[cfg(test)]
mod tests;

/// The password field's width at a regular output.
pub const FIELD_WIDTH: u32 = 360;
/// The password field's height at a regular output (a capsule: its
/// radius is half this).
pub const FIELD_HEIGHT: u32 = 48;
/// The password field's width on a compact output ([`compact`]).
pub const FIELD_WIDTH_COMPACT: u32 = 320;
/// The password field's height on a compact output ([`compact`]).
pub const FIELD_HEIGHT_COMPACT: u32 = 44;
/// Outputs shorter than this, in logical pixels, are compact: 800 is,
/// 1080 is not.
pub const COMPACT_BELOW: u32 = 900;
/// The field's fill: the look's `foreground` over its `surface`, out of
/// 255 (6 %), then at the frosted tint over the backdrop.
pub const FIELD_LIFT: u8 = 15;
/// The field at rest (before the first key) shows its fill at this
/// percentage of its full alpha.
pub const REST_FILL_PCT: u32 = 40;
/// The diameter of a mask dot (a filled circle, never the `*` glyph).
pub const DOT: u32 = 8;
/// The distance from one mask dot's start to the next's.
pub const DOT_STEP: u32 = 14;
/// Once the dots overflow, the oldest fade out over this many pixels at
/// the field's leading edge.
pub const DOT_FADE: u32 = 24;
/// The caret's width: a solid bar after the last dot, never blinking.
pub const CARET: u32 = 2;
/// A glyph in the field's trailing slot (Caps Lock, the failure mark,
/// the spinner).
pub const SLOT_GLYPH: u32 = 16;
/// The keyboard-layout chip's height, inside the field's trailing slot.
pub const LAYOUT_CHIP: u32 = 22;
/// How far the field rises on its first key.
pub const REVEAL_LIFT: u32 = 4;
/// The layout chip's label weight (semibold).
pub const CHIP_WEIGHT: u16 = 600;
/// An echoed (visible) prompt's text size; [`ECHO_SIZE_COMPACT`] on a
/// compact output.
pub const ECHO_SIZE: u32 = 16;
/// An echoed prompt's text size on a compact output.
pub const ECHO_SIZE_COMPACT: u32 = 15;
/// The prompt label above the field: its size, ...
pub const LABEL_SIZE: u32 = 13;
/// ... its line's height, ...
pub const LABEL_LINE: u32 = 16;
/// ... its weight, ...
pub const LABEL_WEIGHT: u16 = 500;
/// ... and the space between it and the field.
pub const LABEL_GAP: u32 = 8;
/// The message row under the field: the space above it, ...
pub const MESSAGE_GAP: u32 = 12;
/// ... a line's text size, ...
pub const MESSAGE_SIZE: u32 = 14;
/// ... and its height.
pub const MESSAGE_LINE: u32 = 20;
/// A warning's or an error's weight in the row ("Caps Lock is on").
pub const MESSAGE_WEIGHT: u16 = 500;
/// An information line's or a hint's weight (the layout hint).
pub const INFO_WEIGHT: u16 = 450;

/// An icon button's diameter (power, switch user, back): a 40 px hit
/// target.
pub const ICON_BUTTON: u32 = 40;
/// The glyph inside an icon button.
pub const ICON_GLYPH: u32 = 20;
/// A text button's height (the confirm rows): a capsule in the field's
/// height family.
pub const BUTTON_HEIGHT: u32 = 40;
/// A chip's height (the session chip under the field).
pub const CHIP_HEIGHT: u32 = 28;
/// A text button's pad either side of its label (the surface's `PAD`
/// plus 2).
pub const BUTTON_PAD: u32 = 18;
/// A text button's label size.
pub const BUTTON_TEXT: u32 = 14;
/// The weight of a button's label and an icon button's label capsule.
pub const CONTROL_WEIGHT: u16 = 500;
/// The spinner in a busy button.
pub const BUTTON_SPINNER: u32 = 16;
/// A disabled control draws at this percentage of its opacity.
pub const DISABLED_PCT: u32 = 45;
/// A pressed icon button's glyph, in percent of its size.
pub const PRESSED_GLYPH_PCT: u32 = 96;
/// The icon glyphs' line, in pixels at [`ICON_GLYPH`].
pub const ICON_STROKE: f32 = 1.75;
/// The label capsule under a keyboard-focused icon button: its height ...
pub const ICON_LABEL: u32 = 24;
/// ... its gap below the button ...
pub const ICON_LABEL_GAP: u32 = 10;
/// ... its pad either side of the text ...
pub const ICON_LABEL_PAD: u32 = 10;
/// ... and its text size.
pub const ICON_LABEL_TEXT: u32 = 12;

/// The chosen user's avatar diameter.
pub const AVATAR: u32 = 64;
/// An avatar in the user list, and beside the name on the lock screen.
pub const AVATAR_SMALL: u32 = 40;
/// Initials on an avatar are this percentage of its diameter.
pub const INITIALS_PCT: u32 = 40;
/// A user-list row's height.
pub const USER_ROW: u32 = 56;
/// The user list shows at most this many rows, then scrolls.
pub const USER_ROWS_SHOWN: u32 = 5;
/// The widest the user picker's row name draws before it ends in "…":
/// the field less the row's avatar, chevron, gaps and pads.
pub const USER_NAME_MAX: u32 = 256;
/// The fade mask at a scrolled list's clipped edge.
pub const LIST_FADE: u32 = 24;
/// The power row's inset from the output's bottom and right edges.
pub const POWER_INSET: u32 = 24;
/// The widest the power row's refusal line runs before it wraps: room for
/// the longest of the login screen's own refusals on one line.
pub const POWER_REFUSED_WIDTH: u32 = 400;

/// The focus ring every auth control shares: a solid ring outside the
/// control with a gap of the control's own fill between, a thin halo of
/// `background` outside it so it holds 3:1 over any wallpaper, and on the
/// password field a soft bloom of the ring's color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ring {
    /// The ring's width.
    pub width: u32,
    /// The gap between the control's edge and the ring.
    pub offset: u32,
    /// The `background` halo's width outside the ring.
    pub halo: u32,
    /// The halo's alpha.
    pub halo_alpha: u8,
    /// The bloom's reach outside the ring (the password field only).
    pub glow: u32,
    /// The bloom's alpha.
    pub glow_alpha: u8,
}

/// The focus ring: 2 px at a 2 px offset, a 1 px halo at 60 %, a 6 px
/// bloom at 35 %.
pub const RING: Ring = Ring {
    width: 2,
    offset: 2,
    halo: 1,
    halo_alpha: 153,
    glow: 6,
    glow_alpha: 89,
};
/// The ring's width under high contrast.
pub const RING_WIDTH_HIGH_CONTRAST: u32 = 3;

/// The failure shake: the field alone, horizontal, a damped sine
/// ([`shake_offset`]). It never overshoots its rest at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shake {
    /// The envelope's amplitude, in pixels.
    pub amplitude: u32,
    /// The whole shake.
    pub ms: u32,
    /// Whole oscillations in that time.
    pub oscillations: u32,
}

/// 10 px, 360 ms, three oscillations.
pub const SHAKE: Shake = Shake {
    amplitude: 10,
    ms: 360,
    oscillations: 3,
};
/// The shake envelope's decay: `e^(−SHAKE_DECAY · t/T)`.
pub const SHAKE_DECAY: f32 = 3.2;

/// The field's horizontal offset `elapsed_ms` into a failure shake:
/// `A · e^(−3.2 t/T) · sin(2π · oscillations · t/T)`, zero at the start
/// and from the end on.
pub fn shake_offset(elapsed_ms: u32) -> f32 {
    if elapsed_ms >= SHAKE.ms {
        return 0.0;
    }
    let p = elapsed_ms as f32 / SHAKE.ms as f32;
    let envelope = SHAKE.amplitude as f32 * (-SHAKE_DECAY * p).exp();
    envelope * (std::f32::consts::TAU * SHAKE.oscillations as f32 * p).sin()
}

/// Rest to active on the first key (the look's curve).
pub const REVEAL_MS: u32 = 200;
/// Active back to rest (ease-out, no lift).
pub const REST_MS: u32 = 150;
/// A new mask dot scales from 60 % to full (ease-out).
pub const DOT_MS: u32 = 90;
/// Every animation under reduced motion: opacity and color only.
pub const REDUCED_MS: u32 = 120;
/// A message fading in.
pub const MESSAGE_IN_MS: u32 = 150;
/// A message fading out.
pub const MESSAGE_OUT_MS: u32 = 120;
/// The session popup opening (the look's curve).
pub const POPUP_MS: u32 = 160;
/// How far the session popup rises as it opens.
pub const POPUP_RISE: u32 = 4;
/// The power row and its inline confirm cross-fading.
pub const CONFIRM_FADE_MS: u32 = 150;

/// The spinner waits this long after Enter, so a quick answer never
/// flashes one.
pub const BUSY_DELAY_MS: u32 = 300;
/// Once shown, the spinner stays at least this long.
pub const BUSY_MIN_MS: u32 = 400;
/// The spinner stops (a static arc, "Still checking…") this long after
/// Enter: animation is bounded even when PAM hangs.
pub const BUSY_STOP_MS: u32 = 10_000;
/// The spinner's frame rate.
pub const SPINNER_FPS: u32 = 30;
/// One spinner revolution.
pub const SPINNER_REV_MS: u32 = 900;
/// The spinner arc's stroke.
pub const SPINNER_STROKE: u32 = 3;
/// The spinner arc's sweep, in degrees.
pub const SPINNER_ARC_DEG: u32 = 270;

/// An empty field returns to rest after this long without input.
pub const REST_AFTER_MS: u32 = 30_000;
/// An armed Restart or Shut down confirm reverts after this long without
/// input. It never acts on its own.
pub const CONFIRM_REVERT_MS: u32 = 10_000;
/// An activation this soon after arming a confirm is ignored, so a double
/// click or a double Enter never carries through.
pub const CONFIRM_GUARD_MS: u32 = 400;
/// The keyboard-layout hint shows this long after the field first takes
/// focus.
pub const LAYOUT_HINT_MS: u32 = 4_000;

/// The clock is this many thousandths of the output's height ...
pub const CLOCK_SCALE_PERMILLE: u32 = 150;
/// ... or this many on an output shorter than [`CLOCK_SMALL_BELOW`].
pub const CLOCK_SCALE_SMALL_PERMILLE: u32 = 120;
/// Outputs shorter than this use the small clock scale.
pub const CLOCK_SMALL_BELOW: u32 = 720;
/// The smallest clock.
pub const CLOCK_MIN: u32 = 72;
/// The largest clock.
pub const CLOCK_MAX: u32 = 200;
/// The date is this percentage of the clock's size.
pub const DATE_PCT: u32 = 14;
/// The kicker (the date in small caps above the clock, editorial).
pub const KICKER: u32 = 13;
/// The clock's colon is two dots drawn by hand (no `case` or `calt` in
/// scootui), each this many thousandths of the clock's size across on a
/// light (300) clock, about its stroke ...
pub const COLON_DOT_LIGHT_PERMILLE: u32 = 80;
/// ... and on a regular (400) clock.
pub const COLON_DOT_REGULAR_PERMILLE: u32 = 96;
/// The space between the two dots, in thousandths of the clock's size;
/// the pair is centered on the digits' cap height.
pub const COLON_GAP_PERMILLE: u32 = 250;

/// The clock's size, in pixels, for an output `output_height` logical
/// pixels tall: 15 % of it (12 % below 720) on the spacing step, within
/// [`CLOCK_MIN`]..=[`CLOCK_MAX`]. 1080 gives 160, 800 gives 120.
pub fn clock_px(output_height: u32) -> u32 {
    let permille = if output_height < CLOCK_SMALL_BELOW {
        CLOCK_SCALE_SMALL_PERMILLE
    } else {
        CLOCK_SCALE_PERMILLE
    };
    let raw = u64::from(output_height) * u64::from(permille) / 1000;
    let step = u64::from(super::STEP);
    let stepped = (raw + step / 2) / step * step;
    // Clamped below CLOCK_MAX, so the narrowing cannot truncate.
    stepped.clamp(u64::from(CLOCK_MIN), u64::from(CLOCK_MAX)) as u32
}

/// The date's size under a clock `clock` pixels tall: 22 at 160.
pub fn date_px(clock: u32) -> u32 {
    clock.saturating_mul(DATE_PCT).saturating_add(50) / 100
}

/// Whether an output `output_height` logical pixels tall takes the
/// compact field.
pub fn compact(output_height: u32) -> bool {
    output_height < COMPACT_BELOW
}

/// The scrim baked into the backdrop: `background` over the blurred
/// wallpaper, strongest behind the text column and lightest over the
/// wallpaper's subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrim {
    /// The alpha behind the text column.
    pub text: u8,
    /// The alpha over the subject's third.
    pub subject: u8,
}

/// A dark look's scrim: 55 % to 25 %.
pub const SCRIM_DARK: Scrim = Scrim {
    text: 140,
    subject: 64,
};
/// A light look's scrim: 30 % to 10 %.
pub const SCRIM_LIGHT: Scrim = Scrim {
    text: 77,
    subject: 26,
};
/// The bake-time solver raises the text column's alpha by this step until
/// `foreground` reads at 4.5:1 on the worst sample ...
pub const SCRIM_STEP: u8 = 13;
/// ... and never past this.
pub const SCRIM_CAP: u8 = 204;
/// High contrast drops the gradient for a flat scrim at this alpha.
pub const SCRIM_HIGH_CONTRAST: u8 = 217;
/// The editorial gradient holds the text alpha this far across the output
/// from the text side's edge (thousandths of the width) ...
pub const SCRIM_HOLD_PERMILLE: u32 = 360;
/// ... and falls linearly to the subject alpha, reached here and held to
/// the far edge.
pub const SCRIM_REACH_PERMILLE: u32 = 720;

/// The accent's bloom behind the clock on a dark look (20 %).
pub const GLOW_DARK: u8 = 51;
/// The accent's bloom behind the clock on a light look (11 %).
pub const GLOW_LIGHT: u8 = 28;
/// The bloom's radius, in percent of the clock's width.
pub const GLOW_RADIUS_PCT: u32 = 130;
/// The bloom's center, in percent of the clock's height down from its top
/// (horizontally it is the clock's center).
pub const GLOW_CENTER_PCT: u32 = 40;
/// The bloom's falloff: (distance from the center, share of its alpha), in
/// thousandths of the radius and of the alpha, linear between: a soft
/// shoulder, then a long tail to nothing at the radius.
pub const GLOW_STOPS: [(u16, u16); 4] = [(0, 1000), (350, 700), (700, 220), (1000, 0)];

/// The bloom's share of its alpha at `distance` thousandths of the radius
/// from its center: 1 at the center, 0 at and past the radius.
pub fn glow_falloff(distance: f32) -> f32 {
    let t = distance * 1000.0;
    if t.is_nan() || t >= 1000.0 {
        return 0.0;
    }
    let mut last = (0.0_f32, 1.0_f32);
    for (at, share) in GLOW_STOPS {
        let (at, share) = (f32::from(at), f32::from(share) / 1000.0);
        if t <= at {
            return if at <= last.0 {
                share
            } else {
                last.1 + (share - last.1) * (t - last.0) / (at - last.0)
            };
        }
        last = (at, share);
    }
    0.0
}

/// The editorial scrim's alpha (0 to 255, unrounded) at `from_text`
/// thousandths of the width from the text side's edge, for `scrim`: the
/// text alpha to [`SCRIM_HOLD_PERMILLE`], linear to the subject alpha at
/// [`SCRIM_REACH_PERMILLE`], the subject alpha past it.
pub fn scrim_at(from_text: f32, scrim: Scrim) -> f32 {
    let (text, subject) = (f32::from(scrim.text), f32::from(scrim.subject));
    let (hold, reach) = (SCRIM_HOLD_PERMILLE as f32, SCRIM_REACH_PERMILLE as f32);
    if from_text.is_nan() || from_text <= hold {
        text
    } else if from_text >= reach {
        subject
    } else {
        text + (subject - text) * (from_text - hold) / (reach - hold)
    }
}

/// The editorial text column's left (or right) edge, in percent of the
/// output's width ...
pub const COLUMN_X_PCT: u32 = 8;
/// ... never past this, so an ultrawide does not strand the column.
pub const COLUMN_X_MAX: u32 = 240;
/// Outputs narrower than this aspect (thousandths) fall back to the
/// centered layout.
pub const EDITORIAL_MIN_ASPECT_PERMILLE: u32 = 1250;

/// The editorial column's inset from its edge for an output
/// `output_width` logical pixels wide: 8 % on the spacing step, at most
/// [`COLUMN_X_MAX`]. 1920 gives 152, 1280 gives 104.
pub fn column_x(output_width: u32) -> u32 {
    let raw = u64::from(output_width) * u64::from(COLUMN_X_PCT) / 100;
    let step = u64::from(super::STEP);
    let stepped = (raw + step / 2) / step * step;
    stepped.min(u64::from(COLUMN_X_MAX)) as u32
}

const _: () = {
    assert!(REST_MS < REVEAL_MS);
    assert!(MESSAGE_OUT_MS < MESSAGE_IN_MS);
    assert!(REDUCED_MS <= MESSAGE_OUT_MS);
    assert!(BUSY_DELAY_MS < BUSY_STOP_MS);
    assert!(CONFIRM_GUARD_MS < CONFIRM_REVERT_MS);
    assert!(FIELD_HEIGHT_COMPACT < FIELD_HEIGHT && FIELD_WIDTH_COMPACT < FIELD_WIDTH);
    assert!(SCRIM_DARK.subject < SCRIM_DARK.text && SCRIM_DARK.text <= SCRIM_CAP);
    assert!(SCRIM_LIGHT.subject < SCRIM_LIGHT.text && SCRIM_LIGHT.text <= SCRIM_CAP);
    assert!(SCRIM_HIGH_CONTRAST > SCRIM_CAP);
    assert!(GLOW_LIGHT < GLOW_DARK);
    assert!(SCRIM_HOLD_PERMILLE < SCRIM_REACH_PERMILLE && SCRIM_REACH_PERMILLE <= 1000);
    assert!(GLOW_CENTER_PCT <= 100);
    // A 40 px icon button is the hit target; the ring and its halo sit
    // outside it and fit in the 12 px between two buttons.
    assert!(ICON_BUTTON >= 40);
    assert!(2 * (RING.offset + RING.width + RING.halo) <= 12);
    assert!(RING_WIDTH_HIGH_CONTRAST > RING.width);
};
