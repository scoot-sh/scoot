//! Keeping the frosted backdrops current: each output's backdrop is the
//! small copy of the wallpaper it is meant to show now
//! (`crate::backdrop`), beside the lock screen's picture and kept the same
//! way (`daemon::lockscreen`).
//!
//! **Nothing here averages or blurs.** The worker made the small copy with
//! the pixels (`daemon::worker`), and it lives with them
//! (`canvas::Memory`); a solid color is one pixel, made here. Each turn of
//! the loop compares, per output, what the choices say it shows now (and
//! the logical size the header names) with what its file was made from,
//! and writes only when they differ. Idle, that is a handful of
//! comparisons and no allocation, system call or wakeup.
//!
//! **The choice, not the frame**, exactly as for the lock picture: a
//! transition's frames never reach the backdrop, and a switch to a
//! workspace whose pixels were stashed re-points it with no new work.
//! Until a `set`'s pixels exist the output keeps the backdrop of what it
//! still shows. An output with no name cannot be matched by an app and
//! gets none; one with nothing chosen (`clear`) loses its file, and the
//! apps fall back to their flat fill there.

use super::change::image_dims;
use super::wayland::State;
use crate::backdrop::{header, solid};
use crate::lockscreen::Source;
use crate::wallpaper::Wallpaper;

/// What one backdrop was made from: the wallpaper, and the output's
/// logical size its header names (a scale change can keep the buffer's
/// size and change that).
pub type Made = (Source, (u32, u32));

/// Brings the backdrops in line with what the outputs show.
pub fn sync(state: &mut State) {
    let State {
        outputs,
        choices,
        backdrops,
        ..
    } = state;
    if !backdrops.enabled() {
        return;
    }
    backdrops.retain(|id| outputs.iter().any(|entry| entry.output.id() == id));
    for entry in outputs.iter() {
        let output = &entry.output;
        let id = output.id();
        let Some(name) = output.info().name.as_deref() else {
            continue;
        };
        let (Some(dims), Some(logical)) = (image_dims(output), output.logical()) else {
            continue;
        };
        let logical = (logical.width, logical.height);
        match choices.for_output(Some(name), output.active_workspace()) {
            None => backdrops.remove(id),
            Some(Wallpaper::Color(color)) => {
                let made = (Source::Color(*color), logical);
                if !backdrops.has(id, name, made) {
                    backdrops.put(id, name, made, &[&header(logical, (1, 1)), &solid(*color)]);
                }
            }
            Some(Wallpaper::Image(image)) => {
                let made = (Source::Image(image.serial, dims), logical);
                if backdrops.has(id, name, made) {
                    continue;
                }
                let Some(pixels) = entry.objects.canvas.image(image.serial, dims) else {
                    continue;
                };
                match pixels.memory().backdrop() {
                    Some(small) => backdrops.put(
                        id,
                        name,
                        made,
                        &[&header(logical, small.dims), &small.pixels],
                    ),
                    None => backdrops.withhold(id, name, made),
                }
            }
        }
    }
    backdrops.flush();
}
