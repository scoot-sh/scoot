use super::*;
use crate::view::render::tests::make_text;
use scoot_ipc::{Toast, ToastPosition};
use scootui::motion::Timing;

fn toast(message: &str, value: Option<(u32, u32)>, muted: bool, duration_ms: u32) -> Toast {
    Toast {
        source: String::from("clipboard"),
        message: message.to_owned(),
        value: value.map(|(value, _)| value),
        max: value.map(|(_, max)| max),
        muted,
        position: ToastPosition::TopRight,
        duration_ms,
    }
}

#[test]
fn a_plain_toast_is_one_line_on_the_shared_pad() {
    let text = make_text();
    let look = Look::default();
    let built = layout(
        &toast("Screenshot copied", None, false, 2200),
        &look,
        &text,
        shadow_room(&look),
    );
    assert!(built.width >= (MIN_WIDTH_EM as f32 * look.font_size_px).ceil() as u32);
    assert_eq!(built.line, "Screenshot copied");
    assert!(built.bar.is_none());
    assert_eq!(
        built.fill.height,
        PAD * 2 + Metrics::of(&text, look.font_size_px).line_h
    );
    assert_eq!(built.dot.width, DOT);
    assert_eq!(built.x, i64::from(built.dot.x + DOT + DOT_GAP));
    // The fill sits inside the shadow's room; the surface is the fill plus it.
    assert_eq!(
        built.width,
        built.fill.width + built.pad.left + built.pad.right
    );
    assert_eq!(
        built.height,
        built.fill.height + built.pad.top + built.pad.bottom
    );
}

#[test]
fn a_value_toast_gets_a_bar_and_the_percent_fills_it() {
    let text = make_text();
    let look = Look::default();
    let built = layout(
        &toast("Volume 49%", Some((49, 100)), false, 900),
        &look,
        &text,
        shadow_room(&look),
    );
    let bar = built.bar.expect("a value toast has a bar");
    assert_eq!(bar.height, VALUE_H);
    assert_eq!(bar.x, built.fill.x + PAD);
    assert_eq!(bar.width, built.fill.width.saturating_sub(PAD * 2));
    assert_eq!(built.fill_pct, 49);
    // The bar adds its room under the line.
    assert_eq!(
        built.fill.height,
        PAD * 2 + Metrics::of(&text, look.font_size_px).line_h + VALUE_ABOVE + VALUE_H
    );
}

#[test]
fn a_level_past_its_scale_fills_but_never_wraps() {
    let text = make_text();
    let look = Look::default();
    for (value, max, pct) in [
        (0, 100, 0),
        (100, 100, 100),
        (105, 100, 100),
        (u32::MAX, 1, 100),
        (1, 0, 0),
    ] {
        let built = layout(
            &toast("Volume", Some((value, max)), false, 900),
            &look,
            &text,
            shadow_room(&look),
        );
        assert_eq!(built.fill_pct, pct, "{value}/{max}");
        assert_eq!(built.bar.is_some(), max > 0, "{value}/{max}");
    }
}

#[test]
fn a_long_line_is_ellipsized_to_the_widest_toast() {
    let text = make_text();
    let look = Look::default();
    let long =
        "a message far too long for any toast to show in one piece, so it ends in an ellipsis";
    let built = layout(
        &toast(long, None, false, 900),
        &look,
        &text,
        shadow_room(&look),
    );
    assert!(built.fill.width <= MAX_WIDTH, "{}", built.fill.width);
    assert!(built.line.ends_with('…'), "{}", built.line);
    assert!(built.line.len() < long.len());
}

#[test]
fn the_duration_is_clamped_again_on_this_side() {
    let text = make_text();
    let look = Look::default();
    for (given, expected) in [
        (0, scoot_ipc::TOAST_DURATION_MIN_MS),
        (2200, 2200),
        (u32::MAX, scoot_ipc::TOAST_DURATION_MAX_MS),
    ] {
        let built = layout(
            &toast("x", None, false, given),
            &look,
            &text,
            shadow_room(&look),
        );
        assert_eq!(built.duration, Duration::from_millis(u64::from(expected)));
    }
}

#[test]
fn the_source_colors_the_dot_and_the_wash() {
    let text = make_text();
    let look = Look::default();
    let one = layout(
        &toast("a", None, false, 900),
        &look,
        &text,
        shadow_room(&look),
    );
    let mut other = toast("a", None, false, 900);
    other.source = String::from("reload");
    let two = layout(&other, &look, &text, shadow_room(&look));
    assert_ne!(
        one.colors.dot, two.colors.dot,
        "different sources carry different hues"
    );
    assert_eq!(one.colors.wash.is_some(), look.app_accent);
    // The muted bar is the quiet ink, never the accent.
    let quiet = layout(
        &toast("Volume", Some((49, 100)), true, 900),
        &look,
        &text,
        shadow_room(&look),
    );
    assert_eq!(quiet.colors.bar, look.theme.dim);
}

#[test]
fn motion_none_never_moves_and_ease_out_starts_inside() {
    let at = Instant::now();
    let still = Showing {
        opened: at,
        until: at + Duration::from_secs(2),
        timing: Timing::NONE,
        leaving: None,
    };
    assert_eq!(still.slide(at), 0);
    assert!(!still.animating(at));
    let moving = Showing {
        opened: at,
        until: at + Duration::from_secs(2),
        timing: Timing::new(scootui::motion::Curve::EaseOut, 150, 0.0),
        leaving: None,
    };
    assert_eq!(moving.slide(at), SLIDE);
    assert!(moving.animating(at + Duration::from_millis(50)));
    assert!(!moving.animating(at + Duration::from_millis(200)));
    // The exit runs the other way and ends the toast.
    let leaving = Showing {
        leaving: Some(at),
        ..moving
    };
    assert_eq!(leaving.slide(at), 0);
    assert!(leaving.animating(at + Duration::from_millis(50)));
    assert!(leaving.departed(at + Duration::from_millis(200)));
}
