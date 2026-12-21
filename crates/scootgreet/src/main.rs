//! `scootgreet`: a greeter for greetd.
//!
//! It holds the greetd client (the frame codec, the answer frame, the
//! conversation with its cancel discipline), `scootgreet greet`, the login
//! screen, `scootgreet session`, which runs that screen under cage and
//! watches it, and `scootgreet login`, the headless login for agents and VM
//! tests. The design is
//! `https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a`.
//!
//! One `unsafe` function (`fd::adopt_raw`, which takes ownership of the
//! descriptor `--answers-fd` or the supervisor names), and nothing links past
//! what `std` links and libxkbcommon, which reads the keyboard.

#![deny(unsafe_code)]

// greetd, PAM and `PR_SET_DUMPABLE` are Linux's: a build for any other
// target stops here and says why.
#[cfg(not(target_os = "linux"))]
compile_error!("scootgreet is Linux-only: it is a greetd greeter");

mod answers;
mod cli;
mod fd;
mod greetd;
mod login;
mod protect;
mod say;
mod screen;
mod session;
mod sessions;
mod state;
mod supervisor;
mod users;

use scoot_rt::print::{print, warn};

fn main() {
    std::process::exit(run(std::env::args_os().collect()));
}

fn run(argv: Vec<std::ffi::OsString>) -> i32 {
    match cli::parse_os(argv) {
        Ok(cli::Command::Help) => exit_status(print(cli::HELP)),
        Ok(cli::Command::Version) => exit_status(print(concat!(
            "scootgreet ",
            env!("CARGO_PKG_VERSION"),
            "\n"
        ))),
        Ok(cli::Command::Login(args)) => {
            login::run(&args, &login::Env::from_process(), &mut std::io::stderr())
        }
        Ok(cli::Command::Session(args)) => {
            supervisor::run(&args, &login::Env::from_process(), &mut std::io::stderr())
        }
        Ok(cli::Command::Greet(args)) => screen::run(&args, &login::Env::from_process()),
        Ok(cli::Command::CageStage(args)) => supervisor::stage::run(&args),
        Ok(cli::Command::ReaderStage(args)) => screen::reader::run(&args),
        Err(error) => {
            warn(format_args!("scootgreet: {error}"));
            2
        }
    }
}

fn exit_status(printed: std::io::Result<()>) -> i32 {
    match printed {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
