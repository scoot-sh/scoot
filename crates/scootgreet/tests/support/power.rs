//! What the power-button tests share: the login screen up with a stand-in
//! logind, where the buttons are, and how a screenshot's corner and
//! greetd's answers are read.

use std::time::Duration;

use super::desk::{Desk, Options};
use super::fake_greetd::Pam;
use super::fake_logind::{Call, FakeLogind};

/// The login screen up, with logind on its own bus.
pub fn start(
    tag: &str,
    scripts: &[(&str, Vec<Pam>)],
    config: &str,
    logind: &FakeLogind,
) -> Option<Desk> {
    let address = logind.address();
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", address.as_str())];
    Desk::start(
        tag,
        scripts,
        &Options {
            config,
            env: &env,
            ..Options::default()
        },
    )
}

/// How long a check that logind was not called waits before it ends the
/// screen ([`end_and_hear_all`]): long enough for a call made a few
/// hundred milliseconds late by mistake. The barrier orders only what the
/// screen has already sent, so the caller first waits for the screen to
/// take the last key. A check that reads what the key did always gets
/// there; [`Desk::idle`] usually does, since it waits only for quiet (see
/// [`Desk::changed`]). Whatever it leaves over, these 400 ms also have to
/// cover.
pub const LATE: Duration = Duration::from_millis(400);

/// Waits [`LATE`], ends the screen (if it has not ended by itself) and
/// waits until the stand-in has every call it made
/// ([`FakeLogind::heard_all`]): the end-of-test form of [`Desk::quiet`]
/// for a check that logind was not called, ordered by the bus instead of a
/// 1.5 s sleep. Call it once the screen has taken the last key (see
/// [`LATE`]).
pub fn end_and_hear_all(desk: &mut Desk, logind: &FakeLogind) {
    std::thread::sleep(LATE);
    desk.greeter.end();
    logind.heard_all();
}

/// An action as the screen calls it: `interactive = false`.
pub fn acted(member: &str) -> Call {
    Call {
        member: member.to_owned(),
        signature: "b".to_owned(),
        interactive: Some(false),
    }
}

/// Waits until the screen has asked all three `Can*` and drawn what they
/// said.
pub fn asked(desk: &Desk, logind: &FakeLogind) {
    logind.wait_for("the three asks", |calls| {
        calls
            .iter()
            .filter(|call| call.member.starts_with("Can"))
            .count()
            >= 3
    });
    desk.idle();
}

/// Long enough for the confirm's guard (400 ms) to pass.
pub const PAST_GUARD: Duration = Duration::from_millis(600);

/// The answers greetd was sent, in order.
pub fn answers(desk: &Desk) -> Vec<String> {
    desk.greetd
        .requests()
        .iter()
        .filter(|r| r["type"] == "post_auth_message_response")
        .map(|r| r["response"].as_str().unwrap_or("").to_owned())
        .collect()
}

pub const PASSWORD: &str = "correct-horse";

pub fn password() -> Vec<Pam> {
    vec![Pam::Secret("Password: ", PASSWORD)]
}

/// Where Suspend and Restart sit on a 1280×800 output at scale 1: the row's
/// bottom-right corner 24 px in, three 40 px buttons 12 px apart.
pub fn buttons() -> ((u32, u32), (u32, u32)) {
    let y = 800 - 24 - 20;
    let shut_down = 1280 - 24 - 20;
    let restart = shut_down - 52;
    let suspend = restart - 52;
    ((suspend, y), (restart, y))
}

/// The middle of the confirm's action button ("Restart", "Suspend") on a
/// 1280×800 output at scale 1: the capsule's right end 24 px in, the button
/// 4 px inside it and about 84 px wide.
pub const CONFIRM_ACTION: (u32, u32) = (1280 - 24 - 46, 800 - 24 - 20);

/// The bottom-right quarter of a screenshot: where the row is.
pub fn corner(png: &[u8], size: (u32, u32)) -> Vec<u8> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().expect("a screenshot");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    let bpp = info.line_size / info.width as usize;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut out = Vec::new();
    for row in h * 3 / 4..h.min(info.height as usize) {
        let start = row * info.line_size + w / 2 * bpp;
        out.extend_from_slice(
            &pixels[start..row * info.line_size + w.min(info.width as usize) * bpp],
        );
    }
    out
}

/// The corner of the 1280×800 test output as it is now.
pub fn now(desk: &Desk) -> Vec<u8> {
    corner(&desk.settled(1), (1280, 800))
}

/// What the screen said on stderr about its confirm, oldest first: each
/// `confirm "Suspend now?" open, focus on Cancel` (or on the action) and
/// `confirm closed`, as drawn.
pub fn told(desk: &Desk) -> Vec<String> {
    desk.greeter
        .log()
        .lines()
        .filter_map(|line| line.strip_prefix("scootgreet: power: "))
        .filter(|line| line.starts_with("confirm "))
        .map(str::to_owned)
        .collect()
}

/// The line the screen says when `question`'s confirm is drawn with focus
/// on `focus` ("Cancel", or the action's label).
pub fn open_on(question: &str, focus: &str) -> String {
    format!("confirm \"{question}\" open, focus on {focus}")
}

pub const CLOSED: &str = "confirm closed";

/// Waits until the last thing the screen said about its confirm is
/// `want`.
#[track_caller]
pub fn wait_told(desk: &Desk, want: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        desk.idle();
        let said = told(desk);
        if said.last().map(String::as_str) == Some(want) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "waited for {want:?}; said {said:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
