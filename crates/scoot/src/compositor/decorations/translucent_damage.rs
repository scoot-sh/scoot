//! A window under a translucent ring blends its corner edge over what is
//! already in the framebuffer (`rounded/blend.rs`), so on a backend that
//! keeps its buffer between frames (`--tty`, a real buffer age) a corner
//! pixel drawn at an alpha where the frame does not repaint what is below
//! it would blend twice, and one left out of the damage would go stale.
//!
//! This drives one framebuffer through a real [`OutputDamageTracker`] at
//! age 1: the two windows of `ring_damage` under a translucent inactive
//! ring, a small opaque element stepping across the unfocused window's
//! corner, and focus moving between them. Every frame must equal a full
//! repaint of the same elements, pixel for pixel.
//!
//! Neuter check (run and reverted): letting the edge pass draw every
//! partly covered pixel, whether or not the damage reaches it, fails this
//! at frame 4 with 67 pixels blended twice; the real code passes.

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::{Bind, ExportMem, Offscreen};
use smithay::utils::{Rectangle, Transform};

use super::Decorations;
use super::ring_damage::{Frame, H, W, appearance, arrangement, gather, render};
use crate::compositor::decorations::Color;

/// Reads `framebuffer` back as `Argb8888` bytes.
fn read_back(
    renderer: &mut PixmanRenderer,
    framebuffer: &<PixmanRenderer as smithay::backend::renderer::RendererSuper>::Framebuffer<'_>,
) -> Vec<u8> {
    let region = Rectangle::new((0, 0).into(), (W, H).into());
    let mapping = renderer
        .copy_framebuffer(framebuffer, region, Fourcc::Argb8888)
        .expect("a framebuffer readback");
    renderer
        .map_texture(&mapping)
        .expect("mapped pixels")
        .to_vec()
}

#[test]
fn a_blended_corner_repaints_exactly_on_a_kept_framebuffer() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let appearance = super::Appearance {
        // A light, translucent edge: what afterglow draws.
        focus_ring_inactive_color: Color::new(0.95, 0.94, 0.92, 0.14),
        focus_ring_width: 1,
        ..appearance(12)
    };
    let window_buffers = [
        SolidColorBuffer::new((140, 140), [0.0, 0.0, 1.0, 1.0]),
        SolidColorBuffer::new((140, 140), [1.0, 1.0, 1.0, 1.0]),
    ];
    // An opaque 6 px square (a cursor, a tooltip) above everything.
    let probe = SolidColorBuffer::new((6, 6), [1.0, 0.5, 0.0, 1.0]);
    let mut image = renderer
        .create_buffer(Fourcc::Argb8888, (W, H).into())
        .expect("an image");
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    // The first window's top-left corner is at (30, 30): step the probe
    // diagonally across it, and across the bottom-right corner of the
    // second window, toggling focus between them every third frame.
    let mut blended = 0;
    for frame in 0..24 {
        let focused = if (frame / 3) % 2 == 0 { 2 } else { 1 };
        let at = if focused == 2 {
            (22 + frame * 2, 22 + frame * 2)
        } else {
            (230 + 140 - 10 + frame, 30 + 140 - 10 + frame)
        };
        let mut elements = vec![Frame::Solid(SolidColorRenderElement::from_buffer(
            &probe,
            at,
            1.0,
            1.0,
            Kind::Unspecified,
        ))];
        let window_elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement(Some(focused)),
            &appearance,
            &window_buffers,
        );
        blended += window_elements
            .iter()
            .filter(|element| matches!(element, Frame::Window(window) if window.blends()))
            .count();
        elements.extend(window_elements);
        let (_, truth) = render(
            &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
            &mut renderer,
            0,
            &elements,
        );
        let age = if frame == 0 { 0 } else { 1 };
        let tracked = {
            let mut framebuffer = renderer.bind(&mut image).expect("a framebuffer");
            tracker
                .render_output(
                    &mut renderer,
                    &mut framebuffer,
                    age,
                    &elements,
                    [0.0, 0.0, 0.0, 1.0],
                )
                .expect("a rendered frame");
            read_back(&mut renderer, &framebuffer)
        };
        let differing = (0..W * H)
            .filter(|i| {
                let i = (*i * 4) as usize;
                tracked[i..i + 4] != truth[i..i + 4]
            })
            .count();
        assert_eq!(
            differing, 0,
            "frame {frame} (focus on {focused}, probe at {at:?}): {differing} pixels differ from a full repaint"
        );
    }
    assert!(blended >= 24, "every frame must carry a blending window");
}
