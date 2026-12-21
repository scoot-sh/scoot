//! scootlock's buffers against a headless scoot: one full frame per
//! output and small bands for what changes, every key shown however fast
//! keys come, and a scale change while locked redrawn whole.
//!
//! The locker is this test binary re-executed into `common::child` (see
//! `lock.rs`'s module docs).

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use scootui::entry::FieldGeometry;
use scootui::surface::auth::{CARET, REVEAL_LIFT};
use scootui::test_support::{Reaper, Session, Shot, wait_exit};

mod common;

use common::wait;

const REQUIRE: &str = "SCOOTLOCK_REQUIRE_SCOOT";

/// The harness's output: 1600x1000.
const W: u32 = 1600;
const H: u32 = 1000;

/// The built-in look's background (the lock screen's corner), and
/// afterglow's accent (the ring while typing).
const LOCK_BG: [u8; 3] = [0x14, 0x16, 0x15];
const ACCENT: [u8; 3] = [0xfd, 0x8c, 0x60];
/// What scoot shows where no lock surface covers an output, and once
/// the locker has died.
const COMPOSITOR_BACKDROP: [u8; 3] = [0, 0, 0];
const ABANDONED: [u8; 3] = [255, 0, 0];

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

fn session(tag: &str, outputs: u32) -> Option<Session> {
    Session::scoot_requiring(
        Path::new(env!("CARGO_BIN_EXE_scootlock")),
        tag,
        outputs,
        "",
        REQUIRE,
    )
}

fn locker(session: &Session, mode: &str, tag: &str) -> Child {
    locker_command(session, mode, tag).spawn().unwrap()
}

fn locker_command(session: &Session, mode: &str, tag: &str) -> Command {
    let exe = std::env::current_exe().unwrap();
    let mut command: Command = session.scratch.command(&exe);
    command
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("SCOOTLOCK_CHILD", mode)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            common::no_session_bus(&session.scratch.0),
        )
        .env("SCOOTLOCK_CHILD_FONT", session.scratch.font())
        .env(common::KEEP_TYPED, "1")
        .stdout(Stdio::null())
        .stderr(
            std::fs::File::create(session.scratch.0.join(format!("locker-{tag}.log"))).unwrap(),
        );
    command
}

/// The locker's own smaps, read by the locker itself (`common::child`'s
/// `SCOOTLOCK_CHILD_SMAPS` hook): it is undumpable, so another process
/// may read its `/proc/PID/smaps` only as root.
fn own_smaps(dir: &Path) -> String {
    let out = dir.join("smaps");
    let _ = std::fs::remove_file(&out);
    std::fs::write(dir.join("request"), b"").unwrap();
    wait("the locker's smaps", || out.is_file());
    std::fs::read_to_string(out).unwrap()
}

