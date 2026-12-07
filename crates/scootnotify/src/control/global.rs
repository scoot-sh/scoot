//! Output-global rectangles for `msg center status` and `msg stack`, under
//! scoot.
//!
//! The daemon knows the panel's rectangles on its own surface, and what
//! places the surface: the edge and side it is anchored to, its margins,
//! its size and the output it entered. scoot places a layer surface that
//! reserves no space inside its output's usable area (the output less the
//! zones bars reserve), `margin` in from the anchored edges, which is the
//! layer-shell rule; `scoot msg outputs` reports that area. So the client
//! asks scoot for it and adds the surface's origin to every rectangle, as
//! `global`. Without scoot (another compositor, no socket) the reply is
//! left as the daemon sent it: surface-relative rectangles and what places
//! them.
//!
//! The scoot request is hand-written (one fixed line), with a timeout each
//! way, as scootbar's `scoot.rs` does: a wedged scoot costs one bounded
//! wait, and linking `scoot-ipc` for one request would cost more than the
//! request.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

/// The longest the client waits on scoot, each way.
const TIMEOUT: Duration = Duration::from_millis(500);
/// The longest reply read.
const MAX_REPLY: u64 = 1 << 20;

/// Where scoot's socket is: `SCOOT_SOCKET`, else `scoot.sock` in
/// `XDG_RUNTIME_DIR` (as `scoot-ipc` reads them; empty is unset).
fn socket() -> Option<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    set("SCOOT_SOCKET")
        .map(PathBuf::from)
        .or_else(|| set("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("scoot.sock")))
}

/// scoot's `outputs` reply, or `None` without a scoot to ask.
pub fn scoot_outputs() -> Option<Value> {
    let mut stream = UnixStream::connect(socket()?).ok()?;
    stream.set_read_timeout(Some(TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(TIMEOUT)).ok()?;
    stream.write_all(b"{\"type\":\"outputs\"}\n").ok()?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REPLY))
        .read_line(&mut line)
        .ok()?;
    let reply: Value = serde_json::from_str(&line).ok()?;
    (reply.get("type")? == "outputs").then_some(reply)
}

/// Adds `global` (`[x, y, width, height]` in output-global logical
/// pixels) beside every `rect` in a `center` reply, and `origin` (the
/// surface's top-left) at the top, from scoot's `outputs` reply. Returns
/// whether it could (the panel is open and configured on an output scoot
/// reports, with a usable area).
pub fn globalize(reply: &mut Value, outputs: &Value) -> bool {
    let Some(origin) = origin(reply, outputs) else {
        return false;
    };
    reply["origin"] = json!([origin.0, origin.1]);
    let Some(rows) = reply.get_mut("rows").and_then(Value::as_array_mut) else {
        return true;
    };
    for row in rows {
        shift(row, origin);
        if let Some(targets) = row.get_mut("targets").and_then(Value::as_array_mut) {
            for target in targets {
                shift(target, origin);
            }
        }
    }
    true
}

/// Adds `global` beside every rectangle a `stack` reply carries (each
/// card, its close box, its buttons and the pill), and `origin` at the
/// top, by the same rule [`globalize`] applies to a `center` reply.
/// Returns whether it could (the surface is up on an output scoot reports,
/// with a usable area and a configured size).
pub fn globalize_stack(reply: &mut Value, outputs: &Value) -> bool {
    let Some(origin) = origin(reply, outputs) else {
        return false;
    };
    reply["origin"] = json!([origin.0, origin.1]);
    if let Some(cards) = reply.get_mut("cards").and_then(Value::as_array_mut) {
        for card in cards {
            shift(card, origin);
            if let Some(close) = card.get_mut("close") {
                shift(close, origin);
            }
            if let Some(buttons) = card.get_mut("buttons").and_then(Value::as_array_mut) {
                for button in buttons {
                    shift(button, origin);
                }
            }
        }
    }
    if let Some(pill) = reply.get_mut("pill") {
        shift(pill, origin);
    }
    true
}

/// Writes `global` beside `object`'s `rect`, moved by `origin`.
fn shift(object: &mut Value, origin: (i64, i64)) {
    let Some(rect) = object.get("rect").and_then(Value::as_array) else {
        return;
    };
    let get = |at: usize| rect.get(at).and_then(Value::as_i64);
    let (Some(x), Some(y), Some(w), Some(h)) = (get(0), get(1), get(2), get(3)) else {
        return;
    };
    object["global"] = json!([x.saturating_add(origin.0), y.saturating_add(origin.1), w, h]);
}

/// The surface's top-left in output-global logical pixels (see the module
/// docs).
fn origin(reply: &Value, outputs: &Value) -> Option<(i64, i64)> {
    if reply.get("open")? != true {
        return None;
    }
    let name = reply.get("output")?.as_str()?;
    let size = reply.get("size")?.as_array()?;
    let (width, height) = (size.first()?.as_i64()?, size.get(1)?.as_i64()?);
    let margin = reply.get("margin")?.as_array()?;
    let m = |at: usize| margin.get(at).and_then(Value::as_i64);
    let (top, right, bottom, left) = (m(0)?, m(1)?, m(2)?, m(3)?);
    let output = outputs
        .get("outputs")?
        .as_array()?
        .iter()
        .find(|output| output.get("name").and_then(Value::as_str) == Some(name))?;
    // An older scoot reports no usable area (all zeros): the full output.
    let area = |key: &str| -> Option<(i64, i64, i64, i64)> {
        let rect = output.get(key)?;
        let field = |name: &str| rect.get(name).and_then(Value::as_i64);
        Some((field("x")?, field("y")?, field("width")?, field("height")?))
    };
    let usable = area("usable").filter(|area| area.2 > 0 && area.3 > 0);
    let (ux, uy, uw, uh) = usable.or_else(|| area("rect"))?;
    let x = match reply.get("side")?.as_str()? {
        "left" => ux + left,
        _ => ux + uw - right - width,
    };
    let y = match reply.get("edge")?.as_str()? {
        "bottom" => uy + uh - bottom - height,
        _ => uy + top,
    };
    Some((x, y))
}

#[cfg(test)]
mod tests;
