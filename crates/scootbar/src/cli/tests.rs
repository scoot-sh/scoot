use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

use super::{
    Command, Error, ModulesError, Msg, MsgError, Topic, daemon_help, msg_help, parse, usage,
    version_string,
};
use crate::bar::{Bar, Edge, Layer, MAX_HEIGHT, Margin, MarginError};
use crate::color::{Color, ColorError};
use crate::config::{Config, MAX_FONT_SIZE};
use crate::layout::{Layout, MAX_GAP};

fn run(args: &[&str]) -> Result<Command, Error> {
    parse(args.iter().map(OsString::from))
}

fn config(args: &[&str]) -> Config {
    let mut all = vec!["daemon"];
    all.extend_from_slice(args);
    match run(&all) {
        Ok(Command::Daemon(command)) => *command.config,
        other => panic!("{args:?}: {other:?}"),
    }
}

fn daemon(args: &[&str]) -> Bar {
    config(args).bar
}

#[test]
fn plain_daemon_is_the_default_bar() {
    assert_eq!(config(&[]), Config::default());
    assert_eq!(daemon(&[]), Bar::default());
}

#[test]
fn every_flag_takes_its_value_either_way() {
    let bar = Bar {
        edge: Edge::Bottom,
        height: 40,
        margin: Margin {
            top: 8,
            right: 4,
            bottom: 8,
            left: 4,
        },
        ..Bar::default()
    };
    assert_eq!(
        daemon(&["--edge", "bottom", "--height", "40", "--margin", "8,4",]),
        bar
    );
    assert_eq!(
        daemon(&["--margin=8,4", "--height=40", "--edge=bottom"]),
        bar
    );
}

#[test]
fn help_and_version() {
    assert_eq!(run(&["--help"]), Ok(Command::Help(Topic::Main)));
    assert_eq!(run(&["-h"]), Ok(Command::Help(Topic::Main)));
    assert_eq!(run(&["help"]), Ok(Command::Help(Topic::Main)));
    assert_eq!(run(&["help", "daemon"]), Ok(Command::Help(Topic::Daemon)));
    assert_eq!(run(&["daemon", "--help"]), Ok(Command::Help(Topic::Daemon)));
    assert_eq!(run(&["daemon", "-h"]), Ok(Command::Help(Topic::Daemon)));
    assert_eq!(run(&["--version"]), Ok(Command::Version));
    assert_eq!(run(&["-V"]), Ok(Command::Version));
    assert!(version_string().starts_with("scootbar "));
    assert!(usage().contains("scootbar daemon"));
    for flag in super::FLAGS {
        assert!(daemon_help().contains(flag), "{flag} is not documented");
    }
}

#[test]
fn help_json_routes_and_typos_teach() {
    assert_eq!(run(&["--help", "--json"]), Ok(Command::Help(Topic::Json)));
    assert_eq!(run(&["help", "--json"]), Ok(Command::Help(Topic::Json)));
    assert_eq!(run(&["help", "help"]), Ok(Command::Help(Topic::Main)));
    assert_eq!(run(&["msg", "help"]), Ok(Command::Help(Topic::Msg)));
    assert_eq!(run(&["daemon", "help"]), Ok(Command::Help(Topic::Daemon)));
    assert!(Topic::Json.text().as_ref().contains("\"schema_version\""));
    assert!(matches!(
        run(&["daemon", "--heigth", "30"]),
        Err(Error::Hint { .. })
    ));
    let error = run(&["daemon", "--heigth", "30"]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "unexpected `--heigth` for `daemon` \
         (did you mean `--height`? see `scootbar help daemon`)"
    );
    assert!(matches!(run(&["msg", "qurey"]), Err(Error::Hint { .. })));
    assert_eq!(run(&["bar"]), Err(Error::Unknown("bar".into())));
    assert!(matches!(
        run(&["msg", "xyzzy"]),
        Err(Error::Msg(MsgError::Unknown(_)))
    ));
}

#[test]
fn help_pages_stay_plain_short_and_ordered() {
    // The contract: plain text (no color escapes), wrapped under 100
    // columns, the same section order in every page.
    let main = Topic::Main.text();
    let ordered = [
        "USAGE:",
        "COMMANDS:",
        "EXAMPLES:",
        "EXIT CODES:",
        "ENVIRONMENT:",
        "SEE ALSO:",
    ];
    let mut cursor = 0;
    for section in ordered {
        let found = main[cursor..]
            .find(section)
            .unwrap_or_else(|| panic!("`{section}` missing or out of order"));
        cursor += found + section.len();
    }
    let msg = Topic::Msg.text();
    let mut cursor = 0;
    for section in ["USAGE:", "EXAMPLES:", "EXIT CODES:", "SEE ALSO:"] {
        let found = msg[cursor..]
            .find(section)
            .unwrap_or_else(|| panic!("msg `{section}` missing or out of order"));
        cursor += found + section.len();
    }
    let daemon = Topic::Daemon.text();
    assert!(
        daemon.contains("EXIT CODES:"),
        "daemon page lost its exit codes"
    );
    assert!(
        daemon.contains("SEE ALSO:"),
        "daemon page lost its see-also"
    );
    for (name, page) in [("main", main), ("msg", msg), ("daemon", daemon)] {
        assert!(
            !page.contains('\x1b'),
            "{name} must not carry color escapes"
        );
        for line in page.as_ref().lines() {
            assert!(
                line.chars().count() < 100,
                "{name}: line over 99 columns: `{line}`"
            );
        }
    }
}

