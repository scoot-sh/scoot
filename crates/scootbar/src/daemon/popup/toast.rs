//! A module's value shown as a short toast: the same `xdg_popup` as a click
//! popup, made from the module's rect on the bar and gone after a hold.
//!
//! What is different, and why:
//!
//! - **No grab, no keyboard, no input region.** Like a tooltip, a toast never
//!   takes the keyboard and its surface never takes a click: the pointer
//!   passes through to whatever is below. It cannot steal focus or a press.
//! - **Its own slot** ([`super::Popups::toast`]). A toast never stacks and
//!   never enters the notification store: a burst of key presses retargets
//!   the one surface and extends its hold.
//! - **It shows the request's value, not the module's view.** The OSD
//!   scripts know the level they just set, so the toast is right on the
//!   first frame even before the module's source catches up. The module only
//!   supplies the rectangle it emerges from; when it is not placed the toast
//!   emerges from the bar's usual corner, and with no bar at all the request
//!   fails and the caller falls back to the OSD.
//! - **Motion is the popup's own.** The surface reserves the entrance room
//!   and slides out of the module's edge on frame callbacks, then slides back
//!   at the deadline. `motion = "none"` adds no room and no callbacks: the
//!   toast appears at rest and is gone at the deadline.
//!
//! Dismissed by: its deadline (after the reverse slide), the bar or output
//! going, its module leaving the bar, a full reload, or the compositor's
//! `popup_done` (a session lock). A style-only reload closes it too: it is a
//! moment, not chrome.

use std::time::{Duration, Instant};

use wayland_client::QueueHandle;

use super::super::surfaces::Objects;
use super::{
    Flavor, Open, Origin, Popups, ToastSpec, anchor_span, corner_anchor, draw_open, resized,
};
use crate::daemon::warned::Failure;
use crate::daemon::wayland::State;
use crate::density::Scale;
use crate::outputs::{Entry, OutputId};
use crate::popup::Content;
use crate::print::warn;
use crate::render;

/// How long a toast holds after the last request, before it slides back.
pub const HOLD: Duration = Duration::from_millis(1600);

/// For the integration tests, in a debug build only: no toast's hold ends
/// while the file `SCOOTBAR_DEBUG_HOLD_TOAST` names is there. One screenshot
/// can take longer than [`HOLD`] on a loaded machine.
#[cfg(debug_assertions)]
fn held() -> bool {
    std::env::var_os("SCOOTBAR_DEBUG_HOLD_TOAST")
        .is_some_and(|file| std::path::Path::new(&file).exists())
}

/// A release build has no knob.
#[cfg(not(debug_assertions))]
const fn held() -> bool {
    false
}

impl State {
    /// Shows `value` of `max` for module `source`, or retargets the toast
    /// already up. `Err` says why not, for the control reply: no bar on
    /// screen, or a popup that cannot be made.
    pub fn show_toast(
        &mut self,
        qh: &QueueHandle<State>,
        source: &str,
        value: u32,
        max: u32,
        muted: bool,
    ) -> Result<(), String> {
        let output = self.toast_output().ok_or("the bar is not on screen")?;
        let entry = self
            .outputs
            .iter()
            .find(|entry| entry.output.id() == output)
            .ok_or("that output is gone")?;
        let bar_width = entry
            .output
            .surface_size(&entry.objects.bar)
            .ok_or("the bar is not configured yet")?
            .width;
        let scale = popup_scale(entry);
        let module = self
            .content
            .modules
            .iter()
            .position(|placed| placed.id == source)
            .filter(|&module| Popups::member_of(&entry.objects.scene, module).is_some());
        let member = module.and_then(|module| Popups::member_of(&entry.objects.scene, module));
        let span = member
            .and_then(|member| entry.objects.scene.spans().get(member).copied())
            .map(|span| anchor_span(scale, span, bar_width))
            .unwrap_or_else(|| corner_anchor(scale, bar_width));
        let anchor = origin_of(module);
        let spec = ToastSpec {
            label: label(source),
            value,
            max,
            muted,
        };
        let now = Instant::now();
        // One surface: a request that lands on the same module retargets it
        // in place (same size) or makes it again at the same anchor (a new
        // digit count); a request for another module/output makes it again
        // where that one is.
        if let Some(mut open) = self.popup.toast.take() {
            // The old hold is gone until the retarget puts one back; a
            // failed rebuild must not leave a deadline with no surface.
            self.popup.toast_until = None;
            let same = open.output == output
                && open.module == module
                && open.anchor == span
                && open.leaving.is_none();
            if same
                && open.toast.is_some()
                && let Some(text) = self.content.text.as_mut()
            {
                let style = self.content.style;
                {
                    let spare = &mut self.popup.toast_spare;
                    spare.clear();
                    toast_content_into(spare, spec);
                }
                let content = &self.popup.toast_spare;
                // Into the open layout: its rows are reused too, so a key
                // repeat allocates nothing once the surface is warm.
                open.layout.compute(
                    content,
                    text,
                    open.em,
                    render::device(style.padding, open.scale),
                    render::device(1, open.scale).max(1),
                );
                // The volume and brightness lines stay under the 13 em
                // floor; a muted microphone line at 20 px exceeds it, so
                // mic-mute takes this rebuild (any longer label would).
                if !resized(&open.layout, open.pad, open.dims) {
                    open.dirty |= *content != open.content;
                    std::mem::swap(&mut self.popup.toast_spare, &mut open.content);
                    open.layout.width = open
                        .dims
                        .0
                        .saturating_sub(open.pad.left)
                        .saturating_sub(open.pad.right)
                        .max(1);
                    open.layout.height = open
                        .dims
                        .1
                        .saturating_sub(open.pad.top)
                        .saturating_sub(open.pad.bottom)
                        .max(1);
                    open.toast = Some(spec);
                    self.popup.toast = Some(open);
                    self.popup.toast_until = Some(now + HOLD);
                    return Ok(());
                }
            }
            open.destroy();
        }
        let open = self.build_popup(qh, output, anchor, Flavor::Toast(spec))?;
        self.popup.toast = Some(open);
        self.popup.toast_until = Some(now + HOLD);
        Ok(())
    }

