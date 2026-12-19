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
    desk.settled(1);
}

/// Long enough for the confirm's guard (400 ms) to pass.
pub const PAST_GUARD: Duration = Duration::from_millis(600);

/// Long enough after the last key for any call it made to reach the
/// stand-in.
pub fn quiet(desk: &Desk) {
    desk.settled(1);
    std::thread::sleep(Duration::from_millis(300));
}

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
