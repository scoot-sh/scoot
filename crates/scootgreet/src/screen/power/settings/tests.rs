use scootui::entry::PowerAction;

use super::{Commands, MAX_ARG, MAX_ARGS, take};

fn parse(text: &str) -> (Commands, Vec<String>) {
    let mut table: toml::Table = text.parse().unwrap();
    let mut notes = Vec::new();
    let commands = take(&mut table, &mut notes);
    assert!(!table.contains_key("power"), "taken out of the table");
    (commands, notes)
}

#[test]
fn each_action_takes_its_own_argv() {
    let (commands, notes) = parse(
        r#"
        [power]
        suspend-command = ["/bin/systemctl", "suspend"]
        reboot-command = ["/sbin/reboot"]
        poweroff-command = ["/sbin/poweroff", "--no-wall"]
        "#,
    );
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        commands.get(PowerAction::Suspend),
        Some(&["/bin/systemctl".to_owned(), "suspend".to_owned()][..])
    );
    assert_eq!(
        commands.get(PowerAction::Restart),
        Some(&["/sbin/reboot".to_owned()][..])
    );
    assert_eq!(
        commands.get(PowerAction::ShutDown),
        Some(&["/sbin/poweroff".to_owned(), "--no-wall".to_owned()][..])
    );
}

#[test]
fn nothing_set_leaves_every_action_to_logind() {
    let (commands, notes) = parse("");
    assert_eq!(commands, Commands::default());
    assert!(notes.is_empty());
    let (commands, notes) = parse("[power]\n");
    assert_eq!(commands, Commands::default());
    assert!(notes.is_empty());
}

#[test]
fn a_command_that_cannot_be_used_is_left_out_and_named() {
    let long = "x".repeat(MAX_ARG + 1);
    let many = vec!["\"a\""; MAX_ARGS + 1].join(", ");
    // A NUL, as TOML writes one: a backslash, then u0000.
    let nul = format!("[\"/sbin/re{}u0000boot\"]", '\\');
    for bad in [
        "\"/sbin/reboot\"".to_owned(),
        "[]".to_owned(),
        "[\"\"]".to_owned(),
        "[\"/sbin/reboot\", 1]".to_owned(),
        nul,
        format!("[\"/sbin/reboot\", \"{long}\"]"),
        format!("[{many}]"),
        "{ program = \"/sbin/reboot\" }".to_owned(),
    ] {
        let (commands, notes) = parse(&format!("[power]\nreboot-command = {bad}\n"));
        assert_eq!(commands.get(PowerAction::Restart), None, "{bad}");
        assert_eq!(notes.len(), 1, "{bad}: {notes:?}");
        assert!(notes[0].contains("power.reboot-command"), "{notes:?}");
    }
}

#[test]
fn the_longest_command_allowed_is_kept() {
    let word = "x".repeat(MAX_ARG);
    let words = vec![format!("\"{word}\""); MAX_ARGS].join(", ");
    let (commands, notes) = parse(&format!("[power]\nsuspend-command = [{words}]\n"));
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        commands.get(PowerAction::Suspend).map(<[String]>::len),
        Some(MAX_ARGS)
    );
}

#[test]
fn unknown_keys_and_a_power_that_is_not_a_table_are_named() {
    let (commands, notes) = parse("[power]\nhibernate-command = [\"/bin/true\"]\n");
    assert_eq!(commands, Commands::default());
    assert_eq!(notes, ["unknown setting `power.hibernate-command`"]);
    let (commands, notes) = parse("power = \"off\"\n");
    assert_eq!(commands, Commands::default());
    assert_eq!(notes, ["`power` must be a table, [power]"]);
}
