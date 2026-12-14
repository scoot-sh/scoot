//! The focus ring on a damage-tracked path: a focus change or a ring color
//! change must repaint every ring pixel it changes.
//!
//! Neither changes anything a client committed, so the only damage the
//! frame can carry is what the ring's own elements report: the square bars'
//! persistent `SolidColorBuffer`s (a recolor bumps their commit), the
//! rounded path's repainted strips and side bars, and the corner fringe
//! above the window. `--headless` and `--nested` render at
//! age 0 and repaint fully either way, so a missed damage only shows on a
//! backend that passes a real buffer age (`--tty`). These tests drive the
//! real [`Decorations`] ring passes and [`Decorations::corners`] through a
//! real [`OutputDamageTracker`] at age 1 on pixman, in the order
//! `render/elements.rs` gathers them (fringe, then window, then the ring
//! under it), and compare each tracked frame against a full repaint of the
//! same elements. Every frame is read back from a fresh buffer, so a pixel
//! that changed but was left out of the damage reads as clear and fails.
//!
//! Neuter checks (each run and reverted): repainting the rounded strips into
//! their existing `MemoryRenderBuffer`s with no reported damage fails the
//! rounded case; building the square bars with a fixed `CommitCounter`
//! fails the square case. Skipping the fringe's commit bump does not fail
//! either: a repainted strip damages its whole canvas (a new buffer with a
//! new `Id` for a reshape, or, for a color-only change, its own buffer
//! recolored in place with the whole canvas reported as damage:
//! `recolor_strips`), and that canvas covers the corner squares the fringe
//! draws in, so the strip's damage already repaints them.

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::element::{Kind, render_elements};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::{Bind, ExportMem, ImportAll, ImportMem, Offscreen};
use smithay::utils::{Rectangle, Transform};

use super::{Appearance, Color, Decorations, RingElement};
use crate::compositor::rounded::fringe::{Corner, Fringe};
use crate::compositor::rounded::mask::CornerProfile;
use crate::compositor::rounded::{Rounded, clip_rect, physical_radius};

render_elements! {
    pub(super) Frame<R> where R: ImportAll + ImportMem;
    Solid = SolidColorRenderElement,
    Painted = MemoryRenderBufferRenderElement<R>,
    Window = Rounded<SolidColorRenderElement>,
    Fringe = Fringe<R>,
}

pub(super) const W: i32 = 400;
pub(super) const H: i32 = 200;
const OUTPUT: OutputId = OutputId(1);
const RING: i32 = 6;

fn bounds() -> Rect {
    Rect::new(0, 0, W, H)
}