#[test]
fn usage_errors() {
    assert_eq!(run(&[]), Err(Error::Missing));
    assert_eq!(run(&["bar"]), Err(Error::Unknown("bar".into())));
    assert_eq!(run(&["help", "bar"]), Err(Error::Unknown("bar".into())));
    assert!(matches!(
        run(&["help", "daemon", "x"]),
        Err(Error::Unexpected { .. })
    ));
    assert!(matches!(
        run(&["--version", "x"]),
        Err(Error::Unexpected { .. })
    ));
    assert!(matches!(
        run(&["daemon", "--help", "x"]),
        Err(Error::Unexpected { .. })
    ));
    // `--help` after a flag is not a help request: it is refused, rather
    // than silently dropping what came before.
    assert!(matches!(
        run(&["daemon", "--height", "30", "--help"]),
        Err(Error::Unexpected { .. })
    ));
    assert!(matches!(
        run(&["daemon", "--width", "30"]),
        Err(Error::Unexpected { .. })
    ));
    assert!(matches!(
        run(&["daemon", "stray"]),
        Err(Error::Unexpected { .. })
    ));
    // `=` only splits a flag, never a stray argument.
    assert!(matches!(
        run(&["daemon", "a=b"]),
        Err(Error::Unexpected { .. })
    ));
}

#[test]
fn a_flag_needs_its_value_once() {
    assert_eq!(
        run(&["daemon", "--height"]),
        Err(Error::MissingValue("--height"))
    );
    assert_eq!(
        run(&["daemon", "--edge", "top", "--edge", "bottom"]),
        Err(Error::Repeated("--edge"))
    );
    assert_eq!(
        run(&["daemon", "--height", "30", "--height", "x"]),
        Err(Error::Repeated("--height"))
    );
}

#[test]
fn bad_values_say_what_they_take() {
    assert_eq!(
        run(&["daemon", "--edge", "left"]),
        Err(Error::Edge("left".into()))
    );
    assert_eq!(
        run(&["daemon", "--height", "0"]),
        Err(Error::Height("0".into()))
    );
    assert_eq!(
        run(&["daemon", "--height", &(MAX_HEIGHT + 1).to_string()]),
        Err(Error::Height((MAX_HEIGHT + 1).to_string()))
    );
    assert_eq!(
        run(&["daemon", "--height="]),
        Err(Error::Height(String::new()))
    );
    assert_eq!(
        run(&["daemon", "--margin", "1,2,3,4,5"]),
        Err(Error::Margin {
            value: "1,2,3,4,5".into(),
            error: MarginError::Malformed
        })
    );
    assert_eq!(
        run(&["daemon", "--background", "1e1e2e"]),
        Err(Error::Color {
            flag: "--background",
            value: "1e1e2e".into(),
            error: ColorError
        })
    );
    let message = run(&["daemon", "--height", "x"]).unwrap_err().to_string();
    assert!(message.contains("1 to 1024"), "{message}");
}

#[test]
fn non_utf8_arguments_are_errors_not_panics() {
    let bad = OsString::from_vec(vec![b'd', 0xff]);
    assert!(matches!(parse([bad.clone()]), Err(Error::Unknown(_))));
    assert!(matches!(
        parse([OsString::from("daemon"), bad.clone()]),
        Err(Error::Unexpected { .. })
    ));
    assert!(matches!(
        parse([OsString::from("daemon"), OsString::from("--height"), bad]),
        Err(Error::Height(_))
    ));
}

#[test]
fn colors_and_text() {
    let config = config(&[
        "--background",
        "#102030",
        "--foreground=#AABBCC",
        "--font",
        "/some/font.ttf",
        "--font-size",
        "20",
    ]);
    assert_eq!(
        config.theme.background,
        Color {
            r: 0x10,
            g: 0x20,
            b: 0x30
        }
    );
    assert_eq!(
        config.theme.foreground,
        Color {
            r: 0xaa,
            g: 0xbb,
            b: 0xcc
        }
    );
    assert_eq!(
        config.font.as_deref(),
        Some(std::path::Path::new("/some/font.ttf"))
    );
    assert_eq!(config.font_size, 20);
    assert!(matches!(
        run(&["daemon", "--foreground", "red"]),
        Err(Error::Color {
            flag: "--foreground",
            ..
        })
    ));
    for bad in ["0", &(MAX_FONT_SIZE + 1).to_string(), "1.5", "+3", ""] {
        assert_eq!(
            run(&["daemon", "--font-size", bad]),
            Err(Error::FontSize(bad.to_owned()))
        );
    }
    assert_eq!(config_font_size_max(), MAX_FONT_SIZE);
}

fn config_font_size_max() -> u32 {
    config(&["--font-size", &MAX_FONT_SIZE.to_string()]).font_size
}

