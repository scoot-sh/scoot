//! A process moved into a systemd scope of its own:
//! `org.freedesktop.systemd1.Manager.StartTransientUnit` on the user's
//! manager, so it no longer lives (and dies) in the cgroup of whatever
//! started it. scootlaunch moves the apps it starts; scootlock's screen
//! reader stage moves itself.

use std::time::Instant;

use crate::conn::BusAddr;
use crate::oneshot::{Call, call_at};
use crate::proto::Writer;

/// The slice systemd's desktop-environment page holds normal
/// applications in.
pub const APP_SLICE: &str = "app.slice";

/// Moves `pid` into `scope` in `slice` (`Slice`, `PIDs`, `CollectMode`, a
/// `Description`): `StartTransientUnit` with mode `fail`. Answers the
/// job path; any refusal or timeout is an `Err` reason for the
/// caller to log once (never the token: none of these strings carries
/// one).
pub fn start_transient_unit_at(
    addr: &BusAddr,
    scope: &str,
    pid: u32,
    description: &str,
    slice: &str,
    deadline: Instant,
) -> Result<(), String> {
    let Some((sig, body)) = transient_body(scope, pid, description, slice) else {
        return Err("cannot move the process into its scope: the call does not fit".to_string());
    };
    let call = Call {
        dest: "org.freedesktop.systemd1",
        path: "/org/freedesktop/systemd1",
        interface: "org.freedesktop.systemd1.Manager",
        member: "StartTransientUnit",
        sig: &sig,
        body: &body,
    };
    let (reply_sig, reply_body) = call_at(addr, &call, deadline)?;
    if reply_sig != "o" {
        return Err("the scope move answered out of shape".to_string());
    }
    let mut reader = crate::proto::Reader::le(&reply_body);
    match reader.str() {
        Ok(_) => Ok(()),
        Err(()) => Err("the scope move answered out of shape".to_string()),
    }
}

/// The `StartTransientUnit` body: `ssa(sv)a(sa(sv))` — the name, the
/// mode, the properties, the empty aux. `None` when it overflows
/// (a hostile id is escaped first, so this is unreachable in
/// practice, but never a panic).
pub fn transient_body(
    scope: &str,
    pid: u32,
    description: &str,
    slice: &str,
) -> Option<(String, Vec<u8>)> {
    let mut out = Writer::new();
    out.str(scope);
    out.str("fail");
    let properties = out.open_array(8)?;
    if out.open_struct() {
        out.str("Slice");
        out.variant("s");
        out.str(slice);
        out.close_struct();
    }
    if out.open_struct() {
        out.str("PIDs");
        out.variant("au");
        let pids = out.open_array(4)?;
        out.u32(pid);
        out.close_array(pids);
        out.close_struct();
    }
    if out.open_struct() {
        out.str("CollectMode");
        out.variant("s");
        out.str("inactive-or-failed");
        out.close_struct();
    }
    if out.open_struct() {
        out.str("Description");
        out.variant("s");
        out.str(description);
        out.close_struct();
    }
    out.close_array(properties);
    let aux = out.open_array(8)?;
    out.close_array(aux);
    let body = out.take_body()?;
    Some(("ssa(sv)a(sa(sv))".to_string(), body))
}
