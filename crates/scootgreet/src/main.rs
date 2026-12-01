//! `scootgreet`: a greeter for greetd.
//!
//! Today it holds the greetd client (the frame codec, the answer frame, the
//! conversation with its cancel discipline) and `scootgreet login`, the
//! headless login for agents and VM tests. The graphical greeter and its
//! supervisor build on the same client. The design is
//! `dev/design/scootgreet.md`.
//!
//! No `unsafe` here, and nothing links past what `std` links.

#![forbid(unsafe_code)]

// greetd, PAM and `PR_SET_DUMPABLE` are Linux's: the macOS CI job leaves
// this crate out, and this says why if a build there tries.
#[cfg(not(target_os = "linux"))]
compile_error!("scootgreet is Linux-only: it is a greetd greeter");

mod answers;
mod cli;
mod greetd;
mod login;
mod session;

use scoot_rt::print::{print, warn};

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    std::process::exit(run(&argv));
}

fn run(argv: &[String]) -> i32 {
    match cli::parse(argv) {
        Ok(cli::Command::Help) => exit_status(print(cli::HELP)),
        Ok(cli::Command::Version) => exit_status(print(concat!(
            "scootgreet ",
            env!("CARGO_PKG_VERSION"),
            "\n"
        ))),
        Ok(cli::Command::Login(args)) => {
            login::run(&args, &login::Env::from_process(), &mut std::io::stderr())
        }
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
