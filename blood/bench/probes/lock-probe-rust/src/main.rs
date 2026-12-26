//! The Rust locker as it is, but asked of a pretended checker with the same
//! made-up passwords as `blood/bench/probes/lock-probe`. PAM is never called.

use std::thread::sleep;
use std::time::Duration;

use scootlock::auth::{Authenticator, Note, NoteKind, Rejection, Verdict};
use scootlock::cli::{self, Command};

struct Pretended;

fn refused(wrong_password: bool, message: &str) -> Verdict {
    Verdict::Rejected(Rejection { wrong_password, message: message.to_owned() })
}

impl Authenticator for Pretended {
    fn check(&mut self, secret: &[u8], note: &mut dyn FnMut(Note)) -> Verdict {
        match secret {
            b"right" => Verdict::Accepted,
            b"slowly" => {
                sleep(Duration::from_millis(1200));
                Verdict::Accepted
            }
            b"expired" => refused(false, "Password expired: change it from another session"),
            b"noted" => {
                note(Note { kind: NoteKind::Info, text: "Place your finger on the reader".to_owned() });
                sleep(Duration::from_millis(1200));
                refused(true, "")
            }
            _ => {
                sleep(Duration::from_millis(50));
                refused(true, "")
            }
        }
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some(scootlock::reader::STAGE) {
        std::process::exit(scootlock::reader::stage());
    }
    // For blood/bench/pretended.sh: `Pretended` is all that is ever asked.
    if argv == ["--pretended"] {
        println!("pretended checker");
        return;
    }
    let code = match cli::parse(&argv) {
        Ok(Command::Lock { font, ready_fd, output }) => scootlock::run_with(
            &scootlock::Options { font, ready_fd, output, ..Default::default() },
            |_user| Pretended,
        ),
        Ok(_) => 0,
        Err(error) => {
            eprintln!("scootlock: {error}");
            2
        }
    };
    std::process::exit(code);
}