    /// How long the loop may sleep for the toast: the hold's remainder. It
    /// is `None` while the exit runs (its frames wake the loop) and with no
    /// toast.
    pub fn toast_wait(&self, now: &mut Option<Instant>) -> Option<Duration> {
        let until = self.popup.toast_until?;
        if self
            .popup
            .toast
            .as_ref()
            .is_some_and(|toast| toast.leaving.is_some())
        {
            // Frames drive the exit; this bounded wake is only the safety
            // net that closes it if the compositor stops sending them.
            return Some(Duration::from_millis(16));
        }
        let now = *now.get_or_insert_with(Instant::now);
        let left = until.saturating_duration_since(now);
        if left.is_zero() && held() {
            return Some(Duration::from_millis(16));
        }
        Some(left)
    }

    /// Once a turn, after the bars draw: follows the module, starts the exit
    /// at the deadline and closes once it has slid back. Nothing at all (one
    /// `Option` check) while no toast is up.
    pub fn pump_toast(&mut self, qh: &QueueHandle<State>, now: &mut Option<Instant>) {
        let Some(mut open) = self.popup.toast.take() else {
            return;
        };
        // Taken with the surface: every exit below either closes the toast
        // (no deadline) or puts both back.
        let until = self.popup.toast_until.take();
        let now = *now.get_or_insert_with(Instant::now);
        let (output, module, anchor, scale) = (open.output, open.module, open.anchor, open.scale);
        let changed = {
            let Some(entry) = self.outputs.get_mut(output) else {
                close(open);
                return;
            };
            if entry.objects.layer.is_none() {
                close(open);
                return;
            }
            // Its module left the bar (a reload, a hotplug, a config
            // change): a toast with no origin to return to goes rather
            // than jumping.
            if let Some(module) = module
                && Popups::member_of(&entry.objects.scene, module).is_none()
            {
                close(open);
                return;
            }
            let bar_width = entry
                .output
                .surface_size(&entry.objects.bar)
                .map_or(0, |size| size.width);
            let here = popup_scale(entry);
            let span = module
                .and_then(|module| Popups::member_of(&entry.objects.scene, module))
                .and_then(|member| entry.objects.scene.spans().get(member).copied())
                .map(|span| anchor_span(here, span, bar_width))
                .unwrap_or_else(|| corner_anchor(here, bar_width));
            // The scale is part of the surface: a change remakes it too.
            span != anchor || here != scale
        };
        if open.leaving.is_none() && until.is_some_and(|until| now >= until) && !held() {
            if open.timing.active() && open.entered.is_some() {
                open.leaving = Some(now);
                open.dirty = true;
            } else {
                close(open);
                return;
            }
        }
        if open
            .leaving
            .is_some_and(|start| crate::popup_motion::settled(&open.timing, start, now))
        {
            close(open);
            return;
        }
        // The bar moved under it (a neighbor grew, a geometry reload): make
        // it again where the module is now, with the same content and hold.
        if changed && open.leaving.is_none() {
            let spec = open.toast;
            open.destroy();
            if let Some(spec) = spec
                && let Ok(fresh) =
                    self.build_popup(qh, output, origin_of(module), Flavor::Toast(spec))
            {
                self.popup.toast = Some(fresh);
                self.popup.toast_until = until;
            }
            return;
        }
        let Some(text) = self.content.text.as_mut() else {
            close(open);
            return;
        };
        let theme = self.content.style.theme;
        if let Err(why) = draw_open(&mut open, &self.globals, qh, text, &theme) {
            if let Some(held) = self.warned.allow(Failure::Draw, Instant::now()) {
                warn(format_args!(
                    "scootbar: cannot draw the {} popup: {why}{held}",
                    open.name
                ));
            }
            close(open);
            return;
        }
        // The last frame of the exit: this turn owns the draw, so close it
        // here instead of leaving it at rest until an event that may never
        // come.
        if open
            .leaving
            .is_some_and(|start| crate::popup_motion::settled(&open.timing, start, now))
        {
            close(open);
            return;
        }
        self.popup.toast = Some(open);
        self.popup.toast_until = until;
    }