fn locked(session: &Session) -> bool {
    session.scoot_ipc(r#"{"type":"locked"}"#)["locked"] == true
}

fn ipc_ok(session: &Session, request: &str) {
    let reply = session.scoot_ipc(request);
    assert_eq!(reply["type"], "ok", "{request}: {reply}");
}

fn type_text(session: &Session, text: &str) {
    ipc_ok(
        session,
        &format!(
            r#"{{"type":"type","text":{}}}"#,
            serde_json::to_string(text).unwrap()
        ),
    );
}

fn key(session: &Session, keys: &str) {
    ipc_ok(session, &format!(r#"{{"type":"key","keys":"{keys}"}}"#));
}

fn wait_drawn(session: &Session, outputs: u64) {
    for id in 1..=outputs {
        wait("the lock screen drawn on every output", || {
            session.scoot_screenshot(id).at(2, 2) == LOCK_BG
        });
    }
}

/// The middle of the kit's ring above the field, at `scale`: the ring is
/// 2 px wide, 2 px outside the field, which lifts 4 px while active (all
/// times the scale).
fn ring_probe(scale: u32) -> (u32, u32) {
    let layout = scootlock::layout::layout(W, H, scale, scootlock::layout::Side::Left, true);
    let field = layout.card.unwrap().field;
    (field.x + field.w / 2, field.y - (4 + 2 + 1) * scale)
}

/// The card's box on output 1 at scale 1, as a screenshot shows it.
fn card_pixels(shot: &Shot) -> Vec<[u8; 3]> {
    let layout = scootlock::layout::layout(W, H, 1, scootlock::layout::Side::Left, true);
    let card = layout.card.unwrap().rect;
    let mut out = Vec::new();
    for y in card.y..card.bottom() {
        for x in card.x..card.right() {
            out.push(shot.at(x, y));
        }
    }
    out
}

/// Whether `shot` shows the field at rest after `keys` keys: the ring lit,
/// the caret just past the last dot, and every dot there at its full size.
/// Read off the picture, not off how long nothing changed: a locker the
/// machine has not run yet looks settled too.
fn shows_every_key(shot: &Shot, keys: u32) -> bool {
    let layout = scootlock::layout::layout(W, H, 1, scootlock::layout::Side::Left, true);
    let card = layout.card.unwrap();
    let kit = FieldGeometry::new(1.0, card.compact, true);
    assert!(keys <= kit.fit, "more dots than the field shows at once");
    let left = card.field.x + kit.lead;
    // The field lifts while it is typed in.
    let middle = card.field.y - REVEAL_LIFT + card.field.h / 2;
    let (ring_x, ring_y) = ring_probe(1);
    // The kit's caret sits 5 px after the last dot.
    let caret = left + (keys - 1) * kit.step + kit.dot + 5 + CARET / 2;
    // Alike, give or take the field's gradient and an edge's antialiasing.
    let alike = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 16);
    let dot_is_whole = |n: u32| {
        let x = left + n * kit.step;
        let ink = shot.at(x + kit.dot / 2, middle);
        // A full-size dot reaches the sides of its box; one still growing
        // leaves them the field's own color, as the gap after it is.
        alike(shot.at(x, middle), ink)
            && alike(shot.at(x + kit.dot - 1, middle), ink)
            && !alike(shot.at(x + kit.dot + 2, middle), ink)
    };
    shot.at(ring_x, ring_y) == ACCENT
        && shot.at(caret, middle) == ACCENT
        && (0..keys).all(dot_is_whole)
}

/// The card once it shows `keys` keys ([`shows_every_key`]) in two shots
/// running.
fn card_with_every_key(session: &Session, keys: u32) -> Vec<[u8; 3]> {
    let mut last = None;
    wait("every key typed slowly on screen", || {
        let shot = session.scoot_screenshot(1);
        let now = shows_every_key(&shot, keys).then(|| card_pixels(&shot));
        let settled = now.is_some() && now == last;
        last = now;
        settled
    });
    last.unwrap()
}

/// The sizes (kB) of the `memfd:scootlock` mappings in `smaps`, and the
/// most any one anonymous mapping holds resident (kB).
/// Resident, not size: an allocator arena reserves far more address space
/// than it ever touches.
fn mappings(smaps: &str) -> (Vec<u64>, u64) {
    let mut memfd = Vec::new();
    let mut anon_max = 0;
    let mut current: Option<bool> = None;
    for line in smaps.lines() {
        let head = line.split_whitespace().next().unwrap_or("");
        if head.contains('-') && head.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            let fields: Vec<_> = line.split_whitespace().collect();
            let name = fields.get(5..).map(|f| f.join(" ")).unwrap_or_default();
            current = if name.contains("memfd:scootlock") {
                Some(true)
            } else if name.is_empty() || name == "[heap]" {
                Some(false)
            } else {
                None
            };
        } else if let Some(size) = line.strip_prefix("Size:")
            && current == Some(true)
        {
            memfd.push(kb(size));
        } else if let Some(rss) = line.strip_prefix("Rss:")
            && current == Some(false)
        {
            anon_max = anon_max.max(kb(rss));
        }
    }
    (memfd, anon_max)
}

fn kb(field: &str) -> u64 {
    field.trim().trim_end_matches("kB").trim().parse().unwrap()
}

/// The spec's budget: each output keeps one full-frame buffer. The bands
/// are a small part of it, and no full-frame copy lives on the heap.
#[test]
fn each_output_keeps_one_full_frame_buffer_and_no_full_frame_copy() {
    let Some(session) = session("budget", 2) else {
        return;
    };
    let dir = session.scratch.0.join("smaps");
    std::fs::create_dir_all(&dir).unwrap();
    let mut command = locker_command(&session, "password:x", "budget");
    command.env("SCOOTLOCK_CHILD_SMAPS", &dir);
    let _child = Reaper(command.spawn().unwrap());
    wait("locked", || locked(&session));
    wait_drawn(&session, 2);
    // A few keys apart, so both of the card band's buffers are in use.
    let (x, y) = ring_probe(1);
    for text in ["a", "b", "c"] {
        type_text(&session, text);
        std::thread::sleep(Duration::from_millis(150));
    }
    wait("the accent ring", || {
        session.scoot_screenshot(1).at(x, y) == ACCENT
    });
    let frame_kb = u64::from(W * H * 4).div_ceil(1024);
    let (memfd, anon_max) = mappings(&own_smaps(&dir));
    let full: Vec<_> = memfd.iter().filter(|kb| **kb >= frame_kb).collect();
    assert_eq!(full.len(), 2, "one full frame per output: {memfd:?} kB");
    let bands: u64 = memfd.iter().filter(|kb| **kb < frame_kb).sum();
    assert!(
        bands * 2 < frame_kb,
        "the bands of both outputs ({bands} kB) are a small part of one frame ({frame_kb} kB): \
         {memfd:?}"
    );
    assert!(
        anon_max < frame_kb / 2,
        "an anonymous mapping of {anon_max} kB: a full-frame copy on the heap?"
    );
}

/// Keys faster than frames, while the compositor still holds the buffer
/// drawn last: every key reaches the field, and the screen ends up as if
/// they had been typed slowly.
#[test]
fn a_burst_of_keys_shows_every_key_and_unlocks() {
    let Some(session) = session("burst", 1) else {
        return;
    };
    let password = "abcdefghijkl";
    let mut child = Reaper(locker(&session, &format!("password:{password}"), "burst"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    // Slowly first: the reference.
    for c in password.chars() {
        type_text(&session, &c.to_string());
        std::thread::sleep(Duration::from_millis(60));
    }
    let slow = card_with_every_key(&session, password.len() as u32);
    // The slow picture must be gone before the burst, or it could pass for
    // the burst's.
    key(&session, "Escape");
    let (x, y) = ring_probe(1);
    wait("the field cleared", || {
        session.scoot_screenshot(1).at(x, y) != ACCENT
    });
    // Then all at once, one request, on the heels of two changes whose
    // frames are still in flight.
    type_text(&session, "x");
    key(&session, "Escape");
    type_text(&session, password);
    wait("the card a burst of keys left like slow typing's", || {
        card_pixels(&session.scoot_screenshot(1)) == slow
    });
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0), "a key was lost");
    assert!(!locked(&session));
}

/// A scale change while locked: a new frame at the new size, with the
/// card over it. On the way, the output never shows the compositor's own
/// backdrop anywhere (until the new frame lands, scoot shows the last
/// whole one at the new scale), the session stays locked, and the
/// password still unlocks it.
#[test]
fn a_scale_change_while_locked_redraws_the_whole_lock_screen() {
    let Some(session) = session("scale", 1) else {
        return;
    };
    let mut child = Reaper(locker(&session, "password:right", "scale"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    type_text(&session, "r");
    let (x1, y1) = ring_probe(1);
    wait("the accent ring at scale 1", || {
        session.scoot_screenshot(1).at(x1, y1) == ACCENT
    });
    ipc_ok(&session, r#"{"type":"output_scale","output":1,"scale":2}"#);
    let (x2, y2) = ring_probe(2);
    wait("the accent ring at scale 2", || {
        let shot = session.scoot_screenshot(1);
        for y in (0..H).step_by(50) {
            for x in (0..W).step_by(50) {
                let px = shot.at(x, y);
                assert!(
                    px != COMPOSITOR_BACKDROP && px != ABANDONED,
                    "({x},{y}) is {px:?}: not the lock screen"
                );
            }
        }
        shot.at(x2, y2) == ACCENT
    });
    let shot = session.scoot_screenshot(1);
    assert_eq!(shot.at(2, 2), LOCK_BG);
    assert_eq!(shot.at(W - 3, H - 3), LOCK_BG);
    assert!(locked(&session));
    assert!(child.0.try_wait().unwrap().is_none(), "the locker exited");
    key(&session, "Escape");
    type_text(&session, "right");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
    assert!(!locked(&session));
}
