//! `scootlock`: the command line over the library. The authenticator is
//! always PAM ([`scootlock::run`]); nothing here can choose another.

#![forbid(unsafe_code)]

use scoot_rt::print::{print, warn};
use scootlock::cli::{self, Command};
use scootlock::{Options, exit};

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // The screen reader's stage, which the locker starts on Super+Alt+S
    // (`scootlock::reader`): never listed in the help.
    if argv.first().map(String::as_str) == Some(scootlock::reader::STAGE) {
        std::process::exit(scootlock::reader::stage());
    }
    let code = match cli::parse(&argv) {
        Ok(Command::Help) => match print(cli::HELP) {
            Ok(()) => 0,
            Err(_) => exit::NOT_LOCKED,
        },
        Ok(Command::Version) => match print(&format!("scootlock {}\n", scoot_version::VERSION)) {
            Ok(()) => 0,
            Err(_) => exit::NOT_LOCKED,
        },
        Ok(Command::Lock {
            font,
            ready_fd,
            output,
        }) => scootlock::run(&Options {
            font,
            ready_fd,
            output,
            icons: None,
            idle_clear: None,
            reader_exe: None,
        }),
        Err(error) => {
            warn(format_args!("scootlock: {error}"));
            exit::USAGE
        }
    };
    std::process::exit(code);
}
