//! The Rust half of bench/lock/greet.sh. Copied into a copy of the repository as
//! crates/scootgreet/src/probe.rs, with `pub mod` for choice and config in
//! screen.rs, `mod probe;` in main.rs and, first in
//! `run`: `if argv.get(1).is_some_and(|a| a == "probe") { return probe::run(&argv[2..]); }`
use crate::greetd::frame::{self, ErrorType, MessageKind, Response};
use crate::greetd::lockout::is_lockout_message;
use crate::screen::{choice, config};
use crate::state::State;
use crate::users::{self, passwd};
use std::fmt::Write as _;
use std::path::Path;

fn hex(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn chunks(path: &str) -> Vec<Vec<u8>> {
    let all = std::fs::read(path).unwrap();
    let mut rest = &all[..];
    let mut out = Vec::new();
    while rest.len() >= 4 {
        let n = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
        out.push(rest[4..4 + n].to_vec());
        rest = &rest[4 + n..];
    }
    out
}

fn memory(state: &State) -> String {
    let habits: Vec<String> = state.sessions().map(|(who, id)| format!("{who}={id}")).collect();
    format!("{}|{}|{}", state.last_user().unwrap_or(""), state.last_session().unwrap_or(""), habits.join(","))
}

fn plan(users: &[users::Account], listing: &crate::sessions::Listing, state: &State, config: &config::Config, out: &mut String) {
    let nobody = State::default();
    let (shown, wanted) = if config.user_list {
        (state, config.session.as_deref())
    } else {
        let last = state.last_session().filter(|id| listing.get(id).is_some());
        (&nobody, last.or(config.session.as_deref()))
    };
    let (plan, notes) = choice::plan(if config.user_list { users } else { &[] }, listing, shown, wanted, config.fallback_session.as_deref());
    match plan {
        choice::Plan::Closed(why) => writeln!(out, "closed {why}"),
        choice::Plan::Ready { launch, picked } => {
            for who in ["ann", "bob", "eve"] {
                let c = launch.for_user(who);
                let _ = writeln!(out, "{who}: {} {}", c.id.as_deref().unwrap_or("-"), c.cmd.join(" "));
            }
            writeln!(out, "first {}", picked.map_or("-".to_owned(), |i| i.to_string()))
        }
    }
    .unwrap();
    writeln!(out, "setting {}", notes.setting.unwrap_or_default()).unwrap();
    for n in notes.log {
        writeln!(out, "note {n}").unwrap();
    }
}

pub fn run(args: &[std::ffi::OsString]) -> i32 {
    let kind = args[0].to_str().unwrap();
    let path = args[1].to_str().unwrap();
    let mut out = String::new();
    if kind == "lists" {
        let root = Path::new(path);
        let (accounts, mut notes) = users::read(&users::Paths::under(root));
        for a in &accounts {
            writeln!(out, "person {} {} {} {}", a.login, a.uid, a.name, a.shell).unwrap();
        }
        let listing = crate::sessions::list(&crate::sessions::Env {
            data_dirs: Some(format!("{path}/a:{path}/b:{path}/none").into()),
            ..crate::sessions::Env::from_process()
        });
        for s in &listing.sessions {
            writeln!(out, "session {} {} {} {}", s.id, s.name, s.cmd.join(" "), s.env.join(" ")).unwrap();
        }
        notes.extend(listing.notes.iter().cloned());
        let (state, note) = crate::state::load(&root.join("state"));
        notes.extend(note);
        writeln!(out, "memory {}", memory(&state)).unwrap();
        let (config, mut wrong) = config::load(&root.join("greet.toml"));
        writeln!(
            out,
            "settings {}|{}|{}|{:.0}|{}|{}|{}|{}",
            config.output.as_deref().unwrap_or(""),
            config.session.as_deref().unwrap_or(""),
            config.fallback_session.as_deref().unwrap_or(""),
            f64::from(config.text_scale) * 1000.0,
            config.wallpaper.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
            config.user_list,
            config.screen_reader.command.join(" "),
            config.screen_reader.start
        )
        .unwrap();
        wrong.sort();
        notes.extend(wrong.into_iter().map(|w| if w.starts_with("greet.toml is not TOML") { "greet.toml is not TOML".to_owned() } else { w }));
        for n in notes {
            writeln!(out, "note {n}").unwrap();
        }
        plan(&accounts, &listing, &state, &config, &mut out);
    } else {
        for d in chunks(path) {
            match kind {
                "frame" => match frame::decode_response(&d) {
                    Ok(Response::Success) => writeln!(out, "success"),
                    Ok(Response::Error { error_type: ErrorType::AuthError, .. }) => writeln!(out, "refused"),
                    Ok(Response::Error { description, .. }) => writeln!(out, "broken {}", hex(&description)),
                    Ok(Response::AuthMessage { auth_message_type: k, auth_message: t }) => match k {
                        MessageKind::Visible => writeln!(out, "ask true {}", hex(&t)),
                        MessageKind::Secret => writeln!(out, "ask false {}", hex(&t)),
                        MessageKind::Info => writeln!(out, "tell false {}", hex(&t)),
                        MessageKind::Error => writeln!(out, "tell true {}", hex(&t)),
                        MessageKind::Unknown => writeln!(out, "strange"),
                    },
                    Err(_) => writeln!(out, "garbled"),
                },
                "passwd" => {
                    for a in passwd::accounts(&d, passwd::UidRange { min: 5, max: 70_000 }) {
                        write!(out, "{} {} {} {};", hex(&a.login), a.uid, hex(&a.name), hex(&a.shell)).unwrap();
                    }
                    writeln!(out)
                }
                "defs" => {
                    let (r, note) = passwd::uid_range(&d);
                    writeln!(out, "{} {} {}", r.min, r.max, note.unwrap_or_default())
                }
                "state" => {
                    let (mut s, note) = State::parse(&d);
                    let a = s.remember("ann", Some("x"), true);
                    let b = s.remember("bob", None, false);
                    let c = s.remember_session(Some("y"));
                    writeln!(out, "{} {a} {b} {c} {}", note.unwrap_or_default(), hex(&s.encode()))
                }
                _ => {
                    let text = String::from_utf8_lossy(&d).into_owned();
                    writeln!(out, "{} {}", is_lockout_message(&text), hex(&crate::login::clean(&text).to_string()))
                }
            }
            .unwrap();
        }
    }
    let _ = scoot_rt::print::print(&out);
    0
}
