//! The ring glow on a real renderer and a damage-tracked path.
//!
//! Two things only pixels can show: that the stretched edge strips draw the
//! same falloff along their whole length on pixman (bilinear over a one-texel
//! axis, `Repeat::Pad` at its ends), and that every change to the glow -- focus
//! moving, focus leaving, a window moving, a reload of its strength or the
//! ring color -- is in the frame's damage. Like `ring_damage.rs`, frames go
//! through a real [`OutputDamageTracker`] at age 1 on pixman, gathered in
//! the order `render/elements.rs` gathers them (windows, the rings under
//! them, the glow under the rings), and each is compared against a full
//! repaint of the same elements read back from a fresh buffer, so a pixel
//! that changed but was left out of the damage reads as clear and fails.
//!
//! Neuter check (run and reverted): building the tiles with a fixed
//! `CommitCounter` fails the strength and color steps, whose tiles change
//! image under the same `Id`s and geometry.

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::element::{Kind, render_elements};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::{Bind, ExportMem, ImportAll, ImportMem, Offscreen};
use smithay::utils::{Rectangle, Transform};

use super::glow::{GLOW_BLUR, GLOW_PEAK, GLOW_SPREAD, GlowTile, falloff};
use super::{Appearance, Color, Decorations, RingElement};
use crate::compositor::rounded::{Rounded, clip_rect, physical_radius};

render_elements! {
    pub(super) Frame<R> where R: ImportAll + ImportMem;
    Solid = SolidColorRenderElement,
    Painted = MemoryRenderBufferRenderElement<R>,
    Window = Rounded<SolidColorRenderElement>,
    Glow = GlowTile<R>,
}

pub(super) const W: i32 = 400;
pub(super) const H: i32 = 240;
const OUTPUT: OutputId = OutputId(1);
const RING: i32 = 2;

fn placement(id: u64, x: i32, y: i32) -> Placement {
    let rect = Rect::new(x, y, 140, 140);
    Placement {
        id: WindowId(id),
        output: OUTPUT,
        rect,
        visible: true,
        fullscreen: false,
        maximized: false,
        floating: false,
        requested: Some(rect.size()),
    }
}

pub(super) fn arrangement(focused: Option<u64>, second_x: i32) -> Arrangement {
    Arrangement {
        placements: vec![placement(1, 30, 50), placement(2, second_x, 50)],
        focused: focused.map(WindowId),
        focused_output: Some(OUTPUT),
    }
}

pub(super) fn appearance(glow: f32, active: Color) -> Appearance {
    Appearance {
        focus_ring_width: RING,
        focus_ring_inactive_width: Some(0),
        focus_ring_active_color: active,
        focus_ring_glow: glow,
        corner_radius: 12,
        ..Appearance::default()
    }
}

/// One frame, front to back: the windows, their rings, then the glow.
pub(super) fn gather(
    decorations: &mut Decorations,
    renderer: &mut PixmanRenderer,
    arrangement: &Arrangement,
    appearance: &Appearance,
    window_buffers: &[SolidColorBuffer; 2],
) -> Vec<Frame<PixmanRenderer>> {
    let bounds = Rect::new(0, 0, W, H);
    let rings: Vec<Frame<PixmanRenderer>> = decorations
        .elements_rounded(
            arrangement,
            appearance,
            OUTPUT,
            bounds,
            1.0,
            |p| p.rect,
            renderer,
            |_| None,
        )
        .into_iter()
        .map(|ring| match ring {
            RingElement::Rect(bar) => Frame::Solid(bar),
            RingElement::Painted(strip) => Frame::Painted(*strip),
        })
        .collect();
    let epoch = Some(decorations.epoch());
    let mut out = Vec::new();
    for (placement, buffer) in arrangement.placements.iter().zip(window_buffers) {
        let clip = clip_rect(placement.rect, 1.0);
        let surface =
            SolidColorRenderElement::from_buffer(buffer, clip.loc, 1.0, 1.0, Kind::Unspecified);
        let radius = physical_radius(
            appearance.corner_radius,
            appearance.corner_profile,
            clip,
            1.0,
        );
        let corners = decorations.corners(placement.id, epoch, radius, appearance.corner_profile);
        out.push(Frame::Window(
            Rounded::with_mask(surface, clip, corners.mask, corners.smooth)
                .blending(corners.blend)
                .clipped_to(clip),
        ));
    }
    out.extend(rings);
    decorations.glow_elements(
        arrangement,
        appearance,
        OUTPUT,
        bounds,
        1.0,
        |p| p.rect,
        renderer,
        |tile| out.push(Frame::Glow(tile)),
    );
    out
}

pub(super) fn render(
    tracker: &mut OutputDamageTracker,
    renderer: &mut PixmanRenderer,
    age: usize,
    elements: &[Frame<PixmanRenderer>],
) -> Vec<u8> {
    let mut image = renderer
        .create_buffer(Fourcc::Argb8888, (W, H).into())
        .expect("an image");
    let mut framebuffer = renderer.bind(&mut image).expect("a framebuffer");
    tracker
        .render_output(
            renderer,
            &mut framebuffer,
            age,
            elements,
            [0.0, 0.0, 0.0, 1.0],
        )
        .expect("a rendered frame");
    let region = Rectangle::new((0, 0).into(), (W, H).into());
    let mapping = renderer
        .copy_framebuffer(&framebuffer, region, Fourcc::Argb8888)
        .expect("a framebuffer readback");
    renderer
        .map_texture(&mapping)
        .expect("mapped pixels")
        .to_vec()
}

pub(super) fn at(pixels: &[u8], x: i32, y: i32) -> [u8; 4] {
    let index = ((y * W + x) * 4) as usize;
    pixels[index..index + 4]
        .try_into()
        .expect("four bytes per pixel")
}