fn placement(id: u64, x: i32) -> Placement {
    let rect = Rect::new(x, 30, 140, 140);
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

fn windows() -> [Placement; 2] {
    [placement(1, 30), placement(2, 230)]
}

pub(super) fn arrangement(focused: Option<u64>) -> Arrangement {
    Arrangement {
        placements: windows().to_vec(),
        focused: focused.map(WindowId),
        focused_output: Some(OUTPUT),
    }
}

pub(super) fn appearance(radius: i32) -> Appearance {
    Appearance {
        focus_ring_width: RING,
        focus_ring_active_color: Color::new(1.0, 0.0, 0.0, 1.0),
        focus_ring_inactive_color: Color::new(0.0, 1.0, 0.0, 1.0),
        corner_radius: radius,
        ..Appearance::default()
    }
}

/// One frame's elements, front to back, built the way `render/elements.rs`
/// builds them: each window's fringe (when its corners are smooth) above
/// the window, the windows above the tiled rings. Square (`radius 0`)
/// sessions take the square ring pass and cut no corners.
pub(super) fn gather(
    decorations: &mut Decorations,
    renderer: &mut PixmanRenderer,
    arrangement: &Arrangement,
    appearance: &Appearance,
    window_buffers: &[SolidColorBuffer; 2],
) -> Vec<Frame<PixmanRenderer>> {
    let rounded = appearance.corner_radius > 0;
    let rings: Vec<Frame<PixmanRenderer>> = if rounded {
        decorations
            .elements_rounded(
                arrangement,
                appearance,
                OUTPUT,
                bounds(),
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
            .collect()
    } else {
        decorations
            .elements(
                arrangement,
                appearance,
                OUTPUT,
                bounds(),
                1.0,
                |p| p.rect,
                |_| None,
            )
            .into_iter()
            .map(Frame::Solid)
            .collect()
    };
    let epoch = rounded.then(|| decorations.epoch());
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
        if radius == 0 {
            out.push(Frame::Solid(surface));
            continue;
        }
        let corners = decorations.corners(placement.id, epoch, radius, CornerProfile::Circular);
        if let Some(fringe) = &corners.fringe {
            for ((corner, image), id) in Corner::ALL
                .into_iter()
                .zip(fringe.images.iter())
                .zip(&fringe.ids)
            {
                out.push(Frame::Fringe(
                    Fringe::new(
                        renderer,
                        image,
                        corner.square(clip, radius),
                        id.clone(),
                        fringe.commit,
                    )
                    .expect("pixman imports memory"),
                ));
            }
        }
        out.push(Frame::Window(
            Rounded::with_mask(surface, clip, corners.mask, corners.smooth)
                .blending(corners.blend)
                .clipped_to(clip),
        ));
    }
    out.extend(rings);
    out
}

/// Renders `elements` at `age` into a fresh (all-zero) buffer and reads it
/// back: whatever the damage left out stays zero.
pub(super) fn render(
    tracker: &mut OutputDamageTracker,
    renderer: &mut PixmanRenderer,
    age: usize,
    elements: &[Frame<PixmanRenderer>],
) -> (bool, Vec<u8>) {
    let mut image = renderer
        .create_buffer(Fourcc::Argb8888, (W, H).into())
        .expect("an image");
    let mut framebuffer = renderer.bind(&mut image).expect("a framebuffer");
    let rendered = tracker
        .render_output(
            renderer,
            &mut framebuffer,
            age,
            elements,
            [0.0, 0.0, 0.0, 1.0],
        )
        .expect("a rendered frame");
    let damaged = rendered.damage.is_some();
    drop(rendered);
    let region = Rectangle::new((0, 0).into(), (W, H).into());
    let mapping = renderer
        .copy_framebuffer(&framebuffer, region, Fourcc::Argb8888)
        .expect("a framebuffer readback");
    let pixels = renderer
        .map_texture(&mapping)
        .expect("mapped pixels")
        .to_vec();
    (damaged, pixels)
}

fn at(pixels: &[u8], x: i32, y: i32) -> [u8; 4] {
    let index = ((y * W + x) * 4) as usize;
    pixels[index..index + 4]
        .try_into()
        .expect("four bytes per pixel")
}

/// One step of a scenario: what the frame shows, and a ring pixel per
/// window with the color it must read (`Argb8888` bytes, so BGRA).
struct Step {
    what: &'static str,
    focused: Option<u64>,
    appearance: Appearance,
    probes: [[u8; 4]; 2],
}

/// The middle of each window's top ring bar: away from the corners, so it
/// reads the ring's plain color on both paths.
fn probe_points() -> [(i32, i32); 2] {
    windows().map(|p| (p.rect.x + p.rect.w / 2, p.rect.y - RING / 2))
}

/// Runs `steps` in order through one tracker at age 1 (the first frame at
/// age 0), checking each against a full repaint of the same elements: every
/// pixel that differs from the previous full repaint must be in the damage.
/// Returns how many fringe elements the frames carried, so the rounded case
/// can tell its corners were really smooth.
fn run(steps: &[Step]) -> usize {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let window_buffers = [
        SolidColorBuffer::new((140, 140), [0.0, 0.0, 1.0, 1.0]),
        SolidColorBuffer::new((140, 140), [1.0, 1.0, 1.0, 1.0]),
    ];
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    let mut previous: Option<Vec<u8>> = None;
    let mut fringes = 0;
    for (index, step) in steps.iter().enumerate() {
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement(step.focused),
            &step.appearance,
            &window_buffers,
        );
        fringes += elements
            .iter()
            .filter(|element| matches!(element, Frame::Fringe(_)))
            .count();
        let (_, truth) = render(
            &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
            &mut renderer,
            0,
            &elements,
        );
        for ((x, y), want) in probe_points().into_iter().zip(step.probes) {
            assert_eq!(at(&truth, x, y), want, "{}: ring at ({x}, {y})", step.what);
        }
        let age = if index == 0 { 0 } else { 1 };
        let (damaged, tracked) = render(&mut tracker, &mut renderer, age, &elements);
        if let Some(before) = &previous {
            let mut step_changed = 0;
            for y in 0..H {
                for x in 0..W {
                    if at(before, x, y) != at(&truth, x, y) {
                        step_changed += 1;
                        assert_eq!(
                            at(&tracked, x, y),
                            at(&truth, x, y),
                            "{}: ({x}, {y}) changed but was not repainted",
                            step.what
                        );
                    }
                }
            }
            assert!(step_changed > 0, "{}: the frame must change", step.what);
            assert!(damaged, "{}: a changed frame carries damage", step.what);
        }
        previous = Some(truth);
    }
    fringes
}

const RED: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const YELLOW: [u8; 4] = [0, 255, 255, 255];
const MAGENTA: [u8; 4] = [255, 0, 255, 255];

/// Focus moving away and back, focus leaving every window, then each ring
/// color changing on its own (a reload, or a look applied) with focus held.
fn steps(radius: i32) -> Vec<Step> {
    let base = appearance(radius);
    let new_active = Appearance {
        focus_ring_active_color: Color::new(1.0, 1.0, 0.0, 1.0),
        ..appearance(radius)
    };
    let new_inactive = Appearance {
        focus_ring_inactive_color: Color::new(1.0, 0.0, 1.0, 1.0),
        ..new_active.clone()
    };
    vec![
        Step {
            what: "first frame",
            focused: Some(1),
            appearance: base.clone(),
            probes: [RED, GREEN],
        },
        Step {
            what: "focus moved to the second window",
            focused: Some(2),
            appearance: base.clone(),
            probes: [GREEN, RED],
        },
        Step {
            what: "focus left every window",
            focused: None,
            appearance: base.clone(),
            probes: [GREEN, GREEN],
        },
        Step {
            what: "focus came back to the first window",
            focused: Some(1),
            appearance: base,
            probes: [RED, GREEN],
        },
        Step {
            what: "the active color changed",
            focused: Some(1),
            appearance: new_active,
            probes: [YELLOW, GREEN],
        },
        Step {
            what: "the inactive color changed",
            focused: Some(1),
            appearance: new_inactive,
            probes: [YELLOW, MAGENTA],
        },
    ]
}

#[test]
fn a_square_ring_repaints_on_focus_and_color_changes() {
    assert_eq!(run(&steps(0)), 0, "a square session cuts no corners");
}

#[test]
fn a_rounded_ring_and_its_fringe_repaint_on_focus_and_color_changes() {
    // Four corners of two windows over six frames: every window is ringed
    // in every frame, so every corner is smooth and fringed.
    assert_eq!(run(&steps(12)), 4 * 2 * 6);
}