    /// The output a toast lands on: the one whose bar the pointer is over
    /// (an empty stretch of the bar counts; a module under the pointer is
    /// only the anchor), else the first with a bar. `None` with no bar on
    /// screen. One surface, so a second monitor never gets a duplicate.
    fn toast_output(&self) -> Option<OutputId> {
        if let Some(focus) = self.input.focus()
            && let Some(entry) = self
                .outputs
                .iter()
                .find(|entry| entry.output.id() == focus.output && entry.objects.layer.is_some())
        {
            return Some(entry.output.id());
        }
        self.outputs
            .iter()
            .find(|entry| entry.objects.layer.is_some())
            .map(|entry| entry.output.id())
    }
}

/// The ToastSpec's label from its source id: the ones the OSD scripts use
/// keep the words a person reads; any other source gets the generic word.
pub(super) fn label(source: &str) -> &'static str {
    match source {
        "volume" => "Volume",
        "microphone" => "Microphone",
        "brightness" => "Brightness",
        "battery" => "Battery",
        _ => "Value",
    }
}

/// Refills `content` with what a toast draws: the labelled value and its
/// track, in the same widgets a module's popup uses (so the same paint,
/// tokens and radius). `clear` keeps the text and widget capacity, so the
/// repeat path allocates nothing.
fn toast_content_into(content: &mut Content, spec: ToastSpec) {
    content.clear();
    content.text(format_args!(
        "{}  {}%{}",
        spec.label,
        spec.value,
        if spec.muted { "  (muted)" } else { "" }
    ));
    content.slider(spec.value, spec.max, "set");
}

/// The scale the bar draws at: the output's, or its integer part where the
/// bar has no viewporter.
fn popup_scale(entry: &Entry<Objects>) -> Scale {
    let drawn = entry.output.scale();
    if entry
        .objects
        .layer
        .as_ref()
        .is_some_and(|layer| layer.viewport.is_some())
    {
        drawn
    } else {
        Scale::Integer(drawn.integer())
    }
}

fn origin_of(module: Option<usize>) -> Origin {
    module.map_or(Origin::Corner, Origin::Module)
}

/// Destroys a toast that was taken out of its slot before closing it: the
/// slot's `close_toast` cannot reach it, and dropping an `Open` does not
/// destroy its surface.
fn close(open: Open) {
    open.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_name_the_osd_sources_and_fall_back_for_anything_else() {
        assert_eq!(label("volume"), "Volume");
        assert_eq!(label("microphone"), "Microphone");
        assert_eq!(label("brightness"), "Brightness");
        assert_eq!(label("battery"), "Battery");
        assert_eq!(label("network"), "Value");
    }

    #[test]
    fn the_content_is_the_value_its_track_and_the_mute_note() {
        let mut content = Content::default();
        toast_content_into(
            &mut content,
            ToastSpec {
                label: "Volume",
                value: 49,
                max: 100,
                muted: false,
            },
        );
        assert_eq!(content.widgets().len(), 2);
        assert_eq!(content.label(&content.widgets()[0]), "Volume  49%");
        // Refilling the same buffer replaces the line without growing it.
        let widgets = content.widgets().len();
        toast_content_into(
            &mut content,
            ToastSpec {
                label: "Volume",
                value: 0,
                max: 100,
                muted: true,
            },
        );
        assert_eq!(content.widgets().len(), widgets);
        assert_eq!(content.label(&content.widgets()[0]), "Volume  0%  (muted)");
    }
}