/// A font path is any bytes: a file name need not be UTF-8.
#[test]
fn a_font_path_need_not_be_utf8() {
    let raw = OsString::from_vec(vec![b'/', 0xff]);
    let parsed = parse([
        OsString::from("daemon"),
        OsString::from("--font"),
        raw.clone(),
    ]);
    match parsed {
        Ok(Command::Daemon(command)) => {
            assert_eq!(command.config.font.unwrap().into_os_string(), raw);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_layout_is_what_is_listed() {
    let default = config(&[]).layout;
    assert_eq!(default, Layout::default());
    #[cfg(feature = "clock")]
    assert_eq!(default.center, ["clock"]);
    #[cfg(feature = "clock")]
    {
        // Any section given sets the whole layout.
        let right = config(&["--right", "clock"]).layout;
        assert_eq!(right.right, ["clock"]);
        assert!(right.center.is_empty() && right.left.is_empty());
        assert!(config(&["--center", ""]).layout.is_empty());
        assert_eq!(
            run(&["daemon", "--left", "clock", "--right", "clock"]),
            Err(Error::Modules {
                flag: "--right",
                error: ModulesError::Twice("clock")
            })
        );
        assert_eq!(
            run(&["daemon", "--center", "clock,clock"]),
            Err(Error::Modules {
                flag: "--center",
                error: ModulesError::Twice("clock")
            })
        );
    }
    // A module no build has: unknown everywhere.
    let unknown = run(&["daemon", "--left", "wifi"]);
    assert_eq!(
        unknown,
        Err(Error::Modules {
            flag: "--left",
            error: ModulesError::Unknown("wifi".into())
        })
    );
    let message = unknown.unwrap_err().to_string();
    assert!(message.contains("no module `wifi`"), "{message}");
    assert!(matches!(
        run(&["daemon", "--left", "clock,"]),
        Err(Error::Modules { .. })
    ));
}

#[test]
#[cfg(all(feature = "clock", feature = "workspaces"))]
fn a_separator_mark_groups_flag_modules() {
    let layout = config(&["--left", "clock,|,workspaces"]).layout;
    assert_eq!(layout.left, ["clock", "|", "workspaces"]);
    assert!(layout.has_markers(crate::layout::Section::Left));
    assert!(!layout.has_markers(crate::layout::Section::Center));
    let plain = config(&["--left", "clock,workspaces"]).layout;
    assert!(!plain.has_markers(crate::layout::Section::Left));
}

#[test]
fn a_stray_separator_mark_is_refused() {
    assert_eq!(
        run(&["daemon", "--left", "|"]),
        Err(Error::Modules {
            flag: "--left",
            error: ModulesError::SeparatorFirst,
        })
    );
    #[cfg(feature = "clock")]
    {
        assert_eq!(
            run(&["daemon", "--left", "clock,|"]),
            Err(Error::Modules {
                flag: "--left",
                error: ModulesError::SeparatorLast,
            })
        );
        assert_eq!(
            run(&["daemon", "--left", "clock,|,|"]),
            Err(Error::Modules {
                flag: "--left",
                error: ModulesError::SeparatorDoubled,
            })
        );
        let message = run(&["daemon", "--left", "|"]).unwrap_err().to_string();
        assert!(message.contains("no module before it"), "{message}");
    }
}

#[test]
fn padding_and_spacing() {
    let layout = config(&["--padding", "0", "--spacing", "12"]).layout;
    assert_eq!((layout.padding, layout.spacing), (0, 12));
    assert_eq!(
        run(&["daemon", "--padding", &(MAX_GAP + 1).to_string()]),
        Err(Error::Gap {
            flag: "--padding",
            value: (MAX_GAP + 1).to_string()
        })
    );
    assert!(matches!(
        run(&["daemon", "--spacing", "-1"]),
        Err(Error::Gap {
            flag: "--spacing",
            ..
        })
    ));
}

#[cfg(feature = "clock")]
#[test]
fn the_clock_format_is_checked_when_read() {
    use crate::modules::clock::format::{Error as FormatError, Format};
    let clock = config(&["--clock-format", "%H:%M"]).modules.clock;
    assert_eq!(clock.format, Format::parse("%H:%M").unwrap());
    assert_eq!(
        run(&["daemon", "--clock-format", "%Q"]),
        Err(Error::ClockFormat {
            value: "%Q".into(),
            error: FormatError::Unknown('Q')
        })
    );
    let message = run(&["daemon", "--clock-format", "a\nb"])
        .unwrap_err()
        .to_string();
    assert!(message.contains("control character"), "{message}");
    assert!(message.contains("\\n"), "the newline is escaped: {message}");
}

/// The help documents what this build has, and nothing it lacks.
#[test]
fn the_help_matches_the_build() {
    let has_clock = crate::modules::find("clock").is_some();
    let has_workspaces = crate::modules::find("workspaces").is_some();
    let has_title = crate::modules::find("window-title").is_some();
    let has_battery = crate::modules::find("battery").is_some();
    let has_brightness = crate::modules::find("brightness").is_some();
    let has_bluetooth = crate::modules::find("bluetooth").is_some();
    let has_power = crate::modules::find("power").is_some();
    let has_looks = crate::modules::find("looks").is_some();
    assert_eq!(daemon_help().contains("--clock-format"), has_clock);
    // Battery sorts first, then bluetooth, then brightness, so with the
    // clock the list opens with whichever of them this build has.
    if has_clock {
        match (has_battery, has_bluetooth, has_brightness) {
            (true, true, true) => {
                assert!(daemon_help().contains("Modules: battery, bluetooth, brightness, clock"))
            }
            (true, true, false) => {
                assert!(daemon_help().contains("Modules: battery, bluetooth, clock"))
            }
            (true, false, true) => {
                assert!(daemon_help().contains("Modules: battery, brightness, clock"))
            }
            (true, false, false) => assert!(daemon_help().contains("Modules: battery, clock")),
            (false, true, true) => {
                assert!(daemon_help().contains("Modules: bluetooth, brightness, clock"))
            }
            (false, true, false) => assert!(daemon_help().contains("Modules: bluetooth, clock")),
            (false, false, true) => {
                assert!(daemon_help().contains("Modules: brightness, clock"))
            }
            (false, false, false) => assert!(daemon_help().contains("Modules: clock")),
        }
    } else {
        assert!(!daemon_help().contains("Modules: clock"));
    }
    assert_eq!(
        daemon_help().contains("the minimap module"),
        crate::modules::find("minimap").is_some()
    );
    assert_eq!(usage().contains("a clock"), has_clock);
    assert_eq!(usage().contains("workspaces"), has_workspaces);
    assert_eq!(
        daemon_help().contains("the workspaces module"),
        has_workspaces
    );
    assert_eq!(daemon_help().contains("ext-workspace-v1"), has_workspaces);
    assert_eq!(daemon_help().contains("the window-title module"), has_title);
    assert_eq!(
        daemon_help().contains("wlr-foreign-toplevel-management-v1"),
        has_title
    );
    assert_eq!(daemon_help().contains("window-title"), has_title);
    assert_eq!(daemon_help().contains("the battery module"), has_battery);
    assert_eq!(daemon_help().contains("battery.warn-below"), has_battery);
    assert_eq!(daemon_help().contains("battery"), has_battery);
    let has_network = crate::modules::find("network").is_some();
    assert_eq!(daemon_help().contains("the network module"), has_network);
    assert_eq!(daemon_help().contains("network.menu-command"), has_network);
    assert_eq!(daemon_help().contains("network"), has_network);
    assert_eq!(
        daemon_help().contains("the brightness module"),
        has_brightness
    );
    assert_eq!(daemon_help().contains("brightness.step"), has_brightness);
    assert_eq!(daemon_help().contains("brightness"), has_brightness);
    let has_tray = crate::modules::find("tray").is_some();
    assert_eq!(daemon_help().contains("the tray module"), has_tray);
    assert_eq!(daemon_help().contains("StatusNotifierItem"), has_tray);
    assert_eq!(daemon_help().contains("tray"), has_tray);
    // Tray sorts after network, so with both the list names it there
    // (after power, when the power module is in the build).
    if has_network && has_tray {
        if has_power {
            assert!(daemon_help().contains("network, power, tray"));
        } else {
            assert!(daemon_help().contains("network, tray"));
        }
    }
    let has_media = crate::modules::find("media").is_some();
    assert_eq!(daemon_help().contains("the media module"), has_media);
    assert_eq!(daemon_help().contains("MPRIS"), has_media);
    assert_eq!(daemon_help().contains("media.player"), has_media);
    // Media sorts after the clock, so with both the list names it there
    // (after `looks`, when the looks module is in the build).
    if has_clock && has_media {
        if has_looks {
            assert!(daemon_help().contains("clock, looks, media"));
        } else {
            assert!(daemon_help().contains("clock, media"));
        }
    }
    let has_bluetooth = crate::modules::find("bluetooth").is_some();
    assert_eq!(
        daemon_help().contains("the bluetooth module"),
        has_bluetooth
    );
    assert_eq!(daemon_help().contains("BlueZ"), has_bluetooth);
    assert_eq!(
        daemon_help().contains("bluetooth.menu-command"),
        has_bluetooth
    );
    if has_battery && has_bluetooth {
        assert!(daemon_help().contains("battery, bluetooth"));
    }
    assert_eq!(daemon_help().contains("the power module"), has_power);
    assert_eq!(daemon_help().contains("power.lock-command"), has_power);
    // (Bare "power" collides with the bluetooth text's "adapter's power".)
    assert_eq!(daemon_help().contains("power.icon"), has_power);
    if has_network && has_power {
        assert!(daemon_help().contains("network, power"));
    }
    if has_power && has_tray {
        assert!(daemon_help().contains("power, tray"));
    }
    assert_eq!(daemon_help().contains("the looks module"), has_looks);
    for flag in super::FLAGS {
        assert!(daemon_help().contains(flag), "{flag} is not documented");
    }
    assert!(!daemon_help().contains("wakes once a minute"));
    // Without the `push` feature no page names a push module: neither the
    // main nor the daemon page ever does, and the msg page's `set` rows
    // follow the feature. (The JSON half is
    // `the_set_row_names_no_push_module_without_the_feature` in `help::tests`.)
    assert!(
        !usage().contains("push"),
        "the main page names a push module"
    );
    assert!(
        !daemon_help().contains("push"),
        "the daemon page names a push module"
    );
    assert_eq!(
        msg_help().contains("push"),
        cfg!(feature = "push"),
        "the msg page's `set` rows do not follow the `push` feature"
    );
    // Every page ends on the live agent index, rendered from the one docs
    // constant -- never a hardcoded domain.
    let index = format!("{}/llms.txt", scoot_ipc::DOCS_URL);
    for (name, page) in [
        ("main", usage()),
        ("daemon", daemon_help()),
        ("msg", msg_help()),
    ] {
        assert!(
            page.contains(&index),
            "{name} does not name the live agent index"
        );
    }
}

/// The `Modules:` line names exactly the modules this build has, in
/// alphabetical order, whichever features it was built with: the line is
/// built at run time from the registry, and a missing or misplaced name
/// is a build whose help lies about what it can place.
#[test]
fn the_modules_line_is_the_registry_in_order() {
    let mut ids: Vec<&str> = crate::modules::REGISTRY
        .iter()
        .map(|spec| spec.id)
        .collect();
    ids.sort_unstable();
    let help = daemon_help();
    let Some(at) = help.find("Modules: ") else {
        assert!(ids.is_empty(), "{ids:?} built, and no Modules: line");
        assert!(help.contains("This build has none"));
        return;
    };
    // The list wraps past 99 columns (the separator at a wrap is `,` plus
    // a newline the test folds back), so unfold before comparing.
    let tail = &help[at + "Modules: ".len()..];
    let unfolded = tail.replace(",\n            ", ", ");
    let line = unfolded.lines().next().unwrap_or("");
    let listed: Vec<&str> = line.split(", ").collect();
    assert_eq!(listed, ids, "{line:?}");
}

#[test]
fn msg_commands_parse() {
    assert_eq!(
        run(&["msg", "query"]),
        Ok(Command::Msg(Msg::Query { id: None }))
    );
    assert_eq!(run(&["msg", "layout"]), Ok(Command::Msg(Msg::Layout)));
    assert_eq!(
        run(&["msg", "reload"]),
        Ok(Command::Msg(Msg::Reload { look: false }))
    );
    assert_eq!(
        run(&["msg", "reload", "--look"]),
        Ok(Command::Msg(Msg::Reload { look: true }))
    );
    assert!(run(&["msg", "reload", "--bogus"]).is_err());
    assert!(run(&["msg", "reload", "--look", "extra"]).is_err());
    assert_eq!(run(&["msg", "version"]), Ok(Command::Msg(Msg::Version)));
    assert_eq!(run(&["msg", "kill"]), Ok(Command::Msg(Msg::Kill)));
    assert_eq!(run(&["msg", "--help"]), Ok(Command::Help(Topic::Msg)));
    assert_eq!(run(&["help", "msg"]), Ok(Command::Help(Topic::Msg)));
    assert!(usage().contains("msg"));
    assert!(msg_help().contains("reload"));
}

#[test]
#[cfg(any(feature = "clock", feature = "workspaces"))]
fn msg_set_takes_an_id_and_json() {
    #[cfg(feature = "clock")]
    let id = "clock";
    #[cfg(all(not(feature = "clock"), feature = "workspaces"))]
    let id = "workspaces";
    match run(&["msg", "set", id, "{\"on\":true}"]) {
        Ok(Command::Msg(Msg::Set { id: got, value })) => {
            assert_eq!(got, id.to_owned());
            assert_eq!(value, "{\"on\":true}");
        }
        other => panic!("{other:?}"),
    }
    // Any JSON value goes, even a bare one.
    assert!(matches!(
        run(&["msg", "set", id, "1"]),
        Ok(Command::Msg(Msg::Set { .. }))
    ));
}

#[test]
fn msg_toast_takes_its_source_its_value_and_its_options() {
    assert_eq!(
        run(&["msg", "toast", "volume", "49"]),
        Ok(Command::Msg(Msg::Toast {
            source: "volume".to_owned(),
            value: 49,
            max: 100,
            muted: false,
        }))
    );
    assert_eq!(
        run(&[
            "msg",
            "toast",
            "brightness",
            "38",
            "--max",
            "120",
            "--muted",
        ]),
        Ok(Command::Msg(Msg::Toast {
            source: "brightness".to_owned(),
            value: 38,
            max: 120,
            muted: true,
        }))
    );
    assert_eq!(
        run(&["msg", "toast"]),
        Err(Error::Msg(MsgError::NeedsSource))
    );
    assert_eq!(
        run(&["msg", "toast", "volume"]),
        Err(Error::Msg(MsgError::NeedsToastValue))
    );
    let bad = run(&["msg", "toast", "volume", "loud"])
        .unwrap_err()
        .to_string();
    assert!(bad.contains("loud"), "{bad}");
    let bad = run(&["msg", "toast", "volume", "49", "--max", "0"])
        .unwrap_err()
        .to_string();
    assert!(bad.contains("toast max"), "{bad}");
    assert_eq!(
        run(&["msg", "toast", "no way", "49"]).unwrap_err(),
        Error::Msg(MsgError::BadModuleId("no way".to_owned()))
    );
    assert!(msg_help().contains("toast"));
}

#[test]
fn msg_refusals_name_what_is_wrong() {
    assert_eq!(run(&["msg"]), Err(Error::Msg(MsgError::Missing)));
    let unknown = run(&["msg", "halt"]).unwrap_err().to_string();
    assert!(unknown.contains("halt"), "{unknown}");
    assert_eq!(run(&["msg", "set"]), Err(Error::Msg(MsgError::NeedsId)));
    assert_eq!(
        run(&["msg", "set", "clock"]),
        Err(Error::Msg(MsgError::NeedsValue))
    );
    // Any well-formed id goes (the daemon knows what is placed); a malformed
    // one is refused by name.
    assert!(run(&["msg", "set", "battery", "{}"]).is_ok());
    let bad = run(&["msg", "set", "no way", "{}"])
        .unwrap_err()
        .to_string();
    assert!(bad.contains("no way") && bad.contains("module id"), "{bad}");
    assert!(run(&["msg", "set", "", "{}"]).is_err());
    let extra = run(&["msg", "query", "x", "y"]).unwrap_err().to_string();
    assert!(extra.contains("msg"), "{extra}");
    let extra = run(&["msg", "layout", "x"]).unwrap_err().to_string();
    assert!(extra.contains("msg"), "{extra}");
}

#[test]
fn msg_query_may_name_a_module() {
    assert_eq!(
        run(&["msg", "query", "clock"]),
        Ok(Command::Msg(Msg::Query {
            id: Some("clock".into())
        }))
    );
    assert_eq!(
        run(&["msg", "query", "no way"]),
        Err(Error::Msg(MsgError::BadModuleId("no way".into())))
    );
}

#[test]
fn msg_invoke_takes_an_action_a_number_and_an_output() {
    assert_eq!(
        run(&["msg", "invoke", "volume", "scroll-up"]),
        Ok(Command::Msg(Msg::Invoke {
            id: "volume".into(),
            action: "scroll-up".into(),
            arg: None,
            output: None,
        }))
    );
    assert_eq!(
        run(&["msg", "invoke", "volume", "raise", "-5", "--output", "DP-1"]),
        Ok(Command::Msg(Msg::Invoke {
            id: "volume".into(),
            action: "raise".into(),
            arg: Some(-5),
            output: Some("DP-1".into()),
        }))
    );
    assert!(matches!(
        run(&["msg", "invoke", "v", "raise", "--output", "DP-1", "3"]),
        Ok(Command::Msg(Msg::Invoke {
            arg: Some(3),
            output: Some(_),
            ..
        }))
    ));
}

#[test]
fn msg_invoke_refusals_name_what_is_wrong() {
    assert_eq!(run(&["msg", "invoke"]), Err(Error::Msg(MsgError::NeedsId)));
    assert_eq!(
        run(&["msg", "invoke", "volume"]),
        Err(Error::Msg(MsgError::NeedsAction))
    );
    assert_eq!(
        run(&["msg", "invoke", "no way", "x"]),
        Err(Error::Msg(MsgError::BadModuleId("no way".into())))
    );
    assert_eq!(
        run(&["msg", "invoke", "v", "x", "1.5"]),
        Err(Error::Msg(MsgError::BadArg("1.5".into())))
    );
    assert_eq!(
        run(&["msg", "invoke", "v", "x", "99999999999"]),
        Err(Error::Msg(MsgError::BadArg("99999999999".into())))
    );
    assert_eq!(
        run(&["msg", "invoke", "v", "x", "--output"]),
        Err(Error::Msg(MsgError::NeedsOutput))
    );
    assert!(run(&["msg", "invoke", "v", "x", "1", "2"]).is_err());
    assert!(run(&["msg", "invoke", "v", "x", "--output", "a", "--output", "b"]).is_err());
}

#[test]
fn msg_subscribe_names_kinds_and_none_means_every_kind() {
    use crate::control::protocol::EventKind;
    assert_eq!(
        run(&["msg", "subscribe"]),
        Ok(Command::Msg(Msg::Subscribe {
            events: vec![EventKind::Module, EventKind::Output]
        }))
    );
    assert_eq!(
        run(&["msg", "subscribe", "output", "output"]),
        Ok(Command::Msg(Msg::Subscribe {
            events: vec![EventKind::Output]
        }))
    );
    let bad = run(&["msg", "subscribe", "window"])
        .unwrap_err()
        .to_string();
    assert!(
        bad.contains("window") && bad.contains("module, output"),
        "{bad}"
    );
}

#[test]
#[cfg(any(feature = "clock", feature = "workspaces"))]
fn msg_set_with_bad_json_names_it() {
    #[cfg(feature = "clock")]
    let id = "clock";
    #[cfg(all(not(feature = "clock"), feature = "workspaces"))]
    let id = "workspaces";
    let bad = run(&["msg", "set", id, "{oops}"]).unwrap_err().to_string();
    assert!(bad.contains("not JSON"), "{bad}");
}

#[test]
fn config_flag_names_the_file_and_changes_nothing_else() {
    match run(&["daemon", "--config", "/tmp/bar.toml"]) {
        Ok(Command::Daemon(command)) => {
            assert_eq!(
                command.file,
                Some(std::path::PathBuf::from("/tmp/bar.toml"))
            );
            assert_eq!(*command.config, Config::default());
        }
        other => panic!("{other:?}"),
    }
    // Either spelling, and twice is still twice.
    assert!(matches!(
        run(&["daemon", "--config=/tmp/bar.toml"]),
        Ok(Command::Daemon(_))
    ));
    assert!(matches!(
        run(&["daemon", "--config", "a", "--config", "b"]),
        Err(Error::Repeated("--config"))
    ));
    assert!(matches!(
        run(&["daemon", "--config"]),
        Err(Error::MissingValue("--config"))
    ));
}

#[test]
#[cfg(any(feature = "clock", feature = "workspaces"))]
fn flags_overlay_the_file_section_by_section() {
    #[cfg(feature = "clock")]
    let id = "clock";
    #[cfg(all(not(feature = "clock"), feature = "workspaces"))]
    let id = "workspaces";
    // One flag replaces its own section; the file's other sections stand.
    #[cfg(all(feature = "clock", feature = "workspaces"))]
    {
        let mut base = Config::default();
        base.layout.left = vec!["workspaces"];
        base.layout.center = vec![];
        let command = match run(&["daemon", "--right", id]) {
            Ok(Command::Daemon(command)) => command,
            other => panic!("{other:?}"),
        };
        command.given.overlay(&mut base).unwrap();
        assert_eq!(base.layout.left, ["workspaces"]);
        assert_eq!(base.layout.right, [id]);
    }
    // One module in the build: an empty section still replaces only
    // itself, leaving the file's placement standing.
    #[cfg(not(all(feature = "clock", feature = "workspaces")))]
    {
        let mut base = Config::default();
        base.layout.left = vec![id];
        base.layout.center = vec![];
        let command = match run(&["daemon", "--center", ""]) {
            Ok(Command::Daemon(command)) => command,
            other => panic!("{other:?}"),
        };
        command.given.overlay(&mut base).unwrap();
        assert_eq!(base.layout.left, [id]);
        assert!(base.layout.center.is_empty());
    }
    let mut base = Config {
        layout: Layout {
            left: vec![id],
            center: vec![],
            right: vec![],
            padding: 8,
            spacing: 0,
            separator: 0,
            margins: vec![],
        },
        ..Config::default()
    };
    let command = match run(&["daemon", "--right", id]) {
        Ok(Command::Daemon(command)) => command,
        other => panic!("{other:?}"),
    };
    let error = command.given.overlay(&mut base).unwrap_err().to_string();
    assert!(error.contains("twice"), "{error}");
    let mut base = Config::default();
    let command = match run(&["daemon", "--height", "40"]) {
        Ok(Command::Daemon(command)) => command,
        other => panic!("{other:?}"),
    };
    command.given.overlay(&mut base).unwrap();
    assert_eq!(base.bar.height, 40);
}

#[test]
fn layer_and_exclusive_flags_take_their_values() {
    let bar = daemon(&["--layer", "overlay", "--exclusive=false"]);
    assert_eq!(bar.layer, Layer::Overlay);
    assert!(!bar.exclusive);
    assert_eq!(daemon(&["--layer=bottom"]).layer, Layer::Bottom);
    assert_eq!(daemon(&[]).layer, Layer::Top);
    assert!(daemon(&["--exclusive", "true"]).exclusive);
    assert_eq!(
        run(&["daemon", "--layer", "background"]),
        Err(Error::Layer("background".into()))
    );
    for bad in ["yes", "1", "True", ""] {
        assert_eq!(
            run(&["daemon", "--exclusive", bad]),
            Err(Error::Exclusive(bad.into()))
        );
    }
    assert_eq!(
        run(&["daemon", "--layer", "top", "--layer", "top"]),
        Err(Error::Repeated("--layer"))
    );
}

#[test]
fn a_layer_flag_overlays_the_files_value() {
    let mut base = Config::default();
    base.bar.layer = Layer::Bottom;
    base.bar.exclusive = false;
    let given = match run(&["daemon", "--layer", "overlay"]) {
        Ok(Command::Daemon(command)) => command.given,
        other => panic!("{other:?}"),
    };
    given.overlay(&mut base).unwrap();
    assert_eq!(base.bar.layer, Layer::Overlay);
    assert!(!base.bar.exclusive);
}

#[test]
fn visibility_commands_take_no_arguments() {
    assert_eq!(run(&["msg", "hide"]), Ok(Command::Msg(Msg::Hide)));
    assert_eq!(run(&["msg", "show"]), Ok(Command::Msg(Msg::Show)));
    assert_eq!(run(&["msg", "toggle"]), Ok(Command::Msg(Msg::Toggle)));
    assert!(matches!(
        run(&["msg", "toggle", "now"]),
        Err(Error::Unexpected { .. })
    ));
    for word in ["hide", "show", "toggle"] {
        assert!(super::msg_help().contains(word), "{word}");
    }
}

#[test]
fn outputs_takes_all_or_connector_names() {
    use crate::policy::Select;
    assert_eq!(config(&[]).outputs.select, Select::All);
    assert_eq!(config(&["--outputs", "all"]).outputs.select, Select::All);
    assert_eq!(
        config(&["--outputs=DP-1,eDP-1"]).outputs.select,
        Select::Named(vec!["DP-1".into(), "eDP-1".into()])
    );
    // Only the exact word `all` is all: a connector called `All` is a name.
    assert_eq!(
        config(&["--outputs", "All"]).outputs.select,
        Select::Named(vec!["All".into()])
    );
}

#[test]
fn a_bad_outputs_value_is_refused() {
    for value in [
        "",
        ",",
        "DP-1,",
        ",DP-1",
        "DP-1,,DP-2",
        "DP-1,DP-1",
        "a\u{1b}b",
    ] {
        assert!(
            matches!(
                run(&["daemon", "--outputs", value]),
                Err(Error::Outputs { .. })
            ),
            "{value:?}"
        );
    }
    let many: Vec<String> = (0..=crate::policy::MAX_OUTPUTS)
        .map(|n| format!("O-{n}"))
        .collect();
    assert!(matches!(
        run(&["daemon", "--outputs", &many.join(",")]),
        Err(Error::Outputs { .. })
    ));
    assert_eq!(
        run(&["daemon", "--outputs", "a", "--outputs", "b"]),
        Err(Error::Repeated("--outputs"))
    );
    // Never echoed raw.
    let message = run(&["daemon", "--outputs", "a\u{1b}[31m,a\u{1b}[31m"])
        .unwrap_err()
        .to_string();
    assert!(!message.contains('\u{1b}'), "{message:?}");
}

/// The list over the file's `[output]` tables: a table the list leaves out
/// could never apply, so the pair is refused.
#[test]
fn the_flag_and_the_files_tables_are_checked_together() {
    use crate::policy::{BarOverride, Override, Policy, Select};
    let mut base = Config {
        outputs: Policy {
            select: Select::All,
            overrides: vec![Override {
                name: "DP-2".into(),
                bar: BarOverride::default(),
                font_size: None,
                modules: None,
                margin_gap: false,
            }],
        },
        ..Config::default()
    };
    let overlay = |base: &mut Config, list: &str| match run(&["daemon", "--outputs", list]) {
        Ok(Command::Daemon(command)) => command.given.overlay(base),
        other => panic!("{other:?}"),
    };
    let error = overlay(&mut base, "DP-1").unwrap_err().to_string();
    assert!(
        error.contains("DP-2") && error.contains("--outputs"),
        "{error}"
    );
    assert_eq!(overlay(&mut base, "DP-1,DP-2"), Ok(()));
    assert_eq!(overlay(&mut base, "all"), Ok(()));
    let mut base = Config::default();
    base.outputs.select = Select::Named(vec!["HDMI-A-1".into()]);
    match run(&["daemon", "--height", "30"]) {
        Ok(Command::Daemon(command)) => command.given.overlay(&mut base).unwrap(),
        other => panic!("{other:?}"),
    }
    assert_eq!(base.outputs.select, Select::Named(vec!["HDMI-A-1".into()]));
}

#[test]
fn check_is_a_switch_that_takes_no_value_and_may_come_once() {
    let check = |args: &[&str]| {
        let mut all = vec!["daemon"];
        all.extend_from_slice(args);
        run(&all)
    };
    match check(&["--check"]) {
        Ok(Command::Daemon(command)) => assert!(command.check),
        other => panic!("{other:?}"),
    }
    match check(&["--height", "40", "--check", "--config", "/x.toml"]) {
        Ok(Command::Daemon(command)) => {
            assert!(command.check);
            assert_eq!(command.file, Some("/x.toml".into()));
            assert_eq!(command.config.bar.height, 40);
        }
        other => panic!("{other:?}"),
    }
    match run(&["daemon"]) {
        Ok(Command::Daemon(command)) => assert!(!command.check),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        check(&["--check", "--check"]),
        Err(Error::Repeated("--check"))
    );
    assert!(matches!(
        check(&["--check=yes"]),
        Err(Error::Unexpected {
            command: "daemon",
            ..
        })
    ));
    assert!(run(&["msg", "--check"]).is_err());
}

#[test]
fn the_help_names_check() {
    assert!(usage().contains("scootbar daemon --check"));
    assert!(daemon_help().contains("--check validates"));
}

#[test]
fn msg_help_does_not_promise_that_exit_0_means_the_daemon_exited() {
    // A subscriber dropped with a full socket ends on a clean newline too.
    let help = super::msg_help();
    assert!(help.contains("does NOT mean the daemon exited"));
    assert!(help.contains("subscribe again and then query"));
    assert!(!help.contains("ends when the daemon does"));
}

#[test]
fn a_color_flag_leaves_a_state_ladder_as_written() {
    use crate::theme::{StateColors, Tint};
    let gray = |v: u8| Tint {
        color: Color { r: v, g: v, b: v },
        alpha: 0x40,
    };
    // The user's own ladder (say `hairline = "#35364a"` in bar.toml) with a
    // `--background` flag: the tints are blended over whatever background
    // the popup ends up with, so the flag changes the surface and nothing
    // else.
    let laddered = || {
        let mut base = Config::default();
        base.theme.state = Some(StateColors {
            hover: gray(1),
            pressed: gray(2),
            selected: gray(3),
            hairline: Tint::opaque(Color {
                r: 0x35,
                g: 0x36,
                b: 0x4a,
            }),
            highlight: gray(5),
        });
        base
    };
    let given = |args: &[&str]| match run(args) {
        Ok(Command::Daemon(command)) => command.given,
        other => panic!("{other:?}"),
    };
    for args in [
        &["daemon", "--background", "#101010"][..],
        &["daemon", "--foreground", "#ffffff"],
        &["daemon", "--height", "40"],
    ] {
        let mut base = laddered();
        given(args).overlay(&mut base).unwrap();
        assert_eq!(base.theme.state, laddered().theme.state, "{args:?}");
    }
    // No ladder: a color flag adds none.
    let mut base = Config::default();
    given(&["daemon", "--foreground", "#ffffff"])
        .overlay(&mut base)
        .unwrap();
    assert_eq!(base.theme.state, None);
}
