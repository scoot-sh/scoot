//! `scoot look` parsing tests: verbs, flags anywhere, and refusals.

use std::path::PathBuf;

use scoot_look::Origin;

use super::{Command, ImageBase, Look, NewSource, cycle, parse_look};
use crate::cli::Error;
use scoot_look::schema::Polarity;

fn parse(args: &[&str]) -> Result<super::Look, Error> {
    parse_look(args.iter().map(|arg| (*arg).to_owned()))
}

fn command(args: &[&str]) -> Result<Command, Error> {
    parse(args).map(|look| look.command)
}

#[test]
fn verbs_parse_bare() {
    assert_eq!(command(&["list"]), Ok(Command::List { names: false }));
    assert_eq!(
        command(&["list", "--names"]),
        Ok(Command::List { names: true })
    );
    assert_eq!(command(&["current"]), Ok(Command::Current));
    assert_eq!(
        command(&["show", "moonrise"]),
        Ok(Command::Show {
            name: "moonrise".to_owned()
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--no-toolkit"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: true,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: false,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--from-compositor"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: true,
            for_secs: None,
            keep: false,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    assert_eq!(command(&["toolkit"]), Ok(Command::Toolkit { action: None }));
    assert_eq!(
        command(&["toolkit", "off"]),
        Ok(Command::Toolkit {
            action: Some(false)
        })
    );
    assert_eq!(
        command(&["toolkit", "on"]),
        Ok(Command::Toolkit { action: Some(true) })
    );
    assert_eq!(command(&["pick"]), Ok(Command::Pick));
    assert_eq!(
        command(&["pick", "extra"]),
        Err(Error::Unknown("extra".to_owned()))
    );
    assert_eq!(command(&["sync"]), Ok(Command::Sync { no_toolkit: false }));
    assert_eq!(
        command(&["sync", "--no-toolkit"]),
        Ok(Command::Sync { no_toolkit: true })
    );
}

#[test]
fn sync_takes_no_name() {
    assert_eq!(
        command(&["sync", "moonrise"]),
        Err(Error::Unknown("moonrise".to_owned()))
    );
}

#[test]
fn validate_and_build_take_a_target_and_an_origin() {
    assert_eq!(
        command(&["validate", "looks/moonrise"]),
        Ok(Command::Validate {
            target: "looks/moonrise".to_owned(),
            origin: Origin::User,
            trust: false,
        })
    );
    assert_eq!(
        command(&["validate", "moonrise", "--origin", "shipped"]),
        Ok(Command::Validate {
            target: "moonrise".to_owned(),
            origin: Origin::Shipped,
            trust: false,
        })
    );
    assert_eq!(
        command(&["build", "looks/moonrise", "--out", "/tmp/out"]),
        Ok(Command::Build {
            target: "looks/moonrise".to_owned(),
            out: PathBuf::from("/tmp/out"),
            origin: Origin::User,
            trust: false,
        })
    );
    assert_eq!(
        command(&["build", "moonrise", "--out=/tmp/out"]),
        Ok(Command::Build {
            target: "moonrise".to_owned(),
            out: PathBuf::from("/tmp/out"),
            origin: Origin::User,
            trust: false,
        })
    );
    assert_eq!(
        parse(&["build", "moonrise"]),
        Err(Error::Missing("a directory after --out"))
    );
}

#[test]
fn json_state_and_socket_ride_anywhere() {
    let look =
        parse(&["--json", "list", "--state", "/s", "--socket=/sock"]).expect("flags anywhere");
    assert!(look.json);
    assert_eq!(look.state, Some(PathBuf::from("/s")));
    assert_eq!(look.socket, Some(PathBuf::from("/sock")));
    let look = parse(&["apply", "moonrise", "--json"]).expect("a trailing flag");
    assert!(look.json);
    assert_eq!(
        look.command,
        Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: false,
            only_if_generation: None,
            wallpaper: None,
        }
    );
}

#[test]
fn cycle_verbs_parse_bare() {
    use super::CycleStep;
    assert_eq!(
        command(&["next"]),
        Ok(Command::Cycle {
            step: CycleStep::Next
        })
    );
    assert_eq!(
        command(&["prev"]),
        Ok(Command::Cycle {
            step: CycleStep::Prev
        })
    );
    assert_eq!(
        command(&["random"]),
        Ok(Command::Cycle {
            step: CycleStep::Random
        })
    );
    assert_eq!(
        command(&["next", "extra"]),
        Err(Error::Unknown("extra".to_owned()))
    );
}

#[test]
fn apply_for_and_keep_parse() {
    assert_eq!(
        command(&["apply", "moonrise", "--for", "20"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: Some(20),
            keep: false,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--for=20"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: Some(20),
            keep: false,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["apply", "--keep"]),
        Ok(Command::Apply {
            name: None,
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: true,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--keep"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: true,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    // A preview that is kept needs no timer.
    assert!(command(&["apply", "moonrise", "--for", "20", "--keep"]).is_err());
    // Zero seconds would revert before the swap lands.
    assert_eq!(
        command(&["apply", "moonrise", "--for", "0"]),
        Err(Error::Invalid {
            what: "--for (preview seconds, 1 or more)",
            value: "0".to_owned(),
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--for", "soon"]),
        Err(Error::Invalid {
            what: "--for (preview seconds, 1 or more)",
            value: "soon".to_owned(),
        })
    );
    assert_eq!(
        command(&["apply", "--for", "20"]),
        Err(Error::Missing("a look name"))
    );
}

#[test]
fn apply_only_if_generation_parses() {
    // The compositor's timed-preview revert passes the generation its
    // preview wrote; a newer choice refuses as superseded, never undone.
    assert_eq!(
        command(&["apply", "moonrise", "--only-if-generation", "7"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: false,
            only_if_generation: Some(7),
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--only-if-generation=7"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: false,
            only_if_generation: Some(7),
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--only-if-generation"]),
        Err(Error::Missing("a generation after --only-if-generation"))
    );
    assert_eq!(
        command(&["apply", "moonrise", "--only-if-generation", "soon"]),
        Err(Error::Invalid {
            what: "--only-if-generation",
            value: "soon".to_owned(),
        })
    );
}

#[test]
fn unknown_verbs_teach_and_bad_names_refuse() {
    assert_eq!(
        command(&["lis"]),
        Err(Error::Hinted {
            kind: "look command",
            what: "lis".to_owned(),
            suggestion: "list".to_owned(),
            topic: "scoot look --help",
        })
    );
    assert_eq!(
        command(&["show", "../evil"]),
        Err(Error::Invalid {
            what: "look name",
            value: "../evil".to_owned(),
        })
    );
    assert_eq!(
        command(&["apply", "LOUD"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
    assert_eq!(command(&["show"]), Err(Error::Missing("a look name")));
    assert_eq!(command(&["apply"]), Err(Error::Missing("a look name")));
    assert_eq!(command(&[]), Err(Error::Missing("a look command")));
    assert_eq!(
        command(&["toolkit", "maybe"]),
        Err(Error::Invalid {
            what: "toolkit action",
            value: "maybe".to_owned(),
        })
    );
    assert_eq!(
        command(&["validate", "moonrise", "--origin", "nix"]),
        Err(Error::Invalid {
            what: "--origin",
            value: "nix".to_owned(),
        })
    );
    // Slashless non-names refuse at parse, like `show` and `apply`.
    assert_eq!(
        command(&["validate", "LOUD"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
    assert_eq!(
        command(&["build", "../evil", "--out", "/tmp/out"]),
        Ok(Command::Build {
            target: "../evil".to_owned(),
            out: PathBuf::from("/tmp/out"),
            origin: Origin::User,
            trust: false,
        })
    );
    assert_eq!(
        command(&["list", "extra"]),
        Err(Error::Unknown("extra".to_owned()))
    );
}

#[test]
fn the_usage_names_every_verb() {
    let text = super::usage();
    for verb in super::COMMANDS {
        assert!(text.contains(verb), "--help hides `{verb}`");
    }
    for flag in [
        "--json",
        "--state",
        "--socket",
        "--no-toolkit",
        "--for",
        "--keep",
        "--out",
        "--origin",
        "--names",
        "--trust",
        "--no-helix",
        "--no-btop",
        "--from-compositor",
        "--only-if-generation",
        "--capture",
        "--width",
        "--height",
        "--timeout",
        "--from",
    ] {
        assert!(text.contains(flag), "--help hides `{flag}`");
    }
    // The hidden revert child stays out of the help and the command
    // list: it is spawned, never typed.
    assert!(
        !text.contains("_preview-revert"),
        "--help leaks the hidden revert child"
    );
}

#[test]
fn apply_trust_and_editor_opt_outs_parse() {
    assert_eq!(
        command(&["apply", "moonrise", "--trust"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: true,
            no_helix: false,
            no_btop: false,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: false,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["apply", "moonrise", "--no-helix", "--no-btop"]),
        Ok(Command::Apply {
            name: Some("moonrise".to_owned()),
            no_toolkit: false,
            trust: false,
            no_helix: true,
            no_btop: true,
            no_leaves: false,
            from_compositor: false,
            for_secs: None,
            keep: false,
            only_if_generation: None,
            wallpaper: None,
        })
    );
    assert_eq!(
        command(&["validate", "looks/moonrise", "--trust"]),
        Ok(Command::Validate {
            target: "looks/moonrise".to_owned(),
            origin: Origin::User,
            trust: true,
        })
    );
    assert_eq!(
        command(&[
            "build",
            "looks/moonrise",
            "--out",
            "/tmp/out",
            "--origin",
            "installed",
            "--trust"
        ]),
        Ok(Command::Build {
            target: "looks/moonrise".to_owned(),
            out: PathBuf::from("/tmp/out"),
            origin: Origin::Installed,
            trust: true,
        })
    );
}

#[test]
fn new_takes_a_name_and_a_base() {
    let base = |name: &str| Command::New {
        name: "my-look".to_owned(),
        source: NewSource::Base(name.to_owned()),
    };
    assert_eq!(
        command(&["new", "my-look", "--from", "moonrise"]),
        Ok(base("moonrise"))
    );
    assert_eq!(
        command(&["new", "my-look", "--from=moonrise"]),
        Ok(base("moonrise"))
    );
    assert_eq!(
        command(&["new", "my-look"]),
        Err(Error::Missing(
            "a base look after --from, or an image after --from-image"
        ))
    );
    assert_eq!(
        command(&["new", "my-look", "--from"]),
        Err(Error::Missing("a base look after --from"))
    );
    assert_eq!(
        command(&["new", "--from", "moonrise"]),
        Err(Error::Missing("a look name"))
    );
    assert_eq!(
        command(&["new", "LOUD", "--from", "moonrise"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
    assert_eq!(
        command(&["new", "my-look", "--from", "LOUD"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
}

#[test]
fn new_takes_an_image_and_a_polarity() {
    let image = |path: &str, polarity| Command::New {
        name: "mine".to_owned(),
        source: NewSource::Image {
            path: PathBuf::from(path),
            polarity,
            base: ImageBase::Default,
        },
    };
    assert_eq!(
        command(&["new", "mine", "--from-image", "wall.jpg"]),
        Ok(image("wall.jpg", None))
    );
    assert_eq!(
        command(&["new", "--from-image=wall.jpg", "mine", "--light"]),
        Ok(image("wall.jpg", Some(Polarity::Light)))
    );
    assert_eq!(
        command(&["new", "mine", "--dark", "--from-image", "~/w.png"]),
        Ok(image("~/w.png", Some(Polarity::Dark)))
    );
    assert_eq!(
        command(&["new", "mine", "--from-image"]),
        Err(Error::Missing("an image after --from-image"))
    );
    assert_eq!(
        command(&["new", "mine", "--from-image="]),
        Err(Error::Missing("an image after --from-image"))
    );
    assert_eq!(
        command(&["new", "mine", "--from-image", "a.png", "--dark", "--light"]),
        Err(Error::Unknown("--light".to_owned()))
    );
    assert_eq!(
        command(&[
            "new",
            "mine",
            "--from-image",
            "a.png",
            "--from-image",
            "b.png"
        ]),
        Err(Error::Unknown("--from-image".to_owned()))
    );
    assert_eq!(
        command(&["new", "mine", "--from", "moonrise", "--from-image", "a.png"]),
        Err(Error::Invalid {
            what: "source (give --from or --from-image, not both)",
            value: "a.png".to_owned(),
        })
    );
    assert_eq!(
        command(&["new", "mine", "--from", "moonrise", "--dark"]),
        Err(Error::Invalid {
            what: "flag (--dark and --light go with --from-image)",
            value: "--dark".to_owned(),
        })
    );
    assert_eq!(
        command(&["new", "mine", "--dark"]),
        Err(Error::Missing(
            "a base look after --from, or an image after --from-image"
        ))
    );
    assert_eq!(
        command(&["new", "mine", "--from-image", "a.png", "--base", "moonrise"]),
        Ok(Command::New {
            name: "mine".to_owned(),
            source: NewSource::Image {
                path: PathBuf::from("a.png"),
                polarity: None,
                base: ImageBase::Named("moonrise".to_owned()),
            },
        })
    );
    assert_eq!(
        command(&[
            "new",
            "mine",
            "--base=afterglow",
            "--from-image=a.png",
            "--light"
        ]),
        Ok(Command::New {
            name: "mine".to_owned(),
            source: NewSource::Image {
                path: PathBuf::from("a.png"),
                polarity: Some(Polarity::Light),
                base: ImageBase::Named("afterglow".to_owned()),
            },
        })
    );
    assert_eq!(
        command(&["new", "mine", "--from-image", "a.png", "--base", "LOUD"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
    assert_eq!(
        command(&["new", "mine", "--from-image", "a.png", "--base"]),
        Err(Error::Missing("a base look after --base"))
    );
    assert_eq!(
        command(&["new", "mine", "--from", "linen", "--base", "afterglow"]),
        Err(Error::Invalid {
            what: "flag (--base and --no-base go with --from-image; --from already names the base)",
            value: "--base".to_owned(),
        })
    );
    assert_eq!(
        command(&["new", "mine", "--from", "afterglow", "--no-base"]),
        Err(Error::Invalid {
            what: "flag (--base and --no-base go with --from-image; --from already names the base)",
            value: "--no-base".to_owned(),
        })
    );
    assert_eq!(
        command(&["new", "mine", "--from-image", "a.png", "--no-base"]),
        Ok(Command::New {
            name: "mine".to_owned(),
            source: NewSource::Image {
                path: PathBuf::from("a.png"),
                polarity: None,
                base: ImageBase::None,
            },
        })
    );
    assert_eq!(
        command(&[
            "new",
            "mine",
            "--from-image",
            "a.png",
            "--base",
            "afterglow",
            "--no-base"
        ]),
        Err(Error::Invalid {
            what: "flag (give --base LOOK or --no-base, not both)",
            value: "--no-base".to_owned(),
        })
    );
    assert_eq!(
        command(&[
            "new",
            "mine",
            "--from-image",
            "a.png",
            "--no-base",
            "--no-base"
        ]),
        Err(Error::Unknown("--no-base".to_owned()))
    );
}

#[test]
fn watch_takes_a_directory() {
    assert_eq!(
        command(&["watch", "user-looks/mine"]),
        Ok(Command::Watch {
            dir: PathBuf::from("user-looks/mine"),
            no_toolkit: false,
            origin: Origin::User,
        })
    );
    assert_eq!(
        command(&[
            "watch",
            "user-looks/mine",
            "--no-toolkit",
            "--origin",
            "shipped"
        ]),
        Ok(Command::Watch {
            dir: PathBuf::from("user-looks/mine"),
            no_toolkit: true,
            origin: Origin::Shipped,
        })
    );
    assert_eq!(command(&["watch"]), Err(Error::Missing("a look directory")));
    assert_eq!(
        command(&["watch", "user-looks/mine", "--origin", "nix"]),
        Err(Error::Invalid {
            what: "--origin",
            value: "nix".to_owned(),
        })
    );
}

#[test]
fn preview_shows_or_captures() {
    assert_eq!(
        command(&["preview"]),
        Ok(Command::Preview {
            target: None,
            capture: false,
            out: None,
            width: 1600,
            height: 1000,
            timeout_secs: 60,
            origin: Origin::User,
        })
    );
    assert_eq!(
        command(&[
            "preview",
            "moonrise",
            "--capture",
            "--width",
            "800",
            "--height=600",
            "--timeout",
            "30"
        ]),
        Ok(Command::Preview {
            target: Some("moonrise".to_owned()),
            capture: true,
            out: None,
            width: 800,
            height: 600,
            timeout_secs: 30,
            origin: Origin::User,
        })
    );
    assert_eq!(
        command(&["preview", "./mine", "--capture", "--out", "/tmp/shot.png"]),
        Ok(Command::Preview {
            target: Some("./mine".to_owned()),
            capture: true,
            out: Some(PathBuf::from("/tmp/shot.png")),
            width: 1600,
            height: 1000,
            timeout_secs: 60,
            origin: Origin::User,
        })
    );
    assert_eq!(
        command(&["preview", "LOUD"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
    assert_eq!(
        command(&["preview", "moonrise", "--width", "0"]),
        Err(Error::Invalid {
            what: "--width (pixels, 1-65535)",
            value: "0".to_owned(),
        })
    );
    assert_eq!(
        command(&["preview", "moonrise", "--timeout", "0"]),
        Err(Error::Invalid {
            what: "--timeout (seconds, 1 or more)",
            value: "0".to_owned(),
        })
    );
}

#[test]
fn target_add_takes_a_path_and_trust() {
    assert_eq!(
        command(&["target", "add", "./pack"]),
        Ok(Command::TargetAdd {
            path: PathBuf::from("./pack"),
            trust: false,
        })
    );
    assert_eq!(
        command(&["target", "add", "./pack", "--trust"]),
        Ok(Command::TargetAdd {
            path: PathBuf::from("./pack"),
            trust: true,
        })
    );
    assert_eq!(
        command(&["target", "add"]),
        Err(Error::Missing("a target directory or pack directory"))
    );
    assert_eq!(
        command(&["target"]),
        Err(Error::Missing("a target action (add)"))
    );
    assert!(command(&["target", "remove", "x"]).is_err());
    assert!(command(&["target", "add", "--bogus"]).is_err());
    assert!(command(&["target", "add", "a", "b"]).is_err());
}

#[test]
fn install_takes_a_git_url_as_the_same_positional() {
    assert_eq!(
        command(&["install", "https://example.com/a/look.git", "--trust"]),
        Ok(Command::Install {
            path: PathBuf::from("https://example.com/a/look.git"),
            trust: true,
        })
    );
    // A leading `-` is still a flag error, URL-shaped or not.
    assert!(command(&["install", "--upload-pack=x"]).is_err());
}

#[test]
fn install_takes_a_path_and_trust() {
    assert_eq!(
        command(&["install", "./handed-over"]),
        Ok(Command::Install {
            path: PathBuf::from("./handed-over"),
            trust: false,
        })
    );
    assert_eq!(
        command(&["install", "handed-over.tar", "--trust"]),
        Ok(Command::Install {
            path: PathBuf::from("handed-over.tar"),
            trust: true,
        })
    );
    assert_eq!(
        command(&["install"]),
        Err(Error::Missing("a look directory, tarball or git URL"))
    );
    assert_eq!(
        command(&["install", "a", "b"]),
        Err(Error::Unknown("b".to_owned()))
    );
}

#[test]
fn export_takes_a_name_and_an_out() {
    assert_eq!(
        command(&["export", "moonrise"]),
        Ok(Command::Export {
            name: "moonrise".to_owned(),
            out: None,
        })
    );
    assert_eq!(
        command(&["export", "moonrise", "--out", "/tmp/moonrise.tar"]),
        Ok(Command::Export {
            name: "moonrise".to_owned(),
            out: Some(PathBuf::from("/tmp/moonrise.tar")),
        })
    );
    assert_eq!(
        command(&["export", "moonrise", "--out=/tmp/moonrise.tar"]),
        Ok(Command::Export {
            name: "moonrise".to_owned(),
            out: Some(PathBuf::from("/tmp/moonrise.tar")),
        })
    );
    assert_eq!(command(&["export"]), Err(Error::Missing("a look name")));
    assert_eq!(
        command(&["export", "LOUD"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
}

#[test]
fn save_takes_a_name() {
    assert_eq!(
        command(&["save", "my-tweak"]),
        Ok(Command::Save {
            name: "my-tweak".to_owned(),
        })
    );
    assert_eq!(command(&["save"]), Err(Error::Missing("a look name")));
    assert_eq!(
        command(&["save", "LOUD"]),
        Err(Error::Invalid {
            what: "look name",
            value: "LOUD".to_owned(),
        })
    );
}

#[test]
fn wiring_takes_no_positionals() {
    assert_eq!(command(&["wiring"]), Ok(Command::Wiring));
    assert_eq!(
        command(&["wiring", "moonrise"]),
        Err(Error::Unknown("moonrise".to_owned()))
    );
}

#[test]
fn flag_shaped_names_refuse_as_usage_errors() {
    // There are no per-command help pages: a trailing `--help` is a
    // usage error (exit 2) pointing at the one page, never a look
    // lookup (exit 1).
    for (args, word) in [
        (&["show", "--help"] as &[&str], "--help"),
        (&["apply", "--help"], "--help"),
        (&["save", "--help"], "--help"),
        (&["export", "--help"], "--help"),
        (&["new", "--help", "--from", "moonrise"], "--help"),
        (&["new", "mine", "--from", "--help"], "--help"),
        (&["watch", "--help"], "--help"),
        (&["install", "--help"], "--help"),
        (&["validate", "--bogus"], "--bogus"),
        (&["build", "--bogus", "--out", "/tmp/out"], "--bogus"),
        (&["preview", "--help"], "--help"),
    ] {
        assert_eq!(
            command(args),
            Err(Error::Unknown(word.to_owned())),
            "{args:?}"
        );
    }
    // Real paths starting with `-` still spell with `./` in front.
    assert_eq!(
        command(&["install", "./-handed-over"]),
        Ok(Command::Install {
            path: PathBuf::from("./-handed-over"),
            trust: false,
        })
    );
}

#[test]
fn truncate_never_cuts_inside_a_multibyte_character() {
    // 399 ASCII bytes, then a 3-byte character straddling byte 400.
    let text = format!("{}文tail", "a".repeat(399));
    let cut = super::truncate(&text, 400);
    assert_eq!(cut, format!("{}…", "a".repeat(399)));
    // Short text and an exact fit pass through untouched.
    assert_eq!(super::truncate("abc", 3), "abc");
}

#[test]
fn a_degraded_body_over_the_cap_is_cut_on_a_boundary() {
    let notes = vec![format!("{}文{}", "a".repeat(399), "b".repeat(50))];
    let body = super::notify::degraded_body(&[], &notes);
    assert!(body.ends_with('…'));
    assert!(body.len() <= 400 + '…'.len_utf8());
}

#[test]
fn auto_parses_as_a_verb_and_the_fire_verb_is_hidden() {
    use super::auto::Action;
    assert_eq!(
        command(&["auto"]),
        Ok(Command::Auto {
            action: Action::Status
        })
    );
    assert_eq!(
        command(&["auto", "--off", "--json"]),
        Ok(Command::Auto {
            action: Action::Off
        })
    );
    assert!(matches!(
        command(&[
            "auto",
            "--light",
            "dawn",
            "--dark",
            "moonrise",
            "--schedule",
            "07:00/19:00"
        ]),
        Ok(Command::Auto {
            action: Action::On(_)
        })
    ));
    assert!(matches!(
        command(&[
            "--state",
            "/tmp/s",
            "_auto-fire",
            "--light",
            "dawn",
            "--dark",
            "moonrise",
            "--schedule",
            "07:00/19:00"
        ]),
        Ok(Command::Auto {
            action: Action::Fire(_)
        })
    ));
    assert!(matches!(
        command(&[
            "auto",
            "--light",
            "dawn",
            "--dark",
            "moonrise",
            "--follow-portal"
        ]),
        Ok(Command::Auto {
            action: Action::On(_)
        })
    ));
    // Not offered as a guess for a typo, like `_preview-revert`.
    assert!(!super::COMMANDS.contains(&"_auto-fire"));
    assert!(super::COMMANDS.contains(&"auto"));
    assert!(super::usage().contains("look auto "));
}

#[test]
fn apply_takes_a_wallpaper_look_or_own() {
    let parsed = |words: &[&str]| parse_look(words.iter().map(|w| (*w).to_owned()));
    for (words, want) in [
        (
            &["apply", "linen", "--wallpaper", "afterglow"][..],
            Some("afterglow"),
        ),
        (&["apply", "--wallpaper=own", "linen"][..], Some("own")),
        (&["apply", "linen"][..], None),
    ] {
        match parsed(words) {
            Ok(Look {
                command: Command::Apply { wallpaper, .. },
                ..
            }) => assert_eq!(wallpaper.as_deref(), want, "{words:?}"),
            other => panic!("{words:?}: {other:?}"),
        }
    }
    for words in [
        &["apply", "linen", "--wallpaper"][..],
        &["apply", "linen", "--wallpaper="][..],
        &["apply", "linen", "--wallpaper", "Not A Name"][..],
        &["apply", "--keep", "--wallpaper", "afterglow"][..],
    ] {
        assert!(parsed(words).is_err(), "{words:?} refuses");
    }
}

/// A reverter that cannot start takes only its own preview file with it:
/// one a newer apply armed meanwhile stays pending.
#[test]
fn a_reverter_that_cannot_start_leaves_a_newer_preview_armed() {
    let state = tempfile::tempdir().expect("a scratch dir");
    let newer = cycle::Preview {
        revert_to: Some("look-a".to_owned()),
        revert_wallpaper: None,
        from_generation: 2,
    };
    cycle::write_preview(state.path(), &newer).expect("a preview file");
    // No argument can carry a NUL, so the reverter's spawn fails.
    let look = Look {
        command: Command::Current,
        state: Some(state.path().to_owned()),
        socket: Some(PathBuf::from("no\0socket")),
        json: false,
    };
    // The timer that fails to start is an older swap's.
    let refused = super::arm_preview_timer(&look, 1, 30).expect_err("no reverter");
    assert!(
        refused.contains("the preview timer never started"),
        "{refused}"
    );
    assert_eq!(
        cycle::read_preview(state.path()),
        cycle::PreviewRead::Present(newer)
    );
    // Its own preview does go.
    super::arm_preview_timer(&look, 2, 30).expect_err("no reverter");
    assert_eq!(
        cycle::read_preview(state.path()),
        cycle::PreviewRead::Missing
    );
}
