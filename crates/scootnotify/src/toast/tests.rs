use super::*;
use crate::view::render::tests::make_text;
use scoot_ipc::{Toast, ToastPosition};
use scootui::density::Scale;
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

#[test]
fn a_large_font_cannot_put_the_floor_above_the_cap() {
    let text = make_text();
    for size in [30.0, 31.0, 40.0, 256.0] {
        let look = Look {
            font_size_px: size,
            ..Look::default()
        };
        let built = layout(
            &toast("a line that has to fit", None, false, 900),
            &look,
            &text,
            shadow_room(&look),
        );
        let floor = ((MIN_WIDTH_EM as f32 * size).ceil() as u32).min(MAX_WIDTH);
        assert!(
            built.fill.width <= MAX_WIDTH,
            "{size}: {}",
            built.fill.width
        );
        assert!(built.fill.width >= floor, "{size}: {}", built.fill.width);
    }
}

#[test]
fn the_paint_maps_the_logical_toast_at_a_fractional_scale() {
    let mut text = make_text();
    let look = Look::default();
    let built = layout(
        &toast("Screenshot copied", Some((49, 100)), false, 900),
        &look,
        &text,
        shadow_room(&look),
    );
    let dev = crate::view::dev::Dev::new(Scale::Fractional(180));
    let (width, height) = (dev.len(built.width), dev.len(built.height));
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let mut canvas = scootui::paint::Canvas::new(&mut pixels, width, height).unwrap();
    paint(&mut canvas, &built, &look, &mut text, None, dev);
    // Inside the fill's top-left corner (two device pixels in) is opaque;
    // the top-right corner of the surface is outside the rounded fill.
    let inside = canvas
        .pixel(dev.x_at(built.fill.x + 2), dev.y_at(built.fill.y + 2))
        .unwrap();
    assert!(inside[3] > 0);
    let outside = canvas.pixel(width - 1, 0).unwrap();
    assert_eq!(outside[3], 0);
}
