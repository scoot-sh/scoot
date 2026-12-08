//! The agent interface: what `query`, `layout` and `invoke` answer, written
//! from the same state the screen is drawn from, so what an agent reads is
//! what a screenshot shows.
//!
//! - **`query`** lists each placed module's view on every output that shows
//!   it ([`views`]): id, section, output, text, class, icon, tooltip and a
//!   `value` where the module has one. The text is asked of the module as
//!   the bar asks it, into one reused [`View`].
//! - **`layout`** lists each output's bar rectangle and each module's
//!   rectangle in the compositor's global logical pixels, **as last drawn**:
//!   the spans are the scene's own (`render::Scene`, the layout the last
//!   committed frame used, in device pixels), converted with the output's
//!   *current* scale (not a scale recorded with the frame: a scale change
//!   not yet redrawn is the one moment the rectangles and the pixels can
//!   disagree), rounded outward so a point inside a rectangle is on the
//!   module. A hidden
//!   or not-yet-configured bar has no rectangle and no modules.
//!   The reply is `{"type":"layout","outputs":[{"output":"DP-1","origin":
//!   {"x":0,"y":0},"size":{"width":1600,"height":900},"scale":1.5,
//!   "bar":{"x":0,"y":0,"width":1600,"height":28}
//!   or null,"modules":[{"id":"clock","section":"center","x":..,"y":..,
//!   "width":..,"height":..}]}]}`, written straight into the reply buffer.
//! - **`invoke`** runs an action exactly as a click or a scroll would: the
//!   same [`crate::action::perform`] a pointer press ends in, so what an
//!   agent does and what a user does cannot diverge.
//!
//! Replies are bounded ([`MAX_REPLY`]): the modules (at most 32) times the
//! outputs, each text and tooltip at most 256 bytes.

use std::borrow::Cow;

#[cfg(test)]
mod tests;

use super::input::Launch;
use super::surfaces::Objects;
use super::wayland::State;
use crate::action::{Action, ModuleAction, Trigger, perform};
use crate::bar::{Bar, Edge};
use crate::control::protocol::{Extent, ModuleView, PlacedRect, Point, Rect, Reply, write_reply};
use crate::density::Scale;
use crate::modules::{ArgKind, OutputView, Placed, View};
use crate::outputs::{Outputs, Size};
use scootui::paint::Pad;

/// The longest reply written, in bytes. A reply that would pass it is
/// replaced by an error saying so: past it a client would be reading more
/// than any real bar holds.
pub const MAX_REPLY: usize = 512 * 1024;

