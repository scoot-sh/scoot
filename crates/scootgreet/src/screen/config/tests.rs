use super::*;

fn parsed(text: &str) -> (Config, Vec<String>) {
    let mut notes = Vec::new();
    let config = parse(text, Look::default(), &mut notes);
    (config, notes)
}

#[test]
fn nothing_set_is_the_default_and_nothing_wrong() {
    assert_eq!(parsed(""), (Config::default(), Vec::new()));
    assert_eq!(parsed("startup-timeout = 30").1, Vec::<String>::new());
}

#[test]
fn every_setting_is_read() {
    let (config, notes) = parsed(
        r##"
        startup-timeout = 30
        output = "DP-1"
        session = "gnome"
        fallback-session = "  scoot-session --verbose "
        text-scale = 1.5
        text-side = "center"
        [colors]
        accent = "#102030"
        [wallpaper]
        image = "/usr/share/backgrounds/hills.jpg"
        "##,
    );
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(config.output.as_deref(), Some("DP-1"));
    assert_eq!(config.session.as_deref(), Some("gnome"));
    assert_eq!(
        config.fallback_session.as_deref(),
        Some("scoot-session --verbose")
    );
    assert_eq!(config.text_scale, 1.5);
    assert_eq!(config.look.accent.r, 0x10);
    assert_ne!(config.look.side, Look::default().side);
    assert_eq!(
        config.wallpaper.as_deref(),
        Some(Path::new("/usr/share/backgrounds/hills.jpg"))
    );
    assert_eq!(parsed("text-scale = 2").0.text_scale, 2.0);
    assert!(parsed("high-contrast = true").0.look.high_contrast);
    assert!(!parsed("high-contrast = false").0.look.high_contrast);
    assert!(!parsed("user-list = false").0.user_list);
    assert!(parsed("user-list = true").0.user_list);
}

#[test]
fn the_user_list_shows_unless_turned_off() {
    assert!(Config::default().user_list);
    assert!(parsed("").0.user_list);
}

#[test]
fn high_contrast_wins_over_the_looks_colors() {
    let (config, _) = parsed("high-contrast = true\n[colors]\nforeground = \"#333333\"");
    assert_eq!(
        config.look.foreground,
        Look::default().contrasted().foreground
    );
}

#[test]
fn a_refused_setting_keeps_its_default_and_says_so() {
    for (text, names) in [
        ("output = 3", "output"),
        ("output = \"\"", "output"),
        ("output = \"a\\tb\"", "output"),
        ("session = \"../evil\"", "session"),
        ("fallback-session = \"\"", "fallback-session"),
        ("fallback-session = \"  \"", "fallback-session"),
        ("fallback-session = [\"scoot\"]", "fallback-session"),
        ("fallback-session = \"a\\nb\"", "fallback-session"),
        ("text-scale = 0.5", "text-scale"),
        ("text-scale = 3", "text-scale"),
        ("text-scale = nan", "text-scale"),
        ("text-scale = \"big\"", "text-scale"),
        ("high-contrast = \"yes\"", "high-contrast"),
        ("user-list = \"no\"", "user-list"),
        ("user-list = 0", "user-list"),
        ("wallpaper = \"/a.png\"", "wallpaper"),
        ("[wallpaper]\nimage = \"a.png\"", "wallpaper.image"),
        ("[wallpaper]\nimage = 1", "wallpaper.image"),
        ("[wallpaper]\nfit = \"fill\"", "wallpaper.fit"),
        ("tint = 1", "tint"),
        ("[colors]\naccent = \"loud\"", "accent"),
        ("not toml", "TOML"),
    ] {
        let (config, notes) = parsed(text);
        assert_eq!(config, Config::default(), "{text}");
        assert_eq!(notes.len(), 1, "{text}: {notes:?}");
        assert!(notes[0].contains(names), "{text}: {notes:?}");
        assert!(!notes[0].contains('\n'), "{text}: one line: {notes:?}");
    }
}

#[test]
fn a_fallback_session_past_its_bound_is_refused() {
    let long = format!("fallback-session = \"{}\"", "x".repeat(4097));
    let (config, notes) = parsed(&long);
    assert_eq!(config.fallback_session, None);
    assert!(notes[0].contains("fallback-session"), "{notes:?}");
    let fits = format!("fallback-session = \"{}\"", "x".repeat(4096));
    assert_eq!(
        parsed(&fits).0.fallback_session.map(|c| c.len()),
        Some(4096)
    );
}

#[test]
fn one_bad_setting_does_not_take_the_others_with_it() {
    let (config, notes) = parsed("text-scale = 9\nsession = \"sway\"\nhigh-contrast = true");
    assert_eq!(notes.len(), 1);
    assert_eq!(config.session.as_deref(), Some("sway"));
    assert!(config.look.high_contrast);
}

#[test]
fn files_that_are_missing_links_or_not_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("greet.toml");
    assert_eq!(load(&path), (Config::default(), Vec::new()), "missing");
    let real = dir.path().join("real.toml");
    std::fs::write(&real, "session = \"sway\"").unwrap();
    std::os::unix::fs::symlink(&real, &path).unwrap();
    assert_eq!(load(&path).0.session.as_deref(), Some("sway"));
    for (name, content) in [
        ("big", vec![b'#'; 70_000]),
        ("latin1", b"session = \"\xe9\"".to_vec()),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        let (config, notes) = load(&path);
        assert_eq!((config, notes.len()), (Config::default(), 1), "{name}");
    }
    let (config, notes) = load(dir.path());
    assert_eq!((config, notes.len()), (Config::default(), 1), "a directory");
}

#[test]
fn the_installed_look_is_under_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("look")).unwrap();
    std::fs::write(
        dir.path().join("look/greet.toml"),
        "motion = \"spring\"\nradius = 5\n[colors]\naccent = \"#010203\"",
    )
    .unwrap();
    let path = dir.path().join("greet.toml");
    let (config, notes) = load(&path);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(config.look.radius, 5);
    std::fs::write(&path, "radius = 9").unwrap();
    let (config, _) = load(&path);
    assert_eq!((config.look.radius, config.look.accent.r), (9, 1));
    assert!(!config.look.reduced_motion(), "its motion stays");
}