pub(super) fn window_buffers() -> [SolidColorBuffer; 2] {
    [
        SolidColorBuffer::new((140, 140), [0.0, 0.0, 1.0, 1.0]),
        SolidColorBuffer::new((140, 140), [1.0, 1.0, 1.0, 1.0]),
    ]
}

pub(super) const WHITE: Color = Color::new(1.0, 1.0, 1.0, 1.0);

#[test]
fn the_stretched_strips_draw_the_falloff_along_their_whole_length() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let elements = gather(
        &mut decorations,
        &mut renderer,
        &arrangement(Some(1), 230),
        &appearance(1.0, WHITE),
        &window_buffers(),
    );
    let pixels = render(
        &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
        &mut renderer,
        0,
        &elements,
    );
    // Window 1 spans x 30..170, y 50..190; its ring 2 px. Past the ring,
    // the glow over the black clear reads as the table's white at that
    // distance, the same at every column of the straight top run and every
    // row of the left one.
    for step in RING..13 {
        let want = (255.0 * GLOW_PEAK * falloff(f64::from(step) + 0.5, GLOW_SPREAD, GLOW_BLUR))
            .round() as u8;
        for x in [30 + 12, 60, 100, 170 - 13] {
            let pixel = at(&pixels, x, 50 - 1 - step);
            assert_eq!(
                pixel,
                [want, want, want, 255],
                "top run, x {x}, step {step}"
            );
        }
        for y in [50 + 12, 90, 190 - 13] {
            let pixel = at(&pixels, 30 - 1 - step, y);
            assert_eq!(
                pixel,
                [want, want, want, 255],
                "left run, y {y}, step {step}"
            );
        }
        // The right and bottom runs mirror them.
        assert_eq!(
            at(&pixels, 170 + step, 90)[0],
            want,
            "right run, step {step}"
        );
        assert_eq!(
            at(&pixels, 90, 190 + step)[0],
            want,
            "bottom run, step {step}"
        );
    }
    // Nothing reaches past the reach, and the unfocused window has none.
    assert_eq!(at(&pixels, 90, 50 - 14), [0, 0, 0, 255]);
    assert_eq!(at(&pixels, 300, 50 - 4), [0, 0, 0, 255]);
    // The window's body is untouched (blue), right to its edge.
    assert_eq!(at(&pixels, 90, 50), [255, 0, 0, 255]);
    assert_eq!(at(&pixels, 30, 90), [255, 0, 0, 255]);
    // The ring is drawn over the glow, its own color.
    assert_eq!(at(&pixels, 90, 49), [255, 255, 255, 255]);
}

struct Step {
    what: &'static str,
    focused: Option<u64>,
    second_x: i32,
    appearance: Appearance,
}

#[test]
fn every_glow_change_is_in_the_frames_damage() {
    let base = appearance(0.35, WHITE);
    let steps = [
        Step {
            what: "first frame",
            focused: Some(1),
            second_x: 230,
            appearance: base.clone(),
        },
        Step {
            what: "focus moved to the second window",
            focused: Some(2),
            second_x: 230,
            appearance: base.clone(),
        },
        Step {
            what: "the focused window moved",
            focused: Some(2),
            second_x: 214,
            appearance: base.clone(),
        },
        Step {
            what: "the glow got stronger",
            focused: Some(2),
            second_x: 214,
            appearance: appearance(0.6, WHITE),
        },
        Step {
            what: "the ring color changed",
            focused: Some(2),
            second_x: 214,
            appearance: appearance(0.6, Color::new(1.0, 0.5, 0.0, 1.0)),
        },
        Step {
            what: "focus left every window",
            focused: None,
            second_x: 214,
            appearance: base.clone(),
        },
        Step {
            what: "focus came back",
            focused: Some(1),
            second_x: 214,
            appearance: base.clone(),
        },
        Step {
            what: "the glow was turned off",
            focused: Some(1),
            second_x: 214,
            appearance: appearance(0.0, WHITE),
        },
    ];
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let buffers = window_buffers();
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    let mut previous: Option<Vec<u8>> = None;
    for (index, step) in steps.iter().enumerate() {
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement(step.focused, step.second_x),
            &step.appearance,
            &buffers,
        );
        let truth = render(
            &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
            &mut renderer,
            0,
            &elements,
        );
        let age = if index == 0 { 0 } else { 1 };
        let tracked = render(&mut tracker, &mut renderer, age, &elements);
        if let Some(before) = &previous {
            let mut changed = 0;
            for y in 0..H {
                for x in 0..W {
                    if at(before, x, y) != at(&truth, x, y) {
                        changed += 1;
                        assert_eq!(
                            at(&tracked, x, y),
                            at(&truth, x, y),
                            "{}: ({x}, {y}) changed but was not repainted",
                            step.what
                        );
                    }
                }
            }
            assert!(changed > 0, "{}: the frame must change", step.what);
        }
        previous = Some(truth);
    }
}

#[test]
fn a_steady_frame_redraws_nothing() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let buffers = window_buffers();
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    let appearance = appearance(0.35, WHITE);
    for age in [0, 1, 1] {
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement(Some(1), 230),
            &appearance,
            &buffers,
        );
        let mut image = renderer
            .create_buffer(Fourcc::Argb8888, (W, H).into())
            .expect("an image");
        let mut framebuffer = renderer.bind(&mut image).expect("a framebuffer");
        let rendered = tracker
            .render_output(
                &mut renderer,
                &mut framebuffer,
                age,
                &elements,
                [0.0, 0.0, 0.0, 1.0],
            )
            .expect("a rendered frame");
        if age == 1 {
            assert!(
                rendered.damage.is_none(),
                "an unchanged glow must not damage the frame: {:?}",
                rendered.damage
            );
        }
    }
}
