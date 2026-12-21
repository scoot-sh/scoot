use super::{DEFAULT_COMMAND, Settings, take};

fn parsed(text: &str) -> (Settings, Vec<String>) {
    let mut table: toml::Table = text.parse().unwrap();
    let mut notes = Vec::new();
    let settings = take(&mut table, &mut notes);
    assert!(table.is_empty(), "[screen-reader] is taken out");
    (settings, notes)
}

#[test]
fn with_nothing_set_it_is_orca_and_off_until_asked() {
    let (settings, notes) = parsed("");
    assert_eq!(settings, Settings::default());
    assert!(!settings.start);
    assert_eq!(settings.command, [DEFAULT_COMMAND]);
    assert!(notes.is_empty());
}

#[test]
fn start_and_command_are_read() {
    let (settings, notes) =
        parsed("[screen-reader]\nstart = true\ncommand = [\"/usr/bin/orca\", \"--replace\"]\n");
    assert!(settings.start);
    assert_eq!(settings.command, ["/usr/bin/orca", "--replace"]);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn what_cannot_be_used_keeps_its_default_with_a_note() {
    for (text, note) in [
        ("screen-reader = 1", "must be a table"),
        (
            "[screen-reader]\nstart = \"yes\"",
            "start` must be true or false",
        ),
        ("[screen-reader]\ncommand = []", "list of words"),
        ("[screen-reader]\ncommand = \"orca\"", "list of words"),
        ("[screen-reader]\ncommand = [\"\"]", "list of words"),
        (
            "[screen-reader]\nvoice = \"x\"",
            "unknown setting `screen-reader.voice`",
        ),
    ] {
        let (settings, notes) = parsed(text);
        assert_eq!(settings, Settings::default(), "{text}");
        assert_eq!(notes.len(), 1, "{text}: {notes:?}");
        assert!(notes[0].contains(note), "{text}: {notes:?}");
    }
}