/// Calls `each` with every placed module's view on every output that shows
/// it, in start order and then output order. `only` is a module's index in
/// `placed`, to list that one alone. `scratch` is the one view they are all
/// asked into.
pub(super) fn views(
    placed: &[Placed],
    outputs: &Outputs<Objects>,
    scratch: &mut View,
    only: Option<usize>,
    mut each: impl FnMut(ModuleView<'_>) -> bool,
) {
    for (index, module) in placed.iter().enumerate() {
        if only.is_some_and(|only| only != index) {
            continue;
        }
        for entry in outputs.iter() {
            let Some(section) = entry.objects.scene.section_of(index) else {
                continue;
            };
            let name = entry.output.info().name.as_deref();
            let output = OutputView { name };
            scratch.clear();
            module.module.view(&output, scratch);
            let view = ModuleView {
                id: module.id,
                section: section.name(),
                output: name,
                text: scratch.text(),
                class: scratch.class().name(),
                icon: scratch.icon(),
                tooltip: scratch.tooltip(),
                value: module.module.value(&output),
            };
            if !each(view) {
                return;
            }
        }
    }
}

/// The `query` reply, for one module or all. `Err` is the error reply's
/// message (a module that is not placed).
pub(super) fn write_query(
    out: &mut Vec<u8>,
    placed: &[Placed],
    outputs: &Outputs<Objects>,
    scratch: &mut View,
    id: Option<&str>,
) -> Result<(), String> {
    let only = match id {
        None => None,
        Some(id) => Some(
            placed
                .iter()
                .position(|p| p.id == id)
                .ok_or_else(|| not_placed(id, placed))?,
        ),
    };
    let start = out.len();
    // Every element serializes (strings, numbers, a char), and writing
    // into a `Vec` cannot fail: `failed` is still checked rather than
    // assumed, so a half-written line never goes out.
    let mut failed = false;
    let mut first = true;
    out.extend_from_slice(br#"{"type":"modules","modules":["#);
    views(placed, outputs, scratch, only, |view| {
        if !first {
            out.push(b',');
        }
        first = false;
        if serde_json::to_writer(&mut *out, &view).is_err() {
            failed = true;
            return false;
        }
        // A reply past the bound is cut here, not at the client.
        out.len() - start <= MAX_REPLY
    });
    if failed || out.len() - start > MAX_REPLY {
        out.truncate(start);
        let message = if failed {
            "internal: reply failed to encode".to_owned()
        } else {
            format!("the reply would be longer than {MAX_REPLY} bytes")
        };
        write_reply(out, &Reply::Error { message: &message });
        return Ok(());
    }
    out.extend_from_slice(b"]}");
    out.push(b'\n');
    Ok(())
}

/// The bar's rectangle on an output at `origin` whose logical size is
/// `output`, for a surface of `surface` logical pixels: the layer-shell
/// placement of a surface anchored to one edge and both sides, which is
/// where the protocol says it goes (the margins in from the edges).
/// `room` is the shadow's logical grown room
/// ([`crate::render::Style::shadow_room`]): the surface is the bar plus
/// that room, so the bar is the surface less the room, at the configured
/// margins. With no room this is exactly the old surface-is-the-bar
/// geometry.
pub(super) fn bar_rect(
    bar: &Bar,
    origin: (i32, i32),
    output: Size,
    surface: Size,
    room: Pad,
) -> Rect {
    let [top, _, bottom, left] = bar.margins();
    let width = surface
        .width
        .saturating_sub(room.left)
        .saturating_sub(room.right)
        .max(1);
    let height = surface
        .height
        .saturating_sub(room.top)
        .saturating_sub(room.bottom)
        .max(1);
    let y = match bar.edge {
        Edge::Top => i64::from(origin.1) + i64::from(top),
        Edge::Bottom => {
            i64::from(origin.1) + i64::from(output.height) - i64::from(bottom) - i64::from(height)
        }
    };
    Rect {
        x: clamp_i32(i64::from(origin.0) + i64::from(left)),
        y: clamp_i32(y),
        width,
        height,
    }
}

/// A module's rectangle: its device-pixel span `x..x + width` on a bar at
/// `bar`, at `scale`, rounded outward (the start down, the end up).
/// `room_left` is the shadow's grown room on the bar's left
/// ([`crate::render::Style::shadow_room`]): spans are in surface
/// coordinates (offset by the bar's origin inside the surface), so the
/// surface origin is `bar.x - room_left` and the span is clamped to the
/// bar's own row (`bar.y`, `bar.height`) and its columns
/// (`room_left..room_left + bar.width` in surface-local logical pixels).
/// With no room this is exactly the old bar-origin span geometry.
pub(super) fn module_rect(x: u32, width: u32, scale: Scale, bar: Rect, room_left: u32) -> Rect {
    let start = scale.logical_floor(x);
    let end = scale.logical_ceil(x.saturating_add(width));
    let lo = u64::from(room_left);
    let hi = lo.saturating_add(u64::from(bar.width));
    let start = u64::from(start).clamp(lo, hi);
    let end = u64::from(end).clamp(lo, hi);
    let surface_x = i64::from(bar.x) - i64::from(room_left);
    Rect {
        x: clamp_i32(surface_x + start as i64),
        y: bar.y,
        width: end.saturating_sub(start) as u32,
        height: bar.height,
    }
}

/// Where the module drawn over device `span` of `entry`'s bar is on its
/// output, from the same rectangles the `layout` reply reports: none
/// before the output's first mode or the bar's first configure, or for a
/// module whose center is off its output (which a drawn module never is).
pub(super) fn spot_of(
    entry: &crate::outputs::Entry<super::surfaces::Objects>,
    style: &crate::render::Style,
    span: crate::paint::Span,
) -> Option<crate::modules::Spot> {
    let info = entry.output.info();
    let scale = entry.output.scale();
    let device = info.device()?;
    let surface = entry.output.surface_size(&entry.objects.bar)?;
    let room = style.shadow_room(entry.objects.bar.edge, entry.objects.bar.margin);
    let logical = scale.logical(device);
    let bar = bar_rect(&entry.objects.bar, info.origin, logical, surface, room);
    let module = module_rect(span.x, span.width, scale, bar, room.left);
    spot(module, info.origin.0, logical.width)
}

/// [`spot_of`]'s arithmetic: `module` (global logical pixels) on the
/// output whose left edge is at `origin_x` and which is `width` wide.
pub(super) fn spot(module: Rect, origin_x: i32, width: u32) -> Option<crate::modules::Spot> {
    let center = i64::from(module.x) + i64::from(module.width / 2) - i64::from(origin_x);
    let center = u32::try_from(center)
        .ok()
        .filter(|center| *center <= width)?;
    Some(crate::modules::Spot {
        center,
        output_width: width,
    })
}

fn clamp_i32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// Marks the minimap's source column: the window and the card's app hue,
/// or neither to clear. A bar without the minimap (or built without the
/// feature) accepts it and marks nothing. The module's revision moves
/// only when the mark changes, so a repeated hover costs no redraw.
pub(super) fn highlight_window(state: &mut State, window: Option<u64>, hue: Option<u32>) {
    #[cfg(feature = "minimap")]
    if let Some(placed) = state
        .content
        .modules
        .iter_mut()
        .find(|placed| placed.id == crate::modules::minimap::ID)
    {
        placed.highlight_window(window, hue);
    }
    #[cfg(not(feature = "minimap"))]
    let _ = (state, window, hue);
}

/// The `layout` reply: every output's bar and the modules it shows, as last
/// drawn, written straight into `out` (no list built first).
pub(super) fn write_layout(out: &mut Vec<u8>, state: &State) {
    let start = out.len();
    out.extend_from_slice(br#"{"type":"layout","outputs":["#);
    let placed = &state.content.modules;
    let mut failed = false;
    for (n, entry) in state.outputs.iter().enumerate() {
        if n > 0 {
            out.push(b',');
        }
        let info = entry.output.info();
        let scale = entry.output.scale();
        let room = state
            .content
            .style
            .shadow_room(entry.objects.bar.edge, entry.objects.bar.margin);
        let bar = entry
            .output
            .surface_size(&entry.objects.bar)
            .zip(info.device())
            .map(|(surface, device)| {
                bar_rect(
                    &entry.objects.bar,
                    info.origin,
                    scale.logical(device),
                    surface,
                    room,
                )
            });
        let origin = Point {
            x: info.origin.0,
            y: info.origin.1,
        };
        failed |= write_json(out, br#"{"output":"#, &info.name.as_deref());
        failed |= write_json(out, br#","origin":"#, &origin);
        // The output's logical size (null before its first mode): with
        // the origin, where the output's far edges are, which a client
        // anchoring to them (scootnotify's stack) needs to place itself
        // against the bar.
        let size = info.device().map(|device| {
            let logical = scale.logical(device);
            Extent {
                width: logical.width,
                height: logical.height,
            }
        });
        failed |= write_json(out, br#","size":"#, &size);
        failed |= write_json(out, br#","scale":"#, &scale.factor());
        failed |= write_json(out, br#","bar":"#, &bar);
        out.extend_from_slice(br#","modules":["#);
        if let Some(bar) = bar {
            let scene = &entry.objects.scene;
            let mut first = true;
            for (member, span) in scene.spans().iter().enumerate() {
                if span.width == 0 {
                    continue;
                }
                let Some(index) = scene.module(member) else {
                    continue;
                };
                let (Some(module), Some(section)) = (placed.get(index), scene.section_of(index))
                else {
                    continue;
                };
                if !first {
                    out.push(b',');
                }
                first = false;
                let rect = PlacedRect {
                    id: module.id,
                    section: section.name(),
                    rect: module_rect(span.x, span.width, scale, bar, room.left),
                };
                failed |= write_json(out, b"", &rect);
            }
        }
        out.extend_from_slice(b"]}");
        if failed || out.len() - start > MAX_REPLY {
            break;
        }
    }
    if failed || out.len() - start > MAX_REPLY {
        out.truncate(start);
        let message = if failed {
            "internal: reply failed to encode".to_owned()
        } else {
            format!("the reply would be longer than {MAX_REPLY} bytes")
        };
        write_reply(out, &Reply::Error { message: &message });
        return;
    }
    out.extend_from_slice(b"]}\n");
}

/// Writes `prefix` and `value` as JSON; whether it failed.
fn write_json(out: &mut Vec<u8>, prefix: &[u8], value: &impl serde::Serialize) -> bool {
    out.extend_from_slice(prefix);
    serde_json::to_writer(out, value).is_err()
}

/// The error for a module that is not placed, naming what is.
pub(super) fn not_placed(id: &str, placed: &[Placed]) -> String {
    if placed.is_empty() {
        return format!("`{id}` is not placed: this bar shows nothing");
    }
    let mut shows = String::new();
    for module in placed {
        shows.push(' ');
        shows.push_str(module.id);
    }
    format!("`{id}` is not placed in this bar (it shows:{shows})")
}

/// The trigger `action` names (`click`, `scroll-up`, ...: a binding's key
/// without its `on-`), if it names one.
fn trigger_named(action: &str) -> Option<Trigger> {
    Trigger::ALL
        .into_iter()
        .find(|trigger| trigger.key().strip_prefix("on-") == Some(action))
}

/// Runs `action` of module `id`, as a click or a scroll would, with `arg`
/// on `output` (by default the first that shows the module).
pub(super) fn invoke(
    state: &mut State,
    id: &str,
    action: &str,
    arg: Option<i32>,
    output: Option<&str>,
    #[cfg(feature = "popup")] qh: &wayland_client::QueueHandle<State>,
) -> Result<(), String> {
    let placed = &state.content.modules;
    let index = placed
        .iter()
        .position(|p| p.id == id)
        .ok_or_else(|| not_placed(id, placed))?;
    let showing: Vec<Option<&str>> = state
        .outputs
        .iter()
        .filter(|entry| entry.objects.scene.section_of(index).is_some())
        .map(|entry| entry.output.info().name.as_deref())
        .collect();
    let name: Option<String> = match output {
        Some(wanted) => {
            if !showing.contains(&Some(wanted)) {
                let mut on = String::new();
                for name in showing.iter().flatten() {
                    on.push(' ');
                    on.push_str(name);
                }
                return Err(if on.is_empty() {
                    format!("`{id}` is not shown on any output")
                } else {
                    format!(
                        "`{id}` is not shown on output `{}` (it is shown on:{on})",
                        wanted.escape_debug()
                    )
                });
            }
            Some(wanted.to_owned())
        }
        None => showing.first().and_then(|name| name.map(str::to_owned)),
    };
    let output_view = OutputView {
        name: name.as_deref(),
    };
    // The output a popup would open on, by identity: names are not unique
    // (a pre-v4 `wl_output` has none).
    #[cfg(feature = "popup")]
    let popup_output = state
        .outputs
        .iter()
        .find(|entry| {
            entry.objects.scene.section_of(index).is_some()
                && (output.is_none() || entry.output.info().name.as_deref() == output)
        })
        .map(|entry| entry.output.id());

    let Some(placed) = state.content.modules.get_mut(index) else {
        return Err(not_placed(id, &[]));
    };
    let Placed {
        id: module_id,
        module,
        bindings,
        revision,
    } = placed;
    let trigger = trigger_named(action);
    let spec_actions = crate::modules::find(module_id).map_or(&[][..], |spec| spec.actions);
    let owned;
    let (action_ref, steps): (&Action, Option<u32>) = if let Some(trigger) = trigger {
        let Some(bound) = bindings.get(trigger) else {
            return Err(format!(
                "`{id}` has no {} binding (`scootbar msg invoke {id} ACTION` runs one of its own \
                 actions instead)",
                trigger.key()
            ));
        };
        let steps = match (arg, trigger) {
            (None, Trigger::ScrollUp | Trigger::ScrollDown) => Some(1),
            (Some(n), Trigger::ScrollUp | Trigger::ScrollDown) => Some(
                u32::try_from(n)
                    .ok()
                    .filter(|n| (1..=crate::pointer::MAX_STEPS).contains(n))
                    .ok_or_else(|| {
                        format!(
                            "`{action}` takes a number of steps from 1 to {}",
                            crate::pointer::MAX_STEPS
                        )
                    })?,
            ),
            (None, _) => None,
            (Some(_), _) => return Err(format!("`{action}` takes no number")),
        };
        (bound, steps)
    } else if let Some(spec) = spec_actions.iter().find(|a| a.name == action) {
        match (spec.arg, arg) {
            (ArgKind::Required, None) => {
                return Err(format!("`{id}` `{action}` takes a whole number"));
            }
            (ArgKind::None, Some(_)) => return Err(format!("`{id}` `{action}` takes no number")),
            _ => {}
        }
        owned = Action::Module(ModuleAction {
            name: Cow::Borrowed(spec.name),
            arg,
        });
        (&owned, None)
    } else {
        let mut known = String::new();
        for spec in spec_actions {
            known.push(' ');
            known.push_str(spec.name);
        }
        for trigger in Trigger::ALL {
            known.push(' ');
            known.push_str(trigger.key().strip_prefix("on-").unwrap_or(trigger.key()));
        }
        return Err(format!(
            "`{id}` has no action `{}` (it has:{known})",
            action.escape_debug()
        ));
    };
    let mut effects = Launch::new(&mut state.spawner);
    perform(
        &mut **module,
        revision,
        &output_view,
        action_ref,
        steps,
        &mut effects,
    )
    .map_err(|failure| format!("`{id}` {action}: {failure}"))?;
    #[cfg(feature = "popup")]
    if effects.popup {
        return toggle_popup(state, qh, index, popup_output)
            .map_err(|why| format!("`{id}` {action}: {why}"));
    }
    // A module action that names what to show (the tray's `menu N`)
    // opens its popup: opening, not toggling, so `menu 0` then `menu 1`
    // switches instead of closing.
    #[cfg(feature = "popup")]
    if module.wants_popup() {
        return open_menu_popup(state, qh, index, popup_output)
            .map_err(|why| format!("`{id}` {action}: {why}"));
    }
    Ok(())
}

/// `invoke ID popup`: closes the module's popup if it is open, else opens
/// it, with no grab (an agent has no input serial to grab with), so it
/// stays until invoked again or any of the usual ends (`daemon::popup`).
#[cfg(feature = "popup")]
fn toggle_popup(
    state: &mut State,
    qh: &wayland_client::QueueHandle<State>,
    module: usize,
    output: Option<crate::outputs::OutputId>,
) -> Result<(), String> {
    let id = output.ok_or("the module is not shown on any output")?;
    let entry = state
        .outputs
        .iter()
        .find(|entry| entry.output.id() == id)
        .ok_or("that output is gone")?;
    if state.popup.is_for(id, module) {
        state.popup.close();
        return Ok(());
    }
    let member = super::popup::Popups::member_of(&entry.objects.scene, module)
        .ok_or("the module has nothing on the bar to open from")?;
    state.open_popup(qh, id, member, None)
}

/// Opens the module's popup for an action that names what to show (the
/// tray's `menu N`): an already-open popup for the module stays (its
/// revision moved, so it re-fills), any other opens anew, with no grab
/// like any agent-opened popup.
#[cfg(feature = "popup")]
fn open_menu_popup(
    state: &mut State,
    qh: &wayland_client::QueueHandle<State>,
    module: usize,
    output: Option<crate::outputs::OutputId>,
) -> Result<(), String> {
    let id = output.ok_or("the module is not shown on any output")?;
    let entry = state
        .outputs
        .iter()
        .find(|entry| entry.output.id() == id)
        .ok_or("that output is gone")?;
    if state.popup.is_for(id, module) {
        return Ok(());
    }
    let member = super::popup::Popups::member_of(&entry.objects.scene, module)
        .ok_or("the module has nothing on the bar to open from")?;
    state.open_popup(qh, id, member, None)
}
